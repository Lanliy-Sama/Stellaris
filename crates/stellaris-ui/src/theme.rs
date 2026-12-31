//! 设计令牌：与上游 `lib/config/theme.dart` / `app_theme_palette.dart` /
//! `app_dimensions.dart` / `app_typography.dart` 一比一同值。
//!
//! 色板按上游 7 套主题（`AppThemeId`）逐色移植；业务组件全部经 [`Palette`] 取色，
//! 与 Flutter 版 `context.astralPalette` 一一对应。

use gpui::{px, Hsla};
use stellaris_core::ThemeId;

/// 单套主题的完整色板（上游 `AppThemePalette`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub background: Hsla,
    pub card: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub canvas: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_tertiary: Hsla,
    pub divider: Hsla,
    pub accent_muted: Hsla,
    pub accent_muted_strong: Hsla,
    pub shadow_soft: Hsla,
    pub shadow_lift: Hsla,
    pub shadow_hairline: Hsla,
    pub error: Hsla,
    pub on_error: Hsla,
    pub online: Hsla,
    pub warning: Hsla,
    pub info: Hsla,
    pub morandi: [Hsla; 7],
}

/// `0xAARRGGBB` → `Hsla`（与 Flutter `Color(0xAARRGGBB)` 同语义）。
pub const fn argb(hex: u32) -> Hsla {
    let a = ((hex >> 24) & 0xFF) as f32 / 255.0;
    let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
    let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
    let b = (hex & 0xFF) as f32 / 255.0;

    let max = if r > g { if r > b { r } else { b } } else if g > b { g } else { b };
    let min = if r < g { if r < b { r } else { b } } else if g < b { g } else { b };
    let l = (max + min) / 2.0;
    let delta = max - min;
    let s = if delta == 0.0 {
        0.0
    } else if l < 0.5 {
        delta / (max + min)
    } else {
        delta / (2.0 - max - min)
    };
    let h = if delta == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / delta) / 6.0
    } else if max == g {
        ((b - r) / delta + 2.0) / 6.0
    } else {
        ((r - g) / delta + 4.0) / 6.0
    };
    let h = if h < 0.0 { h + 1.0 } else { h };
    Hsla { h, s, l, a }
}

/// 带 alpha 覆盖的不透明色派生（上游 `withValues(alpha: x)`）。
pub const fn alpha(color: Hsla, a: f32) -> Hsla {
    Hsla { a, ..color }
}

/// 色板插值（上游 `AppThemePalette.lerp`，用于主题切换过渡）。
pub fn lerp_hsla(a: Hsla, b: Hsla, t: f32) -> Hsla {
    // 经过 sRGB 空间插值，与 Flutter `Color.lerp` 一致。
    let a_rgba: gpui::Rgba = a.into();
    let b_rgba: gpui::Rgba = b.into();
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    gpui::Rgba {
        r: lerp(a_rgba.r, b_rgba.r),
        g: lerp(a_rgba.g, b_rgba.g),
        b: lerp(a_rgba.b, b_rgba.b),
        a: lerp(a_rgba.a, b_rgba.a),
    }
    .into()
}

impl Palette {
    /// 按主题取色板（上游 `AppThemePalette.of`）。
    pub fn of(id: ThemeId) -> Self {
        match id {
            ThemeId::InsCream => Self::INS_CREAM,
            ThemeId::ElegantGreen => Self::ELEGANT_GREEN,
            ThemeId::MistBlue => Self::MIST_BLUE,
            ThemeId::LavenderGrey => Self::LAVENDER_GREY,
            ThemeId::CementGrey => Self::CEMENT_GREY,
            ThemeId::DarkCoffee => Self::DARK_COFFEE,
            ThemeId::Cyber2077 => Self::CYBER_2077,
        }
    }

    /// 与另一套色板逐项插值（主题水滴揭示的过渡底色）。
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let c = |a: Hsla, b: Hsla| lerp_hsla(a, b, t);
        Self {
            background: c(self.background, other.background),
            card: c(self.card, other.card),
            accent: c(self.accent, other.accent),
            on_accent: c(self.on_accent, other.on_accent),
            canvas: c(self.canvas, other.canvas),
            text_primary: c(self.text_primary, other.text_primary),
            text_secondary: c(self.text_secondary, other.text_secondary),
            text_tertiary: c(self.text_tertiary, other.text_tertiary),
            divider: c(self.divider, other.divider),
            accent_muted: c(self.accent_muted, other.accent_muted),
            accent_muted_strong: c(self.accent_muted_strong, other.accent_muted_strong),
            shadow_soft: c(self.shadow_soft, other.shadow_soft),
            shadow_lift: c(self.shadow_lift, other.shadow_lift),
            shadow_hairline: c(self.shadow_hairline, other.shadow_hairline),
            error: c(self.error, other.error),
            on_error: c(self.on_error, other.on_error),
            online: c(self.online, other.online),
            warning: c(self.warning, other.warning),
            info: c(self.info, other.info),
            morandi: std::array::from_fn(|i| c(self.morandi[i], other.morandi[i])),
        }
    }

    /// 上游 `iconPlaceholder`：textTertiary @ 50%。
    pub fn icon_placeholder(&self) -> Hsla {
        alpha(self.text_tertiary, 0.5)
    }

    /// 上游 `textTertiarySoft`：textTertiary @ 80%。
    pub fn text_tertiary_soft(&self) -> Hsla {
        alpha(self.text_tertiary, 0.8)
    }

    /// 页底是否为深色（上游 `brightness` 判定：computeLuminance() < 0.45）。
    pub fn is_dark(&self) -> bool {
        let rgba: gpui::Rgba = self.background.into();
        let idx = |c: f32| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        0.2126 * idx(rgba.r) + 0.7152 * idx(rgba.g) + 0.0722 * idx(rgba.b) < 0.45
    }

    /// `primaryContainer = lerp(raised, accent, 0.22)`（头像底色 / Material 容器色）。
    pub fn primary_container(&self) -> Hsla {
        lerp_hsla(self.card, self.accent, 0.22)
    }

    /// `secondaryContainer = lerp(raised, accent, 0.12)`。
    pub fn secondary_container(&self) -> Hsla {
        lerp_hsla(self.card, self.accent, 0.12)
    }

    /// `tertiaryContainer = lerp(inset, accent, 0.14)`。
    pub fn tertiary_container(&self) -> Hsla {
        lerp_hsla(self.canvas, self.accent, 0.14)
    }

    /// `outlineVariant = lerp(divider, page, 0.35)`。
    pub fn outline_variant(&self) -> Hsla {
        lerp_hsla(self.divider, self.background, 0.35)
    }

    /// `insetDeep = lerp(inset, textPrimary, 0.06)`。
    pub fn inset_deep(&self) -> Hsla {
        lerp_hsla(self.canvas, self.text_primary, 0.06)
    }

    /// `surfaceContainerHighest`（上游显式赋值为 `insetDeep`）。
    pub fn surface_container_highest(&self) -> Hsla {
        self.inset_deep()
    }

    /// `errorContainer`：上游未覆写，取 Material 3 `ColorScheme` 构造器默认
    /// （light `#F9DEDC` / dark `#93000A`）。
    pub fn error_container(&self) -> Hsla {
        if self.is_dark() {
            argb(0xFF93000A)
        } else {
            argb(0xFFF9DEDC)
        }
    }

    /// `onErrorContainer`：同上（light `#410E0B` / dark `#FFDAD6`）。
    pub fn on_error_container(&self) -> Hsla {
        if self.is_dark() {
            argb(0xFFFFDAD6)
        } else {
            argb(0xFF410E0B)
        }
    }

    /// `tertiary`：上游未指定，`ColorScheme` 构造器默认回落到 `primary`。
    pub fn tertiary(&self) -> Hsla {
        self.accent
    }

    /// `onTertiary`：默认回落到 `onPrimary`。
    pub fn on_tertiary(&self) -> Hsla {
        self.on_accent
    }

    /// `mid = lerp(page, inset, 0.55)`。
    pub fn surface_mid(&self) -> Hsla {
        lerp_hsla(self.background, self.canvas, 0.55)
    }

    /// 玻璃胶囊底色（上游 `GlassCapsule`：浅色 78% 卡片、深色 62%）。
    pub fn glass_color(&self) -> Hsla {
        alpha(self.card, if self.is_dark() { 0.62 } else { 0.78 })
    }

    /// 玻璃高光描边色：浅色 85% 白、深色 10% 白。
    pub fn glass_rim(&self) -> Hsla {
        let white = argb(0xFFFFFFFF);
        alpha(white, if self.is_dark() { 0.10 } else { 0.85 })
    }

    /// 玻璃渐变顶色：glassColor 向白 lerp（深 8% / 浅 26%）。
    pub fn glass_sheen_top(&self) -> Hsla {
        lerp_hsla(self.glass_color(), argb(0xFFFFFFFF), if self.is_dark() { 0.08 } else { 0.26 })
    }

    /// 玻璃渐变底色：glassColor 向黑 lerp（深 10% / 浅 2%）。
    pub fn glass_sheen_bottom(&self) -> Hsla {
        lerp_hsla(self.glass_color(), argb(0xFF000000), if self.is_dark() { 0.10 } else { 0.02 })
    }

    // ---- 7 套主题（逐色对账上游 `app_theme_palette.dart`） ----

    /// 默认：奶白 + 奶茶棕。
    pub const INS_CREAM: Palette = Palette {
        background: argb(0xFFE6DED6),
        card: argb(0xFFFFFFFF),
        accent: argb(0xFF9A7F70),
        on_accent: argb(0xFFFFFFFF),
        canvas: argb(0xFFD6CBC2),
        text_primary: argb(0xFF3D3835),
        text_secondary: argb(0xFF7A716A),
        text_tertiary: argb(0xFFA89F96),
        divider: argb(0xFFC9BDB3),
        accent_muted: argb(0x249A7F70),
        accent_muted_strong: argb(0x389A7F70),
        shadow_soft: argb(0x1A3D3835),
        shadow_lift: argb(0x263D3835),
        shadow_hairline: argb(0x0D3D3835),
        error: argb(0xFFC17B7B),
        on_error: argb(0xFFFFFFFF),
        online: argb(0xFF4CAF50),
        warning: argb(0xFFFFC107),
        info: argb(0xFF2196F3),
        morandi: [
            argb(0xFFC4B5A8),
            argb(0xFFA8B5B2),
            argb(0xFFB5A8A8),
            argb(0xFFA8B0B5),
            argb(0xFFC9C0B5),
            argb(0xFFB8ADA3),
            argb(0xFFADB5B0),
        ],
    };

    /// 浅绿 + 鼠尾草。
    pub const ELEGANT_GREEN: Palette = Palette {
        background: argb(0xFFD8E6DE),
        card: argb(0xFFFFFFFF),
        accent: argb(0xFF5F8A6C),
        on_accent: argb(0xFFFFFFFF),
        canvas: argb(0xFFC5D8CC),
        text_primary: argb(0xFF2A3430),
        text_secondary: argb(0xFF5E6E66),
        text_tertiary: argb(0xFF8A9B92),
        divider: argb(0xFFB5C8BC),
        accent_muted: argb(0x245F8A6C),
        accent_muted_strong: argb(0x385F8A6C),
        shadow_soft: argb(0x1A2E3834),
        shadow_lift: argb(0x262E3834),
        shadow_hairline: argb(0x0D2E3834),
        error: argb(0xFFC48888),
        on_error: argb(0xFFFFFFFF),
        online: argb(0xFF4CAF50),
        warning: argb(0xFFFFC107),
        info: argb(0xFF2196F3),
        morandi: [
            argb(0xFFB5C4B8),
            argb(0xFFA8B5B0),
            argb(0xFF9EB5A8),
            argb(0xFFA8B8B5),
            argb(0xFFC0C9B5),
            argb(0xFFADB8A3),
            argb(0xFFA3B5AD),
        ],
    };

    /// 雾白 + 灰蓝。
    pub const MIST_BLUE: Palette = Palette {
        background: argb(0xFFD8E2EA),
        card: argb(0xFFFFFFFF),
        accent: argb(0xFF5A788A),
        on_accent: argb(0xFFFFFFFF),
        canvas: argb(0xFFC5D2DC),
        text_primary: argb(0xFF2A3036),
        text_secondary: argb(0xFF5E6A74),
        text_tertiary: argb(0xFF8A96A0),
        divider: argb(0xFFB4C2CC),
        accent_muted: argb(0x245A788A),
        accent_muted_strong: argb(0x385A788A),
        shadow_soft: argb(0x1A353A3D),
        shadow_lift: argb(0x26353A3D),
        shadow_hairline: argb(0x0D353A3D),
        error: argb(0xFFC17B7B),
        on_error: argb(0xFFFFFFFF),
        online: argb(0xFF4CAF50),
        warning: argb(0xFFFFC107),
        info: argb(0xFF2196F3),
        morandi: [
            argb(0xFFB5C4CE),
            argb(0xFFA8B5C4),
            argb(0xFF9EB0B8),
            argb(0xFFA8B0B8),
            argb(0xFFC0C9D4),
            argb(0xFFADB8C4),
            argb(0xFFA3B0B8),
        ],
    };

    /// 淡紫 + 薰衣草。
    pub const LAVENDER_GREY: Palette = Palette {
        background: argb(0xFFE0DAEA),
        card: argb(0xFFFFFFFF),
        accent: argb(0xFF7A6696),
        on_accent: argb(0xFFFFFFFF),
        canvas: argb(0xFFCFC6DC),
        text_primary: argb(0xFF302C38),
        text_secondary: argb(0xFF6A6478),
        text_tertiary: argb(0xFF968EAA),
        divider: argb(0xFFBDB4CC),
        accent_muted: argb(0x247A6696),
        accent_muted_strong: argb(0x387A6696),
        shadow_soft: argb(0x1A38353D),
        shadow_lift: argb(0x2638353D),
        shadow_hairline: argb(0x0D38353D),
        error: argb(0xFFC17B7B),
        on_error: argb(0xFFFFFFFF),
        online: argb(0xFF4CAF50),
        warning: argb(0xFFFFC107),
        info: argb(0xFF2196F3),
        morandi: [
            argb(0xFFC9C0D4),
            argb(0xFFB8A8C4),
            argb(0xFFADA3B8),
            argb(0xFFB5A8B8),
            argb(0xFFD4C9E0),
            argb(0xFFC4B0C9),
            argb(0xFFB0A3B5),
        ],
    };

    /// 浅灰 + 中性灰。
    pub const CEMENT_GREY: Palette = Palette {
        background: argb(0xFFDCDCDC),
        card: argb(0xFFFFFFFF),
        accent: argb(0xFF5C5C5C),
        on_accent: argb(0xFFFFFFFF),
        canvas: argb(0xFFC8C8C8),
        text_primary: argb(0xFF242424),
        text_secondary: argb(0xFF5C5C5C),
        text_tertiary: argb(0xFF8E8E8E),
        divider: argb(0xFFB8B8B8),
        accent_muted: argb(0x245C5C5C),
        accent_muted_strong: argb(0x385C5C5C),
        shadow_soft: argb(0x1A2C2C2C),
        shadow_lift: argb(0x262C2C2C),
        shadow_hairline: argb(0x0D2C2C2C),
        error: argb(0xFFC17B7B),
        on_error: argb(0xFFFFFFFF),
        online: argb(0xFF4CAF50),
        warning: argb(0xFFFFC107),
        info: argb(0xFF2196F3),
        morandi: [
            argb(0xFFB8B8B8),
            argb(0xFFA8A8A8),
            argb(0xFF9E9E9E),
            argb(0xFFADADAD),
            argb(0xFFC9C9C9),
            argb(0xFFB0B0B0),
            argb(0xFFA3A3A3),
        ],
    };

    /// 深色 + 金棕。
    pub const DARK_COFFEE: Palette = Palette {
        background: argb(0xFF1A1A1A),
        card: argb(0xFF252525),
        accent: argb(0xFFC4A882),
        on_accent: argb(0xFF1A1A1A),
        canvas: argb(0xFF2A2826),
        text_primary: argb(0xFFF0EEEB),
        text_secondary: argb(0xFFA8A5A0),
        text_tertiary: argb(0xFF6E6C68),
        divider: argb(0xFF353535),
        accent_muted: argb(0x33C4A882),
        accent_muted_strong: argb(0x4DC4A882),
        shadow_soft: argb(0x40000000),
        shadow_lift: argb(0x59000000),
        shadow_hairline: argb(0x26000000),
        error: argb(0xFFD48989),
        on_error: argb(0xFF1A1A1A),
        online: argb(0xFF7BBF8A),
        warning: argb(0xFFD9B45B),
        info: argb(0xFF6FA8DC),
        morandi: [
            argb(0xFF8A8078),
            argb(0xFF7A7570),
            argb(0xFF6E6A65),
            argb(0xFF858078),
            argb(0xFF9A9088),
            argb(0xFF807870),
            argb(0xFF757068),
        ],
    };

    /// 赛博朋克 2077：深空底 + 霓虹黄青。
    pub const CYBER_2077: Palette = Palette {
        background: argb(0xFF0B0E14),
        card: argb(0xFF141822),
        accent: argb(0xFFFCEE0A),
        on_accent: argb(0xFF0B0E14),
        canvas: argb(0xFF1C2333),
        text_primary: argb(0xFFE8EAED),
        text_secondary: argb(0xFF8B93A8),
        text_tertiary: argb(0xFF5C6478),
        divider: argb(0xFF2A3347),
        accent_muted: argb(0x33FCEE0A),
        accent_muted_strong: argb(0x4DFCEE0A),
        shadow_soft: argb(0x40000000),
        shadow_lift: argb(0x66000000),
        shadow_hairline: argb(0x2600E5FF),
        error: argb(0xFFFF375F),
        on_error: argb(0xFF0B0E14),
        online: argb(0xFF39FF88),
        warning: argb(0xFFFFCC00),
        info: argb(0xFF00E5FF),
        morandi: [
            argb(0xFFFCEE0A),
            argb(0xFF00E5FF),
            argb(0xFFFF2A6D),
            argb(0xFFBD00FF),
            argb(0xFF5C6478),
            argb(0xFF2A3347),
            argb(0xFF1C2333),
        ],
    };
}

/// 全站交互态透明度（上游 `AppInteraction`）。
pub mod interaction {
    pub const HOVER_OPACITY: f32 = 0.04;
    pub const PRESSED_OPACITY: f32 = 0.08;
    pub const FOCUS_OPACITY: f32 = 0.06;
    pub const DISABLED_OPACITY: f32 = 0.5;
}

/// 延迟配色阈值（上游 `LatencyTone`）。
pub mod latency_tone {
    pub const GOOD_MS: f64 = 80.0;
    pub const FAIR_MS: f64 = 160.0;
}

/// 按 `LatencyTone` 把延迟映射成语义色（上游 `latencyColor`）。
pub fn latency_color(palette: &Palette, latency_ms: f64) -> Hsla {
    if latency_ms <= latency_tone::GOOD_MS {
        palette.online
    } else if latency_ms <= latency_tone::FAIR_MS {
        palette.warning
    } else {
        palette.error
    }
}

/// 弹窗遮罩统一 35% 黑（上游 `astralDialogBarrierColor = 0x59000000`）。
pub const DIALOG_BARRIER: u32 = 0x59000000;

/// 尺寸令牌（上游 `AppDimensions`）。
pub mod dims {
    use gpui::{px, Pixels};
    use std::time::Duration;

    /// 圆角六档：8 / 12 / 16 / 18 / 20 / 999（胶囊）。
    pub const RADIUS_XS: f32 = 8.0;
    pub const RADIUS_SM: f32 = 12.0;
    pub const RADIUS_MD: f32 = 16.0;
    pub const RADIUS_CARD: f32 = 18.0;
    pub const RADIUS_LG: f32 = 20.0;
    pub const RADIUS_PILL: f32 = 999.0;

    /// 间距八档：2 / 4 / 8 / 12 / 16 / 20 / 24 / 32。
    pub const SPACE2: f32 = 2.0;
    pub const SPACE4: f32 = 4.0;
    pub const SPACE8: f32 = 8.0;
    pub const SPACE12: f32 = 12.0;
    pub const SPACE16: f32 = 16.0;
    pub const SPACE20: f32 = 20.0;
    pub const SPACE24: f32 = 24.0;
    pub const SPACE32: f32 = 32.0;

    pub const PAGE_PADDING_H: f32 = 24.0;
    pub const PAGE_PADDING_V: f32 = 20.0;
    pub const SECTION_GAP: f32 = 16.0;
    /// 宽屏有悬浮侧栏时页面内容左侧内边距。
    pub const PAGE_PADDING_H_WITH_SIDE_NAV: f32 = 8.0;
    /// 窄屏（手机）左右边距。
    pub const PAGE_PADDING_H_MOBILE: f32 = 16.0;
    /// 页面底部留白。
    pub const PAGE_PADDING_BOTTOM: f32 = 24.0;
    /// 桌面侧栏总宽。
    pub const SIDE_NAV_WIDTH: f32 = 92.0;
    /// 悬浮胶囊底栏基准高度。
    pub const NAV_BAR_HEIGHT: f32 = 64.0;
    /// 胶囊底栏内部上下留白。
    pub const NAV_BAR_PADDING: f32 = 10.0;
    /// 悬浮底栏距屏幕底边留白。
    pub const NAV_BOTTOM_GAP: f32 = 12.0;
    /// 内容末尾与胶囊上沿之间的呼吸位。
    pub const NAV_CONTENT_GAP: f32 = 12.0;
    /// 有 FAB 时列表底部额外让出的高度。
    pub const LIST_BOTTOM_WITH_FAB: f32 = 88.0;
    /// 可点击图标按钮尺寸。
    pub const ICON_BUTTON_SIZE: f32 = 40.0;
    pub const ICON_SIZE: f32 = 22.0;

    /// 有悬浮底栏时滚动内容末尾需要预留的底部留白。
    pub const LIST_BOTTOM_WITH_NAV: f32 =
        NAV_BOTTOM_GAP + NAV_BAR_PADDING + NAV_BAR_HEIGHT + NAV_CONTENT_GAP;

    /// 动效三档统一节奏：微交互 150 / 常规过渡 200 / 页面级 260。
    pub const MOTION_FAST: Duration = Duration::from_millis(150);
    pub const MOTION_BASE: Duration = Duration::from_millis(200);
    pub const MOTION_PAGE: Duration = Duration::from_millis(260);
    /// 列表项逐个入场的起始延迟乘数。
    pub const FADE_STAGGER: Duration = Duration::from_millis(60);
    /// 骨架屏 shimmer 一个完整周期。
    pub const SHIMMER_PERIOD: Duration = Duration::from_millis(1100);
    /// 主题切换水滴揭示总时长。
    pub const MOTION_REVEAL: Duration = Duration::from_millis(580);

    pub fn radius_xs() -> Pixels {
        px(RADIUS_XS)
    }
}

/// 全站统一断点（上游 `AppBreakpoints.narrow = 600`）。
pub const BREAKPOINT_NARROW: f32 = 600.0;

/// 全站字号档位（上游 `AppTypography`，只允许整数像素）。
pub mod typography {
    pub const MICRO: f32 = 10.0;
    pub const CAPTION: f32 = 11.0;
    pub const LABEL: f32 = 12.0;
    pub const BODY: f32 = 13.0;
    pub const EMPHASIS: f32 = 14.0;
    pub const TITLE: f32 = 15.0;
    pub const HEADING: f32 = 16.0;
}

/// 主字体族（上游 `AppFonts.family = 'Noto Sans'`）。
pub const FONT_FAMILY: &str = "Noto Sans";

/// 字体回退链（上游 `AppFonts.fallback`）。
pub const FONT_FALLBACKS: &[&str] = &[
    "Noto Sans SC",
    "Microsoft YaHei",
    "Microsoft YaHei UI",
    "微软雅黑",
];

/// Material Symbols 图标字体族名。
pub const ICON_FONT_FAMILY: &str = "Material Icons";

/// 玻璃胶囊参数（上游 `GlassCapsule` 常量）。
pub mod glass {
    pub const BLUR_SIGMA: f32 = 18.0;
    pub const ANIMATING_BLUR_SIGMA: f32 = 10.0;
    pub const SHADOW_BLUR: f32 = 24.0;
    pub const SHADOW_OFFSET_Y: f32 = 10.0;
}

/// 返回带 `Noto Sans` 回退链的字体。
pub fn ui_font(weight: gpui::FontWeight) -> gpui::Font {
    let mut font = gpui::font(FONT_FAMILY);
    font.weight = weight;
    font.fallbacks = Some(gpui::FontFallbacks::from_fonts(
        FONT_FALLBACKS.iter().map(|s| s.to_string()).collect(),
    ));
    font
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_rgb8(color: Hsla) -> (u8, u8, u8, u8) {
        let rgba: gpui::Rgba = color.into();
        (
            (rgba.r * 255.0).round() as u8,
            (rgba.g * 255.0).round() as u8,
            (rgba.b * 255.0).round() as u8,
            (rgba.a * 255.0).round() as u8,
        )
    }

    #[test]
    fn cream_palette_matches_flutter_hex() {
        let p = Palette::of(ThemeId::InsCream);
        assert_eq!(to_rgb8(p.background), (0xE6, 0xDE, 0xD6, 0xFF));
        assert_eq!(to_rgb8(p.card), (0xFF, 0xFF, 0xFF, 0xFF));
        assert_eq!(to_rgb8(p.accent), (0x9A, 0x7F, 0x70, 0xFF));
        assert_eq!(to_rgb8(p.canvas), (0xD6, 0xCB, 0xC2, 0xFF));
        assert_eq!(to_rgb8(p.text_primary), (0x3D, 0x38, 0x35, 0xFF));
        assert_eq!(to_rgb8(p.divider), (0xC9, 0xBD, 0xB3, 0xFF));
        assert_eq!(to_rgb8(p.accent_muted), (0x9A, 0x7F, 0x70, 0x24));
    }

    #[test]
    fn cyber_palette_matches_flutter_hex() {
        let p = Palette::of(ThemeId::Cyber2077);
        assert_eq!(to_rgb8(p.background), (0x0B, 0x0E, 0x14, 0xFF));
        assert_eq!(to_rgb8(p.accent), (0xFC, 0xEE, 0x0A, 0xFF));
        assert_eq!(to_rgb8(p.info), (0x00, 0xE5, 0xFF, 0xFF));
        assert!(p.is_dark());
        assert!(!Palette::of(ThemeId::InsCream).is_dark());
    }

    #[test]
    fn primary_container_matches_material_lerp() {
        // lerp(FFFFFF, 9A7F70, 0.22) = E9E3E0
        let p = Palette::of(ThemeId::InsCream);
        let (r, g, b, _) = to_rgb8(p.primary_container());
        assert!((r as i32 - 0xE9).abs() <= 1);
        assert!((g as i32 - 0xE3).abs() <= 1);
        assert!((b as i32 - 0xE0).abs() <= 1);
    }

    #[test]
    fn glass_colors_follow_upstream_formula() {
        let p = Palette::of(ThemeId::InsCream);
        let (r, g, b, a) = to_rgb8(p.glass_color());
        assert_eq!((r, g, b), (0xFF, 0xFF, 0xFF));
        assert!((a as i32 - 199).abs() <= 1); // 0.78 * 255
        let (_, _, _, rim_a) = to_rgb8(p.glass_rim());
        assert!((rim_a as i32 - 217).abs() <= 1); // 0.85 * 255
    }

    #[test]
    fn latency_color_thresholds() {
        let p = Palette::of(ThemeId::InsCream);
        assert_eq!(to_rgb8(latency_color(&p, 80.0)), (0x4C, 0xAF, 0x50, 0xFF));
        assert_eq!(to_rgb8(latency_color(&p, 81.0)), (0xFF, 0xC1, 0x07, 0xFF));
        assert_eq!(to_rgb8(latency_color(&p, 160.0)), (0xFF, 0xC1, 0x07, 0xFF));
        assert_eq!(to_rgb8(latency_color(&p, 161.0)), (0xC1, 0x7B, 0x7B, 0xFF));
    }
}
