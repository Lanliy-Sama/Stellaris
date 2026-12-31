//! 左侧导航与底部导航（上游 `LeftNav` / `BottomNav`）。
//!
//! 几何逐项对账上游 `left_nav.dart`：
//! - 侧栏总宽 92，胶囊左右 inset 12 → 胶囊宽 68；
//! - 单导航项高 64，胶囊内上下留白 10 → 胶囊高 `count*64 + 20`；
//! - 顶部品牌块与底部头像块各 84 高（胶囊正好居中）；
//! - 指示器：`baseWidth = 68-16 = 52`、`baseHeight = 64-10 = 54`，
//!   `center = 10 + position*64 + 32 - direction*64*0.02*speed`；
//! - 拉长/压扁：`stretch = 0.30*liquid*(dragging?1:0.78) + 0.18*speed`，
//!   `squash = 0.14*liquid + 0.10*speed`；
//! - 图标 24（实心/线性交叉淡入 + 选中缩放 `(22+2*sel)/24`），状态点 7×7
//!   `accent` 底 + `card` 1.5 描边，位于图标框右上 (-2,-2)。

use crate::icons::icon;
use crate::liquid::{icon_color, label_color, LiquidIndicator, LiquidNav, Axis};
use crate::theme::{self, dims, Palette};
use crate::util::{W500, W600};
use crate::widgets::glass::glass_capsule;
use crate::widgets::headers::icon_glyph;
use gpui::{
    div, px, canvas, AnyElement, Div, ElementId, Hsla, InteractiveElement, StatefulInteractiveElement, IntoElement, ParentElement, SharedString,
    Stateful, Styled,
};

/// 导航项定义（上游 `NavigationItem`）。
#[derive(Debug, Clone)]
pub struct NavItem {
    pub icon: u32,
    pub active_icon: u32,
    pub label: String,
}

/// 四个默认导航项（上游 Shell `_buildNavigationItems`）。
pub fn default_items() -> Vec<NavItem> {
    vec![
        NavItem {
            icon: icon::I_SPORTS_ESPORTS_OUTLINED,
            active_icon: icon::I_SPORTS_ESPORTS,
            label: "联机".to_string(),
        },
        NavItem {
            icon: icon::I_DNS_OUTLINED,
            active_icon: icon::I_DNS,
            label: "服务器".to_string(),
        },
        NavItem {
            icon: icon::I_BOOKMARK_BORDER_ROUNDED,
            active_icon: icon::I_BOOKMARK_ROUNDED,
            label: "收藏".to_string(),
        },
        NavItem {
            icon: icon::I_SETTINGS_OUTLINED,
            active_icon: icon::I_SETTINGS,
            label: "设置".to_string(),
        },
    ]
}

/// 左侧导航布局常量。
pub mod side {
    /// 单个导航项高度（与底栏胶囊高度一致）。
    pub const ITEM_HEIGHT: f32 = 64.0;
    /// 胶囊内上下留白。
    pub const CAPSULE_PADDING: f32 = 10.0;
    /// 胶囊左右留白（投影空间）。
    pub const CAPSULE_INSET: f32 = 12.0;
    /// 胶囊宽度 = 总宽 - 2*inset = 68。
    pub const CAPSULE_WIDTH: f32 = crate::theme::dims::SIDE_NAV_WIDTH - CAPSULE_INSET * 2.0;
    /// 顶部品牌块与底部头像块高度（相等则胶囊正好居中）。
    pub const CORNER_BLOCK_HEIGHT: f32 = 84.0;
    /// 指示器拉长最大比例。
    pub const MAX_STRETCH: f32 = 0.30;
    /// 拉长时横向压扁最大比例。
    pub const MAX_SQUASH: f32 = 0.14;
}

/// 计算指示器参数（侧栏纵向）。
///
/// 返回 `(LiquidIndicator, render_position)`；`render_position` 用于算每项的
/// selectedness（`1 - |pos - i|` clamp 0..1）。
pub fn side_indicator(nav: &LiquidNav) -> LiquidIndicator {
    let position = nav.render_position();
    let liquid = nav.liquid_amount();
    let speed = nav.velocity_ratio();
    let direction = nav.position.velocity.signum();
    let stretch = side::MAX_STRETCH * liquid * (if nav.dragging { 1.0 } else { 0.78 })
        + 0.18 * speed;
    let squash = side::MAX_SQUASH * liquid + 0.10 * speed;
    let center = side::CAPSULE_PADDING
        + position * side::ITEM_HEIGHT
        + side::ITEM_HEIGHT / 2.0
        - direction * side::ITEM_HEIGHT * 0.02 * speed;
    LiquidIndicator {
        axis: Axis::Vertical,
        center,
        cross_extent: side::CAPSULE_WIDTH - 16.0,
        base_length: side::ITEM_HEIGHT - 10.0,
        length_factor: 1.0 + stretch,
        cross_factor: 1.0 - squash,
        lift: nav.lift_amount(),
    }
}

/// 导航项图标（线性 / 实心交叉淡入 + 选中缩放）。
fn nav_item_icon(
    palette: &Palette,
    item: &NavItem,
    selectedness: f32,
) -> Div {
    let color = icon_color(palette, selectedness);
    let filled = ((selectedness - 0.3) / 0.7).clamp(0.0, 1.0);
    let icon_scale = (22.0 + 2.0 * selectedness) / 24.0;
    let size = 24.0 * icon_scale;

    let mut stack = div()
        .w(px(24.0))
        .h(px(24.0))
        .flex()
        .items_center()
        .justify_center();
    if filled < 0.999 {
        stack = stack.child(
            div()
                .absolute()
                .opacity(1.0 - filled)
                .child(icon_glyph(item.icon, size, color)),
        );
    }
    if filled > 0.001 {
        stack = stack.child(
            div()
                .absolute()
                .opacity(filled)
                .child(icon_glyph(item.active_icon, size, color)),
        );
    }
    stack
}

/// 状态点（7×7，accent 底 + card 1.5 描边，位于图标框右上 (-2,-2)）。
fn status_dot(palette: &Palette) -> Div {
    div()
        .absolute()
        .top(px(-2.0))
        .right(px(-2.0))
        .w(px(7.0))
        .h(px(7.0))
        .rounded(px(3.5))
        .bg(palette.accent)
        .border(px(1.5))
        .border_color(palette.card)
}

/// 单个侧栏导航项（上游 `_SideNavItem`）。
pub fn side_nav_item(
    palette: &Palette,
    item: &NavItem,
    index: usize,
    selectedness: f32,
    show_status_dot: bool,
    on_press: impl Fn(bool, &mut gpui::Window, &mut gpui::App) + 'static,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let label_color = label_color(palette, selectedness);
    let weight = if selectedness >= 0.5 { W600 } else { W500 };

    let mut icon_box = div()
        .relative()
        .w(px(24.0))
        .h(px(24.0))
        .child(nav_item_icon(palette, item, selectedness));
    if show_status_dot {
        icon_box = icon_box.child(status_dot(palette));
    }

    let content = div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(icon_box)
        .child(div().h(px(2.0)))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(11.0))
                .font_weight(weight)
                .text_color(label_color)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(SharedString::from(item.label.clone())),
        );

    let hover_tint = theme::alpha(palette.accent, theme::interaction::HOVER_OPACITY);
    let press_cb = std::rc::Rc::new(on_press);

    div()
        .w(px(side::CAPSULE_WIDTH))
        .h(px(side::ITEM_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(dims::RADIUS_LG))
        .id(ElementId::Name(format!("side-item-{index}").into()))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_tint))
        .on_mouse_down(gpui::MouseButton::Left, {
            let cb = press_cb.clone();
            move |_ev, window, cx| cb(true, window, cx)
        })
        .on_mouse_up(gpui::MouseButton::Left, {
            let cb = press_cb.clone();
            move |_ev, window, cx| cb(false, window, cx)
        })
        .on_click(on_click)
        .child(content)
}

/// 品牌徽标（上游 `_BrandBadge`：56×56, radiusMd 16, shadowSoft blur12 (0,4)）。
pub fn brand_badge(palette: &Palette) -> Div {
    let mut el = div()
        .w(px(56.0))
        .h(px(56.0))
        .rounded(px(dims::RADIUS_MD))
        .overflow_hidden()
        .shadow(crate::widgets::glass::brand_badge_shadow(palette));
    match crate::assets::logo() {
        Some(img) => {
            el = el.child(gpui::img(gpui::ImageSource::Render(img)).size_full());
        }
        None => {
            el = el.bg(palette.accent);
        }
    }
    el
}

/// 左下头像（上游 `LeftNav` 底部：avatar 40 无描边？实际 `AvatarWidget()` 默认 size 40、showBorder true）。
pub fn side_avatar(palette: &Palette, seed: u32, username: &str) -> Div {
    crate::widgets::avatar::avatar_placeholder(palette, seed, username, 40.0, true, 1.0)
}

/// 左侧导航整体（上游 `LeftNav`）。
///
/// 返回一个宽 92、高 100% 的绝对定位层（在 Shell 里用 `absolute` 叠加）。
pub fn left_nav(
    palette: &Palette,
    items: &[NavItem],
    nav: &LiquidNav,
    connected: bool,
    seed: u32,
    username: &str,
    on_select: impl Fn(usize, &mut gpui::Window, &mut gpui::App) + 'static,
    on_press: impl Fn(usize, bool, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Div {
    let count = items.len();
    let position = nav.render_position();
    let indicator = side_indicator(nav);
    let on_select = std::rc::Rc::new(on_select);
    let on_press = std::rc::Rc::new(on_press);

    let indicator_palette = *palette;
    let indicator_el = canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _state, window, _cx| {
            indicator.paint(bounds, window, &indicator_palette);
        },
    )
    .absolute()
    .top(px(0.0))
    .left(px(0.0))
    .size_full();

    let mut item_col = div()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(side::CAPSULE_PADDING));
    for (i, item) in items.iter().enumerate() {
        let selectedness = (1.0 - (position - i as f32).abs()).clamp(0.0, 1.0);
        let show_dot = connected && i == 0;
        let on_click_cb = on_select.clone();
        let on_press_cb = on_press.clone();
        item_col = item_col.child(side_nav_item(
            palette,
            item,
            i,
            selectedness,
            show_dot,
            move |pressed, window, cx| on_press_cb(i, pressed, window, cx),
            move |_ev, window, cx| on_click_cb(i, window, cx),
        ));
    }

    let capsule_h = count as f32 * side::ITEM_HEIGHT + side::CAPSULE_PADDING * 2.0;
    let capsule = glass_capsule(palette, dims::RADIUS_PILL, |b| {
        b.child(
            div()
                .relative()
                .w(px(side::CAPSULE_WIDTH))
                .h(px(capsule_h))
                .child(indicator_el)
                .child(item_col),
        )
    });

    // 顶部品牌块 + 中部胶囊居中 + 底部头像块，三者共用中心线。
    let brand_block = div()
        .h(px(side::CORNER_BLOCK_HEIGHT))
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .child(brand_badge(palette));
    let avatar_block = div()
        .h(px(side::CORNER_BLOCK_HEIGHT))
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            // AvatarWidget(): size 40, 带 1px 边框, primaryContainer 底 + person 图标
            div().p(px(dims::SPACE4)).child(side_avatar(palette, seed, username)),
        );

    div()
        .w(px(dims::SIDE_NAV_WIDTH))
        .h_full()
        .px(px(side::CAPSULE_INSET))
        .flex()
        .flex_col()
        .items_center()
        .child(brand_block)
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .py(px(dims::SPACE12))
                .child(capsule),
        )
        .child(avatar_block)
}

// ---------------------------------------------------------------------------
// 底部导航（窄屏）
// ---------------------------------------------------------------------------

/// 底栏布局常量（上游 `BottomNav`）。
pub mod bottom {
    pub const ITEM_HEIGHT: f32 = 64.0;
    pub const PADDING_H: f32 = 20.0;
    pub const PADDING_TOP: f32 = 12.0;
    pub const PADDING_BOTTOM: f32 = 10.0;
    pub const MAX_STRETCH: f32 = 0.30;
    pub const MAX_SQUASH: f32 = 0.14;
    /// 行动胶囊与导航胶囊间隙。
    pub const TRAILING_GAP: f32 = 12.0;
}

/// 底栏指示器参数（水平）。
pub fn bottom_indicator(nav: &LiquidNav, item_width: f32, bar_height: f32) -> LiquidIndicator {
    let position = nav.render_position();
    let liquid = nav.liquid_amount();
    let speed = nav.velocity_ratio();
    let direction = nav.position.velocity.signum();
    let stretch = bottom::MAX_STRETCH * liquid * (if nav.dragging { 1.0 } else { 0.78 })
        + 0.18 * speed;
    let squash = bottom::MAX_SQUASH * liquid + 0.10 * speed;
    let center = position * item_width + item_width / 2.0
        - direction * item_width * 0.02 * speed;
    LiquidIndicator {
        axis: Axis::Horizontal,
        center,
        cross_extent: bar_height - 12.0,
        base_length: item_width - 12.0,
        length_factor: 1.0 + stretch,
        cross_factor: 1.0 - squash,
        lift: nav.lift_amount(),
    }
}

/// 单个底栏导航项（上游 `_NavItem`）。
fn bottom_nav_item(
    palette: &Palette,
    item: &NavItem,
    index: usize,
    selectedness: f32,
    show_status_dot: bool,
    on_press: impl Fn(bool, &mut gpui::Window, &mut gpui::App) + 'static,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let label_color = label_color(palette, selectedness);
    let weight = if selectedness >= 0.5 { W600 } else { W500 };
    let mut icon_box = div()
        .relative()
        .w(px(24.0))
        .h(px(24.0))
        .child(nav_item_icon(palette, item, selectedness));
    if show_status_dot {
        icon_box = icon_box.child(status_dot(palette));
    }
    let hover_tint = theme::alpha(palette.accent, theme::interaction::HOVER_OPACITY);
    let press_cb = std::rc::Rc::new(on_press);

    div()
        .flex_1()
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .id(ElementId::Name(format!("bottom-item-{index}").into()))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_tint))
        .on_mouse_down(gpui::MouseButton::Left, {
            let cb = press_cb.clone();
            move |_ev, window, cx| cb(true, window, cx)
        })
        .on_mouse_up(gpui::MouseButton::Left, {
            let cb = press_cb.clone();
            move |_ev, window, cx| cb(false, window, cx)
        })
        .on_click(on_click)
        .child(icon_box)
        .child(div().h(px(2.0)))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(11.0))
                .font_weight(weight)
                .text_color(label_color)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(SharedString::from(item.label.clone())),
        )
}

/// 底部悬浮胶囊导航（上游 `BottomNav`）。
pub fn bottom_nav(
    palette: &Palette,
    items: &[NavItem],
    nav: &LiquidNav,
    connected: bool,
    window_width: f32,
    trailing: Option<AnyElement>,
    on_select: impl Fn(usize, &mut gpui::Window, &mut gpui::App) + 'static,
    on_press: impl Fn(usize, bool, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Div {
    let count = items.len().max(1);
    let bar_height = bottom::ITEM_HEIGHT;
    let trailing_width = if trailing.is_some() { bar_height } else { 0.0 };
    let slot_width = if trailing_width > 0.0 {
        trailing_width + bottom::TRAILING_GAP
    } else {
        0.0
    };
    let nav_width = window_width - bottom::PADDING_H * 2.0 - slot_width;
    let item_width = nav_width / count as f32;
    // 标签在窄屏固定宽度下仍可容纳（≥54 且非小窗）。
    let labels_capable = item_width >= 54.0 && window_width >= 320.0;
    let label_progress = if labels_capable {
        ((item_width - 50.0) / 14.0).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let position = nav.render_position();
    let indicator = bottom_indicator(nav, item_width, bar_height);
    let indicator_palette = *palette;
    let indicator_el = canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _state, window, _cx| {
            indicator.paint(bounds, window, &indicator_palette);
        },
    )
    .absolute()
    .top(px(0.0))
    .left(px(0.0))
    .size_full();

    let on_select = std::rc::Rc::new(on_select);
    let on_press = std::rc::Rc::new(on_press);

    let mut row = div().flex().flex_row().w_full().h(px(bar_height));
    for (i, item) in items.iter().enumerate() {
        let selectedness = (1.0 - (position - i as f32).abs()).clamp(0.0, 1.0);
        let show_dot = connected && i == 0;
        let on_click_cb = on_select.clone();
        let on_press_cb = on_press.clone();
        row = row.child(bottom_nav_item(
            palette,
            item,
            i,
            selectedness,
            show_dot && label_progress >= 0.0,
            move |pressed, window, cx| on_press_cb(i, pressed, window, cx),
            move |_ev, window, cx| on_click_cb(i, window, cx),
        ));
    }

    let capsule = div()
        .flex_1()
        .min_w(px(0.0))
        .h(px(bar_height))
        .child(glass_capsule(palette, dims::RADIUS_PILL, |b| {
            b.child(
                div()
                    .relative()
                    .h(px(bar_height))
                    .w_full()
                    .overflow_hidden()
                    .rounded(px(dims::RADIUS_PILL))
                    .child(indicator_el)
                    .child(row),
            )
        }));

    let mut outer = div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .pl(px(bottom::PADDING_H))
        .pr(px(bottom::PADDING_H))
        .pt(px(bottom::PADDING_TOP))
        .pb(px(bottom::PADDING_BOTTOM))
        .child(capsule);

    if let Some(trailing_el) = trailing {
        outer = outer.child(
            div()
                .w(px(slot_width))
                .h(px(bar_height))
                .flex()
                .items_center()
                .justify_end()
                .child(trailing_el),
        );
    }
    outer
}

/// 未使用占位。
#[allow(dead_code)]
pub fn _marker() -> Hsla {
    theme::argb(0)
}

/// 图标常量占位。
#[allow(dead_code)]
pub fn _icon_marker() -> u32 {
    icon::I_SPORTS_ESPORTS
}
