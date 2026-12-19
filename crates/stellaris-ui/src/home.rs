//! 首页（HomePage）：StaggeredGrid 四张 span=2 卡片 + 右下连接 FAB。
//! 度量逐值取自 docs/specs/home.md 与旧版 Svelte/CSS（960×540 下 4 列、卡宽 422、间距 8）。
//!
//! 视图持有共享的 `Entity<AppState>`；每次渲染先取一份快照（[`HomeState`]），
//! 卡片构建函数只读快照，交互通过 [`Actions`] 回调写回状态并持久化。

use crate::icons;
use crate::platform;
use crate::state::{AppState, ConnState, Hitokoto};
use crate::theme::{self, scheme, with_alpha};
use crate::widgets::{
    self, floating_label, home_box, icon_box, icon_btn, outlined_field, switch, text, v_gap,
};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ClickEvent, Context, Entity, IntoElement,
    InteractiveElement, ParentElement, Pixels, Point, Render, SharedString, Size,
    StatefulInteractiveElement, Styled, Window, canvas, div, point, px,
};
use stellaris_core::i18n::tr;
use std::sync::Arc;

/// 首页渲染快照（纯数据，逐值对应旧版各 State 类在首页用到的字段）。
#[derive(Clone, Debug)]
pub struct HomeState {
    pub connection: ConnState,
    pub username: String,
    pub room: Option<String>,
    pub dhcp: bool,
    pub ipv4: String,
    pub disable_p2p: bool,
    pub udp_broadcast_relay: bool,
    pub firewall_on: bool,
    pub app_version: String,
    /// 内核版本号，例如 "2.6.4"。
    pub kernel_number: String,
    /// 平台徽章文字（"Windows" / "Linux" …）；为空则不显示徽章。
    pub platform_name: String,
    pub platform_icon: &'static str,
    pub latest_version: Option<String>,
    pub hitokoto: Hitokoto,
}

impl HomeState {
    fn snapshot(app: &AppState) -> Self {
        let (kernel_number, platform_name, platform_icon) =
            parse_platform_version(&app.kernel_version);
        HomeState {
            connection: app.connection,
            username: app.player_name.clone(),
            room: app.room.clone(),
            dhcp: app.net.dhcp,
            ipv4: app.net.ipv4.clone(),
            disable_p2p: app.net.disable_p2p,
            udp_broadcast_relay: app.net.udp_broadcast_relay,
            firewall_on: app.firewall_on,
            app_version: app.app_version.clone(),
            kernel_number: kernel_number.to_owned(),
            platform_name,
            platform_icon,
            latest_version: app.latest_version.clone(),
            hitokoto: app.hitokoto.clone(),
        }
    }
}

/// 内核版本串 → (版本号, 平台名, 图标)，与旧版 `parsePlatformVersion` 一致：
/// 格式为 `number|platform`；不含 `|` 时整体作为版本号、不显示徽章。
fn parse_platform_version(version: &str) -> (&str, String, &'static str) {
    let Some((number, platform)) = version.split_once('|') else {
        return (version.trim(), String::new(), icons::COMPUTER);
    };
    let platform = platform.trim();
    let name = match platform.to_ascii_lowercase().as_str() {
        "windows" => "Windows",
        "linux" => "Linux",
        "android" => "Android",
        "macos" | "mac" => "macOS",
        "ios" => "iOS",
        other => return (number.trim(), other.to_owned(), icons::COMPUTER),
    };
    let icon = match name {
        "Windows" => icons::WINDOW,
        "Linux" => icons::TERMINAL,
        "Android" => icons::ANDROID,
        _ => icons::COMPUTER,
    };
    (number.trim(), name.to_owned(), icon)
}

type ClickHandler = Arc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// 首页可交互元素的点击回调（由 `Context::listener` 生成）。
#[derive(Clone, Default)]
pub struct Actions {
    pub toggle_p2p: Option<ClickHandler>,
    pub toggle_relay: Option<ClickHandler>,
    pub toggle_firewall: Option<ClickHandler>,
    pub toggle_dhcp: Option<ClickHandler>,
    pub connect: Option<ClickHandler>,
    pub refresh_hitokoto: Option<ClickHandler>,
}

/// 包一层可点击容器（容器尺寸即子元素尺寸）。
fn clickable(
    id: &'static str,
    on_click: &Option<ClickHandler>,
    child: impl IntoElement,
) -> gpui::Stateful<gpui::Div> {
    let element = div().id(id).flex_shrink_0();
    match on_click.clone() {
        Some(on_click) => element
            .cursor_pointer()
            .on_click(move |event, window, cx| on_click(event, window, cx))
            .child(child),
        None => element.child(child),
    }
}

pub struct HomePage {
    pub state: Entity<AppState>,
}

impl HomePage {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        // 状态变化（开关、连接态等）时自动重渲染。
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        HomePage { state }
    }

    fn actions(&self, cx: &mut Context<Self>) -> Actions {
        // 开关类：翻转字段 → 回写 net_config → 通知观察者重渲染。
        let toggle = |cx: &mut Context<Self>, f: fn(&mut AppState)| -> ClickHandler {
            let handler: ClickHandler = Arc::new(cx.listener(
                move |this: &mut HomePage, _event: &ClickEvent, _window, cx| {
                    this.state.update(cx, |state, cx| {
                        f(state);
                        state.persist_net();
                        cx.notify();
                    });
                },
            ));
            handler
        };
        let connect: ClickHandler = Arc::new(cx.listener(
            |this: &mut HomePage, _event: &ClickEvent, _window, cx| {
                this.state.update(cx, |state, cx| {
                    // 网络（astral-core）接入前仅切换可视状态：idle ↔ connecting，connected → idle。
                    state.connection = match state.connection {
                        ConnState::Idle => ConnState::Connecting,
                        ConnState::Connecting | ConnState::Connected => ConnState::Idle,
                    };
                    cx.notify();
                });
            },
        ));
        Actions {
            toggle_p2p: Some(toggle(cx, |s| s.net.disable_p2p = !s.net.disable_p2p)),
            toggle_relay: Some(toggle(cx, |s| {
                s.net.udp_broadcast_relay = !s.net.udp_broadcast_relay
            })),
            toggle_firewall: Some(toggle(cx, |s| s.firewall_on = !s.firewall_on)),
            toggle_dhcp: Some(toggle(cx, |s| s.net.dhcp = !s.net.dhcp)),
            connect: Some(connect),
            refresh_hitokoto: None,
        }
    }
}

impl Render for HomePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::current();
        let st = HomeState::snapshot(self.state.read(cx));
        let actions = self.actions(cx);
        let columns = columns_for(f32::from(window.viewport_size().width));
        let tiles: Vec<AnyElement> = vec![
            user_ip_box(&st, &actions).into_any_element(),
            quick_network_config(&st, &actions).into_any_element(),
            about_home(&st).into_any_element(),
            hitokoto_card(&st, &actions).into_any_element(),
        ];
        div()
            .size_full()
            .relative()
            .bg(t.surface())
            .child(div().size_full().p(px(14.0)).child(masonry(tiles, columns, 2, 8.0)))
            .child(fab_area(&st, &actions))
    }
}

/// 列数（按窗口宽）：≥1200→5；≥900→4；≥600→3；否则 2。
fn columns_for(window_width: f32) -> usize {
    if window_width >= 1200.0 {
        5
    } else if window_width >= 900.0 {
        4
    } else if window_width >= 600.0 {
        3
    } else {
        2
    }
}

/// StaggeredGrid.count 语义：按顺序放置，每块放入使「覆盖列最大高度」最小的起始列
/// （并列取最左，容差 0.5px）。块高在 prepaint 阶段实测。
fn masonry(tiles: Vec<AnyElement>, columns: usize, span: usize, gap: f32) -> impl IntoElement {
    let span = span.min(columns);
    // canvas 的 bounds 同时是 content mask；向外扩 margin 让卡片投影不被裁掉，
    // 卡片原点再加上 margin 抵消，保持与基准一致的位置。
    let margin = widgets::HOME_BOX_SHADOW_MARGIN;
    canvas(
        move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            // 画布各边距各多 margin，但内容区宽度应保持原有可用宽度（不加减 margin），
            // 卡片宽 422 由父级 padding 后的 880 可用宽度算出；坐标另用 margin 补偿。
            let inner_width = f32::from(bounds.size.width);
            let cell_width = (inner_width - gap * (columns as f32 - 1.0)) / columns as f32;
            let tile_width =
                (cell_width * span as f32 + gap * (span as f32 - 1.0)).min(inner_width);
            let mut heights = vec![0.0f32; columns];
            // (投影, 卡片, 卡片原点)：投影先画，再画不透明的卡片盖住中心区域。
            let mut placed: Vec<(AnyElement, AnyElement, Point<Pixels>)> =
                Vec::with_capacity(tiles.len());
            for mut tile in tiles {
                let size = tile.layout_as_root(
                    Size {
                        width: AvailableSpace::Definite(px(tile_width)),
                        height: AvailableSpace::MinContent,
                    },
                    window,
                    cx,
                );
                let width = f32::from(size.width);
                let height = f32::from(size.height);
                let mut best_col = 0usize;
                let mut best_top = f32::INFINITY;
                for start in 0..=(columns - span) {
                    let top = heights[start..start + span]
                        .iter()
                        .cloned()
                        .fold(f32::NEG_INFINITY, f32::max);
                    if top < best_top - 0.5 {
                        best_top = top;
                        best_col = start;
                    }
                }
                if !best_top.is_finite() {
                    best_top = 0.0;
                }
                for slot in &mut heights[best_col..best_col + span] {
                    *slot = best_top + height + gap;
                }
                let origin = bounds.origin
                    + point(
                        px(margin + best_col as f32 * (cell_width + gap)),
                        px(margin + best_top),
                    );
                // 卡片投影：按实测尺寸生成 CSS box-shadow 图层（SVG 高斯模糊）。
                let mut shadow = widgets::box_shadow_svg(
                    width,
                    height,
                    8.0,
                    &widgets::HOME_BOX_SHADOWS,
                    margin,
                )
                .into_any_element();
                shadow.layout_as_root(
                    Size {
                        width: AvailableSpace::Definite(px(width + 2.0 * margin)),
                        height: AvailableSpace::Definite(px(height + 2.0 * margin)),
                    },
                    window,
                    cx,
                );
                shadow.prepaint_at(origin - point(px(margin), px(margin)), window, cx);
                tile.prepaint_at(origin, window, cx);
                placed.push((shadow, tile, origin));
            }
            placed
        },
        |_bounds: Bounds<Pixels>,
         mut placed: Vec<(AnyElement, AnyElement, Point<Pixels>)>,
         window: &mut Window,
         cx: &mut App| {
            for (shadow, tile, _origin) in placed.iter_mut() {
                shadow.paint(window, cx);
                tile.paint(window, cx);
            }
        },
    )
    // 画布比内容区每边大 margin，给阴影留出绘制空间（坐标已在内部补偿）。
    .size_full()
    .p(px(margin))
    .m(px(-margin))
}

/// 标题行 + 右侧自适应占位 + 可选尾部元素。
fn title_row(
    icon_path: &str,
    title: impl Into<SharedString>,
    trailing: Option<AnyElement>,
) -> gpui::Div {
    let t = theme::current();
    // 标题行高度随内容增长（HitokotoCard 的刷新按钮为 40px），最小 22px（图标）。
    let mut row = div().flex().items_center().gap(px(8.0)).min_h(px(22.0)).w_full();
    row = row
        .child(icons::icon(icon_path, 22.0, t.primary()))
        .child(text(title, 18.0, 20.0, t.on_surface(), false));
    if let Some(trailing) = trailing {
        row = row.child(widgets::spacer()).child(trailing);
    }
    row
}

// ---------------------------------------------------------------- UserIpBox

fn user_ip_box(st: &HomeState, actions: &Actions) -> gpui::Div {
    let t = theme::current();
    let s = *scheme();
    let is_idle = st.connection == ConnState::Idle;
    let is_connected = st.connection == ConnState::Connected;

    let locked = (!is_idle).then(|| {
        div()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(12.0))
            .bg(t.secondary_container())
            .child(text(tr("locked"), 12.0, 16.0, t.on_secondary_container(), false))
            .into_any_element()
    });

    // 用户名输入框：prefix person(primary) + 浮动标签 + 值；非 idle 禁用。
    let username_field = outlined_field(!is_idle)
        .relative()
        .child(widgets::field_prefix(icons::PERSON, t.primary()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .relative()
                .child(
                    div().size_full().px(px(12.0)).py(px(12.0)).child(text(
                        // 值非空显示值（禁用时 onSurface@38%），否则显示占位提示（onSurfaceVariant）。
                        if st.username.is_empty() { tr("username_hint") } else { st.username.clone() },
                        16.0,
                        24.0,
                        if st.username.is_empty() {
                            t.on_surface_variant()
                        } else if is_idle {
                            t.on_surface()
                        } else {
                            with_alpha(s.on_surface, 0.38)
                        },
                        false,
                    )),
                )
                .child(floating_label(tr("username"), t.on_surface_variant(), -9.0)),
        );

    // 房间选择器：InkWell + InputDecorator。
    let room_label_color =
        if is_idle { t.on_surface_variant() } else { with_alpha(s.on_surface, 0.38) };
    let room_value_color =
        if is_connected { with_alpha(s.on_surface, 0.38) } else { t.on_surface() };
    let room_border = if is_idle { t.outline() } else { with_alpha(s.on_surface, 0.12) };
    let room_value: SharedString = match &st.room {
        Some(name) => name.clone().into(),
        None => tr("select_room_hint").into(),
    };
    let room_field = div()
        .w_full()
        .h(px(50.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(room_border)
        .flex()
        .items_center()
        .child(widgets::field_prefix(icons::APARTMENT, t.primary()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .relative()
                .px(px(12.0))
                .py(px(12.0))
                .child(floating_label(tr("select_room"), room_label_color, -8.0))
                .child(text(room_value, 16.0, 24.0, room_value_color, false)),
        )
        .child(widgets::field_suffix(icons::MENU, t.primary()));

    // 虚拟 IP 行：高 60，输入框 + 8 + [Switch + 自动/手动]。
    let ip_disabled = st.dhcp || !is_idle;
    let ip_field = outlined_field(ip_disabled)
        .relative()
        .child(widgets::field_prefix(icons::LAN, t.primary()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .relative()
                .child(
                    div().size_full().px(px(12.0)).py(px(12.0)).child(text(
                        if st.ipv4.is_empty() { tr("virtual_network_ip_hint") } else { st.ipv4.clone() },
                        16.0,
                        24.0,
                        if st.ipv4.is_empty() { t.on_surface_variant() } else { with_alpha(s.on_surface, 0.38) },
                        false,
                    )),
                )
                .child(floating_label(tr("virtual_network_ip"), t.on_surface_variant(), -9.0)),
        );
    let ip_row = div()
        .w_full()
        .h(px(60.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(div().flex_1().min_w_0().child(ip_field))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .child(clickable("sw-dhcp", &actions.toggle_dhcp, switch(st.dhcp, false, false)))
                .child(text(
                    if st.dhcp { tr("automatic") } else { tr("manual") },
                    12.0,
                    16.0,
                    t.on_surface(),
                    false,
                )),
        );

    let tail: AnyElement = if st.dhcp {
        div()
            .mt(px(8.0))
            .child(text(tr("auto_assign_ip_notice"), 12.0, 16.0, t.on_surface(), false))
            .into_any_element()
    } else {
        v_gap(12.0).into_any_element()
    };

    home_box()
        .flex()
        .flex_col()
        .items_start()
        .child(title_row(icons::PERSON, tr("user_info"), locked))
        .child(v_gap(14.0))
        .child(username_field)
        .child(v_gap(14.0))
        .child(room_field)
        .child(v_gap(9.0))
        .child(ip_row)
        .child(tail)
}

// -------------------------------------------------------- QuickNetworkConfig

/// 开关行：图标盒 + 12 + 文本列 + 8 + Switch；容器 r8、p12、outline@20% 描边、
/// surfaceContainerHighest@30% 底。
fn switch_row(
    id: &'static str,
    icon_path: &str,
    on: bool,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    top: f32,
    on_toggle: &Option<ClickHandler>,
) -> gpui::Div {
    let t = theme::current();
    let s = *scheme();
    div()
        .w_full()
        .flex()
        .items_center()
        .p(px(12.0))
        .mt(px(top))
        .rounded(px(8.0))
        .border_1()
        .border_color(with_alpha(s.outline, 0.2))
        .bg(with_alpha(s.surface_container_highest, 0.30))
        .child(icon_box(icon_path, on))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .ml(px(12.0))
                .flex()
                .flex_col()
                .items_start()
                .child(text(title, 15.0, 22.0, t.on_surface(), false))
                .child(div().mt(px(2.0)).child(text(
                    subtitle,
                    12.0,
                    16.0,
                    with_alpha(s.on_surface, 0.6),
                    false,
                ))),
        )
        .child(div().ml(px(8.0)).child(clickable(id, on_toggle, switch(on, false, false))))
}

fn quick_network_config(st: &HomeState, actions: &Actions) -> gpui::Div {
    let mut card = home_box()
        .flex()
        .flex_col()
        .items_start()
        .child(title_row(icons::TUNE, "快捷网络配置", None))
        .child(switch_row(
            "sw-p2p",
            icons::ROUTE,
            st.disable_p2p,
            "强制中转",
            "禁用P2P直连，所有流量经服务器中转",
            14.0,
            &actions.toggle_p2p,
        ));
    if platform::is_windows() {
        card = card
            .child(switch_row(
                "sw-relay",
                icons::SETTINGS_INPUT_ANTENNA,
                st.udp_broadcast_relay,
                "广播转发",
                "Windows：将局域网 UDP 广播转发到虚拟网（通常需管理员权限）",
                8.0,
                &actions.toggle_relay,
            ))
            .child(switch_row(
                "sw-firewall",
                icons::SHIELD,
                st.firewall_on,
                tr("firewall"),
                if st.firewall_on { tr("firewall_enabled") } else { tr("firewall_disabled") },
                8.0,
                &actions.toggle_firewall,
            ));
    }
    card
}

// ---------------------------------------------------------------- AboutHome

fn about_home(st: &HomeState) -> gpui::Div {
    let t = theme::current();
    let has_new = st
        .latest_version
        .as_deref()
        .map(|v| !v.is_empty())
        .unwrap_or(false);
    let mut software = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .mt(px(16.0))
        .child(icons::icon(icons::SMARTPHONE, 20.0, t.primary()))
        .child(text(format!("{}:", tr("software_version")), 14.0, 20.0, t.on_surface(), true))
        .child(text(st.app_version.clone(), 14.0, 20.0, t.secondary(), false));
    if has_new {
        software = software.child(icons::icon(icons::ARROW_UPWARD, 16.0, t.primary()));
    }
    let mut kernel = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .mt(px(4.0))
        .child(icons::icon(st.platform_icon, 20.0, t.primary()))
        .child(text(format!("{}:", tr("kernel_version")), 14.0, 20.0, t.on_surface(), true))
        .child(text(st.kernel_number.clone(), 14.0, 20.0, t.secondary(), false));
    // 平台徽章：padding h6 v2、primaryContainer 底、r4、文字 12 onPrimaryContainer。
    if !st.platform_name.is_empty() {
        kernel = kernel.child(
            div()
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(t.primary_container())
                .child(text(st.platform_name.clone(), 12.0, 16.0, t.on_primary_container(), false)),
        );
    }
    home_box()
        .flex()
        .flex_col()
        .items_start()
        .child(title_row(icons::INFO, tr("about"), None))
        .child(software)
        .child(kernel)
}

// -------------------------------------------------------------- HitokotoCard

fn hitokoto_card(st: &HomeState, _actions: &Actions) -> gpui::Div {
    let t = theme::current();
    let s = *scheme();
    let refresh = icon_btn(icons::REFRESH, 18.0, t.primary()).into_any_element();
    let content: AnyElement = match &st.hitokoto {
        Hitokoto::Loading => div()
            .mt(px(16.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(widgets::progress_ring(16.0, t.primary()))
            .child(text("加载中...", 14.0, 20.0, with_alpha(s.on_surface, 0.6), false))
            .into_any_element(),
        Hitokoto::Loaded { text: quote, from } => div()
            .mt(px(16.0))
            .flex()
            .flex_col()
            .items_start()
            .w_full()
            .child(text(quote.clone(), 14.0, 14.0 * 1.4, t.on_surface(), false))
            .child(div().mt(px(6.0)).child(text(
                format!("—— {from}"),
                12.0,
                16.0,
                with_alpha(s.on_surface, 0.6),
                false,
            )))
            .into_any_element(),
        Hitokoto::Failed(message) => div()
            .mt(px(16.0))
            .child(text(*message, 14.0, 20.0, with_alpha(s.on_surface, 0.6), false))
            .into_any_element(),
    };
    home_box()
        .flex()
        .flex_col()
        .items_start()
        .child(title_row(icons::FORMAT_QUOTE, "一言", Some(refresh)))
        .child(content)
}

// ------------------------------------------------------------ ConnectButton

fn fab_area(st: &HomeState, actions: &Actions) -> gpui::Div {
    let t = theme::current();
    let (width, bg, fg, icon_path, label): (f32, gpui::Hsla, gpui::Hsla, &str, &str) =
        match st.connection {
            ConnState::Idle => (100.0, t.primary(), t.on_primary(), icons::POWER_SETTINGS_NEW, "连接"),
            ConnState::Connecting => (180.0, t.error(), t.on_error(), icons::CLOSE, "点击取消"),
            ConnState::Connected => (180.0, t.tertiary(), t.on_tertiary(), icons::LINK, "已连接"),
        };
    let progress: AnyElement = if st.connection == ConnState::Connecting {
        div().h(px(14.0)).w(px(180.0)).flex().items_end()
            .child(div().h(px(6.0)).w(px(180.0)).mb(px(8.0)).rounded(px(3.0)).bg(t.surface_container_highest()))
            .into_any_element()
    } else {
        div().h(px(14.0)).w(px(180.0)).into_any_element()
    };
    // 外层无内边距：绝对定位的投影图层相对它的左上角定位，不受 FAB 的 2px 内边距影响。
    let fab_body = div()
        .h(px(60.0))
        .w(px(width))
        .rounded(px(16.0))
        .bg(bg)
        .px(px(2.0))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .child(icons::icon(icon_path, 24.0, fg))
        .child(text(label, 16.0, 20.0, fg, false));
    let fab = div()
        .relative()
        .flex_shrink_0()
        .child(widgets::box_shadow_overlay(
            width,
            60.0,
            16.0,
            &widgets::FAB_SHADOWS,
            widgets::FAB_SHADOW_MARGIN,
        ))
        .child(fab_body);
    div()
        .absolute()
        .right(px(16.0))
        .bottom(px(16.0))
        .p(px(16.0))
        .flex()
        .justify_end()
        .items_end()
        .child(
            div().flex().flex_col().items_end().justify_end()
                // 进度槽：180×14，仅 connecting 时显示进度条。
                .child(progress)
                .child(clickable("fab-connect", &actions.connect, fab)),
        )
}
