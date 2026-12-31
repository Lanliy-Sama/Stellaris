//! 空状态与分页器（上游 `EmptyState` / `PageNavigator`）。
//!
//! 几何逐项对账：
//! - 空状态：外层 padding 32、图标默认 64（`textTertiary`）、间距 16 / 8 / 20，
//!   标题 `titleLarge`(22, w800)、副标题 `bodyMedium`(14, `textSecondary`)；
//! - 分页器：`padding (16, 8, 16, 12)`、按钮间距 12、页码 `labelLarge`(13)；
//!   按钮 `OutlinedButton` 最小高 44、圆角 `radiusMd`(16)、前景 `accent`。

use crate::theme::{dims, Palette};
use crate::util::{text, W400, W500, W700, W800};
use crate::widgets::headers::icon_glyph;
use gpui::{
    div, px, AnyElement, Div, ElementId, FontWeight, InteractiveElement, StatefulInteractiveElement, IntoElement, ParentElement, SharedString,
    Stateful, Styled,
};

/// 空状态操作按钮样式（上游 `EmptyActionStyle`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyActionStyle {
    Text,
    Tonal,
    Filled,
}

/// 空状态（上游 `EmptyState`）。
pub fn empty_state(
    palette: &Palette,
    icon: u32,
    icon_size: f32,
    title: &str,
    subtitle: Option<&str>,
    action: Option<(&str, Option<u32>, EmptyActionStyle, Box<dyn Fn(&mut gpui::Window, &mut gpui::App) + 'static>)>,
) -> Div {
    let mut col = div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .p(px(dims::SPACE32))
        .child(icon_glyph(icon, icon_size, palette.text_tertiary))
        .child(div().h(px(16.0)))
        .child(
            div()
                .flex()
                .justify_center()
                .text_center()
                .font_family(crate::util::ui_font_family())
                .text_size(px(22.0))
                .font_weight(W800)
                .text_color(palette.text_primary)
                .child(SharedString::from(title.to_string())),
        );
    if let Some(sub) = subtitle {
        col = col.child(div().h(px(8.0))).child(
            div()
                .flex()
                .justify_center()
                .text_center()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .text_color(palette.text_secondary)
                .child(SharedString::from(sub.to_string())),
        );
    }
    if let Some((label, icon_opt, style, on_action)) = action {
        col = col.child(div().h(px(20.0))).child(match style {
            EmptyActionStyle::Text => text_button(palette, label, on_action),
            EmptyActionStyle::Tonal => tonal_button(palette, label, on_action),
            EmptyActionStyle::Filled => {
                filled_icon_button(palette, icon_opt, label, on_action)
            }
        });
    }
    div().flex().flex_1().min_h(px(0.0)).items_center().justify_center().child(col)
}

/// 文本按钮（`TextButton`：前景 accent，最小高 44，文字 14 / w500）。
pub fn text_button(
    palette: &Palette,
    label: &str,
    on_click: Box<dyn Fn(&mut gpui::Window, &mut gpui::App) + 'static>,
) -> Stateful<Div> {
    let label = label.to_string();
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(44.0))
        .px(px(12.0))
        .rounded(px(dims::RADIUS_MD))
        .id(ElementId::Name(format!("text-btn-{label}").into()))
        .cursor_pointer()
        .on_click(move |_ev, window, cx| on_click(window, cx))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .font_weight(W500)
                .text_color(palette.accent)
                .child(SharedString::from(label)),
        )
}

///  tonal 按钮（`FilledButton.tonal`：`secondaryContainer` 底、`textPrimary` 前景）。
pub fn tonal_button(
    palette: &Palette,
    label: &str,
    on_click: Box<dyn Fn(&mut gpui::Window, &mut gpui::App) + 'static>,
) -> Stateful<Div> {
    let label = label.to_string();
    let bg = palette.secondary_container();
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(48.0))
        .px(px(20.0))
        .rounded(px(dims::RADIUS_MD))
        .bg(bg)
        .id(ElementId::Name(format!("tonal-btn-{label}").into()))
        .cursor_pointer()
        .on_click(move |_ev, window, cx| on_click(window, cx))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .font_weight(W500)
                .text_color(palette.text_primary)
                .child(SharedString::from(label)),
        )
}

/// filled 带图标按钮（`FilledButton.icon`：accent 底、onAccent 前景、最小高 48）。
pub fn filled_icon_button(
    palette: &Palette,
    icon_code: Option<u32>,
    label: &str,
    on_click: Box<dyn Fn(&mut gpui::Window, &mut gpui::App) + 'static>,
) -> Stateful<Div> {
    let label = label.to_string();
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .min_h(px(48.0))
        .px(px(20.0))
        .rounded(px(dims::RADIUS_MD))
        .bg(palette.accent)
        .id(ElementId::Name(format!("filled-btn-{label}").into()))
        .cursor_pointer()
        .on_click(move |_ev, window, cx| on_click(window, cx));
    if let Some(code) = icon_code {
        row = row
            .child(icon_glyph(code, 18.0, palette.on_accent))
            .child(div().w(px(8.0)));
    }
    row.child(
        div()
            .font_family(crate::util::ui_font_family())
            .text_size(px(14.0))
            .font_weight(W500)
            .text_color(palette.on_accent)
            .child(SharedString::from(label)),
    )
}

/// filled 按钮（`FilledButton`：accent 底、onAccent 前景、最小高 48）。
pub fn filled_button(
    palette: &Palette,
    label: &str,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(48.0))
        .px(px(24.0))
        .rounded(px(dims::RADIUS_MD))
        .bg(palette.accent)
        .id(ElementId::Name(format!("filled-{label}").into()))
        .cursor_pointer()
        .on_click(on_click)
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .font_weight(W500)
                .text_color(palette.on_accent)
                .child(SharedString::from(label.to_string())),
        )
}

/// outlined 按钮（`OutlinedButton`：描边 `outline`、前景 `accent`、最小高 44）。
pub fn outlined_button(
    palette: &Palette,
    label: &str,
    enabled: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let mut el = div()
        .id(ElementId::Name(format!("outlined-{label}").into()))
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(44.0))
        .px(px(20.0))
        .rounded(px(dims::RADIUS_MD))
        .border_1()
        .border_color(palette.divider)
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .font_weight(W500)
                .text_color(palette.accent)
                .child(SharedString::from(label.to_string())),
        );
    if enabled {
        el = el.cursor_pointer().on_click(on_click);
    } else {
        el = el.opacity(0.45);
    }
    el
}

/// 分页器（上游 `PageNavigator`）。
pub fn page_navigator(
    palette: &Palette,
    current_page: usize,
    total_pages: usize,
    on_page_changed: Box<dyn Fn(usize, &mut gpui::Window, &mut gpui::App) + 'static>,
) -> AnyElement {
    if total_pages <= 1 {
        return div().into_any_element();
    }
    let clamped = current_page.min(total_pages - 1);
    let on_page_changed = std::rc::Rc::new(on_page_changed);
    let prev_cb = on_page_changed.clone();
    let next_cb = on_page_changed;

    let prev = {
        let cb = prev_cb.clone();
        outlined_button(
            palette,
            "上一页",
            clamped > 0,
            move |_ev, window, cx| cb(clamped.saturating_sub(1), window, cx),
        )
    };
    let next = outlined_button(
        palette,
        "下一页",
        clamped + 1 < total_pages,
        move |_ev, window, cx| next_cb(clamped + 1, window, cx),
    );
    div()
        .flex()
        .flex_row()
        .justify_center()
        .items_center()
        .pt(px(dims::SPACE8))
        .pl(px(dims::SPACE16))
        .pr(px(dims::SPACE16))
        .pb(px(dims::SPACE12))
        .child(prev)
        .child(div().w(px(12.0)))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(13.0))
                .font_weight(W500)
                .text_color(palette.text_secondary)
                .child(SharedString::from(format!(
                    "{} / {}",
                    clamped + 1,
                    total_pages
                ))),
        )
        .child(div().w(px(12.0)))
        .child(next)
        .into_any_element()
}

/// 未使用占位。
#[allow(dead_code)]
pub fn _weights() -> (FontWeight, FontWeight, FontWeight) {
    (W400, W700, W800)
}

/// 文本占位。
#[allow(dead_code)]
pub fn _text_marker() -> crate::util::TextStyleSpec {
    text::BODY_MEDIUM
}
