//! 对话框底座（上游 `showDialog` + Material `Dialog` / `AlertDialog` 的几何等价）。
//!
//! 上游所有弹窗都走 Flutter 的 `showDialog`，其默认几何由 Material 3 提供：
//! - 遮罩：`astralDialogBarrierColor = 0x59000000`（主题里显式传入）；
//! - `Dialog.insetPadding` 默认 `EdgeInsets.symmetric(horizontal: 40, vertical: 24)`；
//! - `Dialog` 默认最小宽 280，圆角 `radiusLg = 20`，背景 `card`；
//! - `AlertDialog` 内容内边距 `(24, 标题) / 24 / 24`，动作区右对齐、按钮间 8。
//!
//! GPUI 没有内建对话框层，这里用「全屏遮罩 + 居中卡片」的绝对定位复现，
//! 遮罩点击关闭语义由 `dismissible` 控制（`barrierDismissible`）。

use crate::theme::{dims, Palette};
use gpui::{
    div, px, AnyElement, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, Stateful, StatefulInteractiveElement, Styled,
};
use std::rc::Rc;

/// Material `Dialog` 默认 `insetPadding.horizontal = 40`。
pub const DIALOG_INSET_H: f32 = 40.0;
/// Material `Dialog` 默认 `insetPadding.vertical = 24`。
pub const DIALOG_INSET_V: f32 = 24.0;
/// Material `Dialog` 默认最小宽度。
pub const DIALOG_MIN_WIDTH: f32 = 280.0;
/// `AlertDialog` 内容区内边距（四周 24；标题距内容额外 8）。
pub const ALERT_PADDING: f32 = 24.0;
/// `AlertDialog` 标题与内容之间的间距。
pub const ALERT_TITLE_GAP: f32 = 8.0;
/// `AlertDialog` 动作按钮之间的间距。
pub const ALERT_ACTION_GAP: f32 = 8.0;
/// 对话框默认阴影（`palette.shadowLift`，blur 48 / offset (0,24)）。
pub const DIALOG_SHADOW_BLUR: f32 = 48.0;
pub const DIALOG_SHADOW_OFFSET_Y: f32 = 24.0;

/// 弹窗关闭/确认回调（`action` 为确认动作名，取消/遮罩关闭时为 None）。
pub type DialogCallback = Rc<dyn Fn(Option<&str>, &mut gpui::Window, &mut gpui::App)>;

/// 全屏遮罩层：`0x59000000` 平铺，`dismissible` 时点击关闭。
pub fn barrier(
    palette: &Palette,
    id: &'static str,
    dismissible: bool,
    on_dismiss: Option<DialogCallback>,
) -> AnyElement {
    let overlay = crate::widgets::dialogs::dialog_barrier();
    let base = div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .bg(overlay);
    let _ = palette;
    match (dismissible, on_dismiss) {
        (true, Some(cb)) => base
            .id(ElementId::Name(format!("barrier-{id}").into()))
            .cursor_pointer()
            .on_click(move |_ev, window, cx| cb(None, window, cx))
            .into_any_element(),
        _ => base.into_any_element(),
    }
}

/// 居中容器：把 `content` 放在遮罩中央，并施加 `insetPadding`。
pub fn centered(content: Div, inset_h: f32, inset_v: f32) -> Div {
    div()
        .absolute()
        .top(px(inset_v))
        .left(px(inset_h))
        .right(px(inset_h))
        .bottom(px(inset_v))
        .flex()
        .items_center()
        .justify_center()
        .child(content)
}

/// 对话框表面：`card` 底 + `radiusLg` + `shadowLift(blur48, y24)`。
pub fn dialog_surface(palette: &Palette, max_width: Option<f32>) -> Div {
    let mut el = div()
        .flex()
        .flex_col()
        .items_stretch()
        .rounded(px(dims::RADIUS_LG))
        .bg(palette.card)
        .overflow_hidden()
        .shadow(vec![gpui::BoxShadow::new(
            px(0.0),
            px(DIALOG_SHADOW_OFFSET_Y),
            palette.shadow_lift,
        )
        .blur_radius(px(DIALOG_SHADOW_BLUR))]);
    if let Some(w) = max_width {
        el = el.max_w(px(w));
    }
    el
}

/// `AlertDialog` 标题：`titleLarge`(22, w600) + `textPrimary`。
pub fn alert_title(palette: &Palette, title: &str) -> Div {
    div()
        .font_family(crate::util::ui_font_family())
        .text_size(px(22.0))
        .font_weight(crate::util::W600)
        .text_color(palette.text_primary)
        .child(gpui::SharedString::from(title.to_string()))
}

/// `AlertDialog` 标题行内右侧的关闭图标按钮（上游 `IconButton(Icons.close)`）。
pub fn dialog_close_button(
    palette: &Palette,
    id: &'static str,
    on_click: DialogCallback,
) -> Stateful<Div> {
    let hover_bg = palette.accent_muted;
    div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(40.0))
        .h(px(40.0))
        .rounded(px(dims::RADIUS_PILL))
        .id(ElementId::Name(format!("dialog-close-{id}").into()))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(move |_ev, window, cx| on_click(None, window, cx))
        .child(crate::widgets::headers::icon_glyph(
            crate::icons::icon::I_CLOSE,
            22.0,
            palette.text_secondary,
        ))
}

/// `AlertDialog` 内容区容器：四周 24，标题下方额外 8。
pub fn alert_body(children: Vec<AnyElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .items_stretch()
        .px(px(ALERT_PADDING))
        .pb(px(ALERT_PADDING))
        .children(children)
}

/// `AlertDialog` 标题区：左标题 + 右侧可选控件，`padding (24, 24, 24, 8)`。
pub fn alert_title_row(title: Div, tail: Option<AnyElement>) -> Div {
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(ALERT_TITLE_GAP))
        .pt(px(ALERT_PADDING))
        .pl(px(ALERT_PADDING))
        .pr(px(if tail.is_some() { 12.0 } else { ALERT_PADDING }))
        .pb(px(ALERT_TITLE_GAP))
        .child(div().flex_1().min_w(px(0.0)).child(title));
    if let Some(t) = tail {
        row = row.child(t);
    }
    row
}

/// `AlertDialog` 动作区：右对齐一行，按钮间距 8，`padding (24, 8, 24, 24)`。
pub fn alert_actions(actions: Vec<AnyElement>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .gap(px(ALERT_ACTION_GAP))
        .pt(px(8.0))
        .pl(px(ALERT_PADDING))
        .pr(px(ALERT_PADDING))
        .pb(px(ALERT_PADDING))
        .children(actions)
}

/// 单个 `AlertDialog` 的完整骨架（遮罩 + 居中 + 表面 + 标题 + 内容 + 动作）。
///
/// 顺序即层叠顺序：遮罩在下，卡片在上。
pub fn alert_dialog(
    palette: &Palette,
    id: &'static str,
    dismissible: bool,
    on_dismiss: Option<DialogCallback>,
    title: Div,
    title_tail: Option<AnyElement>,
    body: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    max_width: Option<f32>,
) -> Div {
    let card = dialog_surface(palette, max_width)
        .child(alert_title_row(title, title_tail))
        .child(alert_body(body))
        .child(alert_actions(actions));
    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .child(barrier(palette, id, dismissible, on_dismiss))
        .child(centered(card, DIALOG_INSET_H, DIALOG_INSET_V))
}

/// 固定宽度内容容器（上游各弹窗里的 `SizedBox(width: 420)`）。
pub fn fixed_width(width: f32, child: impl IntoElement) -> Div {
    div().w(px(width)).child(child)
}

/// 输入框容器（上游 `Container(canvas@50% , radiusSm)` + 无边框 `TextField`）。
pub fn field_container(palette: &Palette, child: impl IntoElement) -> Div {
    div()
        .px(px(dims::SPACE16))
        .rounded(px(dims::RADIUS_SM))
        .bg(crate::theme::alpha(palette.canvas, 0.5))
        .child(child)
}

/// 触摸尺寸辅助：`gap` 行内空白。
pub fn v_gap(h: f32) -> Div {
    div().h(px(h))
}

/// 水平空白。
pub fn h_gap(w: f32) -> Div {
    div().w(px(w))
}

#[allow(dead_code)]
pub fn _unused(el: AnyElement) -> AnyElement {
    el
}
