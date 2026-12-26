//! 设置页（宽屏）：账号卡 + 外观 / Windows / 应用 / 网络 / 其他分区。
//!
//! 对应 Flutter `ui/pages/settings/settings_main_page.dart`（宽屏首屏）、
//! `stellaris_grouped_tile.dart`（MD3 设置行）、`stellaris_settings_section.dart`、
//! `section_header.dart`（muted）。
//!
//! 布局策略与服务器/收藏页一致：全部流内 + 显式像素尺寸。行内容（图标 22 主色、
//! 标题 titleMedium w500、副标题 bodyMedium、trailing 开关/chevron、indent 56 分隔线）
//! 逐项对账；设置项的持久化与业务在后续里程碑接入（首版为静态默认值）。

use crate::dashboard::ClickHandler;
use crate::icons;
use crate::palette::{self, text, Argb};
use crate::shell::TAB_BODY_HEIGHT;
use crate::theme;
use crate::tokens::*;
use crate::widgets::{self, h_gap, label, label_ellipsis, v_gap, BorderWidth};
use gpui::{AnyElement, Div, Hsla, IntoElement, ParentElement, SharedString, Styled, div, px};

/// 页头高度：12 + bodySmall 行 16 + 8。
pub const HEADER_HEIGHT: f32 = 36.0;
/// 列表主体高度：516 - 36。
pub const BODY_HEIGHT: f32 = TAB_BODY_HEIGHT - HEADER_HEIGHT;
/// `SectionHeader(muted)` 高度：标题行 20 + 底部 8（左右各 4 并入左右内边距）。
pub const MUTED_HEADER_HEIGHT: f32 = 20.0 + SPACE_8;
/// 有副标题的行高：pt12 + 标题 24 + 2 + 副题 20 + pb12 = 70。
pub const TILE_H_WITH_SUBTITLE: f32 = 12.0 + 24.0 + SPACE_2 + 20.0 + 12.0;
/// 无副标题的行高：pt14 + 标题 24 + pb14 = 52。
pub const TILE_H_PLAIN: f32 = 14.0 + 24.0 + 14.0;

pub struct SettingsView {
    pub username: String,
    pub theme_label: String,
    pub on_edit_profile: ClickHandler,
}

pub fn settings_page(view: SettingsView) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header())
        .child(body(&view))
        .into_any_element()
}

/// `PageHeader`：账号、外观与网络设置。
fn page_header() -> Div {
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
                "账号、外观与网络设置",
                text::BODY_SMALL,
                palette.text_secondary.hsla(),
            )),
        )
}

/// 列表主体：账号卡 + 各分区（超出可视区的部分被裁剪，滚动后续接入）。
fn body(view: &SettingsView) -> Div {
    let mut body = div()
        .w_full()
        .h(px(BODY_HEIGHT))
        .overflow_hidden()
        .flex()
        .flex_col()
        .pl(px(PAGE_PADDING_H_WITH_SIDE_NAV))
        .pr(px(PAGE_PADDING_H))
        .pt(px(SPACE_4))
        .child(account_card(view))
        .child(v_gap(SECTION_GAP));
    body = body
        .child(section("外观"))
        .child(settings_card(vec![grouped_tile(
            icons::PALETTE_OUTLINED,
            "主题",
            Some(view.theme_label.as_str()),
            TileTrailing::Chevron,
        )]))
        .child(v_gap(SECTION_GAP));
    body = body
        .child(section("应用"))
        .child(settings_card(vec![
            grouped_tile(
                icons::WEB_ASSET_OUTLINED,
                "关闭时最小化到托盘",
                Some("点击关闭时最小化到托盘区"),
                TileTrailing::Switch(false),
            ),
            grouped_tile(
                icons::LOGIN_ROUNDED,
                "启动后自动进入房间",
                Some("从收藏中选择要进入的房间"),
                TileTrailing::Switch(false),
            ),
            grouped_tile(
                icons::SYSTEM_UPDATE_OUTLINED,
                "自动检查更新",
                None,
                TileTrailing::Switch(true),
            ),
            grouped_tile(
                icons::SCIENCE_OUTLINED,
                "使用测试版本",
                Some("非专业用户不要开启此选项"),
                TileTrailing::Switch(false),
            ),
            grouped_tile(
                icons::CELEBRATION,
                "节日彩蛋",
                Some("节日当天在首页展示祝福与氛围粒子"),
                TileTrailing::Switch(false),
            ),
            grouped_tile(
                icons::LINK_OFF_ROUNDED,
                "短码分享服务",
                Some("关闭后只用离线邀请链接分享和加入，不连接短码服务器"),
                TileTrailing::Switch(true),
            ),
        ]))
        .child(v_gap(SECTION_GAP));
    body = body
        .child(section("Windows"))
        .child(settings_card(vec![
            grouped_tile(
                icons::POWER_SETTINGS_NEW_OUTLINED,
                "开机启动",
                Some("登录 Windows 后自动启动 Stellaris Game"),
                TileTrailing::Switch(false),
            ),
            grouped_tile(
                icons::ADMIN_PANEL_SETTINGS_OUTLINED,
                "关闭 UAC",
                Some("更改设置后需重启系统生效"),
                TileTrailing::Switch(false),
            ),
        ]))
        .child(v_gap(SECTION_GAP));
    body = body
        .child(section("网络"))
        .child(settings_card(vec![
            grouped_tile(
                icons::GPP_MAYBE_OUTLINED,
                "关闭防火墙",
                Some("当前已开启"),
                TileTrailing::Switch(false),
            ),
            grouped_tile(
                icons::HUB_OUTLINED,
                "禁用 P2P",
                Some("仅通过中继通信，更改后需重启房间生效"),
                TileTrailing::Switch(false),
            ),
            grouped_tile(
                icons::SPEED_OUTLINED,
                "网络测速",
                Some("测试延迟与上下行速度"),
                TileTrailing::Chevron,
            ),
            grouped_tile(
                icons::SETTINGS_ETHERNET_OUTLINED,
                "自动分配虚拟IP",
                Some("关闭后可手动设置虚拟 IP，更改后需重启房间生效"),
                TileTrailing::Switch(true),
            ),
            grouped_tile(
                icons::LAN_OUTLINED,
                "虚拟IPv4地址",
                Some("未设置，点击填写"),
                TileTrailing::Chevron,
            ),
            grouped_tile(
                icons::PUBLIC_OUTLINED,
                "虚拟IPv6地址",
                Some("未设置，点击填写"),
                TileTrailing::Chevron,
            ),
        ]))
        .child(v_gap(SECTION_GAP));
    body = body
        .child(section("其他"))
        .child(settings_card(vec![grouped_tile(
            icons::INFO_OUTLINE_ROUNDED,
            "关于 Stellaris Game",
            None,
            TileTrailing::Chevron,
        )]));
    body
}

/// 账号卡：头像 56 + 昵称列 + chevron（fromLTRB(16,16,12,16)）。
fn account_card(view: &SettingsView) -> Div {
    let palette = theme::palette();
    let scheme = theme::scheme();
    let username = if view.username.trim().is_empty() {
        "玩家"
    } else {
        view.username.trim()
    };
    widgets::card(
        div()
            .w_full()
            .h(px(88.0))
            .pl(px(SPACE_16))
            .pt(px(SPACE_16))
            .pr(px(SPACE_12))
            .pb(px(SPACE_16))
            .flex()
            .items_center()
            .child(
                // AvatarWidget(56, showBorder: false)：primaryContainer 圆底 + 人像图标。
                div()
                    .w(px(56.0))
                    .h(px(56.0))
                    .flex_shrink_0()
                    .rounded(px(28.0))
                    .bg(scheme.primary_container.hsla())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icons::icon(icons::PERSON, 28.0, palette.accent.hsla())),
            )
            .child(h_gap(14.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(label_ellipsis(
                        SharedString::from(username.to_owned()),
                        palette::TextStyleSpec::new(FONT_HEADING, 600.0, 0.15, 24.0 / 16.0),
                        palette.text_primary.hsla(),
                    ))
                    .child(v_gap(3.0))
                    .child(label_ellipsis(
                        "点击修改头像和昵称",
                        text::BODY_SMALL,
                        palette.text_secondary.hsla(),
                    )),
            )
            .child(h_gap(SPACE_12))
            .child(icons::icon(
                icons::CHEVRON_RIGHT_ROUNDED,
                24.0,
                palette.text_secondary.hsla(),
            )),
    )
}

/// `SectionHeader(muted)`：titleSmall w600 textSecondary + 底部 8。
fn section(title: &str) -> Div {
    let palette = theme::palette();
    div()
        .w_full()
        .h(px(MUTED_HEADER_HEIGHT))
        .flex()
        .items_end()
        .pl(px(SPACE_4))
        .pr(px(SPACE_4))
        .child(label(
            format!("{title}"),
            palette::TextStyleSpec::new(FONT_EMPHASIS, 600.0, 0.1, 20.0 / 14.0),
            palette.text_secondary.hsla(),
        ))
}

/// 分组卡片：行 + indent 56 的缩进分隔线（首尾行不带）。
fn settings_card(tiles: Vec<Div>) -> Div {
    let palette = theme::palette();
    let mut card = div().w_full().flex().flex_col();
    let last = tiles.len() - 1;
    for (index, tile) in tiles.into_iter().enumerate() {
        card = card.child(tile);
        if index != last {
            card = card.child(
                div()
                    .w_full()
                    .pl(px(56.0))
                    .child(div().w_full().h(px(1.0)).bg(palette.divider.hsla())),
            );
        }
    }
    widgets::card(card)
}

enum TileTrailing {
    Chevron,
    Switch(bool),
}

/// `StellarisGroupedTile`：主色图标 22 + 标题/副标题列 + trailing + 缩进分隔线。
fn grouped_tile(icon: &'static str, label_text: &str, subtitle: Option<&str>, trailing: TileTrailing) -> Div {
    let palette = theme::palette();
    let height = if subtitle.is_some() {
        TILE_H_WITH_SUBTITLE
    } else {
        TILE_H_PLAIN
    };
    let mut tile = div()
        .w_full()
        .h(px(height))
        .pl(px(SPACE_16))
        .pr(px(SPACE_12))
        .flex()
        .items_center()
        .child(icons::icon(icon, ICON_SIZE, palette.accent.hsla()))
        .child(h_gap(SPACE_16))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_start()
                .child(label_ellipsis(
                    SharedString::from(label_text.to_owned()),
                    palette::TextStyleSpec::new(FONT_HEADING, 500.0, 0.15, 24.0 / 16.0),
                    palette.text_primary.hsla(),
                )),
        );
    if let Some(subtitle_text) = subtitle {
        tile = tile
            .child(v_gap(SPACE_2))
            .child(label_ellipsis(
                SharedString::from(subtitle_text.to_owned()),
                text::BODY_MEDIUM,
                palette.text_secondary.hsla(),
            ));
    }
    tile = tile.child(h_gap(SPACE_12));
    match trailing {
        TileTrailing::Chevron => {
            tile.child(icons::icon(
                icons::CHEVRON_RIGHT_ROUNDED,
                24.0,
                palette.text_secondary.with_alpha(0.65),
            ))
        }
        TileTrailing::Switch(on) => tile.child(m3_switch(on)),
    }
}

/// Material 3 Switch（静止态几何）：轨道 52×32 圆角 16，滑块关 16 / 开 24。
fn m3_switch(on: bool) -> Div {
    let scheme = theme::scheme();
    let track = div()
        .w(px(52.0))
        .h(px(32.0))
        .flex_shrink_0()
        .rounded(px(16.0))
        .flex()
        .items_center();
    if on {
        track
            .bg(scheme.accent.hsla())
            .justify_end()
            .pr(px(SPACE_4))
            .child(
                div()
                    .w(px(24.0))
                    .h(px(24.0))
                    .rounded(px(12.0))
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
                    .w(px(16.0))
                    .h(px(16.0))
                    .rounded(px(8.0))
                    .bg(scheme.outline.hsla()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_page_geometry_matches_flutter() {
        assert_eq!(HEADER_HEIGHT, 36.0);
        assert_eq!(BODY_HEIGHT, 480.0);
        // muted 区头：标题 20 + 底 8。
        assert_eq!(MUTED_HEADER_HEIGHT, 28.0);
        // 有副标题的行 70、无副标题 52。
        assert_eq!(TILE_H_WITH_SUBTITLE, 70.0);
        assert_eq!(TILE_H_PLAIN, 52.0);
    }
}
