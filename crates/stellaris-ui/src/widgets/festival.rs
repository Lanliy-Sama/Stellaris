//! 节日彩蛋层（上游 `festival_badge.dart` + `festival_particles.dart`）。
//!
//! - `FestivalBadge`：风景卡左上 `(16, 12)` 的黑 34% 胶囊，padding `(12, 7)`，
//!   图标 15（节日色）+ 6 + 节日名 `labelMedium` 12 w700 白；点击弹出祝福卡片；
//! - `FestivalParticles`：10s 循环的氛围粒子（按 `FestivalMood` 选形态 / 数量 /
//!   尺寸 / 速度），不接收手势、不占布局；
//! - `FestivalCard`：透明 `Dialog`，`insetPadding.horizontal 24`，`maxWidth 320`，
//!   圆角 20：顶部 132 高渐变（节日色压暗 18% → 节日色@82%，左上→右下）+ 白色粒子 +
//!   居中 52 白图标；下方 `padding (20, 18, 20, 20)`：节日名 `titleLarge` w800、6、
//!   问候 `bodyMedium` `textSecondary` h1.5、16、全宽 `FilledButton('收下祝福')`、10、
//!   「节日氛围可在 设置 - 应用 中关闭」`labelSmall` `textTertiary`。
//!
//! 粒子参数表与上游逐值一致；上游用 Dart `Random(0x5A57 + mood.index)` 生成位置，
//! 这里用同种子的确定性 LCG 复现「同一次启动内粒子稳定、不同节日不同」的语义
//! （Dart VM 的 PRNG 与本实现不同，具体落点不逐一对应）。

use crate::theme::{dims, Palette};
use crate::util::{W400, W500, W700, W800};
use crate::widgets::headers::icon_glyph;
use gpui::{
    canvas, div, px, AnyElement, Div, ElementId, InteractiveElement, IntoElement, LineCap,
    ParentElement, PathBuilder, PathStyle, Point, SharedString, Stateful, StatefulInteractiveElement,
    StrokeOptions, Styled, Window,
};
use stellaris_core::festival::FestivalMood;

/// 粒子周期（上游 `_cycle = 10s`）。
pub const CYCLE_SECS: f32 = 10.0;

/// 单个粒子（上游 `_Particle`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    /// 水平基准位置（0–1）。
    pub x: f32,
    /// 生命周期相位（0–1）。
    pub phase: f32,
    /// 相对速度倍率。
    pub speed: f32,
    pub size: f32,
    /// 水平摆动幅度（占宽度比例）。
    pub sway: f32,
    pub rotation: f32,
    /// 着色索引：0 基础色 / 1 白 / 2 基础色与白 lerp 0.45。
    pub tint: u8,
}

/// 各氛围的 `(count, minSize, maxSize, speedMin, speedMax, sway)`（上游 `_buildParticles`）。
pub fn mood_params(mood: FestivalMood) -> (usize, f32, f32, f32, f32, f32) {
    match mood {
        FestivalMood::None => (0, 0.0, 0.0, 0.0, 0.0, 0.0),
        FestivalMood::Snow => (34, 2.0, 4.5, 0.55, 1.0, 0.02),
        FestivalMood::Petal => (22, 4.0, 7.0, 0.45, 0.8, 0.035),
        FestivalMood::Lantern => (10, 6.0, 10.0, 0.3, 0.5, 0.02),
        FestivalMood::Heart => (16, 3.5, 6.0, 0.35, 0.6, 0.03),
        FestivalMood::Confetti => (30, 3.0, 6.0, 0.7, 1.3, 0.03),
        FestivalMood::Moon => (26, 1.2, 2.6, 0.0, 0.0, 0.0),
        FestivalMood::Pumpkin => (12, 5.0, 8.0, 0.4, 0.7, 0.025),
        FestivalMood::Leaf => (18, 4.0, 7.0, 0.45, 0.9, 0.04),
        FestivalMood::Drizzle => (38, 5.0, 11.0, 1.5, 2.4, 0.008),
    }
}

/// 氛围在枚举中的序号（上游 `mood.index`）。
pub fn mood_index(mood: FestivalMood) -> u32 {
    match mood {
        FestivalMood::None => 0,
        FestivalMood::Snow => 1,
        FestivalMood::Petal => 2,
        FestivalMood::Lantern => 3,
        FestivalMood::Heart => 4,
        FestivalMood::Confetti => 5,
        FestivalMood::Moon => 6,
        FestivalMood::Pumpkin => 7,
        FestivalMood::Leaf => 8,
        FestivalMood::Drizzle => 9,
    }
}

/// 确定性伪随机数（PCG 64 位），种子与上游一致：`0x5A57 + mood.index`。
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    pub fn new(seed: u64) -> Self {
        // PCG XSH-RR 的初始化：先推进一次使小种子也能分散。
        let mut rng = Self { state: 0 };
        rng.next_u64();
        rng.state = rng.state.wrapping_add(seed);
        rng.next_u64();
        rng
    }

    pub fn next_u64(&mut self) -> u64 {
        // 线性同余（Knuth MMIX 常量），足以做装饰性随机。
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.state
    }

    /// 返回 `[0, 1)`（上游 `random.nextDouble()`）。
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// 生成一帧粒子（上游 `_buildParticles`；每个粒子依次取 x / phase / speed / size / sway / rotation）。
pub fn build_particles(mood: FestivalMood) -> Vec<Particle> {
    let (count, min_size, max_size, speed_min, speed_max, sway) = mood_params(mood);
    let mut rng = SeededRng::new(0x5A57 + mood_index(mood) as u64);
    (0..count)
        .map(|index| {
            let x = rng.next_f64() as f32;
            let phase = rng.next_f64() as f32;
            let speed = speed_min + rng.next_f64() as f32 * (speed_max - speed_min);
            let size = min_size + rng.next_f64() as f32 * (max_size - min_size);
            let sway = sway * (0.5 + rng.next_f64() as f32);
            let rotation = rng.next_f64() as f32 * std::f32::consts::PI * 2.0;
            Particle {
                x,
                phase,
                speed,
                size,
                sway,
                rotation,
                tint: (index % 3) as u8,
            }
        })
        .collect()
}

/// 某粒子在 `progress`（0..1）下的位置与透明度（上游 `_ParticlePainter.paint`）。
pub fn particle_pose(p: &Particle, mood: FestivalMood, progress: f32, w: f32, h: f32) -> ((f32, f32), f32) {
    let rise = matches!(mood, FestivalMood::Lantern | FestivalMood::Heart);
    let twinkle = mood == FestivalMood::Moon;
    let t = (progress * p.speed + p.phase) % 1.0;
    let x = p.x * w + ((t * 2.0 + p.phase) * std::f32::consts::PI * 2.0).sin() * p.sway * w;
    let y = if twinkle {
        p.phase * h
    } else if rise {
        h * (1.0 - t)
    } else {
        h * t
    };
    let alpha = if twinkle {
        let blink = 0.5 + 0.5 * (progress * std::f32::consts::PI * 2.0 + p.phase * 6.0).sin();
        0.16 + 0.32 * blink
    } else {
        0.2 + 0.38 * (t * std::f32::consts::PI).sin()
    };
    ((x, y), alpha)
}

/// 粒子层：绝对定位铺满父容器，按 `progress` 绘制。
pub fn particles_layer(mood: FestivalMood, base_color: gpui::Hsla, progress: f32) -> impl IntoElement {
    let particles = build_particles(mood);
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _state, window: &mut Window, _cx| {
            let w = bounds.size.width.as_f32();
            let h = bounds.size.height.as_f32();
            if w <= 0.0 || h <= 0.0 {
                return;
            }
            let ox = bounds.origin.x.as_f32();
            let oy = bounds.origin.y.as_f32();
            let white = gpui::white();
            let mut tint_colors = [base_color, white, base_color];
            tint_colors[2] = crate::theme::lerp_hsla(base_color, white, 0.45);
            for p in &particles {
                let ((x, y), alpha) = particle_pose(p, mood, progress, w, h);
                let color = crate::theme::alpha(tint_colors[p.tint as usize % 3], alpha);
                let cx = ox + x;
                let cy = oy + y;
                let s = p.size;
                match mood {
                    FestivalMood::None => {}
                    FestivalMood::Snow | FestivalMood::Moon => {
                        paint_circle(window, cx, cy, s, color);
                        if mood == FestivalMood::Moon {
                            paint_circle(window, cx, cy, s * 2.2, crate::theme::alpha(tint_colors[p.tint as usize % 3], alpha * 0.35));
                        }
                    }
                    FestivalMood::Drizzle => paint_line(window, cx, cy - s, cx, cy + s, color, 1.1),
                    FestivalMood::Petal | FestivalMood::Leaf => {
                        paint_rotated_ellipse(window, cx, cy, s * 1.7, s, p.rotation + t_of(p, progress) * std::f32::consts::PI * 2.0, color);
                    }
                    FestivalMood::Lantern => {
                        // 圆角矩形 size × size*1.3，圆角 size*0.45；顶部 2px 短线。
                        window.paint_quad(gpui::quad(
                            gpui::Bounds {
                                origin: Point::new(px(cx - s / 2.0), px(cy - s * 1.3 / 2.0)),
                                size: gpui::size(px(s), px(s * 1.3)),
                            },
                            gpui::Corners::all(px(s * 0.45)),
                            color,
                            gpui::Edges::all(px(0.0)),
                            gpui::transparent_black(),
                            gpui::BorderStyle::default(),
                        ));
                        paint_line(window, cx, cy - s * 0.65, cx, cy - s * 0.65 - 2.0, color, 1.0);
                    }
                    FestivalMood::Heart => paint_heart(window, cx, cy, s, color),
                    FestivalMood::Confetti => {
                        paint_rotated_rect(window, cx, cy, s, s * 0.45, p.rotation + t_of(p, progress) * std::f32::consts::PI * 4.0, color);
                    }
                    FestivalMood::Pumpkin => {
                        paint_ellipse(window, cx, cy + s * 0.15, s * 1.3, s, color);
                        paint_line(window, cx, cy - s * 0.35, cx, cy - s * 0.6, color, 1.2);
                    }
                }
            }
        },
    )
    .absolute()
    .top(px(0.0))
    .left(px(0.0))
    .size_full()
}

fn t_of(p: &Particle, progress: f32) -> f32 {
    (progress * p.speed + p.phase) % 1.0
}

fn paint_circle(window: &mut Window, cx: f32, cy: f32, r: f32, color: gpui::Hsla) {
    let mut b = PathBuilder::fill();
    b.move_to(Point::new(px(cx + r), px(cy)));
    b.arc_to(Point::new(px(r), px(r)), px(0.0), false, true, Point::new(px(cx - r), px(cy)));
    b.arc_to(Point::new(px(r), px(r)), px(0.0), false, true, Point::new(px(cx + r), px(cy)));
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_line(window: &mut Window, x0: f32, y0: f32, x1: f32, y1: f32, color: gpui::Hsla, width: f32) {
    let mut b = PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        ..Default::default()
    }));
    b.move_to(Point::new(px(x0), px(y0)));
    b.line_to(Point::new(px(x1), px(y1)));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// 椭圆（用两段三次贝塞尔近似，水平半径 rx / 垂直半径 ry）。
fn paint_ellipse(window: &mut Window, cx: f32, cy: f32, w: f32, h: f32, color: gpui::Hsla) {
    let k = 0.5522848;
    let rx = w / 2.0;
    let ry = h / 2.0;
    let mut b = PathBuilder::fill();
    b.move_to(Point::new(px(cx + rx), px(cy)));
    b.cubic_bezier_to(
        Point::new(px(cx), px(cy + ry)),
        Point::new(px(cx + rx), px(cy + ry * k)),
        Point::new(px(cx + rx * k), px(cy + ry)),
    );
    b.cubic_bezier_to(
        Point::new(px(cx - rx), px(cy)),
        Point::new(px(cx - rx * k), px(cy + ry)),
        Point::new(px(cx - rx), px(cy + ry * k)),
    );
    b.cubic_bezier_to(
        Point::new(px(cx), px(cy - ry)),
        Point::new(px(cx - rx), px(cy - ry * k)),
        Point::new(px(cx - rx * k), px(cy - ry)),
    );
    b.cubic_bezier_to(
        Point::new(px(cx + rx), px(cy)),
        Point::new(px(cx + rx * k), px(cy - ry)),
        Point::new(px(cx + rx), px(cy - ry * k)),
    );
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// 旋转椭圆（花瓣 / 叶子）：先按 `rotation` 旋转坐标系再画轴对齐椭圆。
fn paint_rotated_ellipse(window: &mut Window, cx: f32, cy: f32, w: f32, h: f32, rotation: f32, color: gpui::Hsla) {
    let k = 0.5522848;
    let rx = w / 2.0;
    let ry = h / 2.0;
    let (sin, cos) = rotation.sin_cos();
    let rot = |x: f32, y: f32| Point::new(px(cx + x * cos - y * sin), px(cy + x * sin + y * cos));
    let mut b = PathBuilder::fill();
    b.move_to(rot(rx, 0.0));
    b.cubic_bezier_to(rot(0.0, ry), rot(rx, ry * k), rot(rx * k, ry));
    b.cubic_bezier_to(rot(-rx, 0.0), rot(-rx * k, ry), rot(-rx, ry * k));
    b.cubic_bezier_to(rot(0.0, -ry), rot(-rx, -ry * k), rot(-rx * k, -ry));
    b.cubic_bezier_to(rot(rx, 0.0), rot(rx * k, -ry), rot(rx, -ry * k));
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// 旋转矩形（彩纸）。
fn paint_rotated_rect(window: &mut Window, cx: f32, cy: f32, w: f32, h: f32, rotation: f32, color: gpui::Hsla) {
    let (sin, cos) = rotation.sin_cos();
    let rot = |x: f32, y: f32| Point::new(px(cx + x * cos - y * sin), px(cy + x * sin + y * cos));
    let mut b = PathBuilder::fill();
    b.move_to(rot(-w / 2.0, -h / 2.0));
    b.line_to(rot(w / 2.0, -h / 2.0));
    b.line_to(rot(w / 2.0, h / 2.0));
    b.line_to(rot(-w / 2.0, h / 2.0));
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// 心形（上游 `_drawShape` 的两段 cubicTo）。
fn paint_heart(window: &mut Window, cx: f32, cy: f32, s: f32, color: gpui::Hsla) {
    let p = |x: f32, y: f32| Point::new(px(cx + x), px(cy + y));
    let mut b = PathBuilder::fill();
    b.move_to(p(0.0, s * 0.9));
    b.cubic_bezier_to(p(0.0, -s * 0.35), p(-s * 1.6, -s * 0.2), p(-s * 0.7, -s * 1.2));
    b.cubic_bezier_to(p(0.0, s * 0.9), p(s * 0.7, -s * 1.2), p(s * 1.6, -s * 0.2));
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// 节日徽标（上游 `FestivalBadge`）。
pub fn festival_badge(
    codepoint: u32,
    color: gpui::Hsla,
    name: &str,
    on_tap: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    div()
        .flex()
        .flex_row()
        .items_center()
        .px(px(dims::SPACE12))
        .py(px(7.0))
        .rounded(px(dims::RADIUS_PILL))
        .bg(crate::theme::argb(0x57000000))
        .id(ElementId::Name(format!("festival-badge-{name}").into()))
        .cursor_pointer()
        .on_click(on_tap)
        .child(icon_glyph(codepoint, 15.0, color))
        .child(div().w(px(6.0)))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(12.0))
                .font_weight(W700)
                .text_color(gpui::white())
                .child(SharedString::from(name.to_string())),
        )
}

/// 节日祝福卡片内容（上游 `FestivalCard`）；返回居中容器内的卡片本体。
pub fn festival_card(
    palette: &Palette,
    codepoint: u32,
    color_rgb: (u8, u8, u8),
    mood: FestivalMood,
    name: &str,
    greeting: &str,
    progress: f32,
    on_confirm: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Div {
    let (r, g, b) = color_rgb;
    let color: gpui::Hsla = gpui::rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32).into();
    let dark = crate::theme::lerp_hsla(color, gpui::black(), 0.18);
    let header_h = 132.0;
    let header = div()
        .relative()
        .w_full()
        .h(px(header_h))
        .overflow_hidden()
        .bg(gpui::linear_gradient(
            135.0,
            gpui::linear_color_stop(dark, 0.0),
            gpui::linear_color_stop(crate::theme::alpha(color, 0.82), 1.0),
        ))
        .child(particles_layer(mood, gpui::white(), progress))
        .child(
            div()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(icon_glyph(codepoint, 52.0, gpui::white())),
        );
    let body = div()
        .flex()
        .flex_col()
        .items_start()
        .pl(px(dims::SPACE20))
        .pt(px(18.0))
        .pr(px(dims::SPACE20))
        .pb(px(dims::SPACE20))
        .w_full()
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(22.0))
                .font_weight(W800)
                .text_color(palette.text_primary)
                .child(SharedString::from(name.to_string())),
        )
        .child(div().h(px(6.0)))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .font_weight(W400)
                .text_color(palette.text_secondary)
                .line_height(px(14.0 * 1.5))
                .child(SharedString::from(greeting.to_string())),
        )
        .child(div().h(px(dims::SPACE16)))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .w_full()
                .min_h(px(48.0))
                .rounded(px(dims::RADIUS_MD))
                .bg(palette.accent)
                .id("festival-card-ok")
                .cursor_pointer()
                .on_click(on_confirm)
                .child(
                    div()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(14.0))
                        .font_weight(W500)
                        .text_color(palette.on_accent)
                        .child(SharedString::from("收下祝福")),
                ),
        )
        .child(div().h(px(10.0)))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(11.0))
                .font_weight(W500)
                .text_color(palette.text_tertiary)
                .child(SharedString::from("节日氛围可在 设置 - 应用 中关闭")),
        );
    let card = div()
        .flex()
        .flex_col()
        .items_stretch()
        .w(px(320.0))
        .rounded(px(dims::RADIUS_LG))
        .bg(palette.card)
        .overflow_hidden()
        .child(header)
        .child(body);
    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(card)
}

/// 包成 `AnyElement`（供上层 Stack 叠放）。
pub fn any(el: impl IntoElement) -> AnyElement {
    el.into_any_element()
}

/// 占位。
#[allow(dead_code)]
pub fn _marker() -> gpui::FontWeight {
    W400
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mood_params_match_upstream_table() {
        assert_eq!(mood_params(FestivalMood::Snow), (34, 2.0, 4.5, 0.55, 1.0, 0.02));
        assert_eq!(mood_params(FestivalMood::Drizzle), (38, 5.0, 11.0, 1.5, 2.4, 0.008));
        assert_eq!(mood_params(FestivalMood::None), (0, 0.0, 0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn particles_are_deterministic_per_mood() {
        let a = build_particles(FestivalMood::Lantern);
        let b = build_particles(FestivalMood::Lantern);
        assert_eq!(a, b);
        assert_eq!(a.len(), 10);
        let c = build_particles(FestivalMood::Snow);
        assert_ne!(a, c);
        assert!(a.iter().all(|p| p.tint < 3 && (0.0..=1.0).contains(&p.x)));
    }

    #[test]
    fn pose_rises_for_lantern_and_falls_for_snow() {
        let p = Particle { x: 0.5, phase: 0.0, speed: 1.0, size: 3.0, sway: 0.0, rotation: 0.0, tint: 0 };
        let (_, _) = particle_pose(&p, FestivalMood::Lantern, 0.0, 100.0, 100.0);
        let ((_, y0), _) = particle_pose(&p, FestivalMood::Lantern, 0.25, 100.0, 100.0);
        let ((_, y1), _) = particle_pose(&p, FestivalMood::Snow, 0.25, 100.0, 100.0);
        assert!((y0 - 75.0).abs() < 1e-3);
        assert!((y1 - 25.0).abs() < 1e-3);
    }
}
