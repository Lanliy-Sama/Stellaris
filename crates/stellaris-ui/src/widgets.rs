//! 基础组件：与 Flutter 原版 `lib/ui/widgets/*` 一一对应的绘制函数。
//!
//! 每个函数上方的注释写明对应的 Flutter 组件与关键度量，便于逐项对账。

use crate::fonts;
use crate::paint::{self, GradientStop, Shadow};
use crate::palette::{self, Argb, TextStyleSpec};
use crate::theme;
use crate::tokens::*;
use gpui::{
    AnyElement, Bounds, Div, FontWeight, Hsla, IntoElement, ParentElement, Pixels, SharedString,
    Size, Styled, canvas, div, point, px, size,
};

// ------------------------------------------------------------------ 文本

/// `Text(style: textTheme.x.copyWith(color: ...))`：字号 / 字重 / 行高倍数来自文字主题。
/// `spec.height <= 0.0` 表示沿用字体自然行高（Flutter 未设 `height` 的样式）。
pub fn label(content: impl Into<SharedString>, spec: TextStyleSpec, color: Hsla) -> Div {
    let mut element = div()
        .font_family(fonts::family())
        .font_weight(FontWeight(spec.weight))
        .text_size(px(spec.size))
        .text_color(color);
    if spec.height > 0.0 {
        element = element.line_height(px(spec.line_height()));
    }
    element.child(content.into())
}

/// 单行 + 省略号（`maxLines: 1, overflow: TextOverflow.ellipsis`）。
pub fn label_ellipsis(content: impl Into<SharedString>, spec: TextStyleSpec, color: Hsla) -> Div {
    label(content, spec, color)
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
}

/// `SizedBox(width: w)`。
pub fn h_gap(width: f32) -> Div {
    div().h(px(0.0)).w(px(width)).flex_shrink_0()
}

/// `SizedBox(height: h)`。
pub fn v_gap(height: f32) -> Div {
    div().w(px(0.0)).h(px(height)).flex_shrink_0()
}

/// `Expanded` / `Spacer`：`flex: 1 1 0`。
pub fn spacer() -> Div {
    div().flex_1().min_w_0()
}

// ------------------------------------------------------------------ 投影

/// 给元素加 Flutter `BoxShadow`：投影画在外扩的画布里，内容叠在投影之上。
///
/// 投影位图由 `paint::shadow_image` 在 CPU 上卷积（三次盒模糊 ≈ 高斯，与 Skia
/// 同源同参），按 `paint_image` 绘制 —— `svg()` 的 mask/filter 在 resvg 管线中
/// 渲染不出来（精灵缺席），所以不用 SVG 路线。
///
/// 调用方保证元素自身不裁剪（`overflow_hidden` 会把投影切掉，与 Flutter 一致）。
pub fn shadowed(radius: f32, shadows: &[Shadow], content: impl IntoElement) -> Div {
    let margin = paint::shadow_margin(shadows);
    let layers: Vec<Shadow> = shadows.to_vec();
    let canvas_el = canvas(
        move |bounds: Bounds<Pixels>, _window: &mut gpui::Window, _cx: &mut gpui::App| {
            let width = (f32::from(bounds.size.width) - 2.0 * margin).max(1.0);
            let height = (f32::from(bounds.size.height) - 2.0 * margin).max(1.0);
            paint::cached_image(
                format!("shadow:{width:.0}x{height:.0}:r{radius}:{layers:?}"),
                || paint::shadow_image(width, height, radius, &layers, margin),
            )
        },
        move |bounds: Bounds<Pixels>, image, window: &mut gpui::Window, _cx: &mut gpui::App| {
            let image_size = image.size(0);
            let _ = window.paint_image(
                bounds,
                Bounds {
                    origin: point(px(0.0), px(0.0)),
                    size: size(px(image_size.width.0 as f32), px(image_size.height.0 as f32)),
                },
                px(0.0).into(),
                image,
                0,
                false,
            );
        },
    )
    .absolute()
    .top(px(-margin))
    .left(px(-margin))
    .right(px(-margin))
    .bottom(px(-margin));
    div().relative().child(canvas_el).child(content)
}

// ------------------------------------------------------------------ 卡片

/// `StellarisCard`：圆角 18、卡片色、轻阴影（shadowSoft / blur 20 / offset (0, 6)）。
pub fn card(content: impl IntoElement) -> Div {
    let surface = div()
        .rounded(px(RADIUS_CARD))
        .bg(theme::palette().card.hsla())
        .child(content);
    shadowed(RADIUS_CARD, &[card_shadow()], surface)
}

pub fn card_shadow() -> Shadow {
    Shadow { dx: 0.0, dy: 6.0, blur: 20.0, color: theme::palette().shadow_soft }
}

// ------------------------------------------------------------------ 玻璃胶囊

/// `GlassCapsule`：磨砂底 + 高光描边 + 柔和投影。
///
/// 三色标对角渐变逐像素求值；`BackdropFilter` 的模糊在
/// 均匀页底上不可见（侧栏下方只有页面底色），窄屏内容滚入胶囊下方时再补。
pub fn glass_capsule(width: f32, height: f32, content: impl IntoElement) -> Div {
    let palette = theme::palette();
    let is_dark = theme::is_dark();
    let radius = height / 2.0;
    // paint_image 的圆角裁剪不允许超过尺寸一半（超界会退化裁剪路径）。
    let image_radius = radius.min(width / 2.0).min(height / 2.0);
    let rim = Argb::rgb(255, 255, 255).with_alpha(if is_dark { 0.10 } else { 0.85 });
    let (w, h) = (width as u32, height as u32);
    let glass = canvas(
        move |_bounds: Bounds<Pixels>, _window: &mut gpui::Window, _cx: &mut gpui::App| {
            paint::cached_image(format!("glass:{w}x{h}:{}", theme::id() as u8), || {
                paint::gradient_image(w, h, (0.0, 0.0), (width, height), &glass_stops())
            })
        },
        move |bounds: Bounds<Pixels>, image, window: &mut gpui::Window, _cx: &mut gpui::App| {
            let size = image.size(0);
            let image_bounds = Bounds {
                origin: point(px(0.0), px(0.0)),
                size: Size { width: px(size.width.0 as f32), height: px(size.height.0 as f32) },
            };
            let _ = window.paint_image(bounds, image_bounds, px(image_radius).into(), image, 0, false);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    let body = div()
        .w(px(width))
        .h(px(height))
        .relative()
        .child(glass)
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .rounded(px(radius))
                .border_color(rim)
                .border_width(0.8),
        )
        .child(content);
    shadowed(
        radius,
        &[Shadow { dx: 0.0, dy: 10.0, blur: 24.0, color: palette.shadow_soft }],
        body,
    )
}

/// `GlassCapsule` 的三色标：[sheenTop, glassColor@0.58, sheenBottom]。
pub fn glass_stops() -> [GradientStop; 3] {
    let palette = theme::palette();
    let is_dark = theme::is_dark();
    let glass = paint::ColorF::from_argb(palette.card).with_alpha(if is_dark { 0.62 } else { 0.78 });
    let white = paint::ColorF { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    let black = paint::ColorF { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    let sheen_top = glass.lerp_premultiplied(white, if is_dark { 0.08 } else { 0.26 });
    let sheen_bottom = glass.lerp_premultiplied(black, if is_dark { 0.10 } else { 0.02 });
    [
        paint::stop(0.0, sheen_top),
        paint::stop(0.58, glass),
        paint::stop(1.0, sheen_bottom),
    ]
}

// ------------------------------------------------------------------ 带边框的层

/// 设置边框宽度的辅助（GPUI 只内置 1 / 2px 档位）。
///
/// `StyleRefinement.border_widths` 是逐边的 `EdgesRefinement`，每边 `Option<AbsoluteLength>`
/// （与 `border_1()` 等宏的生成代码一致），因此这里逐边赋值。
pub trait BorderWidth: Styled {
    fn border_width(self, width: f32) -> Self;
}

impl<E: Styled> BorderWidth for E {
    fn border_width(mut self, width: f32) -> Self {
        let edge: gpui::AbsoluteLength = px(width).into();
        let edges = &mut self.style().border_widths;
        edges.top = Some(edge);
        edges.right = Some(edge);
        edges.bottom = Some(edge);
        edges.left = Some(edge);
        self
    }
}

// ------------------------------------------------------------------ 占位

/// 未移植页面的占位：保持壳的几何不变，只显示页面名。
pub fn placeholder_page(title: &str) -> AnyElement {
    let palette = theme::palette();
    let spec = palette::text::TITLE_MEDIUM;
    div()
        .size_full()
        .pt(px(PAGE_PADDING_V))
        .pl(px(PAGE_PADDING_H))
        .child(label(title.to_owned(), spec, palette.text_primary.hsla()))
        .into_any_element()
}
