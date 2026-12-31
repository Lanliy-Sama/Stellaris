//! 二级页骨架：Material 3 `AppBar`（上游 `Scaffold(appBar: AppBar(...))`）+ 标准图标按钮。
//!
//! 几何按 Flutter `app_bar.dart` / `icon_button.dart` 的 M3 默认值 + 上游
//! `appBarTheme` 覆写（`app_theme.dart`）逐项还原：
//! - 工具栏高度 `kToolbarHeight = 56`，背景 `page`，elevation 0；
//! - 标题居中（`centerTitle: true`），`17 / w500 / letterSpacing 0.2 / textPrimary`；
//! - leading 槽宽 56，内含 `BackButton`（M3 `Icons.arrow_back` 24）；
//! - `IconButton` M3 标准态：视觉 `40×40` 圆（padding 8 + 图标 24），布局 `48×48`
//!   （`MaterialTapTargetSize.padded`），hover 叠 `hoverColor = accent@4%`。

use crate::icons::icon;
use crate::theme::{alpha, dims, interaction, Palette};
use crate::util::W500;
use crate::widgets::headers::icon_glyph;
use gpui::{
    div, px, AnyElement, Div, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString,
    Stateful, StatefulInteractiveElement, Styled,
};

/// `kToolbarHeight`。
pub const TOOLBAR_HEIGHT: f32 = 56.0;

/// `kLeadingWidth`。
pub const LEADING_WIDTH: f32 = 56.0;

/// M3 `IconButton` 视觉直径 / 布局尺寸。
pub const ICON_BUTTON_VISUAL: f32 = 40.0;
pub const ICON_BUTTON_LAYOUT: f32 = 48.0;

/// M3 标准图标按钮：`48×48` 布局盒，内部 `40×40` 圆，图标 24；`color` 为前景色
/// （默认 `onSurfaceVariant`；上游 `listTileTheme.iconColor` 覆写为 accent）。
pub fn icon_button(
    palette: &Palette,
    id: impl std::fmt::Display,
    codepoint: u32,
    color: Option<gpui::Hsla>,
    enabled: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let hover_bg = alpha(palette.accent, interaction::HOVER_OPACITY);
    let foreground = color.unwrap_or(palette.text_secondary);
    let visual = div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(ICON_BUTTON_VISUAL))
        .h(px(ICON_BUTTON_VISUAL))
        .rounded(px(ICON_BUTTON_VISUAL / 2.0))
        .child(icon_glyph(codepoint, 24.0, foreground));
    let mut el = div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(ICON_BUTTON_LAYOUT))
        .h(px(ICON_BUTTON_LAYOUT))
        .id(ElementId::Name(format!("icon-btn-{id}").into()))
        .cursor_pointer()
        .hover(move |s| {
            s.bg(hover_bg).rounded(px(ICON_BUTTON_VISUAL / 2.0));
        })
        .child(visual);
    if enabled {
        el = el.on_click(on_click);
    } else {
        el = el.opacity(interaction::DISABLED_OPACITY);
    }
    el
}

/// `AppBar`：高 56，leading 56 宽居中放返回钮，标题按整行居中，右侧 actions。
pub fn app_bar(
    palette: &Palette,
    title: &str,
    actions: Vec<AnyElement>,
    on_back: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Div {
    let back = icon_button(palette, "app-bar-back", icon::I_ARROW_BACK, None, true, on_back);
    let mut actions_row = div().flex().flex_row().items_center();
    for a in actions {
        actions_row = actions_row.child(a);
    }
    div()
        .relative()
        .w_full()
        .h(px(TOOLBAR_HEIGHT))
        .bg(palette.background)
        .child(
            div()
                .absolute()
                .left(px(0.0))
                .top(px(0.0))
                .h(px(TOOLBAR_HEIGHT))
                .w(px(LEADING_WIDTH))
                .flex()
                .items_center()
                .justify_center()
                .child(back),
        )
        .child(
            div()
                .absolute()
                .left(px(0.0))
                .right(px(0.0))
                .top(px(0.0))
                .h(px(TOOLBAR_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(17.0))
                        .font_weight(W500)
                        .text_color(palette.text_primary)
                        .child(SharedString::from(title.to_string())),
                ),
        )
        .child(
            div()
                .absolute()
                .right(px(0.0))
                .top(px(0.0))
                .h(px(TOOLBAR_HEIGHT))
                .flex()
                .items_center()
                .child(actions_row),
        )
}

/// 二级页根：AppBar + 可滚动 body，整页底色 `page`。
pub fn sub_page(palette: &Palette, bar: Div, body: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .items_stretch()
        .size_full()
        .bg(palette.background)
        .child(bar)
        .child(body)
}

/// Material 3 `ListTile` 常量（上游 `list_tile.dart` `_LisTileDefaultsM3`）。
pub mod list_tile {
    /// `contentPadding.start = 16`。
    pub const PADDING_START: f32 = 16.0;
    /// `contentPadding.end = 24`。
    pub const PADDING_END: f32 = 24.0;
    /// `horizontalTitleGap = 16`。
    pub const TITLE_GAP: f32 = 16.0;
    /// `minLeadingWidth = 24`。
    pub const MIN_LEADING_WIDTH: f32 = 24.0;
    /// 单行默认高度 56。
    pub const HEIGHT_ONE_LINE: f32 = 56.0;
    /// 两行默认高度 72。
    pub const HEIGHT_TWO_LINE: f32 = 72.0;
    /// 三行默认高度 88。
    pub const HEIGHT_THREE_LINE: f32 = 88.0;
    /// `adjustedTrailingWidth = max(trailingWidth + 16, 32)`。
    pub const TRAILING_MIN_ADJUSTED: f32 = 32.0;
}

/// Material 3 `ListTile`（两行：title + subtitle），按上游 `listTileTheme` 覆写：
/// leading/trailing 图标 `accent`，title `bodyLarge`(15) / subtitle `bodyMedium`(14)
/// 均为 `textPrimary`；高度 72；leading 宽 24 + 16 间距；trailing 右对齐并前置 16 间距。
pub fn two_line_tile(
    palette: &Palette,
    leading: Option<gpui::Hsla>,
    leading_codepoint: Option<u32>,
    title: &str,
    subtitle: &str,
    trailing: Vec<AnyElement>,
) -> Div {
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .h(px(list_tile::HEIGHT_TWO_LINE))
        .pl(px(list_tile::PADDING_START))
        .pr(px(list_tile::PADDING_END));
    match (leading_codepoint, leading) {
        (Some(code), color) => {
            row = row.child(
                div()
                    .w(px(list_tile::MIN_LEADING_WIDTH))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon_glyph(code, 24.0, color.unwrap_or(palette.accent))),
            );
            row = row.child(div().w(px(list_tile::TITLE_GAP)));
        }
        (None, _) => {}
    }
    row = row.child(
        div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .items_start()
            .justify_center()
            .child(
                div()
                    .w_full()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(15.0))
                    .font_weight(crate::util::W400)
                    .line_height(px(15.0 * 1.5))
                    .text_color(palette.text_primary)
                    .child(SharedString::from(title.to_string())),
            )
            .child(
                div()
                    .w_full()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(14.0))
                    .font_weight(crate::util::W400)
                    .line_height(px(14.0 * 1.45))
                    .text_color(palette.text_primary)
                    .child(SharedString::from(subtitle.to_string())),
            ),
    );
    if !trailing.is_empty() {
        row = row.child(div().w(px(list_tile::TITLE_GAP)));
        let mut tail = div().flex().flex_row().items_center();
        for t in trailing {
            tail = tail.child(t);
        }
        row = row.child(tail);
    }
    row
}

/// 占位。
#[allow(dead_code)]
pub fn _marker() -> gpui::FontWeight {
    W500
}
