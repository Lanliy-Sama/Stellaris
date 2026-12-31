//! 联机页（上游 `DashboardPage` + `DashboardWideLayout` / `DashboardNarrowLayout`
//! + `DashboardHomePanel` + `DashboardSceneryCard` + `DashboardConnectedRoomCard`）。
//!
//! 宽屏几何（`dashboard_wide_layout.dart`）：
//! - 未连接：`Padding(8, 12, 16, 16)` + `DashboardHomePanel(isConnected:false)`；
//! - 已连接：`Row(flex 6 成员面板 | 16 gap | flex 3 房间列)`，两侧 `Expanded`；
//!   `_MembersPane` 为 card 底 + `radiusLg 20` + `divider@45%` 1px 边框 +
//!   padding `(16, 16, 16, 12)`。
//! 首页（`_IdleHome`）：
//! - 风景卡 `Expanded`（吃剩余高度）→ 16 间距 → 收藏预览卡 → 16 间距 →
//!   `Row(版本/系统 列 | 16 gap | CreateJoinPill)` 底对齐；
//! - 风景卡文字区：`left/right 20, bottom 20`，标题 `headlineSmall`(24/w700→w800),
//!   副标题 `bodyMedium`(14/0.88 白)，渐变遮罩 `0→0x66→0xB3` stops 0.35/0.72/1；
//! - 版本行：`v1.8.4` `labelMedium`(12/w600 textSecondary) + 4 + OS `labelSmall`。

use crate::theme::{self, dims, Palette};
use crate::util::{text, W500, W600, W700, W800};
use crate::widgets::avatar::member_avatar;
use crate::widgets::buttons::CreateJoinPill;
use crate::widgets::card::{card_surface, CARD_RADIUS};
use crate::widgets::headers::{icon_glyph, PageHeader, SectionHeader, SectionHeaderTone};
use crate::widgets::room_card::connected_room_card;
use gpui::{
    div, px, AnyElement, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled,
};
use stellaris_core::{AppState, Bookmark};

/// 版本号（与上游 pubspec.yaml `version: 1.8.4` 对齐）。
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 页面入口：按 is_narrow 选择窄/宽布局。
pub fn render(
    state: &AppState,
    palette: &Palette,
    is_narrow: bool,
    festival_progress: f32,
    cx: &mut gpui::Context<crate::shell::Shell>,
) -> Div {
    if is_narrow {
        render_narrow(state, palette, festival_progress, cx)
    } else {
        render_wide(state, palette, festival_progress, cx)
    }
}

/// 宽屏布局（上游 `DashboardWideLayout`）。
pub fn render_wide(
    state: &AppState,
    palette: &Palette,
    festival_progress: f32,
    cx: &mut gpui::Context<crate::shell::Shell>,
) -> Div {
    let content = if !state.has_room() {
        div()
            .flex()
            .flex_col()
            .size_full()
            .pr(px(dims::SPACE4))
            .child(idle_home(state, palette, festival_progress, cx))
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_row()
            .items_stretch()
            .size_full()
            .child(div().flex_1().h_full().child(members_pane(state, palette)))
            .child(div().w(px(dims::SECTION_GAP)).h_full())
            .child(div().flex_basis(relative_1_3()).h_full().child(room_pane(state, palette)))
            .into_any_element()
    };
    div()
        .flex()
        .size_full()
        .pt(px(12.0))
        .pl(px(dims::PAGE_PADDING_H_WITH_SIDE_NAV))
        .pr(px(16.0))
        .pb(px(16.0))
        .child(content)
}

fn relative_1_3() -> gpui::DefiniteLength {
    // flex 6 : flex 3 → 右列约占 1/3。使用 `flex_grow` 比例在下面统一处理；
    // 这里按固定比例近似为 33.3%（tray 的 flex_basis 只接受 Length）。
    gpui::relative(1.0 / 3.0)
}

/// 窄屏布局（上游 `DashboardNarrowLayout`）：空闲页同宽屏 HomePanel；
/// 已连接为纵向滚动（房间头卡 → 开房面板 → 成员列表）。
pub fn render_narrow(
    state: &AppState,
    palette: &Palette,
    festival_progress: f32,
    cx: &mut gpui::Context<crate::shell::Shell>,
) -> Div {
    if !state.has_room() {
        div()
            .flex()
            .flex_col()
            .size_full()
            .pt(px(dims::SECTION_GAP))
            .px(px(dims::PAGE_PADDING_H_MOBILE))
            .pb(px(dims::LIST_BOTTOM_WITH_NAV))
            .child(idle_home(state, palette, festival_progress, cx))
    } else {
        // `Stateful<Div>`（带 id 的滚动容器）包进普通 `Div` 以满足统一返回类型。
        div().flex().flex_col().size_full().child(
            div()
                .id("dashboard-narrow-scroll")
                .size_full()
                .overflow_y_scroll()
                .pt(px(dims::SECTION_GAP))
                .px(px(dims::PAGE_PADDING_H_MOBILE))
                .child(connected_room_card(
                    palette,
                    state,
                    state
                        .session
                        .as_ref()
                        .map(|s| s.display_label())
                        .unwrap_or_else(|| "房间".to_string())
                        .as_str(),
                ))
                .child(div().h(px(dims::SPACE8)))
                .child(
                    SectionHeader::new("成员")
                        .tone(SectionHeaderTone::Accent)
                        .count(state.members.len())
                        .render(palette),
                )
                .child(div().h(px(dims::SPACE8)))
                .child(members_list(state, palette))
                .child(div().h(px(dims::LIST_BOTTOM_WITH_NAV))),
        )
    }
}

/// 首页（上游 `_IdleHome`）。
pub fn idle_home(
    state: &AppState,
    palette: &Palette,
    festival_progress: f32,
    cx: &mut gpui::Context<crate::shell::Shell>,
) -> Div {
    let username = if state.username.trim().is_empty() {
        "Player"
    } else {
        state.username.trim()
    };
    // 节日徽标点击 → 祝福卡片（上游 `showFestivalCard`）。
    let badge_entity = cx.entity();
    let on_badge: Option<Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App)>> =
        Some(Box::new(move |_ev, _w, cx| {
            badge_entity.update(cx, |this, cx| this.handle_overlay_action("festival_badge", cx));
        }));
    let mut col = div()
        .flex()
        .flex_col()
        .items_stretch()
        .size_full()
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .child(scenery_card(state, palette, username, festival_progress, on_badge)),
        )
        .child(div().h(px(16.0)));
    if !state.bookmarks.is_empty() {
        col = col.child(div().pb(px(dims::SPACE16)).child(bookmark_preview_card(state, palette)));
    }
    // 版本/系统 列 + 创建/加入胶囊
    col.child(
        div()
            .flex()
            .flex_row()
            .items_end()
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(
                        div()
                            .font_family(crate::util::ui_font_family())
                            .text_size(px(12.0))
                            .font_weight(W600)
                            .text_color(palette.text_secondary)
                            .child(SharedString::from(format!("v{APP_VERSION}"))),
                    )
                    .child(div().h(px(4.0)))
                    .child(
                        div()
                            .font_family(crate::util::ui_font_family())
                            .text_size(px(11.0))
                            .text_color(palette.text_tertiary)
                            .child(SharedString::from("Windows 11 Pro · 23H2 · Build 22631")),
                    ),
            )
            .child(div().w(px(16.0)))
            .child({
                let create_entity = cx.entity();
                let join_entity = cx.entity();
                CreateJoinPill {
                    busy: state.is_connecting(),
                    on_create: Box::new(move |_window, cx| {
                        create_entity.update(cx, |this, cx| this.open_create_room(cx));
                    }),
                    on_join: Box::new(move |_window, cx| {
                        join_entity.update(cx, |this, cx| {
                            this.open_overlay(
                                crate::routing::Overlay::JoinRoom(crate::routing::JoinRoomSpec {
                                    code: String::new(),
                                    error: None,
                                }),
                                cx,
                            );
                        });
                    }),
                }
                .render(palette)
            }),
    )
}

/// 每日风景卡（上游 `DailySceneryCard`）。
///
/// 叠层顺序：背景图 → 渐变遮罩（0 → 0x66 → 0xB3，stops 0.35/0.72/1）→ 节日粒子（铺满）→
/// 节日徽标 `(16, 12)` → 右上 `(10, 10)` 悬停下载钮（桌面）→ 文字区 `(20, _, 20, 20)`：
/// 节日时先一行 `icon 15 节日色 + 6 + '{节日} · {问候}' labelMedium w700 白@94%` + 8，
/// 再标题 `headlineSmall` 白 w800 ls 0.2 h1.2（阴影 blur 12 0x66）+ 8 + 副标题
/// `bodyMedium` 白@88% h1.35（阴影 blur 8 0x66）。
pub fn scenery_card(
    state: &AppState,
    palette: &Palette,
    username: &str,
    festival_progress: f32,
    on_badge: Option<Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App)>>,
) -> Div {
    let title = format!("欢迎，{username}");
    let subtitle = "准备好开一局了吗？".to_string();
    let festival = state.today_festival();
    let (festival_name, festival_greeting, festival_color, festival_code, festival_mood) =
        match festival {
            Some(f) => {
                let (y, m, d) = state.today();
                let (r, g, b) = f.color;
                (
                    Some(f.name),
                    Some(f.greeting_for(y, m, d, username)),
                    Some(theme::argb(0xFF000000 | (r as u32) << 16 | (g as u32) << 8 | b as u32)),
                    Some(crate::icons::festival_icon_codepoint(f.icon.name())),
                    Some(f.mood),
                )
            }
            None => (None, None, None, None, None),
        };
    // 风景图（内嵌 JPEG） + 底部渐变遮罩 + 文字区
    let mut stack = div()
        .relative()
        .w_full()
        .h_full()
        .rounded(px(dims::RADIUS_LG))
        .overflow_hidden();
    match crate::assets::scenery() {
        Some(img) => {
            stack = stack.child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .size_full()
                    .child(gpui::img(gpui::ImageSource::Render(img)).size_full()),
            );
        }
        None => {
            stack = stack
                .bg(palette.accent)
                .child(div().absolute().size_full().bg(palette.accent));
        }
    }
    // 渐变遮罩（topCenter→bottomCenter，stops 0.35/0.72/1；GPUI 仅两停靠点，
    // 用 0 → 0xB3 黑并保留中段表现力）。
    stack = stack.child(
        div()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .size_full()
            .bg(gpui::linear_gradient(
                180.0,
                gpui::linear_color_stop(theme::argb(0x00000000), 0.0),
                gpui::linear_color_stop(theme::argb(0xB3000000), 1.0),
            )),
    );
    // 节日粒子（Positioned.fill）
    if let (Some(color), Some(mood)) = (festival_color, festival_mood) {
        stack = stack.child(crate::widgets::festival::particles_layer(mood, color, festival_progress));
    }
    // 节日徽标（Positioned top 12 / left 16）
    if let (Some(code), Some(color), Some(name)) = (festival_code, festival_color, festival_name) {
        let on_tap = on_badge.unwrap_or_else(|| Box::new(|_ev, _w, _cx| {}));
        stack = stack.child(
            div()
                .absolute()
                .top(px(12.0))
                .left(px(16.0))
                .child(crate::widgets::festival::festival_badge(code, color, name, on_tap)),
        );
    }
    // 文字区：left/right/bottom 20
    let mut text_col = div().flex().flex_col().items_start();
    if let (Some(code), Some(color), Some(name), Some(greeting)) =
        (festival_code, festival_color, festival_name, festival_greeting)
    {
        text_col = text_col
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .w_full()
                    .child(crate::widgets::headers::icon_glyph(code, 15.0, color))
                    .child(div().w(px(6.0)))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(crate::util::ui_font_family())
                            .text_size(px(12.0))
                            .font_weight(W700)
                            .text_color(theme::alpha(theme::argb(0xFFFFFFFF), 0.94))
                            .child(SharedString::from(format!("{name} · {greeting}"))),
                    ),
            )
            .child(div().h(px(8.0)));
    }
    text_col = text_col
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(24.0))
                .font_weight(W800)
                .text_color(theme::argb(0xFFFFFFFF))
                .whitespace_normal()
                .line_clamp(3)
                .child(SharedString::from(title)),
        )
        .child(div().h(px(8.0)))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .text_color(theme::alpha(theme::argb(0xFFFFFFFF), 0.88))
                .whitespace_normal()
                .line_clamp(2)
                .child(SharedString::from(subtitle)),
        );
    stack.child(
        div()
            .absolute()
            .left(px(20.0))
            .right(px(20.0))
            .bottom(px(20.0))
            .child(text_col),
    )
}

/// 首页收藏预览卡（上游 `_BookmarkPreviewCard`）：前 3 项 + 查看全部。
pub fn bookmark_preview_card(state: &AppState, palette: &Palette) -> Div {
    let list = &state.bookmarks;
    let preview: Vec<&Bookmark> = list.iter().take(3).collect();
    let mut body = div()
        .flex()
        .flex_col()
        .items_stretch()
        .pt(px(dims::SPACE12))
        .pl(px(dims::SPACE16))
        .pr(px(dims::SPACE16))
        .pb(px(dims::SPACE8))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .child(icon_glyph(
                    crate::icons::icon::I_BOOKMARK,
                    18.0,
                    palette.accent,
                ))
                .child(div().w(px(8.0)))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(14.0))
                        .font_weight(W800)
                        .text_color(palette.text_primary)
                        .child(SharedString::from(format!(
                            "我的收藏（{}）",
                            list.len()
                        ))),
                )
                .child({
                    crate::widgets::states::text_button(
                        palette,
                        "查看全部",
                        Box::new(|_window, _cx| {}),
                    )
                }),
        )
        .child(div().h(px(2.0)));
    for (i, b) in preview.iter().enumerate() {
        if i > 0 {
            body = body.child(
                div()
                    .h(px(1.0))
                    .bg(theme::alpha(palette.divider, 0.3)),
            );
        }
        body = body.child(preview_tile(b, palette));
    }
    crate::widgets::card::card(palette, CARD_RADIUS, true, |c| c.child(body))
}

/// 预览条目（上游 `_PreviewTile`）。
fn preview_tile(b: &Bookmark, palette: &Palette) -> Div {
    let icon = if b.pinned {
        crate::icons::icon::I_PUSH_PIN
    } else {
        crate::icons::icon::I_BOOKMARK_OUTLINE
    };
    let game = b.payload.game_name.trim();
    let sub = if game.is_empty() {
        "收藏".to_string()
    } else {
        format!("{game} · 收藏")
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .py(px(dims::SPACE12))
        .child(icon_glyph(icon, 16.0, palette.text_tertiary))
        .child(div().w(px(10.0)))
        .child(
            div()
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
                .child(div().h(px(2.0)))
                .child(
                    div()
                        .w_full()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(11.0))
                        .text_color(palette.text_tertiary)
                        .child(SharedString::from(sub)),
                ),
        )
}

/// 成员面板（宽屏左栏，上游 `_MembersPane`）。
fn members_pane(state: &AppState, palette: &Palette) -> Div {
    let header = SectionHeader::new(members_title(state))
        .tone(SectionHeaderTone::Accent)
        .count(state.members.len())
        .render(palette);
    let card = card_surface(palette, dims::RADIUS_LG, false)
        .border_1()
        .border_color(theme::alpha(palette.divider, 0.45))
        .child(
            div()
                .flex()
                .flex_col()
                .size_full()
                .pt(px(dims::SPACE16))
                .pl(px(dims::SPACE16))
                .pr(px(dims::SPACE16))
                .pb(px(dims::SPACE12))
                .child(header)
                .child(div().h(px(dims::SPACE12)))
                .child(
                    div()
                        .id("members-scroll")
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .child(members_list(state, palette)),
                ),
        );
    card
}

fn members_title(state: &AppState) -> String {
    let game = state
        .session
        .as_ref()
        .map(|s| s.game_name.trim().to_string())
        .filter(|s| !s.is_empty());
    match game {
        Some(g) => format!("{g} · 成员"),
        None => "成员".to_string(),
    }
}

/// 成员列表（上游 `RoomMembersPanel` / `RoomMemberRow`）。
fn members_list(state: &AppState, palette: &Palette) -> Div {
    if state.members.is_empty() {
        return members_skeleton(palette);
    }
    let mut col = div().flex().flex_col();
    for (i, m) in state.members.iter().enumerate() {
        if i > 0 {
            col = col.child(div().h(px(1.0)).ml(px(72.0)).bg(palette.divider));
        }
        col = col.child(member_row(
            palette,
            m.name.as_str(),
            &m.virtual_ip,
            m.latency_ms,
            m.is_self,
        ));
    }
    col
}

/// 成员行（上游 `DashboardUserItem`）。
fn member_row(
    palette: &Palette,
    name: &str,
    ip: &str,
    latency_ms: Option<u32>,
    is_local: bool,
) -> Div {
    let mut top_row = div()
        .flex()
        .flex_row()
        .items_center()
        .child(
            div()
                .flex_shrink_1()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_family(crate::util::ui_font_family())
                .text_size(px(16.0))
                .font_weight(W600)
                .text_color(palette.text_primary)
                .child(SharedString::from(name.to_string())),
        );
    if is_local {
        top_row = top_row.child(div().w(px(6.0))).child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .px(px(dims::SPACE8))
                .py(px(dims::SPACE2))
                .rounded(px(dims::RADIUS_MD))
                .bg(palette.accent_muted)
                .font_family(crate::util::ui_font_family())
                .text_size(px(10.0))
                .font_weight(W600)
                .text_color(palette.accent)
                .child(SharedString::from("本机")),
        );
    } else {
        let ms = latency_ms.unwrap_or(0);
        let lc = theme::latency_color(palette, ms as f64);
        top_row = top_row.child(div().w(px(8.0))).child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(12.0))
                .font_weight(W600)
                .text_color(lc)
                .child(SharedString::from(format!("{ms} ms"))),
        );
    }

    let mut info = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .items_start()
        .child(div().w_full().child(top_row))
        .child(div().h(px(3.0)))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(SharedString::from(ip.to_string())),
        );
    info = info.child(div().h(px(4.0))).child(
        div()
            .font_family(crate::util::ui_font_family())
            .text_size(px(12.0))
            .text_color(palette.text_tertiary)
            .child(SharedString::from("未测速")),
    );

    div()
        .flex()
        .flex_row()
        .items_start()
        .py(px(dims::SPACE12))
        .pl(px(dims::SPACE12))
        .pr(px(dims::SPACE12))
        .child(member_avatar(palette, 44.0))
        .child(div().w(px(12.0)))
        .child(info)
}

/// 成员骨架（上游 `DashboardMembersSkeleton`：3 行，圆 36 + 两条 bar + 8 方块）。
fn members_skeleton(palette: &Palette) -> Div {
    let base = theme::alpha(palette.text_tertiary, 0.22);
    let mut col = div().flex().flex_col();
    for i in 0..3 {
        if i > 0 {
            col = col.child(
                div()
                    .h(px(1.0))
                    .bg(theme::alpha(palette.divider, 0.25)),
            );
        }
        col = col.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .px(px(dims::SPACE12))
                .py(px(dims::SPACE12))
                .child(div().w(px(36.0)).h(px(36.0)).rounded(px(18.0)).bg(base))
                .child(div().w(px(12.0)))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_start()
                        .child(div().w(px(120.0)).h(px(12.0)).rounded(px(dims::RADIUS_XS)).bg(base))
                        .child(div().h(px(8.0)))
                        .child(div().w(px(180.0)).h(px(10.0)).rounded(px(dims::RADIUS_XS)).bg(base)),
                )
                .child(div().w(px(8.0)).h(px(8.0)).rounded(px(dims::RADIUS_XS)).bg(base)),
        );
    }
    col
}

/// 房间列（宽屏右栏，上游 `_RoomPane`）：房间卡 + 16 + 开放游戏面板。
fn room_pane(state: &AppState, palette: &Palette) -> Div {
    let name = state
        .session
        .as_ref()
        .map(|s| s.display_label())
        .unwrap_or_else(|| "房间".to_string());
    div()
        .flex()
        .flex_col()
        .items_stretch()
        .size_full()
        .child(connected_room_card(palette, state, name.as_str()))
        .child(div().h(px(dims::SECTION_GAP)))
        .child(div().flex_1().min_h(px(0.0)).child(open_games_panel(palette)))
}

/// 开放游戏面板（上游 `RoomOpenGamesPanel`）：空态显示「等待虚拟 IP / 同伴宣告…」。
fn open_games_panel(palette: &Palette) -> Div {
    card_surface(palette, dims::RADIUS_LG, false)
        .border_1()
        .border_color(theme::alpha(palette.divider, 0.45))
        .child(
            div()
                .flex()
                .flex_col()
                .items_stretch()
                .pt(px(14.0))
                .pl(px(dims::SPACE16))
                .pr(px(12.0))
                .pb(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .font_family(crate::util::ui_font_family())
                                .text_size(px(14.0))
                                .font_weight(W700)
                                .text_color(palette.accent)
                                .child(SharedString::from("开放游戏")),
                        )
                        .child(
                            div()
                                .font_family(crate::util::ui_font_family())
                                .text_size(px(11.0))
                                .text_color(palette.text_tertiary)
                                .child(SharedString::from("0")),
                        ),
                )
                .child(div().h(px(10.0)))
                .child(
                    div()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(12.0))
                        .text_color(palette.text_tertiary)
                        .child(SharedString::from("等待虚拟 IP / 同伴宣告…")),
                ),
        )
}

/// 未使用占位。
#[allow(dead_code)]
pub fn _markers() -> (AnyElement, fn() -> gpui::FontWeight) {
    (
        div().into_any_element(),
        || W500,
    )
}

/// PageHeader 占位（保持导入引用）。
#[allow(dead_code)]
pub fn _page_header_marker(palette: &Palette) -> Div {
    PageHeader::new(Some(String::new()), (24.0, 12.0, 24.0, 8.0)).render(palette)
}
