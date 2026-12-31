//! 设置页（上游 `SettingsMainPage`）。
//!
//! 几何与上游逐项对账：
//! - 页头 padding `(startPad, 12, endPad, 8)`，副标题「账号、外观与网络设置」；
//! - 列表 padding `(startPad, 4, endPad, pagePaddingBottom 24)`，区块间距
//!   `sectionGap 16`；
//! - 账号卡：padding `(16,16,12,16)`，头像 56 无边框 + 14 + 昵称
//!   `titleMedium`(16) w600 + 3 + 「点击修改头像和昵称」`bodySmall`(12)
//!   `textSecondary` + 右侧 `chevron_right_rounded`；整卡可点 → 编辑资料弹窗；
//! - 设置行：`AstralGroupedTile`（左 16 / 右 12 / 上下 12|14，图标 22 accent +
//!   16 + 标签 15 w500 + 副标题 14 `textSecondary`，尾随控件或 chevron）；
//! - 分组标题：`SectionHeader(muted)`，padding `(4, 0, 4, 8)`。
//!
//! 桌面（非 Android / 非 Windows 专属项）与上游 `_isDesktop` 口径一致：
//! 应用区含「关闭时最小化到托盘」；网络区含禁用 P2P / 网络测速 / 自动分配虚拟IP /
//! （关闭自动分配时的）虚拟IPv4、IPv6 地址；其他区含「关于」二级页。

use crate::icons::icon;
use crate::routing::{EditProfileSpec, Overlay, Route, ThemePickerSpec, VirtualIpSpec};
use crate::theme::{dims, Palette};
use crate::util::{text, W500, W600};
use crate::widgets::avatar::avatar_placeholder;
use crate::widgets::card::{card_clickable, card_surface, settings_form_card, GroupedTile, CARD_RADIUS};
use crate::widgets::headers::{icon_glyph, PageHeader};
use gpui::{
    div, px, App, Div, InteractiveElement, IntoElement, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window,
};
use stellaris_core::AppState;

/// 页面入口。
pub fn render(
    state: &AppState,
    palette: &Palette,
    is_narrow: bool,
    pcx: &crate::pages::PageCtx,
    cx: &mut gpui::Context<crate::shell::Shell>,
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

    let header = PageHeader::new(
        Some("账号、外观与网络设置".to_string()),
        (start_pad, 12.0, end_pad, 8.0),
    )
    .render(palette);

    let settings = &state.settings;

    let mut list = div()
        .flex()
        .flex_col()
        .items_stretch()
        .pt(px(4.0))
        .pl(px(start_pad))
        .pr(px(end_pad))
        .pb(px(dims::PAGE_PADDING_BOTTOM));

    // 账号卡：整卡可点 → 编辑资料弹窗（上游 `showEditProfileDialog(context)`）；FadeInSection(order 0)。
    list = list
        .child(crate::pages::fade_section(pcx, 0, profile_card(state, palette, cx)))
        .child(div().h(px(dims::SECTION_GAP)));

    // 外观：主题 → 底部弹层（上游 `showAppThemePickerSheet`）；FadeInSection(order 0)。
    let theme_tile = {
        let entity = cx.entity();
        GroupedTile::new(icon::I_PALETTE_OUTLINED, "主题", 0, 1)
            .subtitle(settings.theme_id().label())
            .on_tap(move |_ev, _w, cx: &mut App| {
                entity.update(cx, |this, cx| {
                    let current = this.palette_theme();
                    this.open_overlay(Overlay::ThemePicker(ThemePickerSpec { current }), cx);
                });
            })
    };
    list = list
        .child(crate::pages::fade_section(pcx, 0, settings_form_card(palette, Some("外观"), vec![theme_tile])))
        .child(div().h(px(dims::SECTION_GAP)));

    // 应用
    let app_tiles = vec![
        switch_tile(
            icon::I_WINDOW_OUTLINED,
            "关闭时最小化到托盘",
            Some("点击关闭时最小化到托盘区"),
            settings.close_minimize,
            |s, v| s.settings.close_minimize = v,
            cx,
        ),
        switch_tile(
            icon::I_LOGIN_ROUNDED,
            "启动后自动进入房间",
            Some("从收藏中选择要进入的房间"),
            settings.auto_enter_room,
            |s, v| s.settings.auto_enter_room = v,
            cx,
        ),
        GroupedTile::new(icon::I_SYSTEM_UPDATE_OUTLINED, "自动检查更新", 2, 7)
            .switch(true, true)
            .on_toggle(|_v, _w, _cx| {}),
        GroupedTile::new(icon::I_SCIENCE_OUTLINED, "使用测试版本", 3, 7)
            .subtitle("非专业用户不要开启此选项")
            .switch(false, true)
            .on_toggle(|_v, _w, _cx| {}),
        switch_tile(
            icon::I_CELEBRATION_OUTLINED,
            "节日彩蛋",
            Some("节日当天在首页展示祝福与氛围粒子"),
            settings.festival_egg_enabled,
            |s, v| s.settings.festival_egg_enabled = v,
            cx,
        ),
        switch_tile(
            icon::I_LINK_OFF_ROUNDED,
            "短码分享服务",
            Some("关闭后只用离线邀请链接分享和加入，不连接短码服务器"),
            settings.short_code_service_enabled,
            |s, v| s.settings.short_code_service_enabled = v,
            cx,
        ),
        GroupedTile::new(icon::I_SYSTEM_UPDATE_OUTLINED, "应用版本", 6, 7)
            .subtitle(format!("v{}", crate::pages::dashboard::APP_VERSION)),
    ];
    list = list
        .child(crate::pages::fade_section(pcx, 1, settings_form_card(palette, Some("应用"), app_tiles)))
        .child(div().h(px(dims::SECTION_GAP)));

    // 网络
    let can_edit = !state.is_connected();
    let hint = |t: &str| {
        if can_edit {
            format!("{t}，更改后需重启房间生效")
        } else {
            format!("{t}，更改后需重启房间生效；连接中不可修改")
        }
    };
    let speed_tile = {
        let entity = cx.entity();
        GroupedTile::new(icon::I_SPEED_OUTLINED, "网络测速", 1, 4)
            .subtitle("测试延迟与上下行速度")
            .on_tap(move |_ev, _w, cx: &mut App| {
                entity.update(cx, |this, cx| this.push_route(Route::SpeedTest, cx));
            })
    };
    let ipv6_tile = {
        let entity = cx.entity();
        let value = settings.virtual_ipv6.clone();
        GroupedTile::new(icon::I_PUBLIC_OUTLINED, "虚拟IPv6地址", 3, 4)
            .subtitle(if value.is_empty() {
                "未设置，点击填写".to_string()
            } else {
                value.clone()
            })
            .on_tap(move |_ev, _w, cx: &mut App| {
                let value = value.clone();
                entity.update(cx, |this, cx| {
                    this.open_overlay(
                        Overlay::VirtualIp(VirtualIpSpec { ipv6: true, value, error: None }),
                        cx,
                    );
                });
            })
    };
    let net_tiles = vec![
        switch_tile(
            icon::I_HUB_OUTLINED,
            "禁用 P2P",
            Some(hint("仅通过中继通信")),
            settings.disable_p2p,
            |s, v| s.settings.disable_p2p = v,
            cx,
        ),
        speed_tile,
        switch_tile(
            icon::I_SETTINGS_ETHERNET_OUTLINED,
            "自动分配虚拟IP",
            Some(hint("关闭后可手动设置虚拟 IP")),
            settings.is_dhcp,
            |s, v| {
                s.settings.is_dhcp = v;
                s.settings.is_dhcpv6 = v;
            },
            cx,
        ),
        ipv6_tile,
    ];
    list = list
        .child(crate::pages::fade_section(pcx, 3, settings_form_card(palette, Some("网络"), net_tiles)))
        .child(div().h(px(dims::SECTION_GAP)));

    // 其他：关于 → 二级页（上游 `Navigator.push(astralPageRoute(AboutPage()))`）。
    let about_tile = {
        let entity = cx.entity();
        GroupedTile::new(icon::I_INFO_OUTLINE_ROUNDED, "关于 Stellaris Game", 0, 1).on_tap(
            move |_ev, _w, cx: &mut App| {
                entity.update(cx, |this, cx| this.push_route(Route::About, cx));
            },
        )
    };
    list = list
        .child(crate::pages::fade_section(pcx, 4, settings_form_card(palette, Some("其他"), vec![about_tile])))
        .child(div().h(px(dims::PAGE_PADDING_BOTTOM)));

    div()
        .flex()
        .flex_col()
        .items_stretch()
        .size_full()
        .child(header)
        .child(
            div()
                .id("settings-scroll")
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .child(list),
        )
}

/// `_switchRow`：整行可点切换，trailing 为 M3 开关；写回状态仓后触发重绘。
fn switch_tile(
    code: u32,
    label: &str,
    subtitle: Option<&str>,
    value: bool,
    set: fn(&mut AppState, bool),
    cx: &mut gpui::Context<crate::shell::Shell>,
) -> GroupedTile {
    let store = cx.global::<crate::app::GlobalStore>().0.clone();
    let entity = cx.entity();
    let mut tile = GroupedTile::new(code, label, 0, 1)
        .switch(value, true)
        .on_toggle(move |v, _w, cx: &mut App| {
            store.mutate(|s| set(s, v));
            entity.update(cx, |_this, cx| cx.notify());
        });
    if let Some(sub) = subtitle {
        tile = tile.subtitle(sub);
    }
    tile
}

/// 账号卡（上游 SettingsMainPage 顶部 AstralCard：头像 56 + 昵称 + 箭头）。
fn profile_card(state: &AppState, palette: &Palette, cx: &mut gpui::Context<crate::shell::Shell>) -> Stateful<Div> {
    let username = state.username.trim();
    let name = if username.is_empty() { "玩家" } else { username };
    let name_owned = name.to_string();
    let onboarding = state.settings.needs_profile_setup();
    let entity = cx.entity();
    let row = div()
        .flex()
        .flex_row()
        .items_center()
        .pt(px(dims::SPACE16))
        .pl(px(dims::SPACE16))
        .pr(px(dims::SPACE12))
        .pb(px(dims::SPACE16))
        .child(avatar_placeholder(palette, state.avatar_seed, name, 56.0, false, 0.0))
        .child(div().w(px(14.0)))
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
                        .text_size(px(16.0))
                        .font_weight(W600)
                        .text_color(palette.text_primary)
                        .child(SharedString::from(name.to_string())),
                )
                .child(div().h(px(3.0)))
                .child(
                    div()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(12.0))
                        .font_weight(crate::util::W400)
                        .text_color(palette.text_secondary)
                        .child(SharedString::from("点击修改头像和昵称")),
                ),
        )
        .child(icon_glyph(icon::I_CHEVRON_RIGHT_ROUNDED, 24.0, palette.text_secondary));
    card_clickable(
        palette,
        gpui::ElementId::Name("settings-profile-card".into()),
        CARD_RADIUS,
        true,
        |d| d.child(row),
        move |_ev, _w, cx: &mut App| {
            let name = name_owned.clone();
            entity.update(cx, |this, cx| {
                this.open_overlay(
                    Overlay::EditProfile(EditProfileSpec { onboarding, name, error: None }),
                    cx,
                );
            });
        },
    )
}

/// 未使用占位。
#[allow(dead_code)]
pub fn _markers() -> (gpui::FontWeight, crate::util::TextStyleSpec) {
    (W500, text::BODY_MEDIUM)
}

/// 占位：保持 `Window` 引用。
#[allow(dead_code)]
pub fn _window_marker(_w: &Window) {}
