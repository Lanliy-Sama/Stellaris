//! 主题色板：逐值移植自 Flutter 原版
//! `reference/flutter/lib/config/app_theme_palette.dart` 与 `config/theme.dart`。
//!
//! 七套主题的色值是静态常量（不走 HCT 算法），这里原样照搬；
//! Material 3 `ColorScheme` 的派生色（容器色、凹槽色等）按 `theme.dart`
//! 的 `Color.lerp` 公式复算，保证与 Flutter 完全一致。

use gpui::{Hsla, Rgba};

/// ARGB 颜色（与 Flutter `Color(0xAARRGGBB)` 同一编码）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Argb(pub u32);

impl Argb {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Argb(0xFF00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32)
    }

    pub const fn alpha(self) -> f32 {
        ((self.0 >> 24) & 0xFF) as f32 / 255.0
    }

    pub const fn red(self) -> f32 {
        ((self.0 >> 16) & 0xFF) as f32 / 255.0
    }

    pub const fn green(self) -> f32 {
        ((self.0 >> 8) & 0xFF) as f32 / 255.0
    }

    pub const fn blue(self) -> f32 {
        (self.0 & 0xFF) as f32 / 255.0
    }

    pub fn hsla(self) -> Hsla {
        Hsla::from(Rgba {
            r: self.red(),
            g: self.green(),
            b: self.blue(),
            a: self.alpha(),
        })
    }

    /// 对应 `Color.withValues(alpha:)`：只替换透明度。
    pub fn with_alpha(self, alpha: f32) -> Hsla {
        Rgba {
            r: self.red(),
            g: self.green(),
            b: self.blue(),
            a: alpha.clamp(0.0, 1.0),
        }
        .into()
    }

    /// 对应 `Color.withValues(alpha:, red:, green:, blue:)`：非空分量被替换。
    pub fn with_values(
        self,
        alpha: Option<f32>,
        red: Option<f32>,
        green: Option<f32>,
        blue: Option<f32>,
    ) -> Hsla {
        Rgba {
            r: red.unwrap_or_else(|| self.red()).clamp(0.0, 1.0),
            g: green.unwrap_or_else(|| self.green()).clamp(0.0, 1.0),
            b: blue.unwrap_or_else(|| self.blue()).clamp(0.0, 1.0),
            a: alpha.unwrap_or_else(|| self.alpha()).clamp(0.0, 1.0),
        }
        .into()
    }

    /// 对应 `Color.computeLuminance()`：sRGB 分量先转线性再加权。
    pub fn luminance(self) -> f32 {
        fn linear(channel: f32) -> f32 {
            if channel <= 0.03928 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linear(self.red()) + 0.7152 * linear(self.green()) + 0.0722 * linear(self.blue())
    }

    /// 对应 `Color.lerp(a, b, t)`：各通道在预乘透明度空间线性插值后还原。
    pub fn lerp(self, other: Argb, t: f32) -> Argb {
        let t = t.clamp(0.0, 1.0);
        let (aa, ba) = (self.alpha(), other.alpha());
        let alpha = aa + (ba - aa) * t;
        let mix = |x: f32, y: f32| -> u8 {
            let premultiplied = x * aa + (y * ba - x * aa) * t;
            let channel = if alpha > 0.0 {
                premultiplied / alpha
            } else {
                x + (y - x) * t
            };
            (channel.clamp(0.0, 1.0) * 255.0).round() as u8
        };
        Argb::rgb(
            mix(self.red(), other.red()),
            mix(self.green(), other.green()),
            mix(self.blue(), other.blue()),
        )
        .with_alpha_byte((alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    const fn with_alpha_byte(self, alpha: u8) -> Argb {
        Argb(((alpha as u32) << 24) | (self.0 & 0x00FF_FFFF))
    }
}

/// 主题标识，顺序即主题选择器的索引顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeId {
    InsCream,
    ElegantGreen,
    MistBlue,
    LavenderGrey,
    CementGrey,
    DarkCoffee,
    Cyber2077,
}

pub const THEME_IDS: [ThemeId; 7] = [
    ThemeId::InsCream,
    ThemeId::ElegantGreen,
    ThemeId::MistBlue,
    ThemeId::LavenderGrey,
    ThemeId::CementGrey,
    ThemeId::DarkCoffee,
    ThemeId::Cyber2077,
];

impl ThemeId {
    pub fn label(self) -> &'static str {
        match self {
            ThemeId::InsCream => "奶油",
            ThemeId::ElegantGreen => "淡雅绿",
            ThemeId::MistBlue => "雾蓝",
            ThemeId::LavenderGrey => "薰衣草",
            ThemeId::CementGrey => "水泥灰",
            ThemeId::DarkCoffee => "黑咖",
            ThemeId::Cyber2077 => "2077",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            ThemeId::InsCream => "奶白背景 · 奶茶棕强调",
            ThemeId::ElegantGreen => "浅绿背景 · 鼠尾草绿强调",
            ThemeId::MistBlue => "雾白底 · 灰蓝强调",
            ThemeId::LavenderGrey => "淡紫底 · 薰衣草强调",
            ThemeId::CementGrey => "浅灰底 · 中性灰强调",
            ThemeId::DarkCoffee => "深灰底 · 金棕点缀",
            ThemeId::Cyber2077 => "深空底 · 霓虹黄青点缀",
        }
    }

    pub fn from_index(index: usize) -> ThemeId {
        THEME_IDS.get(index).copied().unwrap_or(ThemeId::InsCream)
    }

    pub fn palette(self) -> &'static Palette {
        &PALETTES[self as usize]
    }
}

/// 单套主题的完整色板（字段与 `AppThemePalette` 一一对应）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub background: Argb,
    pub card: Argb,
    pub accent: Argb,
    pub on_accent: Argb,
    pub canvas: Argb,
    pub text_primary: Argb,
    pub text_secondary: Argb,
    pub text_tertiary: Argb,
    pub divider: Argb,
    pub accent_muted: Argb,
    pub accent_muted_strong: Argb,
    pub shadow_soft: Argb,
    pub shadow_lift: Argb,
    pub shadow_hairline: Argb,
    pub error: Argb,
    pub on_error: Argb,
    /// 语义状态色：在线 / 警告 / 信息。深色主题单独给值，避免浅色高饱和色扎眼。
    pub online: Argb,
    pub warning: Argb,
    pub info: Argb,
    pub morandi: [Argb; 7],
}

const fn palette(
    background: u32,
    card: u32,
    accent: u32,
    on_accent: u32,
    canvas: u32,
    text_primary: u32,
    text_secondary: u32,
    text_tertiary: u32,
    divider: u32,
    accent_muted: u32,
    accent_muted_strong: u32,
    shadow_soft: u32,
    shadow_lift: u32,
    shadow_hairline: u32,
    error: u32,
    on_error: u32,
    online: u32,
    warning: u32,
    info: u32,
    morandi: [u32; 7],
) -> Palette {
    let [m0, m1, m2, m3, m4, m5, m6] = morandi;
    Palette {
        background: Argb(background),
        card: Argb(card),
        accent: Argb(accent),
        on_accent: Argb(on_accent),
        canvas: Argb(canvas),
        text_primary: Argb(text_primary),
        text_secondary: Argb(text_secondary),
        text_tertiary: Argb(text_tertiary),
        divider: Argb(divider),
        accent_muted: Argb(accent_muted),
        accent_muted_strong: Argb(accent_muted_strong),
        shadow_soft: Argb(shadow_soft),
        shadow_lift: Argb(shadow_lift),
        shadow_hairline: Argb(shadow_hairline),
        error: Argb(error),
        on_error: Argb(on_error),
        online: Argb(online),
        warning: Argb(warning),
        info: Argb(info),
        morandi: [
            Argb(m0),
            Argb(m1),
            Argb(m2),
            Argb(m3),
            Argb(m4),
            Argb(m5),
            Argb(m6),
        ],
    }
}

const STATUS_LIGHT: [u32; 3] = [0xFF4C_AF50, 0xFFFF_C107, 0xFF21_96F3];

pub static PALETTES: [Palette; 7] = [
    // 默认：奶白 + 奶茶棕。浅色：页底/凹槽压深，白卡靠色差浮起。
    palette(
        0xFFE6_DED6, 0xFFFF_FFFF, 0xFF9A_7F70, 0xFFFF_FFFF, 0xFFD6_CBC2, 0xFF3D_3835, 0xFF7A_716A,
        0xFFA8_9F96, 0xFFC9_BDB3, 0x249A_7F70, 0x389A_7F70, 0x1A3D_3835, 0x263D_3835, 0x0D3D_3835,
        0xFFC1_7B7B, 0xFFFF_FFFF, STATUS_LIGHT[0], STATUS_LIGHT[1], STATUS_LIGHT[2],
        [0xFFC4_B5A8, 0xFFA8_B5B2, 0xFFB5_A8A8, 0xFFA8_B0B5, 0xFFC9_C0B5, 0xFFB8_ADA3, 0xFFAD_B5B0],
    ),
    // 浅绿 + 鼠尾草。
    palette(
        0xFFD8_E6DE, 0xFFFF_FFFF, 0xFF5F_8A6C, 0xFFFF_FFFF, 0xFFC5_D8CC, 0xFF2A_3430, 0xFF5E_6E66,
        0xFF8A_9B92, 0xFFB5_C8BC, 0x245F_8A6C, 0x385F_8A6C, 0x1A2E_3834, 0x262E_3834, 0x0D2E_3834,
        0xFFC4_8888, 0xFFFF_FFFF, STATUS_LIGHT[0], STATUS_LIGHT[1], STATUS_LIGHT[2],
        [0xFFB5_C4B8, 0xFFA8_B5B0, 0xFF9E_B5A8, 0xFFA8_B8B5, 0xFFC0_C9B5, 0xFFAD_B8A3, 0xFFA3_B5AD],
    ),
    // 雾白 + 灰蓝。
    palette(
        0xFFD8_E2EA, 0xFFFF_FFFF, 0xFF5A_788A, 0xFFFF_FFFF, 0xFFC5_D2DC, 0xFF2A_3036, 0xFF5E_6A74,
        0xFF8A_96A0, 0xFFB4_C2CC, 0x245A_788A, 0x385A_788A, 0x1A35_3A3D, 0x2635_3A3D, 0x0D35_3A3D,
        0xFFC1_7B7B, 0xFFFF_FFFF, STATUS_LIGHT[0], STATUS_LIGHT[1], STATUS_LIGHT[2],
        [0xFFB5_C4CE, 0xFFA8_B5C4, 0xFF9E_B0B8, 0xFFA8_B0B8, 0xFFC0_C9D4, 0xFFAD_B8C4, 0xFFA3_B0B8],
    ),
    // 淡紫 + 薰衣草。
    palette(
        0xFFE0_DAEA, 0xFFFF_FFFF, 0xFF7A_6696, 0xFFFF_FFFF, 0xFFCF_C6DC, 0xFF30_2C38, 0xFF6A_6478,
        0xFF96_8EAA, 0xFFBD_B4CC, 0x247A_6696, 0x387A_6696, 0x1A38_353D, 0x2638_353D, 0x0D38_353D,
        0xFFC1_7B7B, 0xFFFF_FFFF, STATUS_LIGHT[0], STATUS_LIGHT[1], STATUS_LIGHT[2],
        [0xFFC9_C0D4, 0xFFB8_A8C4, 0xFFAD_A3B8, 0xFFB5_A8B8, 0xFFD4_C9E0, 0xFFC4_B0C9, 0xFFB0_A3B5],
    ),
    // 浅灰 + 中性灰。
    palette(
        0xFFDC_DCDC, 0xFFFF_FFFF, 0xFF5C_5C5C, 0xFFFF_FFFF, 0xFFC8_C8C8, 0xFF24_2424, 0xFF5C_5C5C,
        0xFF8E_8E8E, 0xFFB8_B8B8, 0x245C_5C5C, 0x385C_5C5C, 0x1A2C_2C2C, 0x262C_2C2C, 0x0D2C_2C2C,
        0xFFC1_7B7B, 0xFFFF_FFFF, STATUS_LIGHT[0], STATUS_LIGHT[1], STATUS_LIGHT[2],
        [0xFFB8_B8B8, 0xFFA8_A8A8, 0xFF9E_9E9E, 0xFFAD_ADAD, 0xFFC9_C9C9, 0xFFB0_B0B0, 0xFFA3_A3A3],
    ),
    // 深色 + 金棕。
    palette(
        0xFF1A_1A1A, 0xFF25_2525, 0xFFC4_A882, 0xFF1A_1A1A, 0xFF2A_2826, 0xFFF0_EEEB, 0xFFA8_A5A0,
        0xFF6E_6C68, 0xFF35_3535, 0x33C4_A882, 0x4DC4_A882, 0x4000_0000, 0x5900_0000, 0x2600_0000,
        0xFFD4_8989, 0xFF1A_1A1A, 0xFF7B_BF8A, 0xFFD9_B45B, 0xFF6F_A8DC,
        [0xFF8A_8078, 0xFF7A_7570, 0xFF6E_6A65, 0xFF85_8078, 0xFF9A_9088, 0xFF80_7870, 0xFF75_7068],
    ),
    // 赛博朋克 2077：深空底 + 霓虹黄青。
    palette(
        0xFF0B_0E14, 0xFF14_1822, 0xFFFC_EE0A, 0xFF0B_0E14, 0xFF1C_2333, 0xFFE8_EAED, 0xFF8B_93A8,
        0xFF5C_6478, 0xFF2A_3347, 0x33FC_EE0A, 0x4DFC_EE0A, 0x4000_0000, 0x6600_0000, 0x2600_E5FF,
        0xFFFF_375F, 0xFF0B_0E14, 0xFF39_FF88, 0xFFFF_CC00, 0xFF00_E5FF,
        [0xFFFC_EE0A, 0xFF00_E5FF, 0xFFFF_2A6D, 0xFFBD_00FF, 0xFF5C_6478, 0xFF2A_3347, 0xFF1C_2333],
    ),
];

/// 全站统一的交互态透明度（`AppInteraction`）。
pub const HOVER_OPACITY: f32 = 0.04;
pub const PRESSED_OPACITY: f32 = 0.08;
pub const FOCUS_OPACITY: f32 = 0.06;
pub const DISABLED_OPACITY: f32 = 0.5;

/// 弹窗遮罩统一 35% 黑（`astralDialogBarrierColor` → 0x59000000）。
pub const DIALOG_BARRIER: Argb = Argb(0x5900_0000);

/// 延迟配色阈值（毫秒，`LatencyTone`）。
pub const LATENCY_GOOD_MS: f64 = 80.0;
pub const LATENCY_FAIR_MS: f64 = 160.0;

/// 按延迟映射语义色（`latencyColor`）。
pub fn latency_color(palette: &Palette, latency_ms: f64) -> Argb {
    if latency_ms <= LATENCY_GOOD_MS {
        palette.online
    } else if latency_ms <= LATENCY_FAIR_MS {
        palette.warning
    } else {
        palette.error
    }
}

/// Material 3 `ColorScheme` 的派生色（`theme.dart` 的 `_createThemeData`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scheme {
    pub is_dark: bool,
    /// `primary` / `secondary`。
    pub accent: Argb,
    pub on_accent: Argb,
    /// `surface` / `surfaceContainerLow` / 卡片色。
    pub raised: Argb,
    /// `surfaceContainerLowest` / 页面底色。
    pub page: Argb,
    /// `surfaceContainerHigh` / 输入框填充色。
    pub inset: Argb,
    /// `surfaceContainerHighest`。
    pub inset_deep: Argb,
    /// `surfaceContainer`。
    pub mid: Argb,
    pub primary_container: Argb,
    pub secondary_container: Argb,
    pub tertiary_container: Argb,
    pub outline: Argb,
    pub outline_variant: Argb,
    /// `splashColor`。
    pub splash: Argb,
    /// `highlightColor`：accent @ 6%。
    pub highlight: Hsla,
    /// `hoverColor`：accent @ 4%。
    pub hover: Hsla,
}

impl Scheme {
    pub fn derive(palette: &Palette) -> Scheme {
        let is_dark = palette.background.luminance() < 0.45;
        let page = palette.background;
        let raised = palette.card;
        let inset = palette.canvas;
        // *Container 必须是不透明色：accentMuted 带 alpha，直接用会透出下层。
        Scheme {
            is_dark,
            accent: palette.accent,
            on_accent: palette.on_accent,
            raised,
            page,
            inset,
            inset_deep: inset.lerp(palette.text_primary, 0.06),
            mid: page.lerp(inset, 0.55),
            primary_container: raised.lerp(palette.accent, 0.22),
            secondary_container: raised.lerp(palette.accent, 0.12),
            tertiary_container: inset.lerp(palette.accent, 0.14),
            outline: palette.divider,
            outline_variant: palette.divider.lerp(page, 0.35),
            splash: palette.accent_muted,
            highlight: palette.accent.with_alpha(0.06),
            hover: palette.accent.with_alpha(0.04),
        }
    }
}

impl Palette {
    pub fn scheme(&self) -> Scheme {
        Scheme::derive(self)
    }

    /// `iconPlaceholder`：textTertiary @ 50%。
    pub fn icon_placeholder(&self) -> Hsla {
        self.text_tertiary.with_alpha(0.5)
    }

    /// `textTertiarySoft`：textTertiary @ 80%。
    pub fn text_tertiary_soft(&self) -> Hsla {
        self.text_tertiary.with_alpha(0.8)
    }
}

/// `Color.lerp(a, b, t)` 的浮点版：不量化到 8 位，供连续驱动的颜色使用。
///
/// 把半透明 `fg` 叠在不透明 `bg` 上时，等价于 `mix(bg, fg, alpha)`。
pub fn mix(a: Argb, b: Argb, t: f32) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    Rgba {
        r: a.red() + (b.red() - a.red()) * t,
        g: a.green() + (b.green() - a.green()) * t,
        b: a.blue() + (b.blue() - a.blue()) * t,
        a: a.alpha() + (b.alpha() - a.alpha()) * t,
    }
    .into()
}

/// 文字样式规格：对应一个 Flutter `TextStyle`（字号 / 字重 / 字距 / 行高倍数）。
///
/// `height` 为行高相对字号的倍数（Flutter 的 `height`），行盒高 = `size * height`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyleSpec {
    pub size: f32,
    /// Flutter `FontWeight` 数值：400 常规 / 500 中等 / 600 半粗 / 700 粗体。
    pub weight: f32,
    /// Flutter `letterSpacing`（逻辑像素）。
    pub letter_spacing: f32,
    pub height: f32,
}

impl TextStyleSpec {
    pub const fn new(size: f32, weight: f32, letter_spacing: f32, height: f32) -> Self {
        TextStyleSpec { size, weight, letter_spacing, height }
    }

    pub const fn line_height(&self) -> f32 {
        self.size * self.height
    }
}

/// 全站文字主题：`theme.dart` 的 `textTheme` 与 Material 3 默认排版合并后的结果
/// （主题里未写的字段沿用 M3 `englishLike2021` 的字距与行高）。
pub mod text {
    use super::TextStyleSpec;

    /// `displayLarge` 48 / w700 / -1 / 1.1。
    pub const DISPLAY_LARGE: TextStyleSpec = TextStyleSpec::new(48.0, 700.0, -1.0, 1.1);
    pub const DISPLAY_MEDIUM: TextStyleSpec = TextStyleSpec::new(36.0, 700.0, -0.5, 1.15);
    pub const DISPLAY_SMALL: TextStyleSpec = TextStyleSpec::new(32.0, 700.0, -0.5, 1.15);
    pub const HEADLINE_LARGE: TextStyleSpec = TextStyleSpec::new(28.0, 700.0, -0.3, 1.2);
    pub const HEADLINE_MEDIUM: TextStyleSpec = TextStyleSpec::new(22.0, 600.0, -0.2, 36.0 / 28.0);
    pub const HEADLINE_SMALL: TextStyleSpec = TextStyleSpec::new(24.0, 700.0, -0.2, 1.25);
    pub const TITLE_LARGE: TextStyleSpec = TextStyleSpec::new(22.0, 800.0, -0.2, 28.0 / 22.0);
    pub const TITLE_MEDIUM: TextStyleSpec = TextStyleSpec::new(16.0, 500.0, 0.15, 24.0 / 16.0);
    pub const TITLE_SMALL: TextStyleSpec = TextStyleSpec::new(14.0, 600.0, 0.1, 20.0 / 14.0);
    pub const BODY_LARGE: TextStyleSpec = TextStyleSpec::new(15.0, 400.0, 0.5, 1.5);
    pub const BODY_MEDIUM: TextStyleSpec = TextStyleSpec::new(14.0, 400.0, 0.25, 1.45);
    pub const BODY_SMALL: TextStyleSpec = TextStyleSpec::new(12.0, 400.0, 0.4, 16.0 / 12.0);
    pub const LABEL_LARGE: TextStyleSpec = TextStyleSpec::new(13.0, 500.0, 0.3, 20.0 / 14.0);
    pub const LABEL_MEDIUM: TextStyleSpec = TextStyleSpec::new(12.0, 600.0, 0.2, 16.0 / 12.0);
    pub const LABEL_SMALL: TextStyleSpec = TextStyleSpec::new(11.0, 500.0, 0.2, 16.0 / 11.0);
    /// 顶栏标题（`appBarTheme.titleTextStyle`）：17 / w500 / 0.2。
    pub const APP_BAR_TITLE: TextStyleSpec = TextStyleSpec::new(17.0, 500.0, 0.2, 24.0 / 17.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ins_cream_palette_is_transcribed_exactly() {
        let p = ThemeId::InsCream.palette();
        assert_eq!(p.background, Argb(0xFFE6_DED6));
        assert_eq!(p.card, Argb(0xFFFF_FFFF));
        assert_eq!(p.accent, Argb(0xFF9A_7F70));
        assert_eq!(p.canvas, Argb(0xFFD6_CBC2));
        assert_eq!(p.text_primary, Argb(0xFF3D_3835));
        assert_eq!(p.text_secondary, Argb(0xFF7A_716A));
        assert_eq!(p.text_tertiary, Argb(0xFFA8_9F96));
        assert_eq!(p.divider, Argb(0xFFC9_BDB3));
        assert_eq!(p.accent_muted, Argb(0x249A_7F70));
        assert_eq!(p.accent_muted_strong, Argb(0x389A_7F70));
        assert_eq!(p.shadow_soft, Argb(0x1A3D_3835));
        assert_eq!(p.error, Argb(0xFFC1_7B7B));
        assert_eq!(p.morandi[0], Argb(0xFFC4_B5A8));
        assert_eq!(p.morandi[6], Argb(0xFFAD_B5B0));
    }

    #[test]
    fn cyber_and_dark_coffee_are_transcribed_exactly() {
        let cyber = ThemeId::Cyber2077.palette();
        assert_eq!(cyber.background, Argb(0xFF0B_0E14));
        assert_eq!(cyber.accent, Argb(0xFFFC_EE0A));
        assert_eq!(cyber.shadow_hairline, Argb(0x2600_E5FF));
        assert_eq!(cyber.online, Argb(0xFF39_FF88));
        let coffee = ThemeId::DarkCoffee.palette();
        assert_eq!(coffee.card, Argb(0xFF25_2525));
        assert_eq!(coffee.on_accent, Argb(0xFF1A_1A1A));
        assert_eq!(coffee.shadow_lift, Argb(0x5900_0000));
        assert_eq!(coffee.warning, Argb(0xFFD9_B45B));
    }

    #[test]
    fn scheme_derivation_matches_color_lerp_math() {
        let scheme = ThemeId::InsCream.palette().scheme();
        assert!(!scheme.is_dark);
        assert!(ThemeId::DarkCoffee.palette().scheme().is_dark);
        assert!(ThemeId::Cyber2077.palette().scheme().is_dark);
        // lerp(FFFFFF, 9A7F70, 0.22) = E9E3E0
        assert_eq!(scheme.primary_container, Argb(0xFFE9_E3E0));
        // lerp(FFFFFF, 9A7F70, 0.12) = F3F0EE
        assert_eq!(scheme.secondary_container, Argb(0xFFF3_F0EE));
        // lerp(D6CBC2, 9A7F70, 0.14) = CEC0B7
        assert_eq!(scheme.tertiary_container, Argb(0xFFCE_C0B7));
        // lerp(E6DED6, D6CBC2, 0.55) = DDD4CB
        assert_eq!(scheme.mid, Argb(0xFFDD_D4CB));
        // lerp(C9BDB3, E6DED6, 0.35) = D3C9BF
        assert_eq!(scheme.outline_variant, Argb(0xFFD3_C9BF));
        // lerp(D6CBC2, 3D3835, 0.06) = CDC2BA
        assert_eq!(scheme.inset_deep, Argb(0xFFCD_C2BA));
    }

    #[test]
    fn luminance_uses_linear_srgb() {
        assert!((Argb(0xFFFF_FFFF).luminance() - 1.0).abs() < 1e-6);
        assert!((Argb(0xFF1A_1A1A).luminance() - 0.0103).abs() < 1e-3);
        assert_eq!(
            [
                ThemeId::InsCream,
                ThemeId::ElegantGreen,
                ThemeId::MistBlue,
                ThemeId::LavenderGrey,
                ThemeId::CementGrey,
            ]
            .map(|id| id.palette().scheme().is_dark),
            [false; 5]
        );
    }

    #[test]
    fn lerp_keeps_alpha_and_is_symmetric_at_endpoints() {
        let half = Argb(0x80FF_0000);
        assert_eq!(half.lerp(Argb(0xFF00_00FF), 0.0), half);
        assert_eq!(half.lerp(Argb(0xFF00_00FF), 1.0), Argb(0xFF00_00FF));
        // 预乘空间插值：alpha 取中值，红被压到 1/3，蓝升到 2/3。
        assert_eq!(half.lerp(Argb(0xFF00_00FF), 0.5), Argb(0xC055_00AA));
    }

    #[test]
    fn theme_ids_round_trip_and_default_to_ins_cream() {
        for (index, id) in THEME_IDS.iter().enumerate() {
            assert_eq!(ThemeId::from_index(index), *id);
            assert!(!id.label().is_empty());
            assert!(!id.subtitle().is_empty());
        }
        assert_eq!(ThemeId::from_index(99), ThemeId::InsCream);
    }

    #[test]
    fn text_theme_merges_m3_defaults() {
        // 主题只改了字号/字重/字距/颜色；行高沿用 M3 默认（20/14）。
        assert_eq!(text::LABEL_LARGE.size, 13.0);
        assert!((text::LABEL_LARGE.height - 20.0 / 14.0).abs() < 1e-6);
        // bodyMedium 的行高被主题显式覆盖为 1.45。
        assert_eq!(text::BODY_MEDIUM.height, 1.45);
        assert_eq!(text::HEADLINE_SMALL.line_height(), 30.0);
    }
}
