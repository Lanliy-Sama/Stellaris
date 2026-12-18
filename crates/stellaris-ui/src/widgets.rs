//! 基础组件：文本、卡片、图标按钮、开关、输入框——度量逐值取自旧版 CSS。
#![allow(dead_code)]

use crate::fonts::MiSans;
use crate::icons;
use crate::theme::{self, over, scheme, with_alpha};
use gpui::{BoxShadow, Div, Hsla, ParentElement, SharedString, Styled, div, px};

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

/// HomeBox：卡片 r8、透明 1px 边框、双层投影、内边距 12、底色 surfaceContainerLow。
pub fn home_box() -> Div {
    let s = scheme();
    div()
        .w_full()
        .rounded(px(8.0))
        .border_1()
        .border_color(gpui::transparent_black())
        .bg(theme::color(s.surface_container_low))
        .shadow(vec![
            BoxShadow::new(px(0.0), px(1.0), gpui::hsla(0.0, 0.0, 0.0, 0.30)).blur_radius(px(2.0)),
            BoxShadow::new(px(0.0), px(1.0), gpui::hsla(0.0, 0.0, 0.0, 0.15))
                .blur_radius(px(3.0))
                .spread_radius(px(1.0)),
        ])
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
