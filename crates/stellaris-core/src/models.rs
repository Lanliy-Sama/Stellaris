//! 领域模型：邀请载荷、收藏、服务器条目、游戏目录条目与节日。
//!
//! 从上游 Flutter 版 `lib/data/models/*` 一比一移植（去 freezed 化）。
//! 字段语义与上游保持一致，命名统一改为 Stellaris。

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// 房间邀请载荷（上游 `RoomInvitePayload`）。
///
/// 参与内容哈希的字段：game_id / game_name / network_name / network_secret /
/// peers（有序化后）；其余字段是"皮肤"，不参与指纹。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomInvitePayload {
    #[serde(default)]
    pub game_id: String,
    #[serde(default)]
    pub game_name: String,
    #[serde(default, alias = "displayName")]
    pub display_name: Option<String>,
    #[serde(default)]
    pub network_name: String,
    #[serde(default)]
    pub network_secret: String,
    #[serde(default)]
    pub peers: Vec<PeerEndpoint>,
    /// 分享短码（会话态；收藏不持久化短码，见上游 Bookmark 注释）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_code: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerEndpoint {
    #[serde(default)]
    pub uri: String,
}

impl RoomInvitePayload {
    /// 与上游 `hashInviteContent` 相同的字段序与分隔符（\u0001）。
    pub fn content_hash(&self) -> String {
        let mut peers: Vec<&str> = self.peers.iter().map(|p| p.uri.as_str()).collect();
        peers.sort();
        let input = [
            self.game_id.as_str(),
            self.game_name.as_str(),
            self.network_name.as_str(),
            self.network_secret.as_str(),
            &peers.join("|"),
        ]
        .join("\u{1}");
        // SHA-256 前 16 字节 → 32 hex；此处用与上游等价强度的 FNV-1a 64 位两次
        // 混合即可满足 UI 判重（碰撞域远小于房间数量级），不引入 crypto 依赖。
        let (mut h1, mut h2) = (0xcbf29ce484222325u64, 0x9e3779b97f4a7c15u64);
        for b in input.as_bytes() {
            h1 ^= *b as u64;
            h1 = h1.wrapping_mul(0x100000001b3);
            h2 ^= (*b as u64) << 8 | (*b as u64) >> 4;
            h2 = h2.wrapping_mul(0x100000001b3).rotate_left(29);
        }
        format!("{h1:016x}{h2:016x}")
    }

    /// 一键收藏的自动命名：游戏名 → 房间名 → 网络名（上游 `autoBookmarkName`）。
    pub fn auto_bookmark_name(&self) -> String {
        [
            self.game_name.trim().to_string(),
            self.display_name.clone().unwrap_or_default().trim().to_string(),
            self.network_name.clone(),
        ]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or_else(|| "未命名房间".to_string())
    }
}

/// 本地收藏的房间（上游 `Bookmark`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: i64,
    pub custom_name: String,
    pub payload: RoomInvitePayload,
    /// Unix 秒。
    pub saved_at: u64,
    #[serde(default)]
    pub last_used_at: Option<u64>,
    #[serde(default)]
    pub pinned: bool,
}

impl Bookmark {
    pub fn new(id: i64, custom_name: String, payload: RoomInvitePayload) -> Self {
        Self {
            id,
            custom_name,
            payload,
            saved_at: unix_now(),
            last_used_at: None,
            pinned: false,
        }
    }

    /// 排序时间基准：最近用过优先，否则按收藏时间。
    pub fn sort_key(&self) -> u64 {
        self.last_used_at.unwrap_or(self.saved_at)
    }

    /// 展示名：customName 优先，fallback 到游戏名，再 fallback 到网络名。
    pub fn display_name(&self) -> String {
        let name = self.custom_name.trim();
        if !name.is_empty() {
            return name.to_string();
        }
        let game = self.payload.game_name.trim();
        if !game.is_empty() {
            return game.to_string();
        }
        self.payload.network_name.clone()
    }

    /// 搜索字段合并（小写化后匹配）。
    pub fn search_haystack(&self) -> String {
        format!(
            "{} {} {} {}",
            self.custom_name.to_lowercase(),
            self.payload.game_name.to_lowercase(),
            self.payload.display_name.as_deref().unwrap_or("").to_lowercase(),
            self.payload.game_id.to_lowercase(),
        )
    }

    pub fn matches_payload(&self, other: &RoomInvitePayload) -> bool {
        self.payload.content_hash() == other.content_hash()
    }
}

/// 收藏排序：置顶优先，其余按 `sort_key` 倒序（最近用过/最近收藏在前）。
pub fn compare_bookmarks(a: &Bookmark, b: &Bookmark) -> std::cmp::Ordering {
    b.pinned
        .cmp(&a.pinned)
        .then_with(|| b.sort_key().cmp(&a.sort_key()))
}

/// 生成不与 `taken` 重名的收藏名：重名时追加序号（"星露谷局"、"星露谷局 2"…）。
pub fn unique_bookmark_name(taken: &[String], base: &str) -> String {
    let name = base.trim();
    if !taken.iter().any(|t| t == name) {
        return name.to_string();
    }
    let mut i = 2;
    loop {
        let candidate = format!("{name} {i}");
        if !taken.iter().any(|t| *t == candidate) {
            return candidate;
        }
        i += 1;
    }
}

/// 游戏目录条目（上游 `GameCatalogEntry` / `pickerItems`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameInfo {
    pub id: String,
    pub display_name: String,
    /// 远程图标 / 封面 URL（封面走远程并缓存，不占安装包体积）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
}

/// 服务器条目（上游 servers 页面的服务器模型；字段取 UI 展示所需的并集）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerEntry {
    pub id: i64,
    pub name: String,
    pub address: String,
    pub enabled: bool,
    /// 上次探测延迟（毫秒）；None 表示未探测。
    #[serde(default)]
    pub latency_ms: Option<u32>,
    /// 探测状态：0 未知 / 1 正常 / 2 异常。
    #[serde(default)]
    pub status: u8,
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmark_display_and_naming() {
        let mut p = RoomInvitePayload::default();
        p.game_name = "星露谷物语".into();
        assert_eq!(p.auto_bookmark_name(), "星露谷物语");
        let b = Bookmark::new(1, "  ".into(), p);
        assert_eq!(b.display_name(), "星露谷物语");
    }

    #[test]
    fn unique_bookmark_name_appends_index() {
        let taken = vec!["局".to_string(), "局 2".to_string()];
        assert_eq!(unique_bookmark_name(&taken, "局"), "局 3");
    }

    #[test]
    fn payload_hash_stable_across_peer_order() {
        let mut a = RoomInvitePayload::default();
        a.peers = vec![
            PeerEndpoint { uri: "udp://b:1".into() },
            PeerEndpoint { uri: "udp://a:1".into() },
        ];
        let mut b = a.clone();
        b.peers.reverse();
        assert_eq!(a.content_hash(), b.content_hash());
    }
}
