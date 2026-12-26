//! 收藏页（宽屏）：页头 + 「置顶 / 全部收藏」两段 Steam 游戏墙式网格。
//!
//! 对应 Flutter `ui/pages/bookmarks_page.dart`（宽屏分支）、`ui/widgets/
//! bookmark_card.dart`（`BookmarkGridCard` / `BookmarkCover` / `_PinBadge`）、
//! `section_header.dart`（strong）、`page_navigator.dart`。
//!
//! 布局策略与服务器页一致：全部流内 + 显式像素尺寸。网格用 Flutter
//! `maxCrossAxisExtent` 的精确算法（列数取最小 n 使单元宽 ≤ 180），逐行
//! 显式排布；加入 / 分享 / 编辑等业务在后续里程碑接入。

use crate::dashboard::ClickHandler;
use crate::icons;
use crate::palette::{self, text, Argb};
use crate::shell::TAB_BODY_HEIGHT;
use crate::theme;
use crate::tokens::*;
use crate::widgets::{self, h_gap, label, label_ellipsis, v_gap};
use gpui::{
    AnyElement, Div, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString,
    Stateful, StatefulInteractiveElement, Styled, div, px, prelude::FluentBuilder,
};
use std::sync::Arc;

/// 假分页每页条数（`_pageSize`）。
pub const PAGE_SIZE: usize = 20;
/// `SliverGridDelegateWithMaxCrossAxisExtent(maxCrossAxisExtent: 180, …)`。
pub const GRID_MAX_CELL: f32 = 180.0;
/// 主轴 / 纵轴间距 12。
pub const GRID_SPACING: f32 = 12.0;
/// `childAspectRatio: 0.74`。
pub const GRID_RATIO: f32 = 0.74;
/// 页头高度：12 + bodySmall 行 16 + 8（宽屏页头无动作）。
pub const HEADER_HEIGHT: f32 = 36.0;
/// 网格主体高度：516 - 36。
pub const BODY_HEIGHT: f32 = TAB_BODY_HEIGHT - HEADER_HEIGHT;
/// 网格卡底部文字区：pt8 + 标题 20 + 间隔 2 + 副题 16 + pb12 = 58。
pub const CARD_TEXT_BLOCK: f32 = SPACE_8 + 20.0 + SPACE_2 + 16.0 + SPACE_12;
/// `SectionHeader(strong)` 高度：pt4 + 标题行 20（徽章 20 同高）。
pub const SECTION_HEADER_HEIGHT: f32 = SPACE_4 + 20.0;

#[derive(Clone, Debug)]
pub struct BookmarkRow {
    pub name: String,
    pub game: String,
    pub pinned: bool,
    /// 相对时间文案（`relativeTime`）。
    pub updated: String,
}

pub struct FavoritesView {
    pub rows: Vec<BookmarkRow>,
    pub on_join: ClickHandler,
    pub on_open_dashboard: ClickHandler,
}

/// Flutter `maxCrossAxisExtent` 网格算法：列数取最小 n 使单元宽 ≤ 180，
/// 返回 (列数, 单元宽, 单元高)。
pub fn grid_spec(content_w: f32) -> (usize, f32, f32) {
    let mut columns = 1usize;
    while columns < 32 {
        let width = (content_w - GRID_SPACING * (columns as f32 - 1.0)) / columns as f32;
        if width <= GRID_MAX_CELL {
            break;
        }
        columns += 1;
    }
    let cell_w = (content_w - GRID_SPACING * (columns as f32 - 1.0)) / columns as f32;
    (columns, cell_w, cell_w / GRID_RATIO)
}

/// 离线演示数据（`STELLARIS_SAMPLE_BOOKMARKS=1`），供无头截图断言使用。
pub fn sample_rows() -> Vec<BookmarkRow> {
    vec![
        BookmarkRow {
            name: "周末联机 · 房间一".to_owned(),
            game: "PalWorld".to_owned(),
            pinned: true,
            updated: "3 分钟前".to_owned(),
        },
        BookmarkRow {
            name: "好友房 · 深岩银河".to_owned(),
            game: "Deep Rock Galactic".to_owned(),
            pinned: false,
            updated: "2 小时前".to_owned(),
        },
        BookmarkRow {
            name: "公会常驻 · 泰拉瑞亚".to_owned(),
            game: "Terraria".to_owned(),
            pinned: false,
            updated: "昨天".to_owned(),
        },
    ]
}

pub fn favorites_page(view: FavoritesView) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(&view))
        .child(body(&view))
        .into_any_element()
}

/// `PageHeader`：左侧状态副标题（宽屏页头无动作）。
fn page_header(view: &FavoritesView) -> Div {
    let palette = theme::palette();
    div()
        .w_full()
        .h(px(HEADER_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .pl(px(PAGE_PADDING_H_WITH_SIDE_NAV))
        .pt(px(SPACE_12))
        .pr(px(PAGE_PADDING_H))
        .pb(px(SPACE_8))
        .child(
            div().flex_1().min_w_0().child(label_ellipsis(
                SharedString::from(header_subtitle(view)),
                text::BODY_SMALL,
                palette.text_secondary.hsla(),
            )),
        )
}

/// 页头副标题：`3 个房间`。
fn header_subtitle(view: &FavoritesView) -> String {
    format!("{} 个房间", view.rows.len())
}

/// 网格主体：置顶与全部收藏两段，每段「分区标题 + 12 + 网格」。
fn body(view: &FavoritesView) -> Div {
    let frame = div()
        .w_full()
        .h(px(BODY_HEIGHT))
        .overflow_hidden()
        .flex()
        .flex_col()
        .pl(px(PAGE_PADDING_H_WITH_SIDE_NAV))
        .pr(px(PAGE_PADDING_H));
    if view.rows.is_empty() {
        return frame.child(empty_state(view));
    }
    // 内容区宽 = 页签区 848 - 左 8 - 右 24。
    let content_w = WINDOW_WIDTH - SIDE_NAV_WIDTH - PAGE_PADDING_H_WITH_SIDE_NAV - PAGE_PADDING_H;
    let (columns, cell_w, cell_h) = grid_spec(content_w);
    let pinned: Vec<&BookmarkRow> = view.rows.iter().filter(|row| row.pinned).collect();
    let unpinned: Vec<&BookmarkRow> = view.rows.iter().filter(|row| !row.pinned).collect();
    let mut body = frame;
    if !pinned.is_empty() {
        body = body
            .child(div().w_full().pt(px(SPACE_12)).child(section_header("置顶", pinned.len())))
            .child(
                div()
                    .w_full()
                    .pt(px(SPACE_12))
                    .child(grid_section(&pinned, columns, cell_w, cell_h, &view.on_join)),
            );
    }
    if !unpinned.is_empty() {
        body = body
            .child(
                div()
                    .w_full()
                    .pt(px(SPACE_12))
                    .child(section_header("全部收藏", unpinned.len())),
            )
            .child(
                div()
                    .w_full()
                    .pt(px(SPACE_12))
                    .pb(px(SPACE_16))
                    .child(grid_section(&unpinned, columns, cell_w, cell_h, &view.on_join)),
            );
    }
    body
}

/// `SectionHeader(strong)`：标题 w800 + accentMuted 胶囊计数徽章。
fn section_header(title: &str, count: usize) -> Div {
    let palette = theme::palette();
    div()
        .w_full()
        .h(px(SECTION_HEADER_HEIGHT))
        .flex()
        .items_center()
        .pl(px(SPACE_2))
        .pr(px(SPACE_2))
        .pt(px(SPACE_4))
        .child(label(
            format!("{title}"),
            palette::TextStyleSpec::new(FONT_EMPHASIS, 800.0, 0.2, 20.0 / 14.0),
            palette.text_primary.hsla(),
        ))
        .child(h_gap(SPACE_8))
        .child(
            div()
                .rounded(px(RADIUS_PILL))
                .bg(palette.accent_muted.hsla())
                .px(px(SPACE_8))
                .py(px(SPACE_2))
                .child(label(
                    format!("{count}"),
                    palette::TextStyleSpec::new(FONT_CAPTION, 700.0, 0.2, 16.0 / 11.0),
                    palette.accent.hsla(),
                )),
        )
}

/// 网格：逐行显式排布（行间距 12，列间用间隔占位避免 margin 换行）。
fn grid_section(
    rows: &[&BookmarkRow],
    columns: usize,
    cell_w: f32,
    cell_h: f32,
    on_join: &ClickHandler,
) -> Div {
    let mut section = div().w_full().flex().flex_col();
    for chunk in rows.chunks(columns) {
        let mut row = div().w_full().flex();
        let last = chunk.len() - 1;
        for (index, bookmark) in chunk.iter().enumerate() {
            row = row.child(bookmark_card(bookmark, cell_w, cell_h, on_join));
            if index != last {
                row = row.child(h_gap(GRID_SPACING));
            }
        }
        section = section.child(row).child(v_gap(GRID_SPACING));
    }
    section
}

/// `BookmarkGridCard`：封面铺满上部 + 底部文字区，右上菜单圆钮、左上置顶徽章。
fn bookmark_card(bookmark: &BookmarkRow, cell_w: f32, cell_h: f32, on_join: &ClickHandler) -> Div {
    let cover_h = cell_h - CARD_TEXT_BLOCK;
    let menu_left = cell_w - SPACE_2 - 26.0;
    let card_id = SharedString::from(format!("bookmark-{}", bookmark.name));
    div().child(widgets::card(
        div()
            .id(card_id)
            .w(px(cell_w))
            .h(px(cell_h))
            .cursor_pointer()
            .on_click({
                let on_join = Arc::clone(on_join);
                move |event, window, cx| on_join(event, window, cx)
            })
            .flex()
            .flex_col()
            // 封面区（StackFit.expand 的 Stack）。
            .child(
                div()
                    .w_full()
                    .h(px(cover_h))
                    .relative()
                    .overflow_hidden()
                    .child(fallback_cover(bookmark))
                    // 右上「更多操作」：黑 45% 圆底 + 白色 more_vert 18（用显式 left 避开
                    // absolute right 偏移累计）。
                    .child(
                        div()
                            .absolute()
                            .top(px(SPACE_2))
                            .left(px(menu_left))
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(13.0))
                            .bg(Argb(0x7300_0000).hsla())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icons::icon(
                                icons::MORE_VERT,
                                18.0,
                                Argb::rgb(255, 255, 255).hsla(),
                            )),
                    )
                    // 左上置顶徽章：黑 55% 圆底 + 白色 pin 12。
                    .when(bookmark.pinned, |cover| {
                        cover.child(
                            div()
                                .absolute()
                                .top(px(6.0))
                                .left(px(6.0))
                                .w(px(20.0))
                                .h(px(20.0))
                                .rounded(px(10.0))
                                .bg(Argb(0x8C00_0000).hsla())
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icons::icon(
                                    icons::PUSH_PIN,
                                    12.0,
                                    Argb::rgb(255, 255, 255).hsla(),
                                )),
                        )
                    }),
            )
            // 底部文字区：fromLTRB(12, 8, 12, 12)。
            .child(
                div()
                    .w_full()
                    .pl(px(SPACE_12))
                    .pt(px(SPACE_8))
                    .pr(px(SPACE_12))
                    .pb(px(SPACE_12))
                    .child(label_ellipsis(
                        SharedString::from(bookmark.name.clone()),
                        palette::TextStyleSpec::new(FONT_EMPHASIS, 700.0, 0.1, 20.0 / 14.0),
                        theme::palette().text_primary.hsla(),
                    ))
                    .child(v_gap(SPACE_2))
                    .child(label_ellipsis(
                        SharedString::from(bookmark.game.clone()),
                        text::LABEL_SMALL,
                        theme::palette().text_secondary.hsla(),
                    )),
            ),
    ))
}

/// `_FallbackCover`：accentMuted 底 + 手柄图标 + 游戏名（无封面资产时的兜底）。
fn fallback_cover(bookmark: &BookmarkRow) -> Div {
    let palette = theme::palette();
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(palette.accent_muted.hsla())
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .p(px(SPACE_8))
        .child(icons::icon(icons::SPORTS_ESPORTS, 28.0, palette.accent.hsla()))
        .child(v_gap(6.0))
        .child(label(
            SharedString::from(bookmark.game.clone()),
            palette::TextStyleSpec::new(FONT_CAPTION, 700.0, 0.2, 16.0 / 11.0),
            palette.text_primary.hsla(),
        ))
}

/// `EmptyState`：图标 72 + 标题 + 副标题 + tonal「去联机页」按钮。
fn empty_state(view: &FavoritesView) -> Div {
    let palette = theme::palette();
    let scheme = theme::scheme();
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .p(px(SPACE_32))
        .child(icons::icon(
            icons::BOOKMARK_BORDER,
            72.0,
            palette.text_tertiary.hsla(),
        ))
        .child(v_gap(SPACE_16))
        .child(label(
            "还没有收藏的房间",
            text::TITLE_LARGE,
            palette.text_primary.hsla(),
        ))
        .child(v_gap(SPACE_8))
        .child(label(
            "加入或创建房间后，点击收藏即可保存",
            text::BODY_MEDIUM,
            palette.text_secondary.hsla(),
        ))
        .child(v_gap(SPACE_20))
        .child(
            div()
                .id("favorites-empty-action")
                .h(px(ICON_BUTTON_SIZE))
                .rounded(px(RADIUS_PILL))
                .bg(scheme.secondary_container.hsla())
                .px(px(SPACE_16))
                .flex()
                .items_center()
                .cursor_pointer()
                .on_click({
                    let on_open = Arc::clone(&view.on_open_dashboard);
                    move |event, window, cx| on_open(event, window, cx)
                })
                .child(label(
                    "去联机页",
                    palette::TextStyleSpec::new(FONT_EMPHASIS, 500.0, 0.1, 20.0 / 14.0),
                    palette.text_primary.hsla(),
                )),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_spec_matches_flutter_max_cross_axis_extent() {
        // 内容宽 816：4 列单元 195 > 180 超限，5 列单元 153.6 达标。
        let (columns, cell_w, cell_h) = grid_spec(816.0);
        assert_eq!(columns, 5);
        assert!((cell_w - 153.6).abs() < 1e-4);
        assert!((cell_h - 153.6 / 0.74).abs() < 1e-4);
        // 封面高 = 单元高 - 底部文字区 58。
        assert_eq!(CARD_TEXT_BLOCK, 58.0);
        assert!((cell_h - CARD_TEXT_BLOCK - 149.567).abs() < 1e-3);
    }

    #[test]
    fn favorites_page_geometry_matches_flutter() {
        assert_eq!(HEADER_HEIGHT, 36.0);
        assert_eq!(BODY_HEIGHT, 480.0);
        assert_eq!(SECTION_HEADER_HEIGHT, 24.0);
        assert_eq!(PAGE_SIZE, 20);
    }

    #[test]
    fn header_subtitle_counts_all_bookmarks() {
        let view = |rows: Vec<BookmarkRow>| FavoritesView {
            rows,
            on_join: Arc::new(|_, _, _| {}),
            on_open_dashboard: Arc::new(|_, _, _| {}),
        };
        assert_eq!(header_subtitle(&view(Vec::new())), "0 个房间");
        assert_eq!(header_subtitle(&view(sample_rows())), "3 个房间");
    }
}
