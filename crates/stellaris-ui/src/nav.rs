//! 宽屏侧栏：纵向悬浮玻璃胶囊导航 + 顶部品牌 + 底部头像。
//!
//! 对应 Flutter `ui/widgets/navigation/left_nav.dart` 与 `liquid_nav.dart`：
//! 选中指示器由弹簧驱动，在两项之间被纵向拉长、横向压扁，并按速度做非对称拖尾。

use crate::icons::{self, NAV_ICONS};
use crate::motion::{self, SpringDescription, SpringSimulation, SPRING_TAP};
use crate::paint::Shadow;
use crate::palette::{self, Argb};
use crate::theme;
use crate::tokens::*;
use crate::widgets::{self, BorderWidth, label};
use gpui::{
    Animation, AnimationExt, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, SharedString, Stateful, StatefulInteractiveElement,
    Styled, StyledImage, div, img, linear_color_stop, linear_gradient, px,
};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 单个导航项高度（与底栏胶囊高度一致）。
pub const ITEM_HEIGHT: f32 = 64.0;
/// 胶囊内上下留白。
pub const CAPSULE_PADDING: f32 = 10.0;
/// 胶囊左右留白：只给投影留一点空间，胶囊保持原宽度。
pub const CAPSULE_INSET: f32 = 12.0;
/// 胶囊宽度：侧栏总宽去掉两侧的投影留白。
pub const CAPSULE_WIDTH: f32 = SIDE_NAV_WIDTH - CAPSULE_INSET * 2.0;
/// 顶部品牌与底部头像各占的高度。
pub const CORNER_BLOCK_HEIGHT: f32 = 84.0;

/// 指示器被拉长的最大比例（位于两项正中间时）。
const MAX_STRETCH: f32 = 0.30;
/// 拉长时横向被压扁的最大比例（体积守恒）。
const MAX_SQUASH: f32 = 0.14;
const MAX_DRAG_VELOCITY: f32 = 6.0;
const MAX_OVERSCROLL: f32 = 0.18;

/// 一级导航标签，顺序与 Flutter `Shell._buildNavigationItems` 一致。
pub const NAV_LABELS: [&str; 4] = ["联机", "服务器", "收藏", "设置"];

pub type ClickHandler = Arc<dyn Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App)>;
/// 选中第 `index` 项。
pub type SelectHandler = Arc<dyn Fn(usize, &mut gpui::Window, &mut gpui::App)>;

/// 液态导航物理状态（`LiquidNavController`）：位置与速度以「项」为单位。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Liquid {
    pub count: usize,
    pub current: usize,
    /// 当前这段弹簧运动的起点 / 初速度 / 目标。
    pub from: f32,
    pub velocity: f32,
    pub target: f32,
    pub spring: SpringDescription,
    pub started: Instant,
    /// 每次重新起跳 +1，用作动画元素 id，让 GPUI 从头播放这一段。
    pub epoch: u64,
    /// 系统「减少动态效果」：快速收敛，不做回弹。
    pub reduce_motion: bool,
}

impl Liquid {
    pub fn new(count: usize, index: usize, reduce_motion: bool) -> Self {
        let target = index.min(count.saturating_sub(1)) as f32;
        Liquid {
            count,
            current: index,
            from: target,
            velocity: 0.0,
            target,
            spring: SPRING_TAP,
            started: Instant::now(),
            epoch: 0,
            reduce_motion,
        }
    }

    pub fn max_index(&self) -> f32 {
        self.count.saturating_sub(1) as f32
    }

    /// 当前这段弹簧（从 `from` / `velocity` 起跳趋向 `target`）。
    pub fn simulation(&self) -> SpringSimulation {
        SpringSimulation::new(self.spring, self.from, self.target, self.velocity)
    }

    fn elapsed(&self, now: Instant) -> f32 {
        now.saturating_duration_since(self.started).as_secs_f32()
    }

    /// 外部切换选中项（`updateSelection`）：从中断处的位置与速度续上新的弹簧。
    pub fn select(&mut self, index: usize, now: Instant) {
        let target = index.min(self.count.saturating_sub(1)) as f32;
        self.current = index;
        if target == self.target {
            return;
        }
        let simulation = self.simulation();
        let elapsed = self.elapsed(now);
        self.from = simulation.x(elapsed);
        self.velocity = simulation.dx(elapsed);
        self.target = target;
        self.spring = if self.reduce_motion {
            motion::SPRING_REDUCED
        } else {
            motion::liquid_spring((target - self.from).abs(), self.velocity)
        };
        self.started = now;
        self.epoch += 1;
    }

    /// 指示器实际绘制位置：给弹簧过冲留一点余量，但别让它跑太远。
    pub fn render_position(position: f32, max_index: f32) -> f32 {
        position.clamp(-MAX_OVERSCROLL - 0.07, max_index + MAX_OVERSCROLL + 0.07)
    }

    /// 离最近一项的距离：0 正好落在项上，1 最大拉伸。
    pub fn liquid_amount(render_position: f32) -> f32 {
        let gap = (render_position - render_position.round()).abs();
        (gap / 0.5).clamp(0.0, 1.0)
    }

    /// 当前速度占最大拖拽速度的比例。
    pub fn velocity_ratio(velocity: f32) -> f32 {
        (velocity.abs() / MAX_DRAG_VELOCITY).clamp(0.0, 1.0)
    }
}

pub struct LeftNav {
    pub liquid: Liquid,
    pub on_select: SelectHandler,
    pub on_avatar: ClickHandler,
}

/// 宽屏侧栏：品牌 84 / 弹囊居中 / 头像 84，三者共用一条中心线。
pub fn left_nav(nav: LeftNav) -> impl IntoElement {
    let count = nav.liquid.count;
    let capsule_height = count as f32 * ITEM_HEIGHT + CAPSULE_PADDING * 2.0;
    let avatar = Arc::clone(&nav.on_avatar);
    div()
        .absolute()
        .top_0()
        .left_0()
        .bottom_0()
        .w(px(SIDE_NAV_WIDTH))
        .px(px(CAPSULE_INSET))
        .flex()
        .flex_col()
        .child(div().h(px(CORNER_BLOCK_HEIGHT)).flex().items_center().justify_center().child(brand_badge()))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .child(div().py(px(SPACE_12)).child(widgets::glass_capsule(
                    CAPSULE_WIDTH,
                    capsule_height,
                    capsule_content_animated(nav.liquid, nav.on_select),
                ))),
        )
        .child(
            div()
                .h(px(CORNER_BLOCK_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .id("nav-avatar")
                        .p(px(SPACE_4))
                        .rounded(px(RADIUS_LG))
                        .hover(|style| style.bg(theme::scheme().hover))
                        .cursor_pointer()
                        .on_click(move |event, window, cx| avatar(event, window, cx))
                        .child(avatar_widget(40.0)),
                ),
        )
}

/// `_BrandBadge`：56×56、圆角 16、轻阴影、Logo 等比裁切铺满。
fn brand_badge() -> Div {
    let badge = div()
        .size(px(56.0))
        .rounded(px(RADIUS_MD))
        .overflow_hidden()
        .child(img(crate::assets::logo()).size_full().object_fit(ObjectFit::Cover));
    widgets::shadowed(
        RADIUS_MD,
        &[Shadow::new(0.0, 4.0, 12.0, theme::palette().shadow_soft)],
        badge,
    )
}

/// `AvatarWidget` 默认形态：圆形、primaryContainer 底、1px outline 描边、人形图标（size/2）。
pub fn avatar_widget(size: f32) -> Div {
    let scheme = theme::scheme();
    div()
        .size(px(size))
        .rounded_full()
        .bg(scheme.primary_container.hsla())
        .border_color(scheme.outline.hsla())
        .border_width(1.0)
        .flex()
        .items_center()
        .justify_center()
        .child(icons::icon(icons::PERSON, size * 0.5, theme::palette().text_primary.hsla()))
}

/// 胶囊内容：用弹簧动画驱动指示器位置（每次起跳换一个元素 id，从头播放）。
fn capsule_content_animated(liquid: Liquid, on_select: SelectHandler) -> impl IntoElement {
    let simulation = liquid.simulation();
    let settle = simulation.settle_time().max(0.001);
    let target = liquid.target;
    // easing 只能返回位置；速度经共享槽位带给绘制函数（拖尾拉伸要用）。
    let velocity_slot = Rc::new(Cell::new(0.0f32));
    let slot = Rc::clone(&velocity_slot);
    let animation = Animation::new(Duration::from_secs_f32(settle)).with_easing(move |t| {
        let time = t.clamp(0.0, 1.0) * settle;
        slot.set(simulation.dx(time));
        if t >= 1.0 { target } else { simulation.x(time) }
    });
    let height = liquid.count as f32 * ITEM_HEIGHT + CAPSULE_PADDING * 2.0;
    let velocity_slot = Rc::clone(&velocity_slot);
    let count = liquid.count;
    let max_index = liquid.max_index();
    let reduce_motion = liquid.reduce_motion;
    div()
        .relative()
        .w(px(CAPSULE_WIDTH))
        .h(px(height))
        .with_animation(
            ElementId::from(("liquid", liquid.epoch as usize)),
            animation,
            move |_root, position| {
                let velocity = if reduce_motion { 0.0 } else { velocity_slot.get() };
                capsule_content(position, velocity, count, max_index, &on_select)
            },
        )
}

/// 胶囊内容：指示器（先画）+ 导航项。
fn capsule_content(position: f32, velocity: f32, count: usize, max_index: f32, on_select: &SelectHandler) -> Div {
    let render_position = Liquid::render_position(position, max_index);
    div()
        .relative()
        .w(px(CAPSULE_WIDTH))
        .h(px(count as f32 * ITEM_HEIGHT + CAPSULE_PADDING * 2.0))
        .child(indicator(render_position, Liquid::liquid_amount(render_position), Liquid::velocity_ratio(velocity), velocity))
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .py(px(CAPSULE_PADDING))
                .children((0..count).map(|index| nav_item(index, render_position, on_select))),
        )
}

/// `LiquidNavPainter`：52×54 基准、按拉伸 / 压扁 / 速度变形的液滴。
fn indicator(center_position: f32, liquid_amount: f32, speed: f32, velocity: f32) -> Div {
    let palette = theme::palette();
    let direction = if velocity > 0.0 {
        1.0
    } else if velocity < 0.0 {
        -1.0
    } else {
        0.0
    };
    let stretch = MAX_STRETCH * liquid_amount * 0.78 + 0.18 * speed;
    let squash = MAX_SQUASH * liquid_amount + 0.10 * speed;
    let base_width = CAPSULE_WIDTH - 16.0;
    let base_height = ITEM_HEIGHT - 10.0;
    let center = CAPSULE_PADDING + center_position * ITEM_HEIGHT + ITEM_HEIGHT / 2.0
        - direction * ITEM_HEIGHT * 0.02 * speed;
    let length = (base_height * (1.0 + stretch)).max(1.0);
    let cross = (base_width * (1.0 - squash)).max(1.0);
    let x = (CAPSULE_WIDTH - cross) / 2.0;
    let y = center - length / 2.0;
    let radius = cross.min(length) / 2.0;

    let fill = div()
        .size_full()
        .rounded(px(radius))
        .bg(linear_gradient(
            135.0,
            linear_color_stop(palette.accent_muted_strong.hsla(), 0.0),
            linear_color_stop(palette.accent_muted.hsla(), 1.0),
        ))
        .border_color(palette.accent.with_alpha(0.12))
        .border_width(0.8);
    // 顶部一道极轻的高光：left + inset(= 70% 圆角) 起、宽 = 元素宽 - 2·inset、高 1.2。
    let inset = radius * 0.7;
    let sheen_width = (cross - inset * 2.0).max(0.0);
    let sheen = div()
        .absolute()
        .top(px(1.2))
        .left(px(inset))
        .w(px(sheen_width))
        .h(px(1.2))
        .rounded(px(1.0))
        .flex()
        .child(
            div()
                .flex_1()
                .h_full()
                .bg(linear_gradient(
                    90.0,
                    linear_color_stop(gpui::transparent_black(), 0.0),
                    linear_color_stop(Argb::rgb(255, 255, 255).with_alpha(0.22), 1.0),
                )),
        )
        .child(
            div()
                .flex_1()
                .h_full()
                .bg(linear_gradient(
                    90.0,
                    linear_color_stop(Argb::rgb(255, 255, 255).with_alpha(0.22), 0.0),
                    linear_color_stop(gpui::transparent_black(), 1.0),
                )),
        );
    let body = div().relative().w(px(cross)).h(px(length)).child(fill).child(sheen);
    let indicator = widgets::shadowed(
        radius,
        &[Shadow::with_sigma(8.0, 0.0, 2.0, palette.shadow_soft)],
        body,
    );
    // 外层只负责定位：left/top 即液滴左上角，投影向外溢出不裁剪。
    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(cross))
        .h(px(length))
        .child(indicator)
}

/// `_SideNavItem`：图标在上、文字在下；配色与尺寸由指示器位置连续驱动。
fn nav_item(index: usize, render_position: f32, on_select: &SelectHandler) -> Stateful<Div> {
    let palette = theme::palette();
    let selectedness = (1.0 - (render_position - index as f32).abs()).clamp(0.0, 1.0);
    let icon_color = palette::mix(palette.text_tertiary, palette.accent, selectedness);
    let label_color = palette::mix(palette.text_secondary, palette.accent, selectedness);
    let filled = ((selectedness - 0.3) / 0.7).clamp(0.0, 1.0);
    let icon_size = 22.0 + 2.0 * selectedness;
    let icon = NAV_ICONS[index];
    let hover = palette.accent.with_alpha(palette::HOVER_OPACITY);
    let icon_stack = div()
        .w(px(24.0))
        .h(px(24.0))
        .relative()
        .flex_shrink_0()
        .child(
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(icons::icon(icon.idle, icon_size, icon_color).opacity(1.0 - filled)),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(icons::icon(icon.active, icon_size, icon_color).opacity(filled)),
        );
    let select = Arc::clone(on_select);
    div()
        .id(ElementId::from(("nav-item", index)))
        .w(px(CAPSULE_WIDTH))
        .h(px(ITEM_HEIGHT))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_LG))
        .hover(move |style| style.bg(hover))
        .cursor_pointer()
        .on_click(move |_event, window, cx| select(index, window, cx))
        .child(icon_stack)
        .child(widgets::v_gap(SPACE_2))
        .child(label(
            SharedString::from(NAV_LABELS[index]),
            palette::TextStyleSpec::new(FONT_CAPTION, 500.0 + 100.0 * selectedness, 0.2, 16.0 / 11.0),
            label_color,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn liquid() -> Liquid {
        Liquid { started: Instant::now(), ..Liquid::new(4, 0, false) }
    }

    #[test]
    fn capsule_geometry_matches_flutter_constants() {
        assert_eq!(CAPSULE_WIDTH, 68.0);
        assert_eq!(CORNER_BLOCK_HEIGHT, 84.0);
        assert_eq!(4.0 * ITEM_HEIGHT + CAPSULE_PADDING * 2.0, 276.0);
        // 指示器基准 52×54；静止时中心落在第一项正中。
        assert_eq!(CAPSULE_WIDTH - 16.0, 52.0);
        assert_eq!(ITEM_HEIGHT - 10.0, 54.0);
        assert_eq!(CAPSULE_PADDING + 0.0 * ITEM_HEIGHT + ITEM_HEIGHT / 2.0, 42.0);
    }

    #[test]
    fn liquid_amount_peaks_between_items() {
        assert_eq!(Liquid::liquid_amount(1.0), 0.0);
        assert_eq!(Liquid::liquid_amount(1.5), 1.0);
        assert!((Liquid::liquid_amount(1.25) - 0.5).abs() < 1e-6);
        assert_eq!(Liquid::render_position(9.0, 3.0), 3.25);
        assert_eq!(Liquid::render_position(-9.0, 3.0), -0.25);
        assert_eq!(Liquid::velocity_ratio(6.0), 1.0);
        assert_eq!(Liquid::velocity_ratio(-3.0), 0.5);
    }

    #[test]
    fn select_restarts_from_current_position_and_velocity() {
        let mut state = liquid();
        let start = state.started;
        state.select(2, start);
        assert_eq!(state.target, 2.0);
        assert_eq!(state.from, 0.0);
        assert_eq!(state.velocity, 0.0);
        assert_eq!(state.spring, motion::SPRING_JUMP, "跨两项应用 jump 弹簧");
        assert_eq!(state.epoch, 1);
        // 途中改选：起点与速度取自上一段的当前值。
        let midway = start + Duration::from_millis(120);
        let simulation = state.simulation();
        let expected_position = simulation.x(0.12);
        state.select(3, midway);
        assert!((state.from - expected_position).abs() < 1e-4);
        assert!(state.velocity.abs() > 0.1);
        assert_eq!(state.epoch, 2);
    }

    #[test]
    fn reduced_motion_uses_the_fast_spring() {
        let mut state = Liquid { started: Instant::now(), ..Liquid::new(4, 0, true) };
        state.select(1, state.started);
        assert_eq!(state.spring, motion::SPRING_REDUCED);
    }

    #[test]
    fn mix_blends_channels() {
        let mixed = palette::mix(Argb::rgb(0, 0, 0), Argb::rgb(200, 100, 50), 0.5);
        let rgba: gpui::Rgba = mixed.into();
        assert!((rgba.r - 100.0 / 255.0).abs() < 1e-5);
        assert!((rgba.g - 50.0 / 255.0).abs() < 1e-5);
    }
}
