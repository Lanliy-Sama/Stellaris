//! 服务器页（宽屏）：页头（状态副标题 + 玻璃刷新/导入导出圆钮 + 主色「添加」胶囊）
//! + 服务器卡片列表（状态条 / 名称 / 地址 / 延迟与状态 / 开关 / 菜单）。
//!
//! 对应 Flutter `ui/pages/servers/servers_main_page.dart`（宽屏分支）、
//! `ui/widgets/page_header.dart`、`glass_icon_button.dart`、`empty_state.dart`。
//!
//! 布局策略与 dashboard 一致：全部流内 + 显式像素尺寸，避免嵌套 absolute。
//! 探测 / 导入导出 / 排序的业务逻辑在后续里程碑接入；开关与按钮先承接点击。

use crate::dashboard::ClickHandler;
use crate::icons;
use crate::palette::{self, text, Argb};
use crate::shell::TAB_BODY_HEIGHT;
use crate::theme;
use crate::tokens::*;
use crate::widgets::{self, h_gap, label, label_ellipsis, v_gap, BorderWidth};
use gpui::{AnyElement, Div, Hsla, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px};
use std::sync::Arc;

/// 页头内边距：宽屏有悬浮侧栏时左侧 8、右侧保持 24（`PageHeader` 默认 + 宽屏覆盖）。
pub const HEADER_PAD_TOP: f32 = 12.0;
pub const HEADER_PAD_BOTTOM: f32 = 8.0;
/// 页头高度：12 + bodySmall 行高 16 + 8。
pub const HEADER_HEIGHT: f32 = HEADER_PAD_TOP + 16.0 + HEADER_PAD_BOTTOM;
/// 列表主体高度：页签区 516 - 页头 36。
pub const BODY_HEIGHT: f32 = TAB_BODY_HEIGHT - HEADER_HEIGHT;
/// `ReorderableListView` 内边距 `(8, 16, 24, 88)`（sectionGap / listBottomWithFab）。
pub const LIST_PAD_TOP: f32 = SECTION_GAP;
pub const LIST_PAD_BOTTOM: f32 = LIST_BOTTOM_WITH_FAB;
/// 服务器卡片内边距 `fromLTRB(12, 12, 8, 12)`，卡片间 8。
pub const CARD_INNER: [f32; 4] = [SPACE_12, SPACE_12, SPACE_8, SPACE_12];
/// 状态色条 4×20 圆角 2。
pub const STATUS_BAR_W: f32 = 4.0;
pub const STATUS_BAR_H: f32 = 20.0;
/// Material 3 Switch：轨道 52×32 圆角 16；关：滑块 16（内缩 8）+ 2px 描边；开：滑块 24（内缩 4）。
pub const SWITCH_TRACK_W: f32 = 52.0;
pub const SWITCH_TRACK_H: f32 = 32.0;
pub const SWITCH_THUMB_OFF: f32 = 16.0;
pub const SWITCH_THUMB_ON: f32 = 24.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ServerStatus {
    Online,
    Offline,
    InUse,
    Unknown,
}

impl ServerStatus {
    pub fn label(self) -> &'static str {
        match self {
            ServerStatus::Online => "在线",
            ServerStatus::Offline => "离线",
            ServerStatus::InUse => "使用中",
            ServerStatus::Unknown => "未检测",
        }
    }

    fn color(self, palette: &palette::Palette) -> Hsla {
        match self {
            ServerStatus::Online => palette.online.hsla(),
            ServerStatus::Offline => palette.error.hsla(),
            ServerStatus::InUse => palette.info.hsla(),
            ServerStatus::Unknown => palette.text_tertiary.hsla(),
        }
    }
}

pub struct ServerRow {
    pub name: String,
    pub url: String,
    pub enable: bool,
    pub status: ServerStatus,
    pub latency: Option<u32>,
}

pub struct ServersView {
    pub rows: Vec<ServerRow>,
    pub probing: bool,
    /// 「上次检测 HH:MM」中的时刻部分。
    pub last_probe_at: Option<String>,
    pub on_add: ClickHandler,
    pub on_refresh: ClickHandler,
    pub on_import_export: ClickHandler,
}

/// 离线演示数据（`STELLARIS_SAMPLE_SERVERS=1`），供无头截图断言使用。
pub fn sample_rows() -> Vec<ServerRow> {
    vec![
        ServerRow {
            name: "官方节点 · 华东".to_owned(),
            url: "et://cn-east-1.stellaris.example:31950".to_owned(),
            enable: true,
            status: ServerStatus::Unknown,
            latency: None,
        },
        ServerRow {
            name: "官方节点 · 华南".to_owned(),
            url: "et://cn-south-1.stellaris.example:31950".to_owned(),
            enable: true,
            status: ServerStatus::Unknown,
            latency: None,
        },
        ServerRow {
            name: "社区中继 · 测试".to_owned(),
            url: "10.0.0.8:31950".to_owned(),
            enable: false,
            status: ServerStatus::Unknown,
            latency: None,
        },
    ]
}

/// 页头副标题：`3 台 · 1 在线 · 上次检测 12:08` / 空态 `还没有添加服务器`。
fn header_subtitle(view: &ServersView) -> String {
    if view.rows.is_empty() {
        return "还没有添加服务器".to_owned();
    }
    let online = view
        .rows
        .iter()
        .filter(|row| matches!(row.status, ServerStatus::Online | ServerStatus::InUse))
        .count();
    let probe_note = view
        .last_probe_at
        .as_deref()
        .map(|time| format!("上次检测 {time}"))
        .unwrap_or_else(|| "尚未检测".to_owned());
    format!("{} 台 · {} 在线 · {}", view.rows.len(), online, probe_note)
}

pub fn servers_page(view: ServersView) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(&view))
        .child(body(&view))
        .into_any_element()
}

/// `PageHeader`：左侧状态副标题（ellipsis）+ 右侧操作（宽屏）。
fn page_header(view: &ServersView) -> Div {
    let palette = theme::palette();
    let mut header = div()
        .w_full()
        .h(px(HEADER_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .pl(px(PAGE_PADDING_H_WITH_SIDE_NAV))
        .pt(px(HEADER_PAD_TOP))
        .pr(px(PAGE_PADDING_H))
        .pb(px(HEADER_PAD_BOTTOM))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(label_ellipsis(
                    SharedString::from(header_subtitle(view)),
                    text::BODY_SMALL,
                    palette.text_secondary.hsla(),
                )),
        );
    if !view.rows.is_empty() {
        header = header
            .child(glass_icon_button("servers-refresh", icons::REFRESH, view.on_refresh.clone()))
            .child(h_gap(SPACE_8));
    }
    header = header
        .child(glass_icon_button(
            "servers-import-export",
            icons::SWAP_VERT,
            view.on_import_export.clone(),
        ))
        .child(h_gap(SPACE_8))
        .child(add_pill(view.on_add.clone()));
    header
}

/// `GlassIconButton`：与悬浮胶囊同款磨砂玻璃圆形按钮（40×40）。
fn glass_icon_button(id: &'static str, icon_path: &'static str, on_click: ClickHandler) -> Div {
    let palette = theme::palette();
    let hover = palette::mix(palette.accent, palette.on_accent, palette::HOVER_OPACITY);
    widgets::glass_capsule(
        ICON_BUTTON_SIZE,
        ICON_BUTTON_SIZE,
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(icons::icon(icon_path, 20.0, palette.text_primary.hsla())),
    )
    .id(id)
    .hover(move |style| style.bg(hover))
    .cursor_pointer()
    .on_click(move |event, window, cx| on_click(event, window, cx))
}

/// 页头主色「添加」胶囊：高 40、水平内边距 16、图标 18 + 间隔 4 + 文案。
fn add_pill(on_add: ClickHandler) -> Div {
    let palette = theme::palette();
    let on_accent = palette.on_accent.hsla();
    let hover = palette::mix(palette.accent, palette.on_accent, palette::HOVER_OPACITY);
    div()
        .id("servers-add")
        .h(px(ICON_BUTTON_SIZE))
        .flex_shrink_0()
        .rounded(px(RADIUS_PILL))
        .bg(palette.accent.hsla())
        .px(px(SPACE_16))
        .flex()
        .items_center()
        .hover(move |style| style.bg(hover))
        .cursor_pointer()
        .on_click(move |event, window, cx| on_add(event, window, cx))
        .child(icons::icon(icons::ADD, 18.0, on_accent))
        .child(h_gap(SPACE_4))
        .child(label(
            "添加",
            // `TextStyle(fontSize: emphasis, fontWeight: w600)`（正文行高）。
            palette::TextStyleSpec::new(FONT_EMPHASIS, 600.0, 0.25, 1.45),
            on_accent,
        ))
}

/// 列表主体：有数据时逐张卡片，空时居中空状态。
fn body(view: &ServersView) -> Div {
    let frame = div()
        .w_full()
        .h(px(BODY_HEIGHT))
        .pl(px(PAGE_PADDING_H_WITH_SIDE_NAV))
        .pt(px(LIST_PAD_TOP))
        .pr(px(PAGE_PADDING_H))
        .pb(px(LIST_PAD_BOTTOM));
    if view.rows.is_empty() {
        frame.child(empty_state(view))
    } else {
        let mut list = div().w_full().flex().flex_col();
        for row in &view.rows {
            list = list.child(server_card(row));
        }
        frame.child(list)
    }
}

/// `EmptyState`：图标 64 + 标题 titleLarge w800 + 副标题 + 主色带图标按钮。
fn empty_state(view: &ServersView) -> Div {
    let palette = theme::palette();
    let on_accent = palette.on_accent.hsla();
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .p(px(SPACE_32))
        .child(icons::icon(icons::DNS_OUTLINED, 64.0, palette.text_tertiary.hsla()))
        .child(v_gap(SPACE_16))
        .child(label(
            "暂无服务器",
            text::TITLE_LARGE,
            palette.text_primary.hsla(),
        ))
        .child(v_gap(SPACE_8))
        .child(label(
            "添加一台服务器后即可开始联机",
            text::BODY_MEDIUM,
            palette.text_secondary.hsla(),
        ))
        .child(v_gap(SPACE_20))
        .child(
            div()
                .id("servers-empty-add")
                .h(px(ICON_BUTTON_SIZE))
                .rounded(px(RADIUS_PILL))
                .bg(palette.accent.hsla())
                .px(px(SPACE_16))
                .flex()
                .items_center()
                .cursor_pointer()
                .on_click({
                    let on_add = Arc::clone(&view.on_add);
                    move |event, window, cx| on_add(event, window, cx)
                })
                .child(icons::icon(icons::ADD, 18.0, on_accent))
                .child(h_gap(SPACE_8))
                .child(label(
                    "添加服务器",
                    // FilledButton 文案：labelLarge（14/500）。
                    palette::TextStyleSpec::new(FONT_EMPHASIS, 500.0, 0.1, 20.0 / 14.0),
                    on_accent,
                )),
        )
}

/// 单张服务器卡片：状态条 + 名称 / 地址 / 延迟与状态 + 开关 + 菜单。
fn server_card(row: &ServerRow) -> Div {
    let palette = theme::palette();
    let status_color = match row.latency {
        Some(ms) => palette::latency_color(&palette, f64::from(ms)).hsla(),
        None => row.status.color(&palette),
    };
    // 名称本身就是地址时不再重复显示。
    let show_address = !row.name.trim().eq_ignore_ascii_case(row.url.trim());
    let name_spec = palette::TextStyleSpec::new(FONT_EMPHASIS, 600.0, 0.25, 1.45);
    let address = row.url.clone();
    let latency_text = row.latency.map(|ms| format!("{ms}ms")).unwrap_or_else(|| "--".to_owned());
    div()
        .mb(px(SPACE_8))
        .child(widgets::card(
            div()
                .w_full()
                .pl(px(CARD_INNER[0]))
                .pt(px(CARD_INNER[1]))
                .pr(px(CARD_INNER[2]))
                .pb(px(CARD_INNER[3]))
                .flex()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .items_start()
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .child(
                                    div()
                                        .w(px(STATUS_BAR_W))
                                        .h(px(STATUS_BAR_H))
                                        .flex_shrink_0()
                                        .rounded(px(2.0))
                                        .bg(status_color),
                                )
                                .child(h_gap(10.0))
                                .child(label_ellipsis(
                                    SharedString::from(row.name.clone()),
                                    name_spec,
                                    palette.text_primary.hsla(),
                                )),
                        )
                        .child_when(show_address, |line| {
                            line.child(
                                div()
                                    .w_full()
                                    .pl(px(SPACE_16))
                                    .pt(px(SPACE_4))
                                    .child(label_ellipsis(
                                        SharedString::from(address),
                                        text::BODY_SMALL,
                                        palette.text_secondary.hsla(),
                                    )),
                            )
                        })
                        .child(
                            div()
                                .w_full()
                                .pl(px(SPACE_16))
                                .pt(px(SPACE_4))
                                .flex()
                                .items_center()
                                .child(label(
                                    latency_text,
                                    text::LABEL_MEDIUM,
                                    palette.text_secondary.hsla(),
                                ))
                                .child(h_gap(SPACE_4))
                                .child(label(
                                    "·",
                                    text::LABEL_MEDIUM,
                                    palette.text_tertiary.hsla(),
                                ))
                                .child(h_gap(SPACE_4))
                                .child(label(
                                    row.status.label(),
                                    text::LABEL_MEDIUM,
                                    status_color,
                                )),
                        ),
                )
                .child(h_gap(SPACE_4))
                .child(switch_widget(row.enable))
                .child(h_gap(SPACE_4))
                .child(menu_button()),
        ))
}

/// Material 3 Switch（静止态几何）：轨道 52×32 圆角 16，滑块关 16 / 开 24。
fn switch_widget(on: bool) -> Div {
    let scheme = theme::scheme();
    let track = div()
        .w(px(SWITCH_TRACK_W))
        .h(px(SWITCH_TRACK_H))
        .flex_shrink_0()
        .rounded(px(SWITCH_TRACK_H / 2.0))
        .flex()
        .items_center();
    if on {
        track
            .bg(scheme.accent.hsla())
            .justify_end()
            .pr(px(SPACE_4))
            .child(
                div()
                    .w(px(SWITCH_THUMB_ON))
                    .h(px(SWITCH_THUMB_ON))
                    .rounded(px(SWITCH_THUMB_ON / 2.0))
                    .bg(scheme.on_accent.hsla()),
            )
    } else {
        track
            .bg(scheme.inset.hsla())
            .border_color(scheme.outline.hsla())
            .border_width(2.0)
            .pl(px(SPACE_8))
            .child(
                div()
                    .w(px(SWITCH_THUMB_OFF))
                    .h(px(SWITCH_THUMB_OFF))
                    .rounded(px(SWITCH_THUMB_OFF / 2.0))
                    .bg(scheme.outline.hsla()),
            )
    }
}

/// 桌面端「更多」菜单按钮：40×40、图标 20。
fn menu_button() -> Div {
    let palette = theme::palette();
    let hover = palette::mix(palette.accent, palette.on_accent, palette::HOVER_OPACITY);
    div()
        .id("servers-menu")
        .w(px(ICON_BUTTON_SIZE))
        .h(px(ICON_BUTTON_SIZE))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .hover(move |style| style.bg(hover))
        .cursor_pointer()
        .child(icons::icon(icons::MORE_VERT, 20.0, palette.text_primary.hsla()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_page_geometry_matches_flutter() {
        // 页头 12 + 16 + 8 = 36；主体 = 516 - 36 = 480。
        assert_eq!(HEADER_HEIGHT, 36.0);
        assert_eq!(BODY_HEIGHT, 480.0);
        // 列表内边距 (8, 16, 24, 88)。
        assert_eq!(LIST_PAD_TOP, 16.0);
        assert_eq!(LIST_PAD_BOTTOM, 88.0);
        // 卡片内边距与状态条。
        assert_eq!(CARD_INNER, [12.0, 12.0, 8.0, 12.0]);
        assert_eq!((STATUS_BAR_W, STATUS_BAR_H), (4.0, 20.0));
        // M3 Switch 几何。
        assert_eq!((SWITCH_TRACK_W, SWITCH_TRACK_H), (52.0, 32.0));
        assert_eq!((SWITCH_THUMB_OFF, SWITCH_THUMB_ON), (16.0, 24.0));
        // 页头右侧动作：40 + 8 + 40 + 8 + 胶囊（≥ 40）。
        assert_eq!(ICON_BUTTON_SIZE, 40.0);
    }

    #[test]
    fn header_subtitle_follows_flutter_format() {
        let view = |rows: Vec<ServerRow>, at: Option<&str>| ServersView {
            rows,
            probing: false,
            last_probe_at: at.map(str::to_owned),
            on_add: Arc::new(|_, _, _| {}),
            on_refresh: Arc::new(|_, _, _| {}),
            on_import_export: Arc::new(|_, _, _| {}),
        };
        assert_eq!(header_subtitle(&view(Vec::new(), None)), "还没有添加服务器");
        let rows = sample_rows();
        assert_eq!(
            header_subtitle(&view(rows.clone(), None)),
            "3 台 · 0 在线 · 尚未检测"
        );
        assert_eq!(
            header_subtitle(&view(rows, Some("08:15".to_owned()))),
            "3 台 · 0 在线 · 上次检测 08:15"
        );
    }

    #[test]
    fn status_labels_match_flutter() {
        assert_eq!(ServerStatus::Online.label(), "在线");
        assert_eq!(ServerStatus::Offline.label(), "离线");
        assert_eq!(ServerStatus::InUse.label(), "使用中");
        assert_eq!(ServerStatus::Unknown.label(), "未检测");
    }
}
