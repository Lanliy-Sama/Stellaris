//! 玻璃胶囊底座（上游 `GlassCapsule`）与胶囊圆角绘制助手。
//!
//! Flutter 版用 `BackdropFilter` 做真实背景模糊；GPUI 没有 backdrop blur，
//! 但本应用胶囊下方始终是纯色页底（background / card），因此用上游同款
//! 半透明渐变 + 高光描边 + 柔和投影就得到逐像素一致的观感。

use crate::theme::{self, glass as gconst, Palette};
use gpui::{
    canvas, div, px, BorderStyle, BoxShadow, Corners, Div, Edges, Hsla, ParentElement, SharedString,
    Styled, FontWeight,
};

/// 玻璃胶囊的盒阴影（上游 `shadowSoft`, blur 24, offset (0,10)）。
pub fn glass_shadow(palette: &Palette) -> Vec<BoxShadow> {
    vec![BoxShadow::new(
        px(0.0),
        px(gconst::SHADOW_OFFSET_Y),
        palette.shadow_soft,
    )
    .blur_radius(px(gconst::SHADOW_BLUR))]
}

/// 玻璃胶囊（圆角矩形）内层外观：渐变 + 0.8px 高光描边。
///
/// 返回一个 `Div`，调用方把内容作为 child 塞进去（上层的视觉参数保持与
/// Flutter 版 `GlassCapsule` 的 `sheenTop / glassColor / sheenBottom` 一致）。
///
/// 描边用绝对定位的 `canvas` 在元素包围盒**内侧**画（Flutter 的 `Border.all`
/// 画在容器盒内），因此元素外尺寸 == 内容尺寸，不会像 `border_1()` 那样把
/// 布局撑大 2px（上游 `SizedBox(68×276)` 是含描边的外尺寸）。
pub fn glass_surface(
    palette: &Palette,
    radius: f32,
    child: impl FnOnce(Div) -> Div,
) -> Div {
    let top = palette.glass_sheen_top();
    let bottom = palette.glass_sheen_bottom();
    let gradient = gpui::linear_gradient(
        135.0,
        gpui::linear_color_stop(top, 0.0),
        gpui::linear_color_stop(bottom, 1.0),
    );
    let rim = palette.glass_rim();
    let base = div().rounded(px(radius)).bg(gradient);
    let mut el = child(base);
    el = el.relative().child(
        canvas(
            |_bounds, _window, _cx| {},
            move |bounds, _state, window, _cx| {
                window.paint_quad(gpui::quad(
                    bounds,
                    gpui::Corners::all(px(radius)),
                    gpui::transparent_black(),
                    gpui::Edges::all(px(1.0)),
                    rim,
                    gpui::BorderStyle::default(),
                ));
            },
        )
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full(),
    );
    el
}

/// 完整玻璃胶囊：外层投影 + 内层玻璃面。
pub fn glass_capsule(
    palette: &Palette,
    radius: f32,
    child: impl FnOnce(Div) -> Div,
) -> Div {
    div()
        .rounded(px(radius))
        .shadow(glass_shadow(palette))
        .child(glass_surface(palette, radius, child))
}

/// 品牌徽标容器（上游 `_BrandBadge`：56×56, radiusMd 16, shadowSoft blur12 (0,4)）。
pub fn brand_badge_shadow(palette: &Palette) -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.0), px(4.0), palette.shadow_soft).blur_radius(px(12.0))]
}

/// 卡片阴影（上游 `AstralCard`：shadowSoft, blur 20, offset (0,6)）。
pub fn card_shadow(palette: &Palette) -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.0), px(6.0), palette.shadow_soft).blur_radius(px(20.0))]
}

/// 浮起胶囊阴影（上游 `CreateJoinPill`：shadowSoft blur20 offset(0,6)）。
pub fn pill_shadow(palette: &Palette) -> Vec<BoxShadow> {
    card_shadow(palette)
}

/// 颜色填充的“文本”子元素（GPUI 文本子树里放文本需要设置字体，故封装）。
pub fn label(
    text: impl Into<SharedString>,
    size: f32,
    weight: FontWeight,
    color: Hsla,
) -> Div {
    let text = text.into();
    div()
        .font_family(crate::util::ui_font_family())
        .text_size(px(size))
        .font_weight(weight)
        .text_color(color)
        .child(text)
}

/// 网页里常见的 `color_with_alpha` 便捷转发，避免调用点反复 `use theme::alpha`。
pub fn with_alpha(c: Hsla, a: f32) -> Hsla {
    theme::alpha(c, a)
}
