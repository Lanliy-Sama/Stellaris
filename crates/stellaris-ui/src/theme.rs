//! GPUI 侧主题：把 `stellaris_core::theme::Scheme`（`0xAARRGGBB`）转成 GPUI 颜色令牌。
//!
//! alpha 合成与浏览器一致：在 8-bit sRGB（伽马编码）空间做 source-over，
//! 这样 `onSurface@0.6` 叠在卡片底色上的结果与 Tauri/Flutter 渲染一致。

use gpui::Hsla;
use stellaris_core::theme::{self, PaletteSpec, Scheme, DEFAULT_SEED_PERSISTED};
use std::sync::OnceLock;

/// `0xAARRGGBB` → GPUI 颜色。
pub fn color(argb: u32) -> Hsla {
    let (r, g, b, a) = theme::split_argb(argb);
    rgba(r, g, b, a as f32 / 255.0)
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    gpui::Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
    .into()
}

/// CSS 式 source-over：`fg` 以 `alpha` 叠在 `bg` 上（8-bit sRGB 空间，四舍五入）。
pub fn over(fg: u32, alpha: f32, bg: u32) -> Hsla {
    let (fr, fg_, fb, _) = theme::split_argb(fg);
    let (br, bg_, bb, _) = theme::split_argb(bg);
    let mix = |f: u8, b: u8| (f as f32 * alpha + b as f32 * (1.0 - alpha)).round() as u8;
    rgba(mix(fr, br), mix(fg_, bg_), mix(fb, bb), 1.0)
}

/// 不透明色的 alpha 变体（结果带 alpha，供 GPUI 自行叠加）。
pub fn with_alpha(argb: u32, alpha: f32) -> Hsla {
    let (r, g, b, _) = theme::split_argb(argb);
    rgba(r, g, b, alpha)
}

/// 全部主题令牌（`u32` 保留原始值以便精确合成）。
#[derive(Debug, Clone)]
pub struct Theme {
    pub is_dark: bool,
    pub spec: PaletteSpec,
    pub scheme: Scheme,
}

static THEME: OnceLock<Theme> = OnceLock::new();

/// 初始化全局主题（进程内一次）。`seed_hex` 形如 `#FF5722`；非法时回退默认种子。
pub fn init(seed_hex: &str, is_dark: bool) -> &'static Theme {
    let seed = theme::parse_argb_hex(seed_hex).unwrap_or(DEFAULT_SEED_PERSISTED);
    THEME.get_or_init(|| Theme::new(seed, is_dark, theme::DEFAULT_SPEC))
}

pub fn current() -> &'static Theme {
    THEME.get_or_init(Theme::default_light)
}

/// `0xAARRGGBB` 令牌的便捷访问器（用于需要精确合成/比较的场合）。
pub fn scheme() -> &'static Scheme {
    &current().scheme
}

impl Theme {
    pub fn new(seed_argb: u32, is_dark: bool, spec: PaletteSpec) -> Self {
        Theme {
            is_dark,
            spec,
            scheme: theme::scheme_from_seed_spec(seed_argb, is_dark, spec),
        }
    }

    /// 首次建库默认：持久化种子 #FF5722（见 CONVENTIONS §3）。
    pub fn default_light() -> Self {
        Theme::new(DEFAULT_SEED_PERSISTED, false, theme::DEFAULT_SPEC)
    }

    // ---- 不透明令牌 ----
    pub fn primary(&self) -> Hsla {
        color(self.scheme.primary)
    }
    pub fn on_primary(&self) -> Hsla {
        color(self.scheme.on_primary)
    }
    pub fn primary_container(&self) -> Hsla {
        color(self.scheme.primary_container)
    }
    pub fn on_primary_container(&self) -> Hsla {
        color(self.scheme.on_primary_container)
    }
    pub fn secondary(&self) -> Hsla {
        color(self.scheme.secondary)
    }
    pub fn secondary_container(&self) -> Hsla {
        color(self.scheme.secondary_container)
    }
    pub fn on_secondary_container(&self) -> Hsla {
        color(self.scheme.on_secondary_container)
    }
    pub fn tertiary(&self) -> Hsla {
        color(self.scheme.tertiary)
    }
    pub fn on_tertiary(&self) -> Hsla {
        color(self.scheme.on_tertiary)
    }
    pub fn error(&self) -> Hsla {
        color(self.scheme.error)
    }
    pub fn on_error(&self) -> Hsla {
        color(self.scheme.on_error)
    }
    pub fn surface(&self) -> Hsla {
        color(self.scheme.surface)
    }
    pub fn on_surface(&self) -> Hsla {
        color(self.scheme.on_surface)
    }
    pub fn surface_variant(&self) -> Hsla {
        color(self.scheme.surface_variant)
    }
    pub fn on_surface_variant(&self) -> Hsla {
        color(self.scheme.on_surface_variant)
    }
    pub fn outline(&self) -> Hsla {
        color(self.scheme.outline)
    }
    pub fn outline_variant(&self) -> Hsla {
        color(self.scheme.outline_variant)
    }
    pub fn inverse_surface(&self) -> Hsla {
        color(self.scheme.inverse_surface)
    }
    pub fn inverse_on_surface(&self) -> Hsla {
        color(self.scheme.inverse_on_surface)
    }
    pub fn surface_dim(&self) -> Hsla {
        color(self.scheme.surface_dim)
    }
    pub fn surface_bright(&self) -> Hsla {
        color(self.scheme.surface_bright)
    }
    pub fn surface_container_lowest(&self) -> Hsla {
        color(self.scheme.surface_container_lowest)
    }
    pub fn surface_container_low(&self) -> Hsla {
        color(self.scheme.surface_container_low)
    }
    pub fn surface_container(&self) -> Hsla {
        color(self.scheme.surface_container)
    }
    pub fn surface_container_high(&self) -> Hsla {
        color(self.scheme.surface_container_high)
    }
    pub fn surface_container_highest(&self) -> Hsla {
        color(self.scheme.surface_container_highest)
    }
}
