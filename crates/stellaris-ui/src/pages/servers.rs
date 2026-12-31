//! 服务器页（上游 `ServersMainPage`）。
//!
//! 几何与上游逐项对账：
//! - 页头 padding `(startPad, 12, endPad, 8)`，告警/服务器副标题
//!   `「N 台 · M 在线 · 上次检测 HH:MM」`；宽屏右侧：刷新玻璃圆钮 40 +
//!   8 + 导入导出玻璃圆钮 40 + 8 + 主色「添加」胶囊（高 40、`radiusPill`、
//!   水平 padding 16、`add_rounded` 18 + 4 + 文本 14 w600）；
//! - 列表 padding `(startPad, 16, endPad, 88)`，每项底 8 间距；
//! - 服务器卡：圆角 18、卡片底、无描边、阴影；内边距 `(12, 12, 8, 12)`；
//!   左列：状态色条 `4×20` 圆角 2 + 10 间距 + 名称（w600、单行省略）；
//!   地址行（左 16 缩进 + 上 4，`bodySmall`(12) `textSecondary`）；
//!   延迟行（左 16 + 上 4）：`42ms`(labelMedium+textSecondary w600) +
//!   「 · 」(textTertiary) + 状态（labelMedium + 状态色 w600）；
//!   右侧 4 间距 + M3 开关 + 桌面 40×40 更多按钮。
//! - 空态：`Icons.dns_outlined` 64 + 「暂无服务器」+ 「添加一台服务器后即可开始联机」
//!   + filled 按钮「添加服务器」。

use crate::icons::icon;
use crate::theme::{self, dims, Palette};
use crate::util::{W500, W600, W700};
use crate::widgets::card::{card_surface, m3_switch, CARD_RADIUS};
use crate::widgets::headers::{icon_glyph, PageHeader};
use crate::widgets::states::{empty_state, EmptyActionStyle};
use gpui::{
    div, px, Div, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled,
};
use stellaris_core::{AppState, ServerEntry};

/// 服务器状态（上游 `ServerStatus`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerStatus {
    Online,
    Offline,
    InUse,
    Unknown,
}

impl ServerStatus {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => ServerStatus::Online,
            2 => ServerStatus::Offline,
            3 => ServerStatus::InUse,
            _ => ServerStatus::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ServerStatus::Online => "在线",
            ServerStatus::Offline => "离线",
            ServerStatus::InUse => "使用中",
            ServerStatus::Unknown => "未检测",
        }
    }
}

fn status_color(palette: &Palette, status: ServerStatus) -> gpui::Hsla {
    match status {
        ServerStatus::Online => palette.online,
        ServerStatus::Offline => palette.error,
        ServerStatus::InUse => palette.info,
        ServerStatus::Unknown => palette.text_tertiary,
    }
}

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
    let servers = &state.servers;
    let online_count = servers
        .iter()
        .filter(|s| {
            matches!(
                ServerStatus::from_u8(s.status),
                ServerStatus::Online | ServerStatus::InUse
            )
        })
        .count();
    let subtitle = if servers.is_empty() {
        "还没有添加服务器".to_string()
    } else {
        format!(
            "{} 台 · {} 在线 · 尚未检测",
            servers.len(),
            online_count
        )
    };

    let mut header = PageHeader::new(Some(subtitle), (start_pad, 12.0, end_pad, 8.0));
    if !is_narrow {
        header = header
            .action(glass_action_button(
                palette,
                icon::I_REFRESH_ROUNDED,
                20.0,
                "refresh-servers",
            ))
            .action(div().w(px(8.0)))
            .action(glass_action_button(
                palette,
                icon::I_SWAP_VERT_ROUNDED,
                20.0,
                "import-export",
            ))
            .action(div().w(px(8.0)))
            .action(add_server_pill(palette));
    }

    let body: Div = if servers.is_empty() {
        div()
            .flex()
            .flex_col()
            .items_stretch()
            .size_full()
            .child(header.render(palette))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(empty_state(
                        palette,
                        icon::I_DNS_OUTLINED,
                        64.0,
                        "暂无服务器",
                        Some("添加一台服务器后即可开始联机"),
                        Some((
                            "添加服务器",
                            Some(icon::I_ADD),
                            EmptyActionStyle::Filled,
                            Box::new(|_window, _cx| {}),
                        )),
                    )),
            )
    } else {
        let mut list = div().flex().flex_col().w_full();
        for s in servers {
            list = list.child(div().pb(px(dims::SPACE8)).child(server_card(palette, s)));
        }
        div()
            .flex()
            .flex_col()
            .items_stretch()
            .size_full()
            .child(header.render(palette))
            .child(
                div()
                    .id("servers-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .pt(px(dims::SECTION_GAP))
                    .pl(px(start_pad))
                    .pr(px(end_pad))
                    .pb(px(dims::LIST_BOTTOM_WITH_FAB))
                    .child(list),
            )
    };
    body
}

/// 宽屏页头的玻璃圆钮（上游 `GlassIconButton(size 40, icon 20 textPrimary)`）。
fn glass_action_button(
    palette: &Palette,
    codepoint: u32,
    icon_size: f32,
    id: &str,
) -> Stateful<Div> {
    let inner = div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(dims::ICON_BUTTON_SIZE))
        .h(px(dims::ICON_BUTTON_SIZE))
        .child(icon_glyph(codepoint, icon_size, palette.text_primary));
    div()
        .id(ElementId::Name(id.into()))
        .cursor_pointer()
        .child(crate::widgets::glass::glass_capsule(
            palette,
            dims::ICON_BUTTON_SIZE,
            |b| b.child(inner),
        ))
}

/// 页头「添加」主色胶囊（上游：高 40、`radiusPill`、`accent` 底、水平 16、
/// `add_rounded` 18 + 4 + 文本 14 w600）。
fn add_server_pill(palette: &Palette) -> Stateful<Div> {
    div()
        .id("add-server")
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .h(px(dims::ICON_BUTTON_SIZE))
        .px(px(dims::SPACE16))
        .rounded(px(dims::RADIUS_PILL))
        .bg(palette.accent)
        .child(icon_glyph(icon::I_ADD_ROUNDED, 18.0, palette.on_accent))
        .child(div().w(px(4.0)))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .font_weight(W600)
                .text_color(palette.on_accent)
                .child(SharedString::from("添加")),
        )
}

/// 服务器卡（上游 `AstralCard` 内行）。
pub fn server_card(palette: &Palette, server: &ServerEntry) -> Div {
    let status = ServerStatus::from_u8(server.status);
    let status_color = status_color(palette, status);
    let address_line = server.address.as_str();
    let show_address = server.name.trim().to_lowercase() != address_line.trim().to_lowercase();

    let mut info = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .items_start()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .child(div().w(px(4.0)).h(px(20.0)).rounded(px(2.0)).bg(status_color))
                .child(div().w(px(10.0)))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(14.0))
                        .font_weight(W600)
                        .text_color(palette.text_primary)
                        .child(SharedString::from(server.name.clone())),
                ),
        );
    if show_address {
        info = info.child(div().h(px(4.0))).child(
            div()
                .flex()
                .flex_col()
                .pl(px(dims::SPACE16))
                .w_full()
                .child(
                    div()
                        .w_full()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(12.0))
                        .text_color(palette.text_secondary)
                        .child(SharedString::from(address_line.to_string())),
                ),
        );
    }
    let latency_text = match server.latency_ms {
        Some(ms) => format!("{ms}ms"),
        None => "--".to_string(),
    };
    info = info.child(div().h(px(4.0))).child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .pl(px(dims::SPACE16))
            .child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(12.0))
                    .font_weight(W600)
                    .text_color(palette.text_secondary)
                    .child(SharedString::from(latency_text)),
            )
            .child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(12.0))
                    .text_color(palette.text_tertiary)
                    .child(SharedString::from(" · ")),
            )
            .child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(12.0))
                    .font_weight(W600)
                    .text_color(status_color)
                    .child(SharedString::from(status.label())),
            ),
    );

    let row = div()
        .flex()
        .flex_row()
        .items_center()
        .pt(px(dims::SPACE12))
        .pl(px(dims::SPACE12))
        .pr(px(dims::SPACE8))
        .pb(px(dims::SPACE12))
        .child(info)
        .child(div().w(px(4.0)))
        .child(m3_switch(palette, server.enabled, true))
        .child(div().w(px(4.0)))
        .child(
            div()
                .w(px(dims::ICON_BUTTON_SIZE))
                .h(px(dims::ICON_BUTTON_SIZE))
                .flex()
                .items_center()
                .justify_center()
                .child(icon_glyph(
                    icon::I_MORE_VERT_ROUNDED,
                    20.0,
                    palette.text_secondary,
                )),
        );

    card_surface(palette, CARD_RADIUS, true).child(row)
}

/// 未使用占位。
#[allow(dead_code)]
pub fn _markers() -> gpui::FontWeight {
    W500
}

/// 占位：`theme` 引用保持。
#[allow(dead_code)]
pub fn _theme_marker() -> gpui::Hsla {
    theme::argb(0)
}
