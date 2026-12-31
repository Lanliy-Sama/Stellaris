//! 液体导航物理控制器 + 指示器绘制（上游 `liquid_nav.dart` 一比一移植）。
//!
//! 上游用 Flutter `AnimationController.unbounded` + `SpringSimulation`：
//! - 相邻项点击：spring `mass 1, stiffness 700, damping 30`（略带回弹）；
//! - 跨多项 / 快速甩动：`640 / 40`（接近临界阻尼）；
//! - 系统“减少动效”：`1200 / 70`（快速收敛，不做回弹）；
//! - 按下抬起：`520 / 24`；
//! - 橡皮筋：首尾之外按 0.35 衰减，最大溢出 0.18 项。
//!
//! GPUI 侧用 `SpringConfig::step` 逐帧积分（与 Flutter 的解析弹簧同族，
//! 且 GPUI 的 `SpringConfig` 同样是 (stiffness, damping, mass) 参数化），
//! 由 `request_animation_frame` 驱动重绘；动画时长/回弹与上游数值一致。
//!
//! 指示器绘制：位置 / 拉伸 / 压缩 / 抬起全部走 `canvas` 绘制层（不触发布局），
//! 投影画在填充之前（`shadowSoft`, blur `8 + 6*lift`, offset `(0, 2 + 2*lift)`），
//! 填充用 `accentMutedStrong → accentMuted` 线性渐变，描边 `accent@12%`
//! 0.8px，顶部高光 `white@22%` 1.2px 圆角条。

use gpui::{
    canvas, div, px, Bounds, Corners, Hsla, IntoElement, Pixels, Point, Size, SpringConfig,
    SpringState, Styled, Window,
};

use crate::theme::{interaction, Palette};

/// 液体指示器的轴向（上游 `LiquidNavPainter.axis`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// 弹簧参数（上游 `LiquidNavController` 常量）。
pub mod spring {
    use gpui::SpringConfig;

    /// 相邻项点击：略带回弹，干净利落。
    pub const TAP: SpringConfig = SpringConfig::new(700.0, 30.0, 1.0);
    /// 跨多项 / 快速甩动：接近临界阻尼。
    pub const JUMP: SpringConfig = SpringConfig::new(640.0, 40.0, 1.0);
    /// 减少动效：快速收敛，不做回弹。
    pub const REDUCED: SpringConfig = SpringConfig::new(1200.0, 70.0, 1.0);
    /// 按下抬起。
    pub const LIFT: SpringConfig = SpringConfig::new(520.0, 24.0, 1.0);
}

/// 拖拽最大速度（项/秒）。
pub const MAX_DRAG_VELOCITY: f32 = 6.0;
/// 拖到首尾之外允许的最大溢出（项）。
pub const MAX_OVERSCROLL: f32 = 0.18;

/// 液体导航状态机（上游 `LiquidNavController`）。
///
/// 与上游一致：`position` 以“项”为单位（允许短暂超出 0..count-1），
/// `lift` 是 0..1.2 的抬起程度。
#[derive(Debug, Clone)]
pub struct LiquidNav {
    pub count: usize,
    pub current_index: usize,
    pub pressed_index: Option<usize>,
    pub dragging: bool,
    pub reduce_motion: bool,

    /// 指示器位置（项）。
    pub position: SpringState,
    pub position_target: f32,
    pub position_spring: SpringConfig,
    /// 抬起程度 0..1。
    pub lift: SpringState,
    pub lift_target: f32,
    pub lift_spring: SpringConfig,

    /// 上次跨项时的最近项（用于触感，无头环境无副作用）。
    pub last_crossing: usize,
    /// 是否仍有未收敛的弹簧（决定是否继续请求动画帧）。
    pub animating: bool,
}

impl LiquidNav {
    pub fn new(count: usize, initial_index: usize) -> Self {
        let current = initial_index.min(count.saturating_sub(1));
        Self {
            count,
            current_index: current,
            pressed_index: None,
            dragging: false,
            reduce_motion: false,
            position: SpringState {
                position: current as f32,
                velocity: 0.0,
            },
            position_target: current as f32,
            position_spring: spring::TAP,
            lift: SpringState {
                position: 0.0,
                velocity: 0.0,
            },
            lift_target: 0.0,
            lift_spring: spring::LIFT,
            last_crossing: current,
            animating: false,
        }
    }

    pub fn max_index(&self) -> usize {
        self.count.saturating_sub(1)
    }

    /// 指示器实际绘制位置：给弹簧过冲留一点余量。
    pub fn render_position(&self) -> f32 {
        let max = self.max_index() as f32;
        self.position
            .position
            .clamp(-MAX_OVERSCROLL - 0.07, max + MAX_OVERSCROLL + 0.07)
    }

    /// 离最近一项的距离：0 表示正好落在项上，1 表示最大拉伸。
    pub fn liquid_amount(&self) -> f32 {
        if self.reduce_motion {
            return 0.0;
        }
        let p = self.render_position();
        let gap = (p - p.round()).abs();
        (gap / 0.5).clamp(0.0, 1.0)
    }

    /// 当前速度占最大拖拽速度的比例。
    pub fn velocity_ratio(&self) -> f32 {
        if self.reduce_motion {
            return 0.0;
        }
        (self.position.velocity.abs() / MAX_DRAG_VELOCITY).clamp(0.0, 1.0)
    }

    pub fn lift_amount(&self) -> f32 {
        if self.reduce_motion {
            return 0.0;
        }
        self.lift.position.clamp(0.0, 1.2)
    }

    /// 外部切换 Tab 时同步选中项（上游 `updateSelection`）。
    pub fn update_selection(&mut self, index: usize) {
        let target = index.min(self.max_index());
        if target == self.current_index {
            return;
        }
        self.current_index = target;
        self.last_crossing = target;
        let vel = if self.dragging { 0.0 } else { self.position.velocity };
        self.animate_to(target as f32, vel);
    }

    /// 点击导航项（重复点击也交给上层）。
    pub fn tap(&mut self, index: usize, on_selected: &mut dyn FnMut(usize)) {
        let target = index.min(self.max_index());
        on_selected(target);
    }

    pub fn set_pressed(&mut self, index: usize, pressed: bool) {
        let next = if pressed {
            Some(index.min(self.max_index()))
        } else {
            None
        };
        if self.pressed_index == next {
            return;
        }
        self.pressed_index = next;
        self.animate_lift(if pressed { 1.0 } else { 0.0 });
        if pressed {
            let vel = self.position.velocity;
            self.animate_to(next.unwrap_or(0) as f32, vel);
        }
    }

    /// 开始拖拽：停掉进行中的弹簧，清掉残留按压态，指示器立即跟手。
    pub fn begin_drag(&mut self, raw_position: f32) {
        if self.count < 2 {
            return;
        }
        self.animating = false;
        self.dragging = true;
        self.pressed_index = None;
        self.animate_lift(1.0);
        self.position = SpringState {
            position: self.rubber(raw_position),
            velocity: 0.0,
        };
        self.position_target = self.position.position;
        self.last_crossing = self.position.position.round() as usize;
    }

    pub fn update_drag(&mut self, raw_position: f32) {
        if !self.dragging {
            return;
        }
        let p = self.rubber(raw_position);
        self.position = SpringState {
            position: p,
            velocity: 0.0,
        };
        self.position_target = p;
        let nearest = p.round().max(0.0) as usize;
        if nearest != self.last_crossing {
            self.last_crossing = nearest;
        }
    }

    /// 松手：吸附到最近的一项，并把拖动速度交给对应弹簧。
    pub fn end_drag(&mut self, velocity: f32, mut on_selected: impl FnMut(usize)) {
        if !self.dragging {
            return;
        }
        let target = (self.position.position.round() as i32)
            .clamp(0, self.max_index() as i32) as usize;
        let changed = target != self.current_index;
        self.dragging = false;
        self.animate_lift(0.0);
        self.animate_to(
            target as f32,
            velocity.clamp(-MAX_DRAG_VELOCITY, MAX_DRAG_VELOCITY),
        );
        if target != self.last_crossing {
            self.last_crossing = target;
        }
        if changed {
            self.current_index = target;
            self.last_crossing = target;
            on_selected(target);
        }
    }

    fn animate_to(&mut self, target: f32, velocity: f32) {
        let distance = (target - self.position.position).abs();
        let conf = if self.reduce_motion {
            spring::REDUCED
        } else if distance > 1.15 || velocity.abs() > 2.5 {
            spring::JUMP
        } else {
            spring::TAP
        };
        self.position_spring = conf;
        self.position_target = target;
        self.position.velocity = velocity;
        self.animating = true;
    }

    fn animate_lift(&mut self, target: f32) {
        if self.reduce_motion {
            self.lift = SpringState {
                position: 0.0,
                velocity: 0.0,
            };
            self.lift_target = 0.0;
            return;
        }
        self.lift_spring = spring::LIFT;
        self.lift_target = target;
        self.animating = true;
    }

    /// 首尾之外按 0.35 的系数衰减，保留一点橡皮筋手感。
    fn rubber(&self, raw: f32) -> f32 {
        let max = self.max_index() as f32;
        if self.reduce_motion {
            return raw.clamp(0.0, max);
        }
        if raw < 0.0 {
            return -(MAX_OVERSCROLL.min(-raw * 0.35));
        }
        if raw > max {
            return max + MAX_OVERSCROLL.min((raw - max) * 0.35);
        }
        raw
    }

    /// 推进一帧（dt 秒）。返回是否还需要继续请求动画帧。
    pub fn step(&mut self, dt: f32) -> bool {
        if !self.animating {
            return false;
        }
        let dt = dt.clamp(0.0, 0.05);
        self.position = self
            .position_spring
            .step(self.position, self.position_target, dt);
        self.lift = self.lift_spring.step(self.lift, self.lift_target, dt);

        let pos_done = (self.position.position - self.position_target).abs() < 0.001
            && self.position.velocity.abs() < 0.01;
        if pos_done {
            self.position.position = self.position_target;
            self.position.velocity = 0.0;
        }
        let lift_done = (self.lift.position - self.lift_target).abs() < 0.001
            && self.lift.velocity.abs() < 0.01;
        if lift_done {
            self.lift.position = self.lift_target;
            self.lift.velocity = 0.0;
        }
        let still = pos_done && lift_done && self.pressed_index.is_none() && !self.dragging;
        if still {
            self.animating = false;
        }
        self.animating
    }
}

/// 指示器绘制几何参数（上游 `LiquidNavPainter` 入参）。
#[derive(Debug, Clone, Copy)]
pub struct LiquidIndicator {
    pub axis: Axis,
    /// 沿轴的中心坐标（px）：水平为 x，垂直为 y。
    pub center: f32,
    /// 横轴基准尺寸：水平导航是高度，垂直导航是宽度。
    pub cross_extent: f32,
    /// 沿轴方向的基准长度。
    pub base_length: f32,
    pub length_factor: f32,
    pub cross_factor: f32,
    pub lift: f32,
}

impl LiquidIndicator {
    /// 计算给定布局尺寸下的最终矩形（上游 `paint` 里的 `Rect.fromCenter`）。
    pub fn rect(&self, size: Size<Pixels>) -> (Pixels, Pixels, Pixels, Pixels) {
        let length = (self.base_length * self.length_factor).max(1.0);
        let cross = (self.cross_extent * self.cross_factor).max(1.0);
        let (w, h) = match self.axis {
            Axis::Horizontal => (length, cross),
            Axis::Vertical => (cross, length),
        };
        let (cx, cy) = match self.axis {
            Axis::Horizontal => (self.center, size.height.as_f32() / 2.0),
            Axis::Vertical => (size.width.as_f32() / 2.0, self.center),
        };
        let left = cx - w / 2.0;
        let top = cy - h / 2.0;
        (px(left), px(top), px(w), px(h))
    }

    /// 在当前元素 bounds 内绘制指示器（`canvas` 的低层绘制）。
    pub fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, palette: &Palette) {
        let size = bounds.size;
        let (x, y, w, h) = self.rect(size);
        let x = x.as_f32() + bounds.origin.x.as_f32();
        let y = y.as_f32() + bounds.origin.y.as_f32();
        let w = w.as_f32();
        let h = h.as_f32();
        let lift = self.lift.clamp(0.0, 1.2);
        let scale = 1.0 + 0.08 * lift;
        let radius = w.min(h) / 2.0;

        // 缩放围绕中心：得到最终绘制矩形
        let cx = x + w / 2.0;
        let cy = y + h / 2.0;
        let dw = w * scale;
        let dh = h * scale;
        let rect = Bounds {
            origin: Point {
                x: px(cx - dw / 2.0),
                y: px(cy - dh / 2.0),
            },
            size: Size {
                width: px(dw),
                height: px(dh),
            },
        };
        let radii = Corners::all(px(radius * scale));

        // 1) 投影（画在填充之前）：
        //    shadowSoft, blur 8 + 6*lift, offset (0, 2 + 2*lift)
        let shadow = gpui::BoxShadow::new(
            px(0.0),
            px(2.0 + 2.0 * lift),
            palette.shadow_soft,
        )
        .blur_radius(px(8.0 + 6.0 * lift));
        // paint_drop_shadows 内部按 `shadow.offset` 平移形状（等价上游 rrect.shift）。
        window.paint_drop_shadows(rect, radii, &[shadow]);

        // 2) 填充：LinearGradient(accentMutedStrong → accentMuted)，左上→右下（135°）
        let fill = gpui::linear_gradient(
            135.0,
            gpui::linear_color_stop(palette.accent_muted_strong, 0.0),
            gpui::linear_color_stop(palette.accent_muted, 1.0),
        );
        window.paint_quad(
            gpui::quad(
                rect,
                radii,
                fill,
                gpui::Edges::all(px(0.0)),
                palette.accent,
                gpui::BorderStyle::Solid,
            )
            .border_widths(gpui::Edges::all(px(0.8)))
            .border_color(crate::theme::alpha(palette.accent, 0.12)),
        );

        // 3) 顶部高光：inset = radius * 0.7，高 1.2，圆角 1
        let inset = radius * scale * 0.7;
        let sheen_w = (dw - inset * 2.0).max(0.0);
        if sheen_w > 1.0 {
            let sheen_rect = Bounds {
                origin: Point {
                    x: px(rect.origin.x.as_f32() + inset),
                    y: px(rect.origin.y.as_f32() + 1.2),
                },
                size: Size {
                    width: px(sheen_w),
                    height: px(1.2),
                },
            };
            let white = crate::theme::argb(0xFFFFFFFF);
            let sheen_bg = gpui::linear_gradient(
                90.0,
                gpui::linear_color_stop(crate::theme::alpha(white, 0.0), 0.0),
                gpui::linear_color_stop(crate::theme::alpha(white, 0.22), 1.0),
            );
            window.paint_quad(gpui::quad(
                sheen_rect,
                Corners::all(px(1.0)),
                sheen_bg,
                gpui::Edges::all(px(0.0)),
                crate::theme::alpha(white, 0.0),
                gpui::BorderStyle::Solid,
            ));
        }
    }
}

/// 一个小扩展：给 `Bounds` 加偏移（对应上游 `rect.shift(offset)`）。
trait BoundsOffset {
    fn bounds_with_offset(&self, dx: f32, dy: f32) -> Bounds<Pixels>;
}

impl BoundsOffset for Bounds<Pixels> {
    fn bounds_with_offset(&self, dx: f32, dy: f32) -> Bounds<Pixels> {
        Bounds {
            origin: Point {
                x: self.origin.x + px(dx),
                y: self.origin.y + px(dy),
            },
            size: self.size,
        }
    }
}

/// 把指示器包装成 `canvas` 元素（尺寸由外层决定）。
pub fn indicator_element(palette: Palette, indicator: LiquidIndicator) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _state, window, _cx| {
            indicator.paint(bounds, window, &palette);
        },
    )
    .absolute()
    .top(px(0.0))
    .left(px(0.0))
    .size_full()
}

/// 键盘/触控不产生副作用时用到的交互透明度转发（保持与上游同源常量）。
#[allow(dead_code)]
pub fn hover_opacity() -> f32 {
    interaction::HOVER_OPACITY
}

/// 当前选中项下每项图标颜色插值（上游 `Color.lerp(textTertiary, accent, selectedness)`）。
pub fn icon_color(palette: &Palette, selectedness: f32) -> Hsla {
    crate::theme::lerp_hsla(palette.text_tertiary, palette.accent, selectedness)
}

/// 当前选中项下每项标签颜色插值（上游 `Color.lerp(textSecondary, accent, selectedness)`）。
pub fn label_color(palette: &Palette, selectedness: f32) -> Hsla {
    crate::theme::lerp_hsla(palette.text_secondary, palette.accent, selectedness)
}

/// 垂直/水平导航共用：布局几何（胶囊宽/高）。
pub fn nav_geometry(axis: Axis, capsule_extent: f32, item_extent: f32) -> (f32, f32) {
    match axis {
        Axis::Horizontal => (capsule_extent, item_extent),
        Axis::Vertical => (item_extent, capsule_extent),
    }
}

/// 占位：`div` 导入在子模块重导出时使用。
#[allow(dead_code)]
pub fn _marker() -> gpui::Div {
    div()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_position_matches_index() {
        let nav = LiquidNav::new(4, 2);
        assert_eq!(nav.position.position, 2.0);
        assert_eq!(nav.render_position(), 2.0);
        assert_eq!(nav.liquid_amount(), 0.0);
    }

    #[test]
    fn spring_constants_match_flutter() {
        assert_eq!(spring::TAP.stiffness, 700.0);
        assert_eq!(spring::TAP.damping, 30.0);
        assert_eq!(spring::JUMP.stiffness, 640.0);
        assert_eq!(spring::JUMP.damping, 40.0);
        assert_eq!(spring::LIFT.stiffness, 520.0);
        assert_eq!(spring::LIFT.damping, 24.0);
    }

    #[test]
    fn tap_animates_and_settles() {
        let mut nav = LiquidNav::new(4, 0);
        let mut selected = None;
        nav.tap(2, &mut |i| selected = Some(i));
        assert_eq!(selected, Some(2));
        nav.update_selection(2);
        assert!(nav.animating);
        let mut steps = 0;
        while nav.step(1.0 / 60.0) && steps < 600 {
            steps += 1;
        }
        assert!(steps < 600, "spring should settle");
        assert!((nav.position.position - 2.0).abs() < 0.01);
    }

    #[test]
    fn drag_rubber_bands_edges() {
        let mut nav = LiquidNav::new(3, 0);
        nav.begin_drag(-1.0);
        // 越界按 0.35 衰减且不超过 0.18
        assert!(nav.position.position < 0.0);
        assert!(nav.position.position >= -MAX_OVERSCROLL - 0.001);
        nav.update_drag(5.0);
        assert!((nav.position.position - (2.0 + MAX_OVERSCROLL)).abs() < 0.06);
        let mut picked = None;
        nav.end_drag(0.0, |i| picked = Some(i));
        assert_eq!(picked, Some(2));
    }

    #[test]
    fn reduce_motion_snaps_without_overshoot() {
        let mut nav = LiquidNav::new(3, 0);
        nav.reduce_motion = true;
        nav.update_selection(2);
        let mut steps = 0;
        while nav.step(1.0 / 60.0) && steps < 240 {
            steps += 1;
        }
        assert!((nav.position.position - 2.0).abs() < 0.001);
        assert_eq!(nav.liquid_amount(), 0.0);
        assert_eq!(nav.velocity_ratio(), 0.0);
        assert_eq!(nav.lift_amount(), 0.0);
    }
}
