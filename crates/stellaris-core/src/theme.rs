//! Material 3 色彩引擎：种子色 → HCT 调色板 → `ColorScheme` 角色，与官方
//! `@material/material-color-utilities` 0.3.0 数值逐项对齐（真值见测试）。
//!
//! 两套调色板规格（都源自 Material 官方实现，区别只在彩度与 surface tone）：
//! - [`PaletteSpec::Legacy`]：MCUs 废弃的 `CorePalette` + `Scheme.light/dark`
//!   （即 Flutter ≤3.21 `ColorScheme.fromSeed` 的行为）。primary 彩度
//!   `max(48, 源彩度)`、neutral 4、surface tone 99。**基准截图
//!   `docs/screenshots/*.png` 使用的就是这套**，作为默认。
//! - [`PaletteSpec::TonalSpot`]：MCUs `SchemeTonalSpot`（Flutter ≥3.22
//!   `ColorScheme.fromSeed` 默认）。primary 36、neutral 6、surface tone 98。
//!
//! 注意：不要使用 crate 自带的 `blend::cam16_ucs`（非 Flutter 忠实移植），
//! tertiary 调色板两套规格里都是 `hue + 60`，不需要 blend。

use material_color_utilities::hct::Hct;
use material_color_utilities::palettes::TonalPalette;

/// 默认展示种子色（Colors.blue）。首次建库实际写入 `0xFFFF5722`（#FF5722）。
pub const DEFAULT_SEED_DISPLAY: u32 = 0xFF2196F3;
/// ThemeSettings 构造默认值；首次持久化写入此值。
pub const DEFAULT_SEED_PERSISTED: u32 = 0xFFFF5722;
/// M3 error 调色板固定为 hue 25 / chroma 84（两套规格相同）。
pub const ERROR_HUE: f64 = 25.0;
pub const ERROR_CHROMA: f64 = 84.0;

/// 亮色主题 surfaceContainer 各档 tone。
pub const LIGHT_TONES: ToneSet = ToneSet {
    lowest: 100,
    low: 96,
    container: 94,
    high: 92,
    highest: 90,
    dim: 87,
    bright: 98,
};

/// 暗色主题 surfaceContainer 各档 tone。
pub const DARK_TONES: ToneSet = ToneSet {
    lowest: 4,
    low: 10,
    container: 12,
    high: 17,
    highest: 21,
    dim: 6,
    bright: 24,
};

/// 默认调色板规格：与基准截图一致。
pub const DEFAULT_SPEC: PaletteSpec = PaletteSpec::Legacy;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToneSet {
    pub lowest: u8,
    pub low: u8,
    pub container: u8,
    pub high: u8,
    pub highest: u8,
    pub dim: u8,
    pub bright: u8,
}

/// 调色板规格（见模块文档）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteSpec {
    /// MCUs `CorePalette` + 废弃 `Scheme`：Flutter ≤3.21 行为，基准截图所用。
    Legacy,
    /// MCUs `SchemeTonalSpot`：Flutter ≥3.22 `fromSeed` 默认。
    TonalSpot,
}

/// 将 `0xAARRGGBB` 拆成 (r, g, b, a)。
pub fn split_argb(color: u32) -> (u8, u8, u8, u8) {
    (
        ((color >> 16) & 0xFF) as u8,
        ((color >> 8) & 0xFF) as u8,
        (color & 0xFF) as u8,
        ((color >> 24) & 0xFF) as u8,
    )
}

/// 解析 `#RRGGBB` / `#AARRGGBB` / `RRGGBB` / `AARRGGBB` 为 `0xAARRGGBB`（6 位缺省 alpha=FF）。
pub fn parse_argb_hex(hex: &str) -> Option<u32> {
    let s = hex.trim().trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(match s.len() {
        6 => 0xFF00_0000 | v,
        8 => v,
        _ => return None,
    })
}

/// `0xAARRGGBB` → `#RRGGBB`（测试/日志用）。
pub fn hex_rgb(argb: u32) -> String {
    let (r, g, b, _) = split_argb(argb);
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Flutter `ColorScheme` 全部角色，`0xAARRGGBB`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scheme {
    pub primary: u32,
    pub on_primary: u32,
    pub primary_container: u32,
    pub on_primary_container: u32,
    pub secondary: u32,
    pub on_secondary: u32,
    pub secondary_container: u32,
    pub on_secondary_container: u32,
    pub tertiary: u32,
    pub on_tertiary: u32,
    pub tertiary_container: u32,
    pub on_tertiary_container: u32,
    pub error: u32,
    pub on_error: u32,
    pub error_container: u32,
    pub on_error_container: u32,
    pub background: u32,
    pub on_background: u32,
    pub surface: u32,
    pub on_surface: u32,
    pub surface_variant: u32,
    pub on_surface_variant: u32,
    pub surface_tint: u32,
    pub inverse_surface: u32,
    pub inverse_on_surface: u32,
    pub inverse_primary: u32,
    pub outline: u32,
    pub outline_variant: u32,
    pub shadow: u32,
    pub scrim: u32,
    pub surface_dim: u32,
    pub surface_bright: u32,
    pub surface_container_lowest: u32,
    pub surface_container_low: u32,
    pub surface_container: u32,
    pub surface_container_high: u32,
    pub surface_container_highest: u32,
}

/// 五条 HCT 调色板（Flutter `CorePalette` 的 a1/a2/a3/n1/n2 + error）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palettes {
    pub primary: TonalPalette,
    pub secondary: TonalPalette,
    pub tertiary: TonalPalette,
    pub neutral: TonalPalette,
    pub neutral_variant: TonalPalette,
    pub error: TonalPalette,
}

fn sanitize_degrees(deg: f64) -> f64 {
    let d = deg % 360.0;
    if d < 0.0 {
        d + 360.0
    } else {
        d
    }
}

/// 由种子色推导六条调色板。
pub fn palettes(source_argb: u32, spec: PaletteSpec) -> Palettes {
    let source = Hct::from_int(source_argb);
    let hue = source.hue();
    let (primary_chroma, neutral_chroma) = match spec {
        PaletteSpec::Legacy => (source.chroma().max(48.0), 4.0),
        PaletteSpec::TonalSpot => (36.0, 6.0),
    };
    Palettes {
        primary: TonalPalette::from_hue_and_chroma(hue, primary_chroma),
        secondary: TonalPalette::from_hue_and_chroma(hue, 16.0),
        tertiary: TonalPalette::from_hue_and_chroma(sanitize_degrees(hue + 60.0), 24.0),
        neutral: TonalPalette::from_hue_and_chroma(hue, neutral_chroma),
        neutral_variant: TonalPalette::from_hue_and_chroma(hue, 8.0),
        error: TonalPalette::from_hue_and_chroma(ERROR_HUE, ERROR_CHROMA),
    }
}

/// 由调色板按规格对应的 tone 映射生成 `ColorScheme`。
pub fn scheme_from_palettes(p: &Palettes, is_dark: bool, spec: PaletteSpec) -> Scheme {
    let t = |pal: &TonalPalette, light: u8, dark: u8| pal.tone(if is_dark { dark } else { light });
    let n = &p.neutral;
    let nv = &p.neutral_variant;
    let (surface_tone, bg_tone, on_bg_tone, inverse_on, on_err_container) = match (spec, is_dark) {
        (PaletteSpec::Legacy, false) => (99, 99, 10, 95, 10),
        (PaletteSpec::Legacy, true) => (10, 10, 90, 20, 80),
        (PaletteSpec::TonalSpot, false) => (98, 98, 10, 95, 10),
        (PaletteSpec::TonalSpot, true) => (6, 6, 90, 20, 90),
    };
    let tones = if is_dark { DARK_TONES } else { LIGHT_TONES };
    let primary = t(&p.primary, 40, 80);
    Scheme {
        primary,
        on_primary: t(&p.primary, 100, 20),
        primary_container: t(&p.primary, 90, 30),
        on_primary_container: t(&p.primary, 10, 90),
        secondary: t(&p.secondary, 40, 80),
        on_secondary: t(&p.secondary, 100, 20),
        secondary_container: t(&p.secondary, 90, 30),
        on_secondary_container: t(&p.secondary, 10, 90),
        tertiary: t(&p.tertiary, 40, 80),
        on_tertiary: t(&p.tertiary, 100, 20),
        tertiary_container: t(&p.tertiary, 90, 30),
        on_tertiary_container: t(&p.tertiary, 10, 90),
        error: t(&p.error, 40, 80),
        on_error: t(&p.error, 100, 20),
        error_container: t(&p.error, 90, 30),
        on_error_container: p.error.tone(on_err_container),
        background: n.tone(bg_tone),
        on_background: n.tone(on_bg_tone),
        surface: n.tone(surface_tone),
        on_surface: n.tone(on_bg_tone),
        surface_variant: t(nv, 90, 30),
        on_surface_variant: t(nv, 30, 80),
        surface_tint: primary,
        inverse_surface: t(n, 20, 90),
        inverse_on_surface: n.tone(inverse_on),
        inverse_primary: t(&p.primary, 80, 40),
        outline: t(nv, 50, 60),
        outline_variant: t(nv, 80, 30),
        shadow: n.tone(0),
        scrim: n.tone(0),
        surface_dim: n.tone(tones.dim),
        surface_bright: n.tone(tones.bright),
        surface_container_lowest: n.tone(tones.lowest),
        surface_container_low: n.tone(tones.low),
        surface_container: n.tone(tones.container),
        surface_container_high: n.tone(tones.high),
        surface_container_highest: n.tone(tones.highest),
    }
}

/// 种子色 → 完整 `ColorScheme`（等价 Flutter `ColorScheme.fromSeed(seedColor, brightness:)`）。
pub fn scheme_from_seed(seed_argb: u32, is_dark: bool) -> Scheme {
    scheme_from_seed_spec(seed_argb, is_dark, DEFAULT_SPEC)
}

/// 指定规格的种子色 → `ColorScheme`。
pub fn scheme_from_seed_spec(seed_argb: u32, is_dark: bool, spec: PaletteSpec) -> Scheme {
    scheme_from_palettes(&palettes(seed_argb, spec), is_dark, spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 把方案的全部角色摊平成 (名称, #RRGGBB)，便于逐项断言。
    fn flat(s: &Scheme) -> Vec<(&'static str, String)> {
        let items = [
            ("primary", s.primary),
            ("on_primary", s.on_primary),
            ("primary_container", s.primary_container),
            ("on_primary_container", s.on_primary_container),
            ("secondary", s.secondary),
            ("on_secondary", s.on_secondary),
            ("secondary_container", s.secondary_container),
            ("on_secondary_container", s.on_secondary_container),
            ("tertiary", s.tertiary),
            ("on_tertiary", s.on_tertiary),
            ("tertiary_container", s.tertiary_container),
            ("on_tertiary_container", s.on_tertiary_container),
            ("error", s.error),
            ("on_error", s.on_error),
            ("error_container", s.error_container),
            ("on_error_container", s.on_error_container),
            ("background", s.background),
            ("on_background", s.on_background),
            ("surface", s.surface),
            ("on_surface", s.on_surface),
            ("surface_variant", s.surface_variant),
            ("on_surface_variant", s.on_surface_variant),
            ("inverse_surface", s.inverse_surface),
            ("inverse_on_surface", s.inverse_on_surface),
            ("inverse_primary", s.inverse_primary),
            ("outline", s.outline),
            ("outline_variant", s.outline_variant),
            ("surface_dim", s.surface_dim),
            ("surface_bright", s.surface_bright),
            ("surface_container_lowest", s.surface_container_lowest),
            ("surface_container_low", s.surface_container_low),
            ("surface_container", s.surface_container),
            ("surface_container_high", s.surface_container_high),
            ("surface_container_highest", s.surface_container_highest),
        ];
        items.iter().map(|(k, v)| (*k, hex_rgb(*v))).collect()
    }

    fn assert_hex(s: &Scheme, expected: &[(&str, &str)]) {
        let got = flat(s);
        for (name, want) in expected {
            let actual = got
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
                .unwrap();
            assert_eq!(actual, *want, "role {name}");
        }
    }

    #[test]
    fn seeds_match_flutter() {
        assert_eq!(split_argb(DEFAULT_SEED_DISPLAY), (0x21, 0x96, 0xF3, 0xFF));
        assert_eq!(split_argb(DEFAULT_SEED_PERSISTED), (0xFF, 0x57, 0x22, 0xFF));
    }

    #[test]
    fn tone_tables_match_material3_svelte() {
        assert_eq!(LIGHT_TONES.container, 94);
        assert_eq!(DARK_TONES.container, 12);
        assert_eq!(LIGHT_TONES.bright, 98);
        assert_eq!(DARK_TONES.highest, 21);
    }

    #[test]
    fn parse_argb_hex_forms() {
        assert_eq!(parse_argb_hex("#2196F3"), Some(0xFF2196F3));
        assert_eq!(parse_argb_hex("FF5722"), Some(0xFFFF5722));
        assert_eq!(parse_argb_hex("#80FF5722"), Some(0x80FF5722));
        assert_eq!(parse_argb_hex("zz"), None);
    }

    // 真值来源：官方 @material/material-color-utilities 0.3.0（themeFromSourceColor =
    // CorePalette + Scheme.light）独立数值复算，并与 docs/screenshots/01-home-light.png
    // 的像素直方图逐值核对一致（primary/primaryContainer/onPrimaryContainer/secondary/
    // surface/onSurface/surfaceContainerLow/surfaceContainerHighest/outline/onSurfaceVariant）。
    #[test]
    fn legacy_orange_light_matches_mcus_reference() {
        let s = scheme_from_seed_spec(0xFFFF5722, false, PaletteSpec::Legacy);
        assert_hex(
            &s,
            &[
                ("primary", "#B02F00"),
                ("on_primary", "#FFFFFF"),
                ("primary_container", "#FFDBD1"),
                ("on_primary_container", "#3B0900"),
                ("secondary", "#77574E"),
                ("secondary_container", "#FFDBD1"),
                ("on_secondary_container", "#2C150F"),
                ("tertiary", "#6C5D2F"),
                ("tertiary_container", "#F5E1A7"),
                ("on_tertiary_container", "#231B00"),
                ("error", "#BA1A1A"),
                ("error_container", "#FFDAD6"),
                ("on_error_container", "#410002"),
                ("surface", "#FFFBFF"),
                ("background", "#FFFBFF"),
                ("on_surface", "#201A18"),
                ("on_background", "#201A18"),
                ("surface_variant", "#F5DED8"),
                ("on_surface_variant", "#53433F"),
                ("inverse_surface", "#362F2D"),
                ("inverse_on_surface", "#FBEEEB"),
                ("inverse_primary", "#FFB5A0"),
                ("outline", "#85736E"),
                ("outline_variant", "#D8C2BC"),
                ("surface_container_lowest", "#FFFFFF"),
                ("surface_container_low", "#FEF1ED"),
                ("surface_container", "#F8EBE8"),
                ("surface_container_high", "#F3E5E2"),
                ("surface_container_highest", "#EDE0DC"),
                ("surface_dim", "#E4D7D4"),
                ("surface_bright", "#FFF8F6"),
            ],
        );
    }

    #[test]
    fn legacy_orange_dark_matches_mcus_reference() {
        let s = scheme_from_seed_spec(0xFFFF5722, true, PaletteSpec::Legacy);
        assert_hex(
            &s,
            &[
                ("primary", "#FFB5A0"),
                ("on_primary", "#5F1500"),
                ("primary_container", "#862200"),
                ("on_primary_container", "#FFDBD1"),
                ("secondary", "#E7BDB2"),
                ("tertiary", "#D8C58D"),
                ("error", "#FFB4AB"),
                ("on_error_container", "#FFB4AB"),
                ("surface", "#201A18"),
                ("on_surface", "#EDE0DC"),
                ("surface_variant", "#53433F"),
                ("on_surface_variant", "#D8C2BC"),
                ("outline", "#A08C87"),
                ("outline_variant", "#53433F"),
                ("inverse_surface", "#EDE0DC"),
                ("inverse_on_surface", "#362F2D"),
                ("inverse_primary", "#B02F00"),
                ("surface_container_lowest", "#120D0B"),
                ("surface_container_low", "#201A18"),
                ("surface_container", "#251E1C"),
                ("surface_container_high", "#2F2827"),
                ("surface_container_highest", "#38312F"),
                ("surface_dim", "#181210"),
                ("surface_bright", "#3F3735"),
            ],
        );
    }

    #[test]
    fn legacy_blue_light_matches_mcus_reference() {
        let s = scheme_from_seed_spec(0xFF2196F3, false, PaletteSpec::Legacy);
        assert_hex(
            &s,
            &[
                ("primary", "#0061A4"),
                ("primary_container", "#D1E4FF"),
                ("on_primary_container", "#001D36"),
                ("secondary", "#535F70"),
                ("secondary_container", "#D7E3F7"),
                ("on_secondary_container", "#101C2B"),
                ("tertiary", "#6B5778"),
                ("tertiary_container", "#F2DAFF"),
                ("surface", "#FDFCFF"),
                ("on_surface", "#1A1C1E"),
                ("surface_variant", "#DFE2EB"),
                ("on_surface_variant", "#43474E"),
                ("outline", "#73777F"),
                ("outline_variant", "#C3C7CF"),
                ("inverse_surface", "#2F3033"),
                ("inverse_on_surface", "#F1F0F4"),
                ("inverse_primary", "#9ECAFF"),
                ("surface_container_lowest", "#FFFFFF"),
                ("surface_container_low", "#F4F3F7"),
                ("surface_container", "#EEEDF1"),
                ("surface_container_high", "#E8E8EB"),
                ("surface_container_highest", "#E2E2E6"),
                ("surface_dim", "#DADADD"),
                ("surface_bright", "#FAF9FC"),
            ],
        );
    }

    #[test]
    fn legacy_blue_dark_matches_mcus_reference() {
        let s = scheme_from_seed_spec(0xFF2196F3, true, PaletteSpec::Legacy);
        assert_hex(
            &s,
            &[
                ("primary", "#9ECAFF"),
                ("on_primary", "#003258"),
                ("primary_container", "#00497D"),
                ("surface", "#1A1C1E"),
                ("on_surface", "#E2E2E6"),
                ("surface_container_lowest", "#0D0E11"),
                ("surface_container", "#1E2022"),
                ("surface_container_highest", "#313335"),
                ("surface_dim", "#121316"),
                ("surface_bright", "#38393C"),
            ],
        );
    }

    /// MCUs `SchemeTonalSpot`（Flutter ≥3.22 fromSeed 默认）的已知值。
    #[test]
    fn tonal_spot_matches_mcus_reference() {
        let s = scheme_from_seed_spec(0xFFFF5722, false, PaletteSpec::TonalSpot);
        assert_hex(
            &s,
            &[
                ("primary", "#8F4C38"),
                ("primary_container", "#FFDBD1"),
                ("on_primary_container", "#3A0B01"),
                ("surface", "#FFF8F6"),
                ("on_surface", "#231917"),
                ("surface_container_low", "#FFF1ED"),
                ("surface_container_highest", "#F1DFDA"),
                ("surface_bright", "#FFF8F6"),
            ],
        );
        let b = scheme_from_seed_spec(0xFF2196F3, false, PaletteSpec::TonalSpot);
        assert_hex(&b, &[("primary", "#36618E"), ("surface", "#F8F9FF")]);
    }

    #[test]
    fn all_roles_are_opaque() {
        for spec in [PaletteSpec::Legacy, PaletteSpec::TonalSpot] {
            for is_dark in [false, true] {
                for seed in [0xFF2196F3, 0xFFFF5722] {
                    let s = scheme_from_seed_spec(seed, is_dark, spec);
                    for (name, hex) in flat(&s) {
                        assert!(hex.starts_with('#') && hex.len() == 7, "{name}");
                    }
                    for c in [
                        s.primary,
                        s.surface,
                        s.surface_container,
                        s.error,
                        s.inverse_primary,
                        s.shadow,
                    ] {
                        assert_eq!(c >> 24, 0xFF, "alpha must be opaque: {:08X}", c);
                    }
                }
            }
        }
    }
}
