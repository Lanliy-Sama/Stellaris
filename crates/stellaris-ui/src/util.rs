//! UI 通用工具：颜色派生、字体与文本样式、常用交互常量。
//!
//! 这些函数把上游 Flutter 的 `TextStyle(...)` / `Color.withValues(...)` /
//! `WidgetStateProperty` 惯用法映射成 GPUI 的等价调用，保证各组件用同一套值。

use crate::theme::{self, alpha, dims, interaction, Palette};
use gpui::{FontWeight, Hsla, SharedString, Styled};

/// 字重常量：对应 Flutter `FontWeight.w400/w500/w600/w700/w800`。
pub const W400: FontWeight = FontWeight(400.0);
pub const W500: FontWeight = FontWeight(500.0);
pub const W600: FontWeight = FontWeight(600.0);
pub const W700: FontWeight = FontWeight(700.0);
pub const W800: FontWeight = FontWeight(800.0);

/// 把 `SharedString` 转成一次性的子元素文本。
pub fn ss(s: impl Into<SharedString>) -> SharedString {
    s.into()
}

/// 语义悬停/按压叠加色（上游 `WidgetStateProperty` 里的 `accent.withValues(alpha: ...)`）。
pub fn hover_tint(palette: &Palette) -> Hsla {
    alpha(palette.accent, interaction::HOVER_OPACITY)
}

pub fn pressed_tint(palette: &Palette) -> Hsla {
    alpha(palette.accent, interaction::PRESSED_OPACITY)
}

pub fn focus_tint(palette: &Palette) -> Hsla {
    alpha(palette.accent, interaction::FOCUS_OPACITY)
}

/// 数字格式化为「xx ms」/ 时间等常用文本。
pub fn fmt_latency(latency_ms: Option<u32>) -> String {
    match latency_ms {
        Some(ms) => format!("{ms}ms"),
        None => "--".to_string(),
    }
}

/// 上游 `relativeTime(DateTime)` 的纯 Rust 版。
pub fn relative_time(saved_at_unix: u64, now_unix: u64) -> String {
    if now_unix <= saved_at_unix {
        return "刚刚".to_string();
    }
    let diff = now_unix - saved_at_unix;
    let minutes = diff / 60;
    if minutes < 1 {
        return "刚刚".to_string();
    }
    if minutes < 60 {
        return format!("{minutes} 分钟前");
    }
    let hours = diff / 3600;
    if hours < 24 {
        return format!("{hours} 小时前");
    }
    let days = diff / 86400;
    if days < 7 {
        return format!("{days} 天前");
    }
    if days < 30 {
        return format!("{} 周前", days / 7);
    }
    if days < 365 {
        return format!("{} 个月前", days / 30);
    }
    format!("{} 年前", days / 365)
}

/// Material 开关尺寸（uni/M3 默认 `Switch` 的 52×32 轨道、24 圆钮、4 内边距）。
pub mod m3_switch {
    pub const TRACK_W: f32 = 52.0;
    pub const TRACK_H: f32 = 32.0;
    pub const THUMB: f32 = 24.0;
    pub const INSET: f32 = 4.0;
    pub const TRACK_RADIUS: f32 = 16.0;
    pub const THUMB_RADIUS: f32 = 12.0;
}

/// 圆角胶囊：`radius = min(w,h)/2` 时的像素值（GPUI 没有 pill 单独常量）。
pub fn pill_radius(height: f32) -> f32 {
    height / 2.0
}

/// 行高等比像素换算用。
pub fn line_height_px(size: f32, multiplier: f32) -> f32 {
    size * multiplier
}

/// 字体族回退：若 `Noto Sans` 不可用，GPUI 会沿 `Font::fallbacks` 回退。
pub fn ui_font_family() -> SharedString {
    SharedString::from(theme::FONT_FAMILY)
}

/// 图标字体族名。
pub fn icon_font_family() -> SharedString {
    SharedString::from(crate::icons::MATERIAL_ICONS_FAMILY)
}

/// 常用字号 + 字重（对应 Flutter `Theme.of(context).textTheme.*`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyleSpec {
    pub size: f32,
    pub weight: FontWeight,
    pub line_height: Option<f32>,
    pub letter_spacing: f32,
}

impl TextStyleSpec {
    pub const fn new(size: f32, weight: FontWeight) -> Self {
        Self {
            size,
            weight,
            line_height: None,
            letter_spacing: 0.0,
        }
    }

    pub const fn with_line_height(mut self, multiplier: f32) -> Self {
        self.line_height = Some(self.size * multiplier);
        self
    }

    pub const fn with_letter_spacing(mut self, spacing: f32) -> Self {
        self.letter_spacing = spacing;
        self
    }
}

/// 把 [`TextStyleSpec`] 应用到 GPUI 文本元素的辅助（在 `div()` 上链式调用）。
pub fn text_style_of(el: gpui::Div, spec: TextStyleSpec, color: Hsla) -> gpui::Div {
    let mut el = el
        .text_size(gpui::px(spec.size))
        .font_weight(spec.weight)
        .text_color(color)
        .font_family(ui_font_family());
    if let Some(lh) = spec.line_height {
        el = el.line_height(gpui::px(lh));
    }
    el
}

/// 上游 `TextTheme` 的常用档位（与 `theme.dart` 的 `textTheme` 对应）。
pub mod text {
    use super::*;

    /// displayLarge: 48 / w700 / h1.1 / ls -1
    pub const DISPLAY_LARGE: TextStyleSpec = TextStyleSpec {
        size: 48.0,
        weight: W700,
        line_height: Some(48.0 * 1.1),
        letter_spacing: -1.0,
    };
    /// headlineSmall: 24 / w700 / h1.25 / ls -0.2
    pub const HEADLINE_SMALL: TextStyleSpec = TextStyleSpec {
        size: 24.0,
        weight: W700,
        line_height: Some(24.0 * 1.25),
        letter_spacing: -0.2,
    };
    /// headlineMedium: 22 / w600 / ls -0.2
    pub const HEADLINE_MEDIUM: TextStyleSpec = TextStyleSpec {
        size: 22.0,
        weight: W600,
        line_height: None,
        letter_spacing: -0.2,
    };
    /// titleLarge: 22 / w800 / ls -0.2
    pub const TITLE_LARGE: TextStyleSpec = TextStyleSpec {
        size: 22.0,
        weight: W800,
        line_height: None,
        letter_spacing: -0.2,
    };
    /// titleMedium: 16 / w500
    pub const TITLE_MEDIUM: TextStyleSpec = TextStyleSpec {
        size: 16.0,
        weight: W500,
        line_height: None,
        letter_spacing: 0.0,
    };
    /// titleSmall: 14 / w600
    pub const TITLE_SMALL: TextStyleSpec = TextStyleSpec {
        size: 14.0,
        weight: W600,
        line_height: None,
        letter_spacing: 0.0,
    };
    /// bodyLarge: 15 / w400 / h1.5
    pub const BODY_LARGE: TextStyleSpec = TextStyleSpec {
        size: 15.0,
        weight: W400,
        line_height: Some(15.0 * 1.5),
        letter_spacing: 0.0,
    };
    /// bodyMedium: 14 / w400 / h1.45
    pub const BODY_MEDIUM: TextStyleSpec = TextStyleSpec {
        size: 14.0,
        weight: W400,
        line_height: Some(14.0 * 1.45),
        letter_spacing: 0.0,
    };
    /// bodySmall: 12 / w400
    pub const BODY_SMALL: TextStyleSpec = TextStyleSpec {
        size: 12.0,
        weight: W400,
        line_height: None,
        letter_spacing: 0.0,
    };
    /// labelLarge: 13 / w500 / ls 0.3
    pub const LABEL_LARGE: TextStyleSpec = TextStyleSpec {
        size: 13.0,
        weight: W500,
        line_height: None,
        letter_spacing: 0.3,
    };
    /// labelMedium: 12 / w600 / ls 0.2
    pub const LABEL_MEDIUM: TextStyleSpec = TextStyleSpec {
        size: 12.0,
        weight: W600,
        line_height: None,
        letter_spacing: 0.2,
    };
    /// labelSmall: 11 / w500 / ls 0.2
    pub const LABEL_SMALL: TextStyleSpec = TextStyleSpec {
        size: 11.0,
        weight: W500,
        line_height: None,
        letter_spacing: 0.2,
    };
}

/// 反色 8 位 alpha 色（用于视频/图片遮罩等固定黑色/白色叠加）。
pub fn black_alpha(a: f32) -> Hsla {
    alpha(theme::argb(0xFF000000), a)
}

pub fn white_alpha(a: f32) -> Hsla {
    alpha(theme::argb(0xFFFFFFFF), a)
}

/// 共享的整数尺寸换算到 `px`。
pub fn p(v: f32) -> gpui::Pixels {
    gpui::px(v)
}

/// 常用间距别名（便于在构建代码中保持 `space16()` 读法）。
pub mod sp {
    use gpui::Pixels;

    pub fn s2() -> Pixels {
        gpui::px(crate::theme::dims::SPACE2)
    }
    pub fn s4() -> Pixels {
        gpui::px(crate::theme::dims::SPACE4)
    }
    pub fn s8() -> Pixels {
        gpui::px(crate::theme::dims::SPACE8)
    }
    pub fn s12() -> Pixels {
        gpui::px(crate::theme::dims::SPACE12)
    }
    pub fn s16() -> Pixels {
        gpui::px(crate::theme::dims::SPACE16)
    }
    pub fn s20() -> Pixels {
        gpui::px(crate::theme::dims::SPACE20)
    }
    pub fn s24() -> Pixels {
        gpui::px(crate::theme::dims::SPACE24)
    }
    pub fn s32() -> Pixels {
        gpui::px(crate::theme::dims::SPACE32)
    }
}

/// `FontWeight` 直接常量再导出，避免调用点重复 import。
pub use gpui::FontWeight as GpuiFontWeight;

/// 保持 `dims` 在未使用警告场景下可引用（某些 bin 构建路径只用到子集）。
#[allow(dead_code)]
pub fn _dims_marker() -> gpui::Pixels {
    gpui::px(dims::SPACE16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_time_matches_upstream_buckets() {
        let now = 1_000_000_000u64;
        assert_eq!(relative_time(now - 10, now), "刚刚");
        assert_eq!(relative_time(now - 120, now), "2 分钟前");
        assert_eq!(relative_time(now - 7200, now), "2 小时前");
        assert_eq!(relative_time(now - 172_800, now), "2 天前");
        assert_eq!(relative_time(now - 86_400 * 14, now), "2 周前");
        assert_eq!(relative_time(now - 86_400 * 90, now), "3 个月前");
        assert_eq!(relative_time(now - 86_400 * 800, now), "2 年前");
    }

    #[test]
    fn fmt_latency_handles_none() {
        assert_eq!(fmt_latency(None), "--");
        assert_eq!(fmt_latency(Some(42)), "42ms");
    }
}
