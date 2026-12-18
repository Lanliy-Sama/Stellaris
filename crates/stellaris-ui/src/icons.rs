//! 图标：Material Symbols（与旧版 `.ms` 字体渲染同一份字形数据）。
//!
//! 字形路径见 [`crate::symbols`]（从 `public/fonts/material-symbols-outlined.woff2`
//! 按 wght 400 / GRAD 0 / opsz 24 实例化导出）。每个图标用实心（FILL 1）还是
//! 轮廓（FILL 0）与旧版 `Icon.svelte` 的 `FILLED_BY_DEFAULT` + `filled` 入参一致。

use crate::symbols;
use gpui::{Hsla, Styled, Svg, px, svg};

/// 渲染一个 Material Symbol（尺寸为逻辑 px，颜色为填充色）。
/// 字体轮廓依赖非零环绕规则，必须显式声明 `fill-rule="nonzero"`。
///
/// 注意：GPUI 的 `svg().path()` 是资源路径，内联 SVG 必须用 `data()`；
/// `data()` 按内容哈希缓存，重复渲染同一图标不会重复解析。
pub fn icon(d: &str, size: f32, color: Hsla) -> Svg {
    let doc = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{}\">\
<path fill=\"#000\" fill-rule=\"nonzero\" d=\"{d}\"/></svg>",
        symbols::SYMBOLS_VIEWBOX
    );
    svg()
        .data(doc.as_bytes())
        .size(px(size))
        .text_color(color)
        .flex_shrink_0()
}

// ---- 首页 ----
pub const PERSON: &str = symbols::PERSON_F;
pub const APARTMENT: &str = symbols::APARTMENT_O;
pub const MENU: &str = symbols::MENU_F;
pub const LAN: &str = symbols::LAN_F;
pub const TUNE: &str = symbols::TUNE_O;
pub const ROUTE: &str = symbols::ROUTE_F;
pub const SETTINGS_INPUT_ANTENNA: &str = symbols::SETTINGS_INPUT_ANTENNA_F;
pub const SHIELD: &str = symbols::SHIELD_F;
/// `info_outline` 在旧版映射到 symbol `info`，且属于默认实心集合。
pub const INFO: &str = symbols::INFO_F;
pub const SMARTPHONE: &str = symbols::SMARTPHONE_F;
pub const FORMAT_QUOTE: &str = symbols::FORMAT_QUOTE_F;
pub const REFRESH: &str = symbols::REFRESH_F;
pub const POWER_SETTINGS_NEW: &str = symbols::POWER_SETTINGS_NEW_F;
pub const CLOSE: &str = symbols::CLOSE_F;
pub const LINK: &str = symbols::LINK_F;
pub const ARROW_UPWARD: &str = symbols::ARROW_UPWARD_F;

// ---- 左侧导航（未选中用轮廓，选中用实心） ----
pub const HOME: &str = symbols::HOME_F;
pub const HOME_OUTLINED: &str = symbols::HOME_O;
pub const ROOM_PREFERENCES: &str = symbols::ROOM_PREFERENCES_F;
pub const ROOM_PREFERENCES_OUTLINED: &str = symbols::ROOM_PREFERENCES_O;
pub const BUILD: &str = symbols::BUILD_F;
pub const BUILD_OUTLINED: &str = symbols::BUILD_O;
pub const DNS: &str = symbols::DNS_F;
pub const DNS_OUTLINED: &str = symbols::DNS_O;
pub const SETTINGS: &str = symbols::SETTINGS_F;
pub const SETTINGS_OUTLINED: &str = symbols::SETTINGS_O;

// ---- 状态栏 / 窗口控制 ----
pub const AUTO_MODE: &str = symbols::AUTO_MODE_F;
pub const COLOR_LENS: &str = symbols::COLOR_LENS_F;
pub const LANGUAGE: &str = symbols::LANGUAGE_F;
pub const REMOVE: &str = symbols::REMOVE_F;
pub const CROP_SQUARE: &str = symbols::CROP_SQUARE_F;
/// 平台图标（parsePlatformVersion：Windows → window，Linux → terminal，未知 → computer）。
pub const WINDOW: &str = symbols::WINDOW_F;
pub const TERMINAL: &str = symbols::TERMINAL_F;
pub const COMPUTER: &str = symbols::COMPUTER_F;
pub const ANDROID: &str = symbols::ANDROID_F;

/// 环形描边（用于 CircularProgressIndicator）。
pub fn ring(size: f32, stroke: f32, color: Hsla) -> Svg {
    let stroke_units = stroke * 24.0 / size;
    let radius = (24.0 - stroke_units) / 2.0;
    let doc = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\">\
<circle cx=\"12\" cy=\"12\" r=\"{radius}\" fill=\"none\" stroke=\"#000\" stroke-width=\"{stroke_units}\"/></svg>"
    );
    svg()
        .data(doc.as_bytes())
        .size(px(size))
        .text_color(color)
        .flex_shrink_0()
}
