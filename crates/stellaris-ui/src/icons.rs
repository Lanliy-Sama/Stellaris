//! 图标：Material Icons，与 Flutter `Icons.*` 共用同一份母版轮廓。
//!
//! 路径数据见 [`crate::icons_data`]。Flutter 用 `IconData(codepoint)` 渲染字体字形；
//! 这里把同一条路径内联成 SVG（GPUI 的 `svg().path()` 是资源路径，内联必须用 `data()`，
//! 按内容哈希缓存，重复渲染同一图标不会重复解析）。
//!
//! 字体轮廓依赖非零环绕规则，必须显式声明 `fill-rule="nonzero"`。

use crate::icons_data as data;
use gpui::{Hsla, Styled, Svg, px, svg};

/// 渲染一个 Material Icon：`size` 为逻辑像素（24 单位的字形等比缩放），对应 `Icon(size:)`。
pub fn icon(path: &str, size: f32, color: Hsla) -> Svg {
    let doc = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{}\">\
<path fill=\"#000\" fill-rule=\"nonzero\" d=\"{path}\"/></svg>",
        data::VIEWBOX
    );
    svg()
        .data(doc.as_bytes())
        .size(px(size))
        .text_color(color)
        .flex_shrink_0()
}

// ---- 一级导航（未选中用轮廓，选中用实心） ----
pub const SPORTS_ESPORTS: &str = data::SPORTS_ESPORTS;
pub const SPORTS_ESPORTS_OUTLINED: &str = data::SPORTS_ESPORTS_OUTLINED;
pub const DNS: &str = data::DNS;
pub const DNS_OUTLINED: &str = data::DNS_OUTLINED;
pub const BOOKMARK: &str = data::BOOKMARK;
pub const BOOKMARK_BORDER: &str = data::BOOKMARK_BORDER;
pub const SETTINGS: &str = data::SETTINGS;
pub const SETTINGS_OUTLINED: &str = data::SETTINGS_OUTLINED;

// ---- 桌面窗口控制 ----
pub const REMOVE: &str = data::REMOVE;
pub const CROP_SQUARE: &str = data::CROP_SQUARE;
pub const FILTER_NONE: &str = data::FILTER_NONE;
pub const CLOSE: &str = data::CLOSE;

// ---- 创建 / 加入胶囊 ----
pub const ADD_CIRCLE_OUTLINE: &str = data::ADD_CIRCLE_OUTLINE;
pub const PERSON_ADD_ALT_1_OUTLINED: &str = data::PERSON_ADD_ALT_1_OUTLINED;

// ---- 风景卡 ----
pub const DOWNLOAD: &str = data::DOWNLOAD;

// ---- 头像 / 收藏 ----
pub const PERSON: &str = data::PERSON;
pub const BOOKMARK_OUTLINE: &str = data::BOOKMARK_OUTLINE;
pub const PUSH_PIN: &str = data::PUSH_PIN;

// ---- 其余页面 ----
pub const SEARCH: &str = data::SEARCH;
pub const SWAP_VERT: &str = data::SWAP_VERT;
pub const REFRESH: &str = data::REFRESH;
pub const ADD: &str = data::ADD;
pub const ARROW_BACK: &str = data::ARROW_BACK;
pub const MORE_VERT: &str = data::MORE_VERT;

// ---- 收藏页（4.0.0 母版没有 bookmark_add，用描边书签兑底） ----
pub const SEARCH_OFF: &str = data::SEARCH_OFF;

// ---- 设置页（window / celebration 无变体目录，用同形状老图标兑底） ----
pub const PALETTE_OUTLINED: &str = data::PALETTE_OUTLINED;
pub const WEB_ASSET_OUTLINED: &str = data::WEB_ASSET_OUTLINED;
pub const LOGIN_ROUNDED: &str = data::LOGIN_ROUNDED;
pub const SYSTEM_UPDATE_OUTLINED: &str = data::SYSTEM_UPDATE_OUTLINED;
pub const SCIENCE_OUTLINED: &str = data::SCIENCE_OUTLINED;
pub const CELEBRATION: &str = data::CELEBRATION;
pub const LINK_OFF_ROUNDED: &str = data::LINK_OFF_ROUNDED;
pub const CHEVRON_RIGHT_ROUNDED: &str = data::CHEVRON_RIGHT_ROUNDED;
pub const GPP_MAYBE_OUTLINED: &str = data::GPP_MAYBE_OUTLINED;
pub const HUB_OUTLINED: &str = data::HUB_OUTLINED;
pub const SPEED_OUTLINED: &str = data::SPEED_OUTLINED;
pub const SETTINGS_ETHERNET_OUTLINED: &str = data::SETTINGS_ETHERNET_OUTLINED;
pub const INFO_OUTLINE_ROUNDED: &str = data::INFO_OUTLINE_ROUNDED;
pub const POWER_SETTINGS_NEW_OUTLINED: &str = data::POWER_SETTINGS_NEW_OUTLINED;
pub const ADMIN_PANEL_SETTINGS_OUTLINED: &str = data::ADMIN_PANEL_SETTINGS_OUTLINED;
pub const PUBLIC_OUTLINED: &str = data::PUBLIC_OUTLINED;
pub const LAN_OUTLINED: &str = data::LAN_OUTLINED;

/// 导航项：对应 Flutter `NavigationItem(icon, activeIcon, label)`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavIcon {
    pub idle: &'static str,
    pub active: &'static str,
}

pub const NAV_ICONS: [NavIcon; 4] = [
    NavIcon { idle: SPORTS_ESPORTS_OUTLINED, active: SPORTS_ESPORTS },
    NavIcon { idle: DNS_OUTLINED, active: DNS },
    NavIcon { idle: BOOKMARK_BORDER, active: BOOKMARK },
    NavIcon { idle: SETTINGS_OUTLINED, active: SETTINGS },
];
