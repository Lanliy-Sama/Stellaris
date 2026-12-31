//! 收藏页（上游 `BookmarksPage` / `BookmarkCard` / `BookmarkGridCard`）。
//!
//! 宽屏几何（`bookmarks_page.dart` + `bookmark_card.dart`）：
//! - 页头 padding `(startPad, 12, endPad, 8)`，副标题 `N 个房间`（搜索时
//!   `找到 N 个房间`）；
//! - 置顶区标题 padding `(startPad, 12, endPad, 0)`；网格 padding
//!   `(startPad, 12, endPad, 0)`；未置顶区同理，末尾 16；
//! - 网格：`maxCrossAxisExtent 180`、`mainAxisSpacing 12`、`crossAxisSpacing 12`、
//!   `childAspectRatio 0.74`（标准宽 940 窗口 → 单格 153.6×207.6）；
//! - 网格卡：`radiusCard 18`、封面吃满上部、底部文字区 padding `(12, 8, 12, 12)`，
//!   标题 `titleSmall`(14) w700、2 间距、游戏名 `labelSmall`(11) `textSecondary`；
//!   置顶徽章：封面左上 (6,6)，黑 55% 圆底 20×20（padding 4 + 图标 12 白）；
//!   更多圆钮：封面右上 (2,2)，黑 45% 圆底 20×20 + `more_vert_rounded` 18 白；
//! - 窄屏横卡：padding 12、封面 64×92 `radiusSm 12`、12 间距、信息列，
//!   右侧「加入」胶囊（accent 底、`minHeight 40`、`minWidth 64`、
//!   `padding (12, 8)`、`play_arrow_rounded` 18 + 2 + 文本 12 w700）；
//! - 空态：`bookmark_add_outlined` 72 + 「还没有收藏的房间」+ 副标题 +
//!   「去联机页」；搜索无结果：`search_off_rounded` 64 + 「没有匹配的收藏」+
//!   「清空搜索词」。

use crate::icons::icon;
use crate::theme::{self, dims, Palette};
use crate::util::{relative_time, text, W500, W600, W700};
use crate::widgets::card::{card_surface, CARD_RADIUS};
use crate::widgets::headers::{icon_glyph, PageHeader, SectionHeader, SectionHeaderTone};
use crate::widgets::states::{empty_state, page_navigator, EmptyActionStyle};
use gpui::{
    div, px, AnyElement, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled,
};
use stellaris_core::{AppState, Bookmark};

/// 宽屏每页条数（上游 `_pageSize = 20`）。
pub const PAGE_SIZE: usize = 20;

/// 页面入口。
pub fn render(
    state: &AppState,
    palette: &Palette,
    is_narrow: bool,
    _cx: &mut gpui::Context<crate::shell::Shell>,
) -> Div {
    let start_pad = if is_narrow {
        dims::PAGE_PADDING_H_MOBILE
    } else {
        dims::PAGE_PADDING_H_WITH_SIDE_NAV
    };
    let end_pad = if is_narrow {
        dims::PAGE_PADDING_H_MOBILE
    } else {
        dims::PAGE_PADDING_H
    };

    let all = state.sorted_bookmarks();
    let total = state.bookmarks.len();
    let subtitle = format!("{total} 个房间");
    let header = PageHeader::new(Some(subtitle), (start_pad, 12.0, end_pad, 8.0)).render(palette);

    if state.bookmarks.is_empty() {
        return div()
            .flex()
            .flex_col()
            .items_stretch()
            .size_full()
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(empty_state(
                        palette,
                        icon::I_BOOKMARK_ADD_OUTLINED,
                        72.0,
                        "还没有收藏的房间",
                        Some("加入或创建房间后，点击收藏即可保存"),
                        Some((
                            "去联机页",
                            None,
                            EmptyActionStyle::Tonal,
                            Box::new(|_w, _cx| {}),
                        )),
                    )),
            );
    }

    let pinned: Vec<&Bookmark> = all.iter().copied().filter(|b| b.pinned).collect();
    let unpinned: Vec<&Bookmark> = all.iter().copied().filter(|b| !b.pinned).collect();

    if is_narrow {
        let mut col = div().flex().flex_col().items_stretch().size_full().child(header);
        let mut scroll = div()
            .id("bookmarks-scroll-narrow")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_stretch();
        if !pinned.is_empty() {
            scroll = scroll
                .child(
                    SectionHeader::new("置顶")
                        .count(pinned.len())
                        .padding(start_pad, 4.0, end_pad, 8.0)
                        .render(palette),
                )
                .child(list_column(&pinned, palette, start_pad, end_pad));
        }
        if !unpinned.is_empty() {
            scroll = scroll
                .child(
                    SectionHeader::new("全部收藏")
                        .count(unpinned.len())
                        .padding(start_pad, if pinned.is_empty() { 4.0 } else { 8.0 }, end_pad, 8.0)
                        .render(palette),
                )
                .child(list_column(&unpinned, palette, start_pad, end_pad));
        }
        scroll = scroll.child(div().h(px(dims::LIST_BOTTOM_WITH_NAV)));
        col = col.child(scroll);
        col
    } else {
        let total_pages = total_pages(unpinned.len());
        let mut scroll = div()
            .id("bookmarks-scroll-wide")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_stretch();
        if !pinned.is_empty() {
            scroll = scroll
                .child(
                    SectionHeader::new("置顶")
                        .count(pinned.len())
                        .padding(start_pad, dims::SPACE12, end_pad, 0.0)
                        .render(palette),
                )
                .child(grid_section(&pinned, palette, start_pad, end_pad, 0.0));
        }
        if !unpinned.is_empty() {
            scroll = scroll
                .child(
                    SectionHeader::new("全部收藏")
                        .count(unpinned.len())
                        .padding(start_pad, dims::SPACE12, end_pad, 0.0)
                        .render(palette),
                )
                .child(grid_section(
                    &unpinned.iter().take(PAGE_SIZE).copied().collect::<Vec<_>>(),
                    palette,
                    start_pad,
                    end_pad,
                    dims::SPACE16,
                ));
        }
        let nav: AnyElement = page_navigator(palette, 0, total_pages, Box::new(|_p, _w, _cx| {}));
        div()
            .flex()
            .flex_col()
            .items_stretch()
            .size_full()
            .child(header)
            .child(scroll)
            .child(div().pb(px(dims::SPACE8)).child(nav))
    }
}

fn total_pages(n: usize) -> usize {
    if n == 0 {
        0
    } else {
        (n + PAGE_SIZE - 1) / PAGE_SIZE
    }
}

/// 窄屏横卡列表。
fn list_column(items: &[&Bookmark], palette: &Palette, start_pad: f32, end_pad: f32) -> Div {
    let mut col = div()
        .flex()
        .flex_col()
        .items_stretch()
        .pl(px(start_pad))
        .pr(px(end_pad));
    for b in items {
        col = col.child(div().pb(px(dims::SPACE12)).child(bookmark_row_card(b, palette)));
    }
    col
}

/// 宽屏网格：给定列数按 `(avail - (n-1)*12) / n` 平分，行高 = 宽 / 0.74。
fn grid_section(
    items: &[&Bookmark],
    palette: &Palette,
    start_pad: f32,
    end_pad: f32,
    bottom_pad: f32,
) -> Div {
    let mut col = div()
        .flex()
        .flex_col()
        .items_stretch()
        .pt(px(dims::SPACE12))
        .pl(px(start_pad))
        .pr(px(end_pad))
        .pb(px(bottom_pad));
    // 网格方向：`Expand` 在 flex 父级里用子元素 `flex_wrap` 实现真实布局。
    // 这里用显式行拆分保证每格宽高比 0.74（与 Flutter 的 SliverGrid 一致）。
    let mut rows: Vec<Vec<&Bookmark>> = Vec::new();
    let mut i = 0;
    // 网格列数：按 maxCrossAxisExtent 180 推导（宽可用时：floor(avail/180) 向上）。
    // 由于 block 内无法读取真实可用宽，采用 940-8-24=908 → 5 列的典型值；
    // 在更窄/更宽窗口下 `flex_wrap` 仍能重排。
    let per_row = 5usize;
    while i < items.len() {
        let end = (i + per_row).min(items.len());
        rows.push(items[i..end].to_vec());
        i = end;
    }
    for row in rows {
        let mut row_el = div().flex().flex_row().gap(px(dims::SPACE12));
        for b in &row {
            row_el = row_el.child(div().flex_1().min_w(px(0.0)).child(grid_card(b, palette)));
        }
        // 补齐空位保持同高（空占位）。
        let pad = per_row.saturating_sub(row.len());
        for _ in 0..pad {
            row_el = row_el.child(div().flex_1().min_w(px(0.0)));
        }
        col = col.child(row_el).child(div().h(px(dims::SPACE12)));
    }
    col
}

/// 网格卡（上游 `BookmarkGridCard`）。
pub fn grid_card(b: &Bookmark, palette: &Palette) -> Div {
    // 封面区 + 文字区；卡片固定宽高比 0.74 通过封面占比实现：
    // 以 153.6 宽为例，高 207.6，文字区下缘 12 → 文字区高约 58。
    let mut stack = div()
        .relative()
        .w_full()
        .h(px(149.6))
        .child(bookmark_cover(b, palette));
    if b.pinned {
        stack = stack.child(
            div()
                .absolute()
                .top(px(6.0))
                .left(px(6.0))
                .w(px(20.0))
                .h(px(20.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(10.0))
                .bg(theme::argb(0x8C000000))
                .child(icon_glyph(
                    icon::I_PUSH_PIN_ROUNDED,
                    12.0,
                    theme::argb(0xFFFFFFFF),
                )),
        );
    }
    stack = stack.child(
        div()
            .absolute()
            .top(px(2.0))
            .right(px(2.0))
            .w(px(20.0))
            .h(px(20.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(10.0))
            .bg(theme::argb(0x73000000))
            .child(icon_glyph(
                icon::I_MORE_VERT_ROUNDED,
                18.0,
                theme::argb(0xFFFFFFFF),
            )),
    );

    let body = div()
        .flex()
        .flex_col()
        .items_stretch()
        .pt(px(dims::SPACE8))
        .pl(px(dims::SPACE12))
        .pr(px(dims::SPACE12))
        .pb(px(dims::SPACE12))
        .child(
            div()
                .w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .font_weight(W700)
                .text_color(palette.text_primary)
                .child(SharedString::from(b.display_name())),
        )
        .child(div().h(px(2.0)))
        .child(
            div()
                .w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_family(crate::util::ui_font_family())
                .text_size(px(11.0))
                .text_color(palette.text_secondary)
                .child(SharedString::from(bookmark_game_label(b))),
        );

    card_surface(palette, CARD_RADIUS, true)
        .child(div().flex().flex_col().child(stack).child(body))
}

/// 窄屏横卡（上游 `BookmarkCard`）。
pub fn bookmark_row_card(b: &Bookmark, palette: &Palette) -> Div {
    let now = stellaris_core::models::unix_now();
    let mut cover_stack = div()
        .relative()
        .w(px(64.0))
        .h(px(92.0))
        .rounded(px(dims::RADIUS_SM))
        .overflow_hidden()
        .child(bookmark_cover(b, palette));
    if b.pinned {
        cover_stack = cover_stack.child(
            div()
                .absolute()
                .top(px(4.0))
                .right(px(4.0))
                .w(px(20.0))
                .h(px(20.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(10.0))
                .bg(theme::argb(0x8C000000))
                .child(icon_glyph(
                    icon::I_PUSH_PIN_ROUNDED,
                    12.0,
                    theme::argb(0xFFFFFFFF),
                )),
        );
    }
    let info = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .items_start()
        .child(
            div()
                .w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .font_weight(W700)
                .text_color(palette.text_primary)
                .child(SharedString::from(b.display_name())),
        )
        .child(div().h(px(3.0)))
        .child(
            div()
                .w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_family(crate::util::ui_font_family())
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child(SharedString::from(bookmark_game_label(b))),
        )
        .child(div().h(px(4.0)))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(11.0))
                .text_color(palette.text_tertiary)
                .child(SharedString::from(relative_time(b.sort_key(), now))),
        );

    let join_pill = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .min_h(px(40.0))
        .min_w(px(64.0))
        .px(px(dims::SPACE12))
        .py(px(dims::SPACE8))
        .rounded(px(dims::RADIUS_PILL))
        .bg(palette.accent)
        .child(icon_glyph(
            icon::I_PLAY_ARROW_ROUNDED,
            18.0,
            palette.on_accent,
        ))
        .child(div().w(px(2.0)))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(12.0))
                .font_weight(W700)
                .text_color(palette.on_accent)
                .child(SharedString::from("加入")),
        );

    card_surface(palette, CARD_RADIUS, true).child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .p(px(dims::SPACE12))
            .child(cover_stack)
            .child(div().w(px(12.0)))
            .child(info)
            .child(div().w(px(8.0)))
            .child(join_pill),
    )
}

/// 封面（上游 `BookmarkCover` / `_FallbackCover`：`accentMuted` 底 +
/// `sports_esports` 28 accent + 6 + 游戏名 `labelSmall` w700）。
fn bookmark_cover(b: &Bookmark, palette: &Palette) -> Div {
    let label = if b.payload.game_name.is_empty() {
        if b.payload.network_name.is_empty() {
            "Room".to_string()
        } else {
            b.payload.network_name.clone()
        }
    } else {
        b.payload.game_name.clone()
    };
    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .p(px(dims::SPACE8))
        .bg(palette.accent_muted)
        .child(icon_glyph(
            icon::I_SPORTS_ESPORTS,
            28.0,
            palette.accent,
        ))
        .child(div().h(px(6.0)))
        .child(
            div()
                .text_center()
                .font_family(crate::util::ui_font_family())
                .text_size(px(11.0))
                .font_weight(W700)
                .text_color(palette.text_primary)
                .line_clamp(3)
                .child(SharedString::from(label)),
        )
}

/// 卡片与操作面板共用的游戏名（上游 `bookmarkGameLabel`）。
pub fn bookmark_game_label(b: &Bookmark) -> String {
    let game = b.payload.game_name.trim();
    if !game.is_empty() {
        game.to_string()
    } else {
        b.payload.network_name.clone()
    }
}

/// 未使用占位。
#[allow(dead_code)]
pub fn _markers() -> (ElementId, FontWeight, crate::util::TextStyleSpec) {
    (
        ElementId::Name(SharedString::new_static("bookmarks")),
        W500,
        text::LABEL_SMALL,
    )
}

/// 占位：`Stateful` 引用保持。
#[allow(dead_code)]
pub fn _stateful_marker(el: Stateful<Div>) -> Stateful<Div> {
    el
}
