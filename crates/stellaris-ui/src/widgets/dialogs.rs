//! 浮层与弹窗：主题切换的水滴揭示遮罩（上游 `ThemeWaterDropHost`）。
//!
//! 上游用 `ClipPath` + `Path.combine(difference, rect, circle)` 把旧主题色
//! 从点击处向外“挖开”，再叠一圈模糊的 `accent@22%` 3px 描边；`easeOutCubic`
//! 曲线，总时长 `motionReveal = 580ms`。GPUI 没有 path 布尔运算，这里用
//! 四块矩形 + 四角扇形近似“矩形减圆”（几何等价），边缘再画一圈描边圆。

use crate::theme::{alpha, argb, Palette};
use gpui::{div, px, canvas, Div, ParentElement, Styled};
use std::f32::consts::PI;

/// 水滴揭示遮罩（旧主题色铺满、从 `origin` 挖出半径 `radius_frac * max_r` 的圆）。
///
/// `size` 为窗口逻辑尺寸。
pub fn water_drop_overlay(
    old_palette: &Palette,
    origin: (f32, f32),
    progress: f32,
    size: (f32, f32),
) -> Div {
    let (w, h) = size;
    let (ox, oy) = origin;
    let max_r = max_reveal_radius(origin, size);
    let radius = (max_r * progress).max(0.0);
    let bg = old_palette.background;
    let edge = alpha(old_palette.accent, 0.22);
    let p = *old_palette;
    let palette_copy = p;

    // 四块矩形覆盖“矩形减圆”的互补区域：上/下两条整宽 + 左/右两条与圆相切高度。
    let top_h = (oy - radius).max(0.0);
    let bottom_top = (oy + radius).min(h);
    let left_w = (ox - radius).max(0.0);
    let right_left = (ox + radius).min(w);
    let band_top = top_h.min(h);
    let band_h = (bottom_top - band_top).max(0.0);

    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .w(px(w))
        .h(px(h))
        .child(canvas(
            |_bounds, _window, _cx| {},
            move |_bounds, _state, window, _cx| {
                // 上带
                if band_top > 0.0 {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(px(0.0), px(0.0)),
                            size: gpui::size(px(w), px(band_top)),
                        },
                        bg,
                    ));
                }
                // 下带
                if bottom_top < h {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(px(0.0), px(bottom_top)),
                            size: gpui::size(px(w), px(h - bottom_top)),
                        },
                        bg,
                    ));
                }
                // 左带（与圆同高）
                if left_w > 0.0 && band_h > 0.0 {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(px(0.0), px(band_top)),
                            size: gpui::size(px(left_w), px(band_h)),
                        },
                        bg,
                    ));
                }
                // 右带（与圆同高）
                if right_left < w && band_h > 0.0 {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds {
                            origin: gpui::point(px(right_left), px(band_top)),
                            size: gpui::size(px(w - right_left), px(band_h)),
                        },
                        bg,
                    ));
                }
                // 四角扇形补齐（圆角外侧）：用四分之一圆与带之间的近似三角。
                paint_corner_wedges(window, ox, oy, radius, w, h, bg);

                // 水滴边缘描边：accent@22%, 3px 宽，模糊 6。
                if radius > 0.0 {
                    paint_circle_edge(window, ox, oy, radius, edge, 3.0, 6.0);
                }
                let _ = palette_copy;
            },
        ))
}

/// 计算从点击点到四角最大距离 + 8（上游 `_maxRevealRadius`）。
pub fn max_reveal_radius(origin: (f32, f32), size: (f32, f32)) -> f32 {
    let (ox, oy) = origin;
    let (w, h) = size;
    let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
    let mut max_d: f32 = 0.0;
    for (cx, cy) in corners {
        let d = ((cx - ox).powi(2) + (cy - oy).powi(2)).sqrt();
        if d > max_d {
            max_d = d;
        }
    }
    max_d + 8.0
}

/// 补充圆周外侧与四角之间的扇形区域：用多个三角形近似圆弧。
fn paint_corner_wedges(
    window: &mut gpui::Window,
    cx: f32,
    cy: f32,
    r: f32,
    w: f32,
    h: f32,
    color: gpui::Hsla,
) {
    if r <= 0.0 {
        return;
    }
    // 圆在 (cx,cy)，半径 r；四角区域是矩形 corner 到圆的两条切线之间的区域。
    // 用径向条带填充四角小方块区域（最多 4 个），每个区域半径从 r 到 corner 距离。
    let corners = [
        (0.0f32, 0.0f32, 0.0f32, 0.0f32, -1.0f32, -1.0f32), // 左上：x<ox-r 时已由上/左带覆盖，这里填角
        (w, 0.0, 0.0, 0.0, 1.0, -1.0),
        (0.0, h, 0.0, h, -1.0, 1.0),
        (w, h, w, h, 1.0, 1.0),
    ];
    const SEGS: usize = 12;
    for (corner_x, corner_y, clamp_x, clamp_y, sx, sy) in corners {
        // 只处理位于圆所在象限的角（角在圆的外侧象限）。
        let dx = corner_x - cx;
        let dy = corner_y - cy;
        if dx * sx < 0.0 || dy * sy < 0.0 {
            continue;
        }
        let dist = (dx * dx + dy * dy).sqrt();
        if dist <= r {
            continue;
        }
        // 以圆心为中心，把 [0, 90°] 扇形分成 SEGS 份，每份画一个四边形（内弧点 → 外角点）。
        let base = match (sx, sy) {
            (-1.0, -1.0) => PI,
            (1.0, -1.0) => 1.5 * PI,
            (-1.0, 1.0) => 0.5 * PI,
            _ => 0.0,
        };
        let _ = (corner_x, corner_y);
        for i in 0..SEGS {
            let a0 = base + (PI / 2.0) * (i as f32 / SEGS as f32);
            let a1 = base + (PI / 2.0) * ((i + 1) as f32 / SEGS as f32);
            let (sin0, cos0) = a0.sin_cos();
            let (sin1, cos1) = a1.sin_cos();
            let p0 = gpui::point(px(cx + r * cos0), px(cy + r * sin0));
            let p1 = gpui::point(px(cx + r * cos1), px(cy + r * sin1));
            let far0 = gpui::point(
                px((cx + (dist + 4.0) * cos0).clamp(0.0, w)),
                px((cy + (dist + 4.0) * sin0).clamp(0.0, h)),
            );
            let far1 = gpui::point(
                px((cx + (dist + 4.0) * cos1).clamp(0.0, w)),
                px((cy + (dist + 4.0) * sin1).clamp(0.0, h)),
            );
            let mut builder = gpui::PathBuilder::fill();
            builder.move_to(p0);
            builder.line_to(far0);
            builder.line_to(far1);
            builder.line_to(p1);
            builder.close();
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        }
        let _ = (clamp_x, clamp_y);
    }
}

/// 画一圈描边圆（折线近似），带扩张宽度模拟模糊。
fn paint_circle_edge(
    window: &mut gpui::Window,
    cx: f32,
    cy: f32,
    r: f32,
    color: gpui::Hsla,
    stroke_width: f32,
    blur_sigma: f32,
) {
    // GPUI 的 path stroke 支持 line_width；模糊无法表达，用三层半透明描边近似。
    let layers = [
        (stroke_width + blur_sigma * 2.0, color.opacity(0.25)),
        (stroke_width + blur_sigma, color.opacity(0.45)),
        (stroke_width, color),
    ];
    const SEGS: usize = 128;
    for (width, col) in layers {
        let mut builder = gpui::PathBuilder::stroke(px(width));
        for i in 0..=SEGS {
            let a = 2.0 * PI * (i as f32 / SEGS as f32);
            let (sin, cos) = a.sin_cos();
            let pt = gpui::point(px(cx + r * cos), px(cy + r * sin));
            if i == 0 {
                builder.move_to(pt);
            } else {
                builder.line_to(pt);
            }
        }
        if let Ok(path) = builder.build() {
            window.paint_path(path, col);
        }
    }
}

/// 弹窗遮罩色（上游 `astralDialogBarrierColor = 0x59000000`）。
pub fn dialog_barrier() -> gpui::Hsla {
    argb(crate::theme::DIALOG_BARRIER)
}
