//! 操作按钮（上游 `CreateJoinPill` / `GlassIconButton`）。
//!
//! 几何与上游逐项对账：
//! - CreateJoinPill：外胶囊 `radiusPill`、白色卡片底、`shadowSoft blur20 (0,6)`、
//!   内边距 `(8, 8, 12, 8)`，两半之间 4 间距；「创建」半高 `minHeight 44`、
//!   accent 底、`padding (16, 12)`、图标 18 + 6 + 文字 14 w700 onAccent；
//!   「加入」半 `padding (12, 12)`、文字 14 w600 textSecondary、图标 16；
//! - GlassIconButton：`size×size` 玻璃圆钮 + `GlassCapsule(radius size)`。

use crate::icons::icon;
use crate::theme::{interaction, Palette};
use crate::util::{W600, W700};
use crate::widgets::glass::glass_capsule;
use crate::widgets::headers::icon_glyph;
use gpui::{
    div, px, AnyElement, Div, ElementId, FontWeight, InteractiveElement, StatefulInteractiveElement, IntoElement, ParentElement, SharedString,
    Stateful, Styled,
};

/// 玻璃圆形图标按钮（上游 `GlassIconButton`）。
pub fn glass_icon_button(
    palette: &Palette,
    size: f32,
    icon_code: u32,
    icon_size: f32,
    icon_color: gpui::Hsla,
    enabled: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let inner = div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(size))
        .h(px(size))
        .child(icon_glyph(icon_code, icon_size, icon_color));
    let capsule = div()
        .relative()
        .w(px(size))
        .h(px(size))
        .child(glass_capsule(palette, size, |b| b.child(inner)));
    let mut el = capsule
        .id(ElementId::Name(format!("glass-icon-{icon_code}").into()))
        .cursor_pointer()
        .hover(move |s| s.opacity(0.96));
    if enabled {
        el = el.on_click(on_click);
    } else {
        el = el.opacity(interaction::DISABLED_OPACITY);
    }
    el
}

/// 「创建 / 加入」一体胶囊（上游 `CreateJoinPill`）。
///
/// `busy` 为真时两半都不可点，「创建」半图标换成旋转进度圈（由调用方通过
/// `spinner` 传入或按 `busy` 走占位）。
pub struct CreateJoinPill {
    pub busy: bool,
    pub on_create: Box<dyn Fn(&mut gpui::Window, &mut gpui::App) + 'static>,
    pub on_join: Box<dyn Fn(&mut gpui::Window, &mut gpui::App) + 'static>,
}

impl CreateJoinPill {
    pub fn render(self, palette: &Palette) -> Div {
        let can_create = !self.busy;
        let can_join = !self.busy;

        // 「创建」半：accent 底 + 图标 + "创建"
        let mut create_row = div()
            .flex()
            .flex_row()
            .items_center()
            .px(px(16.0))
            .py(px(12.0))
            .min_h(px(44.0))
            .rounded(px(999.0))
            .bg(palette.accent)
            .child(
                div()
                    .w(px(18.0))
                    .h(px(18.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(if self.busy {
                        // 忙碌时用 create 图标占位（旋转动画由 Shell 上的动画帧驱动，
                        // 见 `create_pill_spin_glyph`）。
                        icon_glyph(icon::I_REFRESH_ROUNDED, 18.0, palette.on_accent)
                    } else {
                        icon_glyph(icon::I_ADD_CIRCLE_OUTLINE, 18.0, palette.on_accent)
                    }),
            )
            .child(div().w(px(6.0)))
            .child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(14.0))
                    .font_weight(W700)
                    .text_color(palette.on_accent)
                    .child(SharedString::from("创建")),
            );
        let create_row: AnyElement = if can_create {
            let cb = std::rc::Rc::new(self.on_create);
            create_row
                .id("create-half")
                .cursor_pointer()
                .on_click(move |_ev, window, cx| cb(window, cx))
                .into_any_element()
        } else {
            create_row.opacity(0.9).into_any_element()
        };

        // 「加入」半：透明底 + 悬停 accentMuted；文字 textSecondary
        let mut join_row = div()
            .flex()
            .flex_row()
            .items_center()
            .px(px(12.0))
            .py(px(12.0))
            .min_h(px(44.0))
            .rounded(px(999.0))
            .child(icon_glyph(
                icon::I_PERSON_ADD_ALT_1_OUTLINED,
                16.0,
                palette.text_secondary,
            ))
            .child(div().w(px(6.0)))
            .child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(14.0))
                    .font_weight(W600)
                    .text_color(palette.text_secondary)
                    .child(SharedString::from("加入")),
            );
        let join_row: AnyElement = if can_join {
            let hover_bg = palette.accent_muted;
            let cb = std::rc::Rc::new(self.on_join);
            join_row
                .id("join-half")
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(move |_ev, window, cx| cb(window, cx))
                .into_any_element()
        } else {
            join_row.opacity(interaction::DISABLED_OPACITY).into_any_element()
        };

        let body = div()
            .flex()
            .flex_row()
            .items_center()
            .pl(px(8.0))
            .pr(px(12.0))
            .py(px(8.0))
            .rounded(px(999.0))
            .bg(palette.card)
            .shadow(crate::widgets::glass::pill_shadow(palette))
            .child(create_row)
            .child(div().w(px(4.0)))
            .child(join_row);
        body
    }
}

/// 细滚动条/进度圈等无状态视觉占位。
#[allow(dead_code)]
pub fn _weights() -> FontWeight {
    W600
}

/// 图标码点转发。
#[allow(dead_code)]
pub fn _icon_marker() -> u32 {
    icon::I_ADD_ROUNDED
}

/// 把一个已渲染的按钮包进可选 `<div>` 占位。
#[allow(dead_code)]
pub fn _any(el: impl IntoElement) -> AnyElement {
    el.into_any_element()
}
