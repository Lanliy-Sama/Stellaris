//! 基础组件：文本、卡片、图标按钮、开关、输入框——度量逐值取自旧版 CSS。
#![allow(dead_code)]

use crate::fonts::MiSans;
use crate::icons;
use crate::theme::{self, over, scheme, with_alpha};
use gpui::{Div, Hsla, ParentElement, SharedString, Styled, div, px, svg};

/// 单行/多行文本：字号、行高、颜色、是否强调档（CSS ≥600）。
pub fn text(content: impl Into<SharedString>, size: f32, line: f32, color: Hsla, strong: bool) -> Div {
    let el = div().text_size(px(size)).line_height(px(line)).text_color(color);
    (if strong { el.mi_strong() } else { el.mi_body() }).child(content.into())
}

/// 固定宽度的水平间隙。
pub fn h_gap(width: f32) -> Div {
    div().h(px(0.0)).w(px(width)).flex_shrink_0()
}

/// 固定高度的垂直间隙。
pub fn v_gap(height: f32) -> Div {
    div().w(px(0.0)).h(px(height)).flex_shrink_0()
}

/// 灵活间隙（`flex: 1 1 0`）。
pub fn spacer() -> Div {
    div().flex_1()
}

/// 一层 CSS box-shadow：offset(dx,dy) / blur / spread / alpha（颜色固定为黑）。
/// 与 CSS 语义一致：形状按 spread 外扩、按 (dx,dy) 平移、再做 σ = blur/2 的高斯模糊。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowLayer {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub spread: f32,
    pub alpha: f32,
}

const SHADOW_1: ShadowLayer =
    ShadowLayer { dx: 0.0, dy: 1.0, blur: 2.0, spread: 0.0, alpha: 0.30 };
const SHADOW_2: ShadowLayer =
    ShadowLayer { dx: 0.0, dy: 1.0, blur: 3.0, spread: 1.0, alpha: 0.15 };

/// HomeBox 卡片投影：`0 1px 2px rgba(0,0,0,.3), 0 1px 3px 1px rgba(0,0,0,.15)`。
pub const HOME_BOX_SHADOWS: [ShadowLayer; 2] = [SHADOW_1, SHADOW_2];
/// 卡片投影画布向外留白（扩展 1 + 偏移 1 + 3σ=4.5，取 8）。
pub const HOME_BOX_SHADOW_MARGIN: f32 = 8.0;

/// FAB 投影：`0 1px 3px rgba(0,0,0,.3), 0 4px 8px 3px rgba(0,0,0,.15)`。
pub const FAB_SHADOWS: [ShadowLayer; 2] = [
    ShadowLayer { dx: 0.0, dy: 1.0, blur: 3.0, spread: 0.0, alpha: 0.30 },
    ShadowLayer { dx: 0.0, dy: 4.0, blur: 8.0, spread: 3.0, alpha: 0.15 },
];
/// FAB 投影画布向外留白（偏移 4 + 扩展 3 + 3σ=12，取 20）。
pub const FAB_SHADOW_MARGIN: f32 = 20.0;

/// 生成元素尺寸 (w,h)、圆角 radius 的 CSS box-shadow 图层：
/// 画布比元素每边大 `margin`；用 SVG feGaussianBlur 复刻 CSS 高斯衰减，
/// 并用 mask 挖掉元素自身区域，因此可放在元素之前或之后绘制。
/// （GPUI 原生阴影是平滑阶跃衰减，边缘处过重且外扩过远，与 CSS 形状不同。）
pub fn box_shadow_svg(
    w: f32,
    h: f32,
    radius: f32,
    layers: &[ShadowLayer],
    margin: f32,
) -> gpui::Svg {
    let full_w = w + 2.0 * margin;
    let full_h = h + 2.0 * margin;
    let mut defs = String::new();
    let mut rects = String::new();
    for (index, layer) in layers.iter().enumerate() {
        let filter = if layer.blur > 0.0 {
            defs.push_str(&format!(
                "<filter id=\"f{index}\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\" \
                 color-interpolation-filters=\"sRGB\"><feGaussianBlur stdDeviation=\"{:.3}\"/></filter>",
                layer.blur / 2.0
            ));
            format!(" filter=\"url(#f{index})\"")
        } else {
            String::new()
        };
        let x = margin + layer.dx - layer.spread;
        let y = margin + layer.dy - layer.spread;
        rects.push_str(&format!(
            "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" \
             fill=\"#000\" fill-opacity=\"{:.3}\"{filter}/>",
            w + 2.0 * layer.spread,
            h + 2.0 * layer.spread,
            radius + layer.spread,
            layer.alpha,
        ));
    }
    let doc = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{full_w:.2}\" height=\"{full_h:.2}\" \
         viewBox=\"0 0 {full_w:.2} {full_h:.2}\"><defs>{defs}\
         <mask id=\"cut\"><rect width=\"{full_w:.2}\" height=\"{full_h:.2}\" fill=\"#fff\"/>\
         <rect x=\"{margin:.2}\" y=\"{margin:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" rx=\"{radius:.2}\" fill=\"#000\"/>\
         </mask></defs><g mask=\"url(#cut)\">{rects}</g></svg>"
    );
    svg()
        .data(doc.as_bytes())
        .w(px(full_w))
        .h(px(full_h))
        .flex_shrink_0()
}

/// 绝对定位到元素左上角外侧的投影图层（作为元素的第一个子节点）。
pub fn box_shadow_overlay(
    w: f32,
    h: f32,
    radius: f32,
    layers: &[ShadowLayer],
    margin: f32,
) -> Div {
    div()
        .absolute()
        .left(px(-margin))
        .top(px(-margin))
        .flex_shrink_0()
        .child(box_shadow_svg(w, h, radius, layers, margin))
}

/// HomeBox：卡片 r8、透明 1px 边框、内边距 12、底色 surfaceContainerLow。
/// 投影由 [`box_shadow_svg`] 单独绘制（瀑布流在测得卡片尺寸后生成）。
pub fn home_box() -> Div {
    let s = scheme();
    div()
        .w_full()
        .rounded(px(8.0))
        .border_1()
        .border_color(gpui::transparent_black())
        .bg(theme::color(s.surface_container_low))
        .p(px(12.0))
}

/// 卡片标题行：`Icon(primary, 22) + 8 + 标题(18, w400)`。
pub fn card_title(icon_path: &str, title: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(22.0))
        .child(icons::icon(icon_path, 22.0, theme::current().primary()))
        .child(text(title, 18.0, 20.0, theme::current().on_surface(), false))
}

/// IconButton：40×40 圆形，图标居中。
pub fn icon_btn(icon_path: &str, size: f32, color: Hsla) -> Div {
    div()
        .size(px(40.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .flex_shrink_0()
        .child(icons::icon(icon_path, size, color))
}

/// M3 Switch：52×32 轨道 r16、2px 描边；thumb 关 16px@left8 / 开 24px@left24（相对轨道外沿）。
/// 禁用态与悬停色对照旧版 `.md-switch` 规则；thumb 上不绘制任何图标。
/// 轨道描边画在独立的 inset 子层，thumb 坐标相对无描边的外层，避免边框偏移歧义。
pub fn switch(on: bool, disabled: bool, hovered: bool) -> Div {
    let s = scheme();
    let t = theme::current();
    let (track_fill, track_border) = if disabled {
        if on {
            (with_alpha(s.on_surface, 0.12), gpui::transparent_black())
        } else {
            (with_alpha(s.surface_container_highest, 0.12), with_alpha(s.on_surface, 0.12))
        }
    } else if on {
        (t.primary(), t.primary())
    } else {
        (t.surface_container_highest(), t.outline())
    };
    let thumb_color = if disabled {
        if on {
            t.surface()
        } else {
            with_alpha(s.on_surface, 0.38)
        }
    } else if on {
        if hovered { t.primary_container() } else { t.on_primary() }
    } else if hovered {
        t.on_surface_variant()
    } else {
        t.outline()
    };
    let (thumb_size, thumb_left) = if on { (24.0, 24.0) } else { (16.0, 8.0) };
    let thumb_top = (32.0 - thumb_size) / 2.0;
    div()
        .w(px(52.0))
        .h(px(32.0))
        .relative()
        .flex_shrink_0()
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bottom_0()
                .rounded_full()
                .border_2()
                .border_color(track_border)
                .bg(track_fill),
        )
        .child(
            div()
                .absolute()
                .left(px(thumb_left))
                .top(px(thumb_top))
                .size(px(thumb_size))
                .rounded_full()
                .bg(thumb_color),
        )
}

/// Outlined 输入框外壳：50px 高、1px outline 描边、r4。
pub fn outlined_field(disabled: bool) -> Div {
    let s = scheme();
    div()
        .w_full()
        .h(px(50.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(if disabled {
            with_alpha(s.on_surface, 0.12)
        } else {
            theme::color(s.outline)
        })
        .bg(if disabled {
            with_alpha(s.on_surface, 0.04)
        } else {
            gpui::transparent_black()
        })
        .flex()
        .items_center()
}

/// 输入框前置图标区：水平 padding 12 + 24px 图标。
pub fn field_prefix(icon_path: &str, color: Hsla) -> Div {
    div()
        .h_full()
        .px(px(12.0))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(icons::icon(icon_path, 24.0, color))
}

/// 输入框后置图标区。
pub fn field_suffix(icon_path: &str, color: Hsla) -> Div {
    field_prefix(icon_path, color)
}

/// 浮动标签：12px/16px，压在外框上沿（行盒上沿 = 内容区上沿 + offset）。
pub fn floating_label(label: impl Into<SharedString>, color: Hsla, offset_top: f32) -> Div {
    div()
        .absolute()
        .top(px(offset_top))
        .left(px(0.0))
        .pl(px(4.0))
        .ml(px(-4.0))
        .flex_shrink_0()
        .child(text(label, 12.0, 16.0, color, false))
}

/// 开关行左侧图标盒：padding 8、r8、20px 图标。
pub fn icon_box(icon_path: &str, on: bool) -> Div {
    let t = theme::current();
    div()
        .size(px(36.0))
        .p(px(8.0))
        .rounded(px(8.0))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .bg(if on { t.primary_container() } else { t.surface_container_highest() })
        .child(icons::icon(
            icon_path,
            20.0,
            if on { t.on_primary_container() } else { t.on_surface_variant() },
        ))
}

/// `onSurface` 以 alpha 叠在卡片底色上（CSS rgba 合成）。
pub fn on_surface_alpha(alpha: f32, base: u32) -> Hsla {
    over(scheme().on_surface, alpha, base)
}

/// CircularProgressIndicator：`size`×`size`、描边 2、颜色 primary。
pub fn progress_ring(size: f32, color: Hsla) -> gpui::Svg {
    icons::ring(size, 2.0, color)
}
