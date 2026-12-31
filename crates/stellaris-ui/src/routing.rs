//! 路由与浮层状态机（上游 `AstralPageRoute` 推入栈 + `showDialog` 弹窗层）。
//!
//! 上游二级页（测速 / 关于 / VPN 路由）走 `Navigator.push(astralPageRoute(...))`：
//! `motionPage = 260ms`、`easeOutCubic` 淡入 + 从 `Offset(0, 0.03)` 上移；
//! 返回时 `easeInCubic` 反向。
//!
//! 弹窗层（`showDialog` / `showModalBottomSheet`）用 `Overlay` 枚举表示，
//! 所有弹窗共享 `dialog_barrier()` 遮罩与 `widgets::dialog` 的几何底座。

use crate::theme::dims;
use std::time::Duration;
use stellaris_core::{Bookmark, ThemeId};

/// 二级页面（上游 `Navigator.push` 目标）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// 网络测速（上游 `SpeedTestPage`）。
    SpeedTest,
    /// 关于（上游 `AboutPage`）。
    About,
    /// 自定义 VPN 路由（上游 `VpnRoutesPage`）。
    VpnRoutes,
}

/// 弹窗种类（上游 `showDialog` / `showModalBottomSheet` 的各个入口）。
#[derive(Debug, Clone, PartialEq)]
pub enum Overlay {
    None,
    /// 通用确认弹窗（上游 `showConfirmDialog`）。
    Confirm(ConfirmSpec),
    /// 分享房间（上游 `showShareRoomDialog`）。
    ShareRoom(ShareSpec),
    /// 收藏命名 / 编辑收藏（上游 `showBookmarkNameDialog` / `showBookmarkEditor`）。
    BookmarkName(BookmarkNameSpec),
    BookmarkEdit(BookmarkEditSpec),
    /// 创建房间（上游 `showCreateRoomDialog`）。
    CreateRoom(CreateRoomSpec),
    /// 加入房间（上游 `dashboard_page.dart` 内联 AlertDialog）。
    JoinRoom(JoinRoomSpec),
    /// 编辑资料（上游 `showEditProfileDialog`）。
    EditProfile(EditProfileSpec),
    /// 头像裁剪（上游 `showAvatarEditor`）。
    AvatarEditor(AvatarEditorSpec),
    /// 主题选择底部弹层（上游 `showAppThemePickerSheet`）。
    ThemePicker(ThemePickerSpec),
    /// 从收藏中选择启动后进入的房间（上游 `_showBookmarkPickerDialog`）。
    BookmarkPicker(BookmarkPickerSpec),
    /// 编辑虚拟 IP / IPv6（上游 `_editVirtualIp` / `_editVirtualIpv6`）。
    VirtualIp(VirtualIpSpec),
    /// 添加 / 编辑 VPN 路由（上游 `VpnRoutesPage._editRoute`）。
    VpnRouteEdit(VpnRouteEditSpec),
    /// 测速节点选择底部弹层（上游 `_NodePickerSheet`）。
    SpeedNodePicker(SpeedNodePickerSpec),
    /// Linux CAP_NET_ADMIN 提示（上游 `showLinuxCapabilityPrompt`）。
    LinuxCapability(LinuxCapabilitySpec),
    /// 离开房间提示（上游 `_consumeForceEndNotice` 的 AlertDialog）。
    ForceEndNotice(String),
    /// 通用通知（标题 + 文案 + 单按钮，上游各处 `AlertDialog` 单动作形态）。
    Notice(NoticeSpec),
    /// 节日祝福卡片（上游 `showFestivalCard`）。
    FestivalCard(FestivalCardSpec),
}

/// 节日祝福卡片参数（从 `Festival` 拷贝所需字段，避免 `Overlay` 持有引用）。
#[derive(Debug, Clone, PartialEq)]
pub struct FestivalCardSpec {
    pub name: &'static str,
    pub icon_codepoint: u32,
    pub color_rgb: (u8, u8, u8),
    pub mood: stellaris_core::FestivalMood,
    pub greeting: String,
}

/// 确认弹窗参数。
#[derive(Debug, Clone, PartialEq)]
pub struct ConfirmSpec {
    pub title: String,
    pub content: String,
    pub confirm_label: String,
    pub cancel_label: String,
    /// 确认后执行的动作（由调用方在 `Shell` 中按 id 分派）。
    pub action: ConfirmAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    LeaveRoom,
    RemoveBookmark(i64),
    DeleteServer(i64),
    ClearBookmarks,
    CloseUac,
    /// 删除第 `usize` 条自定义 VPN 路由（上游 `_deleteRoute`）。
    DeleteVpnRoute(usize),
}

impl Default for ConfirmSpec {
    fn default() -> Self {
        Self {
            title: "确认".into(),
            content: String::new(),
            confirm_label: "确认".into(),
            cancel_label: "取消".into(),
            action: ConfirmAction::LeaveRoom,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShareSpec {
    pub url: String,
    pub via_short: bool,
    pub short_code_disabled: bool,
    pub game_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BookmarkNameSpec {
    pub initial_name: String,
    pub cancel_label: String,
    /// 确认后要执行的用途（收藏当前房间 / 收藏并加入）。
    pub purpose: BookmarkNamePurpose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookmarkNamePurpose {
    BookmarkCurrentRoom,
    BookmarkAndJoin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BookmarkEditSpec {
    pub bookmark: Bookmark,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreateRoomSpec {
    /// 游戏目录（已过滤 `show_in_picker`）。
    pub catalog: Vec<stellaris_core::GameCatalogEntry>,
    pub query: String,
    pub selected_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JoinRoomSpec {
    pub code: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EditProfileSpec {
    pub onboarding: bool,
    pub name: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvatarEditorSpec {
    /// 原图字节（`image` crate 解码后的 RGBA 宽高 + 原始字节）。
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub animated: bool,
    pub scale: f32,
    pub offset: (f32, f32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThemePickerSpec {
    pub current: ThemeId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BookmarkPickerSpec {
    pub current_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VirtualIpSpec {
    pub ipv6: bool,
    pub value: String,
    pub error: Option<String>,
}

/// VPN 路由编辑弹窗参数（`index == None` 为添加）。
#[derive(Debug, Clone, PartialEq)]
pub struct VpnRouteEditSpec {
    pub index: Option<usize>,
    pub value: String,
    pub error: Option<String>,
}

/// 单按钮通知弹窗参数。
#[derive(Debug, Clone, PartialEq)]
pub struct NoticeSpec {
    pub title: String,
    pub message: String,
    pub button_label: String,
}

/// 测速节点选择底部弹层参数（含搜索词）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpeedNodePickerSpec {
    pub query: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinuxCapabilitySpec {
    pub startup: bool,
}

/// 路由栈条目：目标 + 入场进度。
#[derive(Debug, Clone)]
pub struct RouteEntry {
    pub route: Route,
    /// 0..1 入场进度（`motionPage` 内 easeOutCubic 推进）。
    pub progress: f32,
    /// 退场中（点击返回后 1→0，结束后从栈弹出）。
    pub exiting: bool,
}

impl RouteEntry {
    pub fn new(route: Route) -> Self {
        Self {
            route,
            progress: 0.0,
            exiting: false,
        }
    }
}

/// 路由栈（上游 `Navigator`）。
#[derive(Debug, Default)]
pub struct RouteStack {
    pub entries: Vec<RouteEntry>,
}

impl RouteStack {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn top(&self) -> Option<&RouteEntry> {
        self.entries.last()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 推入二级页（`Navigator.push`）。
    pub fn push(&mut self, route: Route) {
        self.entries.push(RouteEntry::new(route));
    }

    /// 返回（`Navigator.pop`）：把栈顶标记为退场，动画结束后移除。
    pub fn pop(&mut self) {
        if let Some(entry) = self.entries.last_mut() {
            if !entry.exiting {
                entry.exiting = true;
            }
        }
    }

    /// 立即移除退场完成的栈顶。
    pub fn finish_pop(&mut self) {
        if let Some(entry) = self.entries.last() {
            if entry.exiting && entry.progress <= 0.0 {
                self.entries.pop();
            }
        }
    }

    /// 推进所有路由的过渡进度；返回是否仍需动画帧。
    pub fn step(&mut self, dt: Duration) -> bool {
        let total = dims::MOTION_PAGE.as_secs_f32();
        let delta = if total > 0.0 {
            (dt.as_secs_f32() / total).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let mut animating = false;
        for entry in &mut self.entries {
            if entry.exiting {
                entry.progress = (entry.progress - delta).max(0.0);
                if entry.progress > 0.0 {
                    animating = true;
                }
            } else if entry.progress < 1.0 {
                entry.progress = (entry.progress + delta).min(1.0);
                if entry.progress < 1.0 {
                    animating = true;
                }
            }
        }
        self.finish_pop();
        animating
    }

    /// 路由的淡入透明度（`easeOutCubic`）。
    pub fn opacity_of(entry: &RouteEntry) -> f32 {
        if entry.exiting {
            ease_in_cubic(entry.progress)
        } else {
            ease_out_cubic(entry.progress)
        }
    }

    /// 路由的垂直位移（`0.03` × 高度，向上归位）。
    pub fn offset_frac_of(entry: &RouteEntry) -> f32 {
        0.03 * (1.0 - Self::opacity_of(entry))
    }
}

fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn ease_in_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}

/// 弹窗与路由共用的「返回」语义判定：Escape 关闭当前浮层。
pub fn escape_closes_overlay(overlay: &Overlay) -> bool {
    !matches!(
        overlay,
        Overlay::EditProfile(EditProfileSpec { onboarding: true, .. })
    )
}

/// 上游 `_connectionService.payloadFromCurrentSession()`：由当前会话拼出可收藏的邀请载荷。
/// 无会话时返回空载荷（上游返回 null → 提示「还没有可收藏的房间配置」）。
pub fn current_payload(state: &stellaris_core::AppState) -> stellaris_core::RoomInvitePayload {
    match &state.session {
        Some(s) => stellaris_core::RoomInvitePayload {
            game_id: s.game_id.clone(),
            game_name: s.game_name.clone(),
            display_name: s.display_name.clone(),
            network_name: s.network_name.clone(),
            network_secret: String::new(),
            peers: Vec::new(),
            short_code: s.short_code.clone(),
        },
        None => stellaris_core::RoomInvitePayload::default(),
    }
}

/// 分享弹窗「收藏当前房间」用的载荷（同 [`current_payload`]，`game_name` 仅用于兜底命名）。
pub fn payload_for_bookmark(game_name: &str, state: &stellaris_core::AppState) -> stellaris_core::RoomInvitePayload {
    let mut p = current_payload(state);
    if p.game_name.trim().is_empty() && !game_name.trim().is_empty() {
        p.game_name = game_name.trim().to_string();
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_push_pop_transition() {
        let mut stack = RouteStack::new();
        assert!(stack.is_empty());
        stack.push(Route::About);
        assert_eq!(stack.top().unwrap().route, Route::About);
        // 推入后 260ms 内应推进到 1。
        let mut animating = true;
        for _ in 0..20 {
            animating = stack.step(Duration::from_millis(26));
        }
        assert!(!animating);
        assert!((stack.top().unwrap().progress - 1.0).abs() < 1e-4);
        stack.pop();
        let mut frames = 0;
        while stack.step(Duration::from_millis(26)) {
            frames += 1;
            assert!(frames < 30);
        }
        assert!(stack.is_empty());
    }

    #[test]
    fn route_offset_and_opacity_are_complementary() {
        let mut e = RouteEntry::new(Route::SpeedTest);
        e.progress = 0.5;
        let o = RouteStack::opacity_of(&e);
        assert!(o > 0.0 && o < 1.0);
        let off = RouteStack::offset_frac_of(&e);
        assert!(off > 0.0 && off < 0.03);
    }
}
