//! 应用设置：与上游 `SettingsState` 字段一比一对应，JSON 持久化。

use serde::{Deserialize, Serialize};

/// 主题标识（上游 `AppThemeId`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ThemeId {
    /// 默认：奶白 + 奶茶棕
    InsCream = 0,
    /// 浅绿 + 鼠尾草
    ElegantGreen = 1,
    /// 雾白 + 灰蓝
    MistBlue = 2,
    /// 淡紫 + 薰衣草
    LavenderGrey = 3,
    /// 浅灰 + 中性灰
    CementGrey = 4,
    /// 深色 + 金棕
    DarkCoffee = 5,
    /// 赛博朋克 2077：深空底 + 霓虹黄青
    Cyber2077 = 6,
}

impl Default for ThemeId {
    fn default() -> Self {
        Self::InsCream
    }
}

impl ThemeId {
    pub fn from_index(index: u8) -> Self {
        match index {
            0 => Self::InsCream,
            1 => Self::ElegantGreen,
            2 => Self::MistBlue,
            3 => Self::LavenderGrey,
            4 => Self::CementGrey,
            5 => Self::DarkCoffee,
            6 => Self::Cyber2077,
            _ => Self::InsCream,
        }
    }

    pub fn storage_index(self) -> u8 {
        self as u8
    }

    /// 主题名（上游 `label`）。
    pub fn label(self) -> &'static str {
        match self {
            Self::InsCream => "奶油",
            Self::ElegantGreen => "淡雅绿",
            Self::MistBlue => "雾蓝",
            Self::LavenderGrey => "薰衣草",
            Self::CementGrey => "水泥灰",
            Self::DarkCoffee => "黑咖",
            Self::Cyber2077 => "2077",
        }
    }

    /// 主题副标题（上游 `subtitle`）。
    pub fn subtitle(self) -> &'static str {
        match self {
            Self::InsCream => "奶白背景 · 奶茶棕强调",
            Self::ElegantGreen => "浅绿背景 · 鼠尾草绿强调",
            Self::MistBlue => "雾白底 · 灰蓝强调",
            Self::LavenderGrey => "淡紫底 · 薰衣草强调",
            Self::CementGrey => "浅灰底 · 中性灰强调",
            Self::DarkCoffee => "深灰底 · 金棕点缀",
            Self::Cyber2077 => "深空底 · 霓虹黄青点缀",
        }
    }

    pub const ALL: [ThemeId; 7] = [
        ThemeId::InsCream,
        ThemeId::ElegantGreen,
        ThemeId::MistBlue,
        ThemeId::LavenderGrey,
        ThemeId::CementGrey,
        ThemeId::DarkCoffee,
        ThemeId::Cyber2077,
    ];
}

/// 持久化设置（上游 `AppSettingsService` + `SettingsState` 的并集）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme_index: u8,
    /// 关闭窗口时最小化到托盘。
    pub close_minimize: bool,
    pub disable_p2p: bool,
    /// 节日彩蛋：节日当天在首页展示问候与氛围粒子。
    pub festival_egg_enabled: bool,
    /// 短码服务开关。
    pub short_code_service_enabled: bool,
    pub floating_overlay_enabled: bool,
    /// 房间成员列表：简洁模式（仅显示 IP / 延迟）。
    pub member_list_compact: bool,
    /// DHCP 自动分配虚拟 IP。
    pub is_dhcp: bool,
    /// DHCPv6 自动分配虚拟 IPv6。
    pub is_dhcpv6: bool,
    pub virtual_ip: String,
    pub virtual_ipv6: String,
    /// Windows：开机启动后直接驻留托盘。
    pub start_to_tray: bool,
    /// 启动后自动进入收藏的房间。
    pub auto_enter_room: bool,
    pub auto_enter_bookmark_id: Option<i64>,
    /// 用户资料（上游 NodeManagementService.initUserInfo 的本地部分）。
    pub nickname: String,
    pub avatar_seed: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme_index: 0,
            close_minimize: true,
            disable_p2p: false,
            festival_egg_enabled: true,
            short_code_service_enabled: true,
            floating_overlay_enabled: false,
            member_list_compact: false,
            is_dhcp: true,
            is_dhcpv6: true,
            virtual_ip: String::new(),
            virtual_ipv6: String::new(),
            start_to_tray: false,
            auto_enter_room: false,
            auto_enter_bookmark_id: None,
            nickname: String::new(),
            avatar_seed: 0,
        }
    }
}

impl Settings {
    pub fn theme_id(&self) -> ThemeId {
        ThemeId::from_index(self.theme_index)
    }

    /// 是否从未设置昵称（上游 `needsProfileSetup`）。
    pub fn needs_profile_setup(&self) -> bool {
        self.nickname.trim().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_roundtrip() {
        for i in 0..7u8 {
            assert_eq!(ThemeId::from_index(i).storage_index(), i);
        }
        assert_eq!(ThemeId::from_index(200), ThemeId::InsCream);
    }

    #[test]
    fn defaults_match_upstream_signals() {
        let s = Settings::default();
        assert!(s.close_minimize);
        assert!(s.festival_egg_enabled);
        assert!(!s.start_to_tray);
        assert!(!s.auto_enter_room);
        assert!(s.needs_profile_setup());
    }
}
