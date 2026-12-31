//! 应用状态：设置 / 收藏 / 服务器 / 会话的内存权威副本。
//!
//! 上游用 signals + get_it 分发；这里收敛为一个带版本号的不可变快照仓，
//! UI 侧以「读取快照 + 提交事件」的方式使用，天然适配 GPUI 的渲染循环。

use crate::models::{compare_bookmarks, Bookmark, ServerEntry};
use crate::settings::{Settings, ThemeId};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

/// 房间会话（上游 `ActiveRoomSession` 的 UI 可见子集）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ActiveRoomSession {
    pub game_id: String,
    pub game_name: String,
    pub display_name: Option<String>,
    pub network_name: String,
    pub short_code: Option<String>,
}

impl ActiveRoomSession {
    pub fn from_payload(payload: &crate::models::RoomInvitePayload) -> Self {
        Self {
            game_id: payload.game_id.clone(),
            game_name: payload.game_name.clone(),
            display_name: payload.display_name.clone(),
            network_name: payload.network_name.clone(),
            short_code: None,
        }
    }

    /// 房间展示名（上游 `roomDisplayLabel`）：房间名 → 游戏名 → 网络名。
    pub fn display_label(&self) -> String {
        if let Some(d) = &self.display_name {
            let d = d.trim();
            if !d.is_empty() {
                return d.to_string();
            }
        }
        if !self.game_name.trim().is_empty() {
            return self.game_name.trim().to_string();
        }
        self.network_name.clone()
    }
}

/// 房间成员（上游房间成员行的 UI 字段）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RoomMember {
    pub name: String,
    pub virtual_ip: String,
    /// 延迟毫秒；None 表示未知。
    pub latency_ms: Option<u32>,
    pub is_self: bool,
    pub avatar_seed: u32,
}

/// 连接阶段（上游 `connection_phase.dart` 的 UI 口径）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnectionPhase {
    #[default]
    Idle,
    Creating,
    Joining,
    Linking,
    Connected,
    Failed,
}

/// 全量应用状态快照。UI 每帧读取一次（`snapshot()` 开销为两把读锁）。
#[derive(Debug, Clone, Default)]
pub struct AppState {
    pub settings: Settings,
    pub bookmarks: Vec<Bookmark>,
    pub servers: Vec<ServerEntry>,
    pub session: Option<ActiveRoomSession>,
    pub members: Vec<RoomMember>,
    pub phase: ConnectionPhase,
    /// 当前用户昵称 / 头像种子（上游 NodeManagementService.initUserInfo）。
    pub username: String,
    pub avatar_seed: u32,
    /// 自定义 VPN 路由（上游 `VpnState.customRoutes`，CIDR 列表）。
    pub vpn_routes: Vec<String>,
    /// 网络测速页状态（上游 `SpeedTestState`）。
    pub speed_test: crate::speed_test::SpeedTestState,
}

impl AppState {
    pub fn theme_id(&self) -> ThemeId {
        self.settings.theme_id()
    }

    pub fn is_connected(&self) -> bool {
        self.phase == ConnectionPhase::Connected
    }

    /// 是否处于某个房间会话中（上游 `DashboardRoomView.showRoom = session != null`）。
    pub fn has_room(&self) -> bool {
        self.session.is_some()
    }

    pub fn is_connecting(&self) -> bool {
        matches!(self.phase, ConnectionPhase::Creating | ConnectionPhase::Joining | ConnectionPhase::Linking)
    }

    /// 收藏排序后的只读列表：置顶优先，其余按最近使用倒序。
    pub fn sorted_bookmarks(&self) -> Vec<&Bookmark> {
        let mut v: Vec<&Bookmark> = self.bookmarks.iter().collect();
        v.sort_by(|a, b| compare_bookmarks(a, b));
        v
    }

    /// 今天的节日（上游风景卡 `FestivalCalendar.resolve(today)`，受「节日彩蛋」开关控制）。
    pub fn today_festival(&self) -> Option<&'static crate::festival::Festival> {
        if !self.settings.festival_egg_enabled {
            return None;
        }
        let (y, m, d) = crate::festival::today_ymd();
        crate::festival::resolve_festival(y, m, d)
    }

    /// 今天的 `(year, month, day)`。
    pub fn today(&self) -> (i32, u8, u8) {
        crate::festival::today_ymd()
    }
}

/// 线程安全状态仓 + 变更版本号。
#[derive(Debug, Default)]
pub struct Store {
    state: RwLock<AppState>,
    version: AtomicU64,
}

pub type SharedStore = Arc<Store>;

impl Store {
    pub fn new(initial: AppState) -> Self {
        Self {
            state: RwLock::new(initial),
            version: AtomicU64::new(1),
        }
    }

    /// 当前快照。
    pub fn snapshot(&self) -> AppState {
        self.state.read().expect("state lock poisoned").clone()
    }

    /// 变更版本号：UI 用它判断是否需要重绘状态相关区域。
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Relaxed)
    }

    /// 提交一次状态变更：`mutate` 在写锁内修改状态。
    pub fn mutate(&self, f: impl FnOnce(&mut AppState)) {
        let mut guard = self.state.write().expect("state lock poisoned");
        f(&mut guard);
        drop(guard);
        self.version.fetch_add(1, Ordering::Relaxed);
    }

    pub fn set_theme(&self, id: ThemeId) {
        self.mutate(|s| s.settings.theme_index = id.storage_index());
    }

    pub fn set_phase(&self, phase: ConnectionPhase) {
        self.mutate(|s| s.phase = phase);
    }

    pub fn set_session(&self, session: Option<ActiveRoomSession>) {
        self.mutate(|s| {
            s.session = session;
            if s.session.is_none() {
                s.members.clear();
            }
        });
    }

    /// 修改测速页状态（上游 `SpeedTestState` 的各 signal 写入）。
    pub fn mutate_speed_test(&self, f: impl FnOnce(&mut crate::speed_test::SpeedTestState)) {
        self.mutate(|s| f(&mut s.speed_test));
    }

    /// 添加自定义 VPN 路由（上游 `VpnState.addCustomRoute`）。
    pub fn add_vpn_route(&self, cidr: String) {
        self.mutate(|s| s.vpn_routes.push(cidr));
    }

    /// 更新自定义 VPN 路由（上游 `VpnState.updateCustomRoute`）。
    pub fn update_vpn_route(&self, index: usize, cidr: String) {
        self.mutate(|s| {
            if let Some(r) = s.vpn_routes.get_mut(index) {
                *r = cidr;
            }
        });
    }

    /// 删除自定义 VPN 路由（上游 `VpnState.removeCustomRoute`）。
    pub fn remove_vpn_route(&self, index: usize) {
        self.mutate(|s| {
            if index < s.vpn_routes.len() {
                s.vpn_routes.remove(index);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::RoomInvitePayload;

    #[test]
    fn bookmark_sorting_pinned_first() {
        let mut s = AppState::default();
        let mut b1 = Bookmark::new(1, "普通".into(), RoomInvitePayload::default());
        b1.saved_at = 100;
        let mut b2 = Bookmark::new(2, "置顶".into(), RoomInvitePayload::default());
        b2.saved_at = 50;
        b2.pinned = true;
        s.bookmarks = vec![b1, b2];
        let sorted = s.sorted_bookmarks();
        assert_eq!(sorted[0].id, 2);
        assert_eq!(sorted[1].id, 1);
    }

    #[test]
    fn store_mutations_bump_version() {
        let store = Store::new(AppState::default());
        let v0 = store.version();
        store.set_theme(ThemeId::Cyber2077);
        assert!(store.version() > v0);
        assert_eq!(store.snapshot().theme_id(), ThemeId::Cyber2077);
    }

    #[test]
    fn session_display_label_fallback_chain() {
        let mut session = ActiveRoomSession::default();
        session.network_name = "net-a".into();
        assert_eq!(session.display_label(), "net-a");
        session.game_name = "游戏".into();
        assert_eq!(session.display_label(), "游戏");
        session.display_name = Some("房间 X".into());
        assert_eq!(session.display_label(), "房间 X");
    }
}
