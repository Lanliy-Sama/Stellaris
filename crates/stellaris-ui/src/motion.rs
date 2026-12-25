//! 动效数学：Flutter 缓动曲线与弹簧的解析解，逐式移植自 Flutter SDK
//! `animation/curves.dart`、`animation/interval.dart`、`physics/spring_simulation.dart`。
//!
//! 全部是纯函数：输入归一化时间，输出插值系数。界面层用 GPUI 的
//! `with_animation` 驱动，把这些函数作为 easing 传入，即可得到与 Flutter
//! 逐帧一致的运动轨迹。

use std::time::{Duration, Instant};

// ------------------------------------------------------------------ 三次贝塞尔

/// Flutter `Cubic(a, b, c, d)`：控制点为 (a, b) 与 (c, d)。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cubic {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
}

/// Flutter `_cubicErrorBound`。
const CUBIC_ERROR_BOUND: f32 = 0.001;

fn evaluate_cubic(a: f32, b: f32, m: f32) -> f32 {
    3.0 * a * (1.0 - m) * (1.0 - m) * m + 3.0 * b * (1.0 - m) * m * m + m * m * m
}

impl Cubic {
    pub const fn new(a: f32, b: f32, c: f32, d: f32) -> Self {
        Cubic { a, b, c, d }
    }

    /// `Cubic.transform(t)`：Flutter 用二分法反解 x→参数，再取 y。
    pub fn transform(&self, t: f32) -> f32 {
        if t == 0.0 || t == 1.0 {
            return t;
        }
        let (mut start, mut end) = (0.0f32, 1.0f32);
        loop {
            let midpoint = (start + end) / 2.0;
            let estimate = evaluate_cubic(self.a, self.c, midpoint);
            if (t - estimate).abs() < CUBIC_ERROR_BOUND {
                return evaluate_cubic(self.b, self.d, midpoint);
            }
            if estimate < t {
                start = midpoint;
            } else {
                end = midpoint;
            }
        }
    }
}

pub fn linear(t: f32) -> f32 {
    t
}

/// `Curves.easeOutCubic`。
pub const EASE_OUT_CUBIC: Cubic = Cubic::new(0.215, 0.61, 0.355, 1.0);
/// `Curves.easeInCubic`。
pub const EASE_IN_CUBIC: Cubic = Cubic::new(0.55, 0.055, 0.675, 0.19);
/// `Curves.easeInOutCubic`。
pub const EASE_IN_OUT_CUBIC: Cubic = Cubic::new(0.645, 0.045, 0.355, 1.0);
/// `Curves.easeOutBack`。
pub const EASE_OUT_BACK: Cubic = Cubic::new(0.175, 0.885, 0.32, 1.275);
/// `Curves.easeInBack`。
pub const EASE_IN_BACK: Cubic = Cubic::new(0.6, -0.28, 0.735, 0.045);
/// `Curves.decelerate`。
pub const DECELERATE: Cubic = Cubic::new(0.0, 0.0, 0.58, 1.0);
/// `Curves.easeOutQuart`。
pub const EASE_OUT_QUART: Cubic = Cubic::new(0.165, 0.84, 0.44, 1.0);
/// `Curves.easeInQuad`。
pub const EASE_IN_QUAD: Cubic = Cubic::new(0.55, 0.085, 0.68, 0.53);
/// `Curves.easeOutQuad`。
pub const EASE_OUT_QUAD: Cubic = Cubic::new(0.25, 0.46, 0.45, 0.94);
/// `Curves.easeInOut`。
pub const EASE_IN_OUT: Cubic = Cubic::new(0.42, 0.0, 0.58, 1.0);
/// `Curves.easeOutExpo`。
pub const EASE_OUT_EXPO: Cubic = Cubic::new(0.87, 0.0, 0.13, 1.0);

/// 可作为 easing 传入 GPUI 动画的曲线。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Linear,
    Bezier(Cubic),
}

impl Curve {
    pub fn transform(self, t: f32) -> f32 {
        match self {
            Curve::Linear => t,
            Curve::Bezier(cubic) => cubic.transform(t),
        }
    }
}

impl From<Cubic> for Curve {
    fn from(cubic: Cubic) -> Curve {
        Curve::Bezier(cubic)
    }
}

/// `Interval(begin, end, curve)`：只把 [begin, end] 这一段映射到曲线。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub begin: f32,
    pub end: f32,
    pub curve: Curve,
}

impl Interval {
    pub const fn new(begin: f32, end: f32, curve: Curve) -> Self {
        Interval { begin, end, curve }
    }

    pub fn transform(&self, t: f32) -> f32 {
        if t == 0.0 || t == 1.0 {
            return t;
        }
        let scaled = ((t - self.begin) / (self.end - self.begin)).clamp(0.0, 1.0);
        self.curve.transform(scaled)
    }
}

// ---------------------------------------------------------------------- 弹簧

/// Flutter `SpringDescription`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringDescription {
    pub mass: f32,
    pub stiffness: f32,
    pub damping: f32,
}

/// 相邻项点击：略带回弹，干净利落。
pub const SPRING_TAP: SpringDescription = SpringDescription { mass: 1.0, stiffness: 700.0, damping: 30.0 };
/// 跨多项 / 快速甩动：接近临界阻尼。
pub const SPRING_JUMP: SpringDescription = SpringDescription { mass: 1.0, stiffness: 640.0, damping: 40.0 };
/// 系统「减少动态效果」：快速收敛，不回弹。
pub const SPRING_REDUCED: SpringDescription =
    SpringDescription { mass: 1.0, stiffness: 1200.0, damping: 70.0 };
/// 按下时指示器的轻微抬起。
pub const SPRING_LIFT: SpringDescription = SpringDescription { mass: 1.0, stiffness: 520.0, damping: 24.0 };

/// Flutter `Tolerance.defaultTolerance`。
const TOLERANCE: f32 = 1e-3;

/// 闭式解：按阻尼比分为临界 / 过阻尼 / 欠阻尼三种。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Solution {
    Critical { w0: f32, distance: f32, velocity: f32 },
    Overdamped { r1: f32, r2: f32, c1: f32, c2: f32 },
    Underdamped { w0: f32, zeta: f32, wd: f32, a: f32, b: f32 },
}

impl Solution {
    fn new(spring: SpringDescription, distance: f32, velocity: f32) -> Solution {
        let SpringDescription { mass, stiffness, damping } = spring;
        let cmk = damping * damping - 4.0 * mass * stiffness;
        if cmk == 0.0 {
            Solution::Critical { w0: (stiffness / mass).sqrt(), distance, velocity }
        } else if cmk > 0.0 {
            let root = cmk.sqrt();
            let r1 = (-damping - root) / (2.0 * mass);
            let r2 = (-damping + root) / (2.0 * mass);
            let c1 = (velocity - r2 * distance) / (r1 - r2);
            let c2 = (r1 * distance - velocity) / (r1 - r2);
            Solution::Overdamped { r1, r2, c1, c2 }
        } else {
            let w0 = (stiffness / mass).sqrt();
            let zeta = damping / (2.0 * (stiffness * mass).sqrt());
            let wd = w0 * (1.0 - zeta * zeta).sqrt();
            let a = distance;
            let b = (velocity + zeta * w0 * distance) / wd;
            Solution::Underdamped { w0, zeta, wd, a, b }
        }
    }

    /// 相对终点的位移。
    fn x(&self, time: f32) -> f32 {
        match *self {
            Solution::Critical { w0, distance, velocity } => {
                (distance + (velocity + w0 * distance) * time) * (-w0 * time).exp()
            }
            Solution::Overdamped { r1, r2, c1, c2 } => {
                c1 * (r1 * time).exp() + c2 * (r2 * time).exp()
            }
            Solution::Underdamped { w0, zeta, wd, a, b } => {
                (-zeta * w0 * time).exp() * (a * (wd * time).cos() + b * (wd * time).sin())
            }
        }
    }

    fn dx(&self, time: f32) -> f32 {
        match *self {
            Solution::Critical { w0, distance, velocity } => {
                (velocity - w0 * (velocity + w0 * distance) * time) * (-w0 * time).exp()
            }
            Solution::Overdamped { r1, r2, c1, c2 } => {
                c1 * r1 * (r1 * time).exp() + c2 * r2 * (r2 * time).exp()
            }
            Solution::Underdamped { w0, zeta, wd, a, b } => {
                let decay = (-zeta * w0 * time).exp();
                let (sin, cos) = (wd * time).sin_cos();
                decay * ((-zeta * w0 * a + wd * b) * cos + (-zeta * w0 * b - wd * a) * sin)
            }
        }
    }

    /// 位移与速度的包络上界（随时间单调衰减，用于求收敛时刻）。
    fn bound(&self, time: f32) -> (f32, f32) {
        match *self {
            Solution::Critical { w0, distance, velocity } => {
                let decay = (-w0 * time).exp();
                let p = distance.abs();
                let q = (velocity + w0 * distance).abs();
                (decay * (p + q * time), decay * (velocity.abs() + w0 * q * time))
            }
            Solution::Overdamped { r1, r2, c1, c2 } => (
                c1.abs() * (r1 * time).exp() + c2.abs() * (r2 * time).exp(),
                (c1 * r1).abs() * (r1 * time).exp() + (c2 * r2).abs() * (r2 * time).exp(),
            ),
            Solution::Underdamped { w0, zeta, wd, a, b } => {
                let decay = (-zeta * w0 * time).exp();
                (
                    decay * (a.abs() + b.abs()),
                    decay * ((-zeta * w0 * a + wd * b).abs() + (-zeta * w0 * b - wd * a).abs()),
                )
            }
        }
    }
}

/// Flutter `SpringSimulation`：从 `start` 以 `velocity` 起跳趋向 `end`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringSimulation {
    pub end: f32,
    solution: Solution,
}

impl SpringSimulation {
    pub fn new(spring: SpringDescription, start: f32, end: f32, velocity: f32) -> Self {
        // 与 Flutter 一致：解的是「相对终点的位移」，初值 = start - end。
        SpringSimulation { end, solution: Solution::new(spring, start - end, velocity) }
    }

    /// 时刻 `time`（秒）的位置。
    pub fn x(&self, time: f32) -> f32 {
        self.end + self.solution.x(time)
    }

    /// 时刻 `time` 的速度（单位/秒）。
    pub fn dx(&self, time: f32) -> f32 {
        self.solution.dx(time)
    }

    /// Flutter `Simulation.isDone`：位移与速度都落在容差内。
    pub fn is_done(&self, time: f32) -> bool {
        self.solution.x(time).abs() <= TOLERANCE && self.solution.dx(time).abs() <= TOLERANCE
    }

    /// 此后位移与速度恒在容差内的最早时刻。
    pub fn settle_time(&self) -> f32 {
        let (x0, v0) = self.solution.bound(0.0);
        if x0 <= TOLERANCE && v0 <= TOLERANCE {
            return 0.0;
        }
        const STEP: f32 = 1.0 / 1000.0;
        let mut time = 0.0;
        while time < 20.0 {
            let (x, v) = self.solution.bound(time);
            let (x_next, v_next) = self.solution.bound(time + STEP);
            if x <= TOLERANCE && v <= TOLERANCE && x_next <= TOLERANCE && v_next <= TOLERANCE {
                return time;
            }
            time += STEP;
        }
        20.0
    }
}

/// 液态导航弹簧：按起跳距离 / 速度自动选型（`_springFor`）。
pub fn liquid_spring(distance: f32, velocity: f32) -> SpringDescription {
    if distance > 1.15 || velocity.abs() > 2.5 {
        SPRING_JUMP
    } else {
        SPRING_TAP
    }
}

/// 把一次弹簧运动包装成 GPUI 动画的时长与 easing。
///
/// 返回值用作 `Animation::new(duration).with_easing(easing)`，easing 输出
/// 归一化时间对应的位置；终点处收敛到精确目标值。
pub fn spring_animation(
    spring: SpringDescription,
    start: f32,
    end: f32,
    velocity: f32,
) -> (Duration, impl Fn(f32) -> f32 + 'static) {
    let simulation = SpringSimulation::new(spring, start, end, velocity);
    let settle = simulation.settle_time().max(0.001);
    (
        Duration::from_secs_f32(settle),
        move |t: f32| {
            if t >= 1.0 {
                end
            } else {
                simulation.x(t * settle)
            }
        },
    )
}

// ------------------------------------------------------------------ 页面动效

/// `FadeInSection`：透明度 + 轻微上移，多段错开节奏。返回 0..1 的进度比例。
///
/// Flutter 先用 `easeOutCubic` 作用于总时长，再扣掉延迟后按本段时长归一化。
pub fn fade_in_ratio(t: f32, order: u32, base_delay: Duration, duration: Duration) -> f32 {
    let delay_ms = base_delay.as_millis() as f32 * order as f32;
    let duration_ms = duration.as_millis() as f32;
    let total_ms = duration_ms + delay_ms;
    if total_ms <= 0.0 {
        return 1.0;
    }
    let eased = EASE_OUT_CUBIC.transform(t.clamp(0.0, 1.0));
    ((eased * total_ms - delay_ms) / duration_ms).clamp(0.0, 1.0)
}

/// 进场位移：`(1 - ratio) * offset_y`。
pub fn fade_in_offset_y(ratio: f32, offset_y: f32) -> f32 {
    (1.0 - ratio) * offset_y
}

/// 页签切换过渡（`ShellTabPane`）。`progress` 为切换后的归一化时间（0→1）。
/// 返回 (透明度, 水平位移占页宽比例)。
///
/// 进场页的控制器从 0 正放；退场页从 1 倒放。旧页只用前 `EXIT_FRACTION` 的时间淡出；
/// 新页等旧页退场后再淡入并从一侧滑入，两个页面不会同时半透明地叠在一起。
pub const EXIT_FRACTION: f32 = 0.28;
/// 新页进场时自侧面滑入的距离（占页面宽度的比例）。
pub const TAB_SLIDE: f32 = 0.022;

pub fn tab_pane_transition(progress: f32, active: bool, direction: f32) -> (f32, f32) {
    let controller = if active { progress } else { 1.0 - progress };
    let enter = Interval::new(EXIT_FRACTION, 1.0, Curve::Bezier(EASE_OUT_CUBIC)).transform(controller);
    let exit = Interval::new(1.0 - EXIT_FRACTION, 1.0, Curve::Bezier(EASE_IN_CUBIC)).transform(controller);
    let signed_slide = direction * TAB_SLIDE;
    if active {
        (enter, signed_slide * (1.0 - enter))
    } else {
        (exit, -signed_slide * (1.0 - exit))
    }
}

/// `CreateJoinPill` 的入场：透明度、上移 8px 回落、自右下角 0.98→1 缩放。返回进度。
pub fn pill_entrance(t: f32) -> f32 {
    EASE_OUT_CUBIC.transform(t.clamp(0.0, 1.0))
}

/// 记录一次动画的起点时刻，便于在动画中途读取「当前值与当前速度」。
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub started: Instant,
    pub duration: f32,
}

impl Clock {
    pub fn start(duration: Duration) -> Self {
        Clock { started: Instant::now(), duration: duration.as_secs_f32() }
    }

    /// 归一化进度（0..1）。
    pub fn progress(&self) -> f32 {
        if self.duration <= 0.0 {
            return 1.0;
        }
        (self.started.elapsed().as_secs_f32() / self.duration).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubic_curves_hit_endpoints_and_known_midpoints() {
        for cubic in [EASE_OUT_CUBIC, EASE_IN_CUBIC, EASE_IN_OUT_CUBIC, EASE_OUT_BACK, DECELERATE] {
            assert_eq!(cubic.transform(0.0), 0.0);
            assert_eq!(cubic.transform(1.0), 1.0);
        }
        // easeOutCubic 前半段已走过大半。
        let mid = EASE_OUT_CUBIC.transform(0.5);
        assert!((mid - 0.8751).abs() < 0.01, "easeOutCubic(0.5) = {mid}");
        let in_mid = EASE_IN_CUBIC.transform(0.5);
        assert!((in_mid - 0.1453).abs() < 0.01, "easeInCubic(0.5) = {in_mid}");
        // easeOutBack 会越过 1 再回落。
        let over = EASE_OUT_BACK.transform(0.7);
        assert!(over > 1.0, "easeOutBack(0.7) = {over}");
    }

    #[test]
    fn cubic_is_monotonic_in_x_and_matches_flutter_bisection() {
        // Flutter 二分法在 x=0.3 处的结果：先解 3a(1-m)^2 m + 3b(1-m)m^2 + m^3 = 0.3。
        let target = 0.3;
        let (mut start, mut end) = (0.0f32, 1.0f32);
        let mut midpoint = 0.0;
        while (target - evaluate_cubic(EASE_OUT_CUBIC.a, EASE_OUT_CUBIC.c, midpoint)).abs() >= CUBIC_ERROR_BOUND {
            midpoint = (start + end) / 2.0;
            if evaluate_cubic(EASE_OUT_CUBIC.a, EASE_OUT_CUBIC.c, midpoint) < target {
                start = midpoint;
            } else {
                end = midpoint;
            }
        }
        assert_eq!(EASE_OUT_CUBIC.transform(target), evaluate_cubic(EASE_OUT_CUBIC.b, EASE_OUT_CUBIC.d, midpoint));
    }

    #[test]
    fn interval_waits_for_exit_then_enters() {
        let enter = Interval::new(EXIT_FRACTION, 1.0, Curve::Linear);
        assert_eq!(enter.transform(0.1), 0.0);
        assert!((enter.transform((1.0 + EXIT_FRACTION) / 2.0) - 0.5).abs() < 1e-6);
        assert_eq!(enter.transform(1.0), 1.0);
        let exit = Interval::new(1.0 - EXIT_FRACTION, 1.0, Curve::Linear);
        assert_eq!(exit.transform(0.5), 0.0);
        assert_eq!(exit.transform(0.0), 0.0);
    }

    #[test]
    fn tab_pane_never_overlaps_half_transparent_pages() {
        // 进场页在前 EXIT_FRACTION 段保持全透明，退场页正好在这段内淡出。
        assert_eq!(tab_pane_transition(EXIT_FRACTION * 0.5, true, 1.0).0, 0.0);
        let (exit_opacity, exit_dx) = tab_pane_transition(EXIT_FRACTION * 0.5, false, 1.0);
        assert!(exit_opacity > 0.0 && exit_opacity < 1.0);
        // 退场页向反方向滑出。
        assert!(exit_dx < 0.0, "exit dx = {exit_dx}");
        // 切换刚开始：新页透明，旧页不透明；切换结束：旧页完全透明。
        assert_eq!(tab_pane_transition(0.0, true, 1.0).0, 0.0);
        assert_eq!(tab_pane_transition(0.0, false, 1.0).0, 1.0);
        assert_eq!(tab_pane_transition(1.0, false, 1.0).0, 0.0);
        assert_eq!(tab_pane_transition(1.0, true, 1.0).0, 1.0);
        assert_eq!(tab_pane_transition(1.0, true, 1.0).1, 0.0);
        // 新页进场位移 = 方向 × 2.2% × (1 - 进度)。
        let (_, enter_dx) = tab_pane_transition(0.0, true, 1.0);
        assert!((enter_dx - TAB_SLIDE).abs() < 1e-6);
        let (_, reverse_dx) = tab_pane_transition(0.0, true, -1.0);
        assert!((reverse_dx + TAB_SLIDE).abs() < 1e-6);
    }

    #[test]
    fn spring_starts_at_start_and_converges_to_end() {
        let simulation = SpringSimulation::new(SPRING_TAP, 0.0, 1.0, 0.0);
        assert!((simulation.x(0.0) - 0.0).abs() < 1e-6);
        let settle = simulation.settle_time();
        // 理论值：速度包络 e^{-15t}·31.8 衰减到 1e-3 ≈ 0.692s。
        assert!((settle - 0.692).abs() < 0.01, "settle = {settle}");
        assert!(simulation.is_done(settle + 0.01));
        assert!((simulation.x(settle + 0.01) - 1.0).abs() < TOLERANCE);
        // 回弹弹簧：途中会越过终点。
        assert!(simulation.x(0.15) > 1.0, "overshoot x = {}", simulation.x(0.15));
    }

    #[test]
    fn spring_initial_velocity_is_preserved() {
        let simulation = SpringSimulation::new(SPRING_JUMP, 2.0, 3.0, 4.0);
        let epsilon = 1e-4;
        let numeric = (simulation.x(epsilon) - simulation.x(0.0)) / epsilon;
        assert!((numeric - 4.0).abs() < 0.05, "dx(0) = {numeric}");
        assert!((simulation.dx(0.0) - 4.0).abs() < 1e-3);
    }

    #[test]
    fn critically_and_over_damped_solutions_are_covered() {
        // damping^2 = 4mk → 临界。
        let critical = SpringSimulation::new(SpringDescription { mass: 1.0, stiffness: 100.0, damping: 20.0 }, 5.0, 0.0, 0.0);
        assert!((critical.x(0.0) - 5.0).abs() < 1e-6);
        assert!(critical.settle_time() > 0.0);
        // damping 很大 → 过阻尼。
        let over = SpringSimulation::new(SpringDescription { mass: 1.0, stiffness: 100.0, damping: 40.0 }, 5.0, 0.0, 0.0);
        assert!((over.x(0.0) - 5.0).abs() < 1e-6);
        assert!(over.x(0.1) < 5.0 && over.x(0.1) > 0.0);
    }

    #[test]
    fn liquid_spring_choice_follows_flutter_rules() {
        assert_eq!(liquid_spring(1.0, 0.0), SPRING_TAP);
        assert_eq!(liquid_spring(1.2, 0.0), SPRING_JUMP);
        assert_eq!(liquid_spring(0.5, -3.0), SPRING_JUMP);
    }

    #[test]
    fn spring_animation_easing_matches_simulation() {
        let (duration, easing) = spring_animation(SPRING_TAP, 0.0, 3.0, 1.0);
        assert_eq!(duration, Duration::from_secs_f32(SpringSimulation::new(SPRING_TAP, 0.0, 3.0, 1.0).settle_time().max(0.001)));
        assert!((easing(0.0) - 0.0).abs() < 1e-6);
        assert_eq!(easing(1.0), 3.0);
        let simulation = SpringSimulation::new(SPRING_TAP, 0.0, 3.0, 1.0);
        assert!((easing(0.37) - simulation.x(0.37 * duration.as_secs_f32())).abs() < 1e-5);
    }

    #[test]
    fn fade_in_staggers_by_order() {
        let base = Duration::from_millis(60);
        let duration = Duration::from_millis(260);
        assert_eq!(fade_in_ratio(0.0, 0, base, duration), 0.0);
        assert_eq!(fade_in_ratio(1.0, 3, base, duration), 1.0);
        // 第二段在自己的延迟结束前保持 0。
        assert_eq!(fade_in_ratio(0.0, 2, base, duration), 0.0);
        // 同一时刻，靠前的段进度更快。
        let early = fade_in_ratio(0.4, 0, base, duration);
        let late = fade_in_ratio(0.4, 4, base, duration);
        assert!(early > late, "{early} vs {late}");
    }

    #[test]
    fn pill_entrance_uses_ease_out_cubic() {
        assert_eq!(pill_entrance(0.0), 0.0);
        assert_eq!(pill_entrance(1.0), 1.0);
        assert!((pill_entrance(0.5) - EASE_OUT_CUBIC.transform(0.5)).abs() < 1e-6);
    }
}
