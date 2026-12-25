//! 光栅绘制工具：多色标线性渐变位图、高斯投影位图。
//!
//! GPUI 0.3.0 的渐变（样式层与场景层）都只支持两个色标，而原版有多处三色标
//! 渐变（玻璃胶囊 0 / 0.58 / 1，风景卡遮罩 0.35 / 0.72 / 1）。这里按 Skia
//! 的求值方式在 CPU 上逐像素求值，生成 BGRA 位图后用 `paint_image` 绘制
//! （支持圆角裁剪），与 Flutter 逐像素一致。
//!
//! 投影同理：GPUI 原生阴影是平滑阶跃衰减，`svg()` 的 mask/filter 在 resvg
//! 管线中无法渲染（精灵缺席），因此投影用可分离盒式模糊×3（≈高斯，与 Skia
//! 的 blur 实现同源）在 CPU 上卷积成位图。

use crate::palette::Argb;
use gpui::RenderImage;
use image::{Frame, RgbaImage};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Flutter `BoxShadow.blurRadius` → Skia 的 σ：`0.57735 * r + 0.5`。
pub fn blur_to_sigma(blur_radius: f32) -> f32 {
    if blur_radius > 0.0 {
        0.57735 * blur_radius + 0.5
    } else {
        0.0
    }
}

/// 浮点颜色（sRGB，非预乘）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorF {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ColorF {
    pub const fn from_argb(c: Argb) -> ColorF {
        ColorF { r: c.red(), g: c.green(), b: c.blue(), a: c.alpha() }
    }

    /// `Color.withValues(alpha:)`。
    pub fn with_alpha(self, alpha: f32) -> ColorF {
        ColorF { a: alpha.clamp(0.0, 1.0), ..self }
    }

    /// Skia 渐变的默认插值：预乘空间线性插值，再还原为非预乘。
    pub fn lerp_premultiplied(self, other: ColorF, t: f32) -> ColorF {
        let t = t.clamp(0.0, 1.0);
        let alpha = self.a + (other.a - self.a) * t;
        let unpremultiply = |pre: f32| if alpha > 0.0 { pre / alpha } else { 0.0 };
        ColorF {
            r: unpremultiply(self.r * self.a + (other.r * other.a - self.r * self.a) * t),
            g: unpremultiply(self.g * self.a + (other.g * other.a - self.g * self.a) * t),
            b: unpremultiply(self.b * self.a + (other.b * other.a - self.b * self.a) * t),
            a: alpha,
        }
    }

    fn to_bgra(self) -> [u8; 4] {
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        [channel(self.b), channel(self.g), channel(self.r), channel(self.a)]
    }
}

/// 渐变色标：`position` 为 0..1。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    pub position: f32,
    pub color: ColorF,
}

pub const fn stop(position: f32, color: ColorF) -> GradientStop {
    GradientStop { position, color }
}

/// 分段线性求值（两端 clamp，对应 Flutter 默认的 `TileMode.clamp`）。
pub fn gradient_color(t: f32, stops: &[GradientStop]) -> ColorF {
    let t = t.clamp(0.0, 1.0);
    let Some(first) = stops.first() else {
        return ColorF { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
    };
    let Some(last) = stops.last() else {
        return first.color;
    };
    if t <= first.position {
        return first.color;
    }
    if t >= last.position {
        return last.color;
    }
    for pair in stops.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if t >= a.position && t <= b.position {
            let span = b.position - a.position;
            let local = if span > 0.0 { (t - a.position) / span } else { 1.0 };
            return a.color.lerp_premultiplied(b.color, local);
        }
    }
    last.color
}

/// 逐像素栅格化为 `RenderImage`（GPUI 要求 BGRA）。
pub fn render_image(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Arc<RenderImage> {
    let mut buffer = RgbaImage::new(width.max(1), height.max(1));
    for y in 0..buffer.height() {
        for x in 0..buffer.width() {
            buffer.put_pixel(x, y, image::Rgba(pixel(x, y)));
        }
    }
    Arc::new(RenderImage::new(vec![Frame::new(buffer)]))
}

/// 线性渐变位图。
///
/// `begin` / `end` 为矩形内的逻辑像素坐标：Flutter 的 `topLeft` → `bottomRight`
/// 经 `Alignment.interpolate(rect)` 落在矩形顶点上，参数 t 是像素中心在该线段上的投影。
pub fn gradient_image(
    width: u32,
    height: u32,
    begin: (f32, f32),
    end: (f32, f32),
    stops: &[GradientStop],
) -> Arc<RenderImage> {
    let (dx, dy) = (end.0 - begin.0, end.1 - begin.1);
    let length_sq = dx * dx + dy * dy;
    render_image(width, height, |x, y| {
        let t = if length_sq > 0.0 {
            let (px_, py_) = (x as f32 + 0.5 - begin.0, y as f32 + 0.5 - begin.1);
            (px_ * dx + py_ * dy) / length_sq
        } else {
            0.0
        };
        gradient_color(t, stops).to_bgra()
    })
}

/// 进程内位图缓存：同一个键只栅格化一次。
pub fn cached_image(key: String, build: impl FnOnce() -> Arc<RenderImage>) -> Arc<RenderImage> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<RenderImage>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().expect("image cache poisoned");
    if let Some(image) = guard.get(&key) {
        return image.clone();
    }
    let image = build();
    guard.insert(key, image.clone());
    image
}

/// 一层 Flutter `BoxShadow`（无 spread）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    /// Flutter `blurRadius`。
    pub blur: f32,
    pub color: Argb,
}

impl Shadow {
    pub const fn new(dx: f32, dy: f32, blur: f32, color: Argb) -> Shadow {
        Shadow { dx, dy, blur, color }
    }

    /// 直接给 σ 的投影（对应 `MaskFilter.blur(sigma:)`），反算成 blurRadius 存储。
    pub fn with_sigma(sigma: f32, dx: f32, dy: f32, color: Argb) -> Shadow {
        Shadow { dx, dy, blur: ((sigma - 0.5) / 0.57735).max(0.0), color }
    }
}

/// 投影需要向外留白的范围：偏移 + 3σ 覆盖 99.7% 的高斯能量。
pub fn shadow_margin(shadows: &[Shadow]) -> f32 {
    let reach = shadows
        .iter()
        .map(|s| s.dx.abs().max(s.dy.abs()) + 3.0 * blur_to_sigma(s.blur))
        .fold(0.0f32, f32::max);
    reach.ceil() + 1.0
}

/// 圆角矩形的有符号距离（负在内）。`cx/cy` 为矩形中心，`hw/hh` 为半宽半高。
///
/// 标准圆角盒 SDF：`q = |p−c| − (半宽 − r)`，`d = len(max(q,0)) + min(max(qx,qy),0) − r`。
/// 末尾的 `− radius` 不能少：少了它形状每边会向内缩 `radius`（40×40 变 24×24）。
fn rounded_rect_sdf(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, radius: f32) -> f32 {
    let radius = radius.min(hw).min(hh);
    let dx = (x - cx).abs() - (hw - radius);
    let dy = (y - cy).abs() - (hh - radius);
    let outside_x = dx.max(0.0);
    let outside_y = dy.max(0.0);
    let outside = (outside_x * outside_x + outside_y * outside_y).sqrt();
    let inside = dx.max(dy).min(0.0);
    outside + inside - radius
}

/// 单次盒模糊（水平或垂直），窗口求和 + 归一化（边沿收缩窗口，等价 clamp 语义）。
/// `src` / `dst` 都是行主序的扁平缓冲（`width` × `height`）。
fn box_blur_pass(src: &[f32], dst: &mut [f32], width: usize, height: usize, radius: usize, horizontal: bool) {
    if horizontal {
        for y in 0..height {
            let row = y * width;
            for x in 0..width {
                let lo = x.saturating_sub(radius);
                let hi = (x + radius).min(width - 1);
                let mut sum = 0.0f32;
                for value in &src[row + lo..row + hi + 1] {
                    sum += value;
                }
                dst[row + x] = sum / (hi - lo + 1) as f32;
            }
        }
    } else {
        for x in 0..width {
            for y in 0..height {
                let lo = y.saturating_sub(radius);
                let hi = (y + radius).min(height - 1);
                let mut sum = 0.0f32;
                for row in lo..=hi {
                    sum += src[row * width + x];
                }
                dst[y * width + x] = sum / (hi - lo + 1) as f32;
            }
        }
    }
}

/// 三次盒式模糊近似高斯（与 Skia / CSS blur 的实现同源）。
/// `alpha` 为形状覆盖度图（0..1），在原地按 σ 模糊。
fn box_blur_3(alpha: &mut [f32], width: usize, height: usize, sigma: f32) {
    if sigma <= 0.0 {
        return;
    }
    // 三次盒模糊的理想盒宽（高斯近似的标准公式）。半径 = (宽−1)/2；取
    // [base, base, base−1] 使三盒的等效 σ 与目标偏差 < 1.5%（全用 base 会
    // 超模糊 +7%，把 `wide` 直接当半径更是翻倍）。
    let wide = (12.0 * sigma * sigma / 3.0 + 1.0).sqrt();
    let base = (wide / 2.0).floor() as usize;
    let radii = [base, base, base.saturating_sub(1)];
    if radii.iter().all(|r| *r == 0) {
        return;
    }
    let mut temp = vec![0.0f32; alpha.len()];
    for radius in radii {
        if radius == 0 {
            continue;
        }
        box_blur_pass(alpha, &mut temp, width, height, radius, true);
        box_blur_pass(&temp, alpha, width, height, radius, false);
    }
}

/// 高斯投影位图：画布比元素每边大 `margin`；逐层做「圆角矩形覆盖度 → 三次盒模糊
/// ≈ 高斯」后按 src-over 叠加。与 Skia 的 `MaskFilter.blur` 同源同参，逐像素一致。
///
/// 投影画在元素之后（下层），内容不透明处自然盖住投影中心，无需挖洞。
pub fn shadow_image(
    w: f32,
    h: f32,
    radius: f32,
    shadows: &[Shadow],
    margin: f32,
) -> Arc<RenderImage> {
    let full_w = (w + 2.0 * margin).ceil() as usize;
    let full_h = (h + 2.0 * margin).ceil() as usize;
    let mut accumulated = vec![0.0f32; full_w * full_h];
    for layer in shadows {
        let sigma = blur_to_sigma(layer.blur);
        let mut shape = vec![0.0f32; full_w * full_h];
        let (hw, hh) = (w / 2.0, h / 2.0);
        let cx = margin + layer.dx + hw;
        let cy = margin + layer.dy + hh;
        for y in 0..full_h {
            for x in 0..full_w {
                let d = rounded_rect_sdf(x as f32 + 0.5, y as f32 + 0.5, cx, cy, hw, hh, radius);
                // 1px 宽的平滑边沿，接近 Skia 的抗锯齿覆盖度。
                shape[y * full_w + x] = (0.5 - d).clamp(0.0, 1.0);
            }
        }
        box_blur_3(&mut shape, full_w, full_h, sigma);
        for (acc, value) in accumulated.iter_mut().zip(shape.iter()) {
            // src-over 合成：多层投影互相叠加。
            *acc = *value + *acc * (1.0 - *value);
        }
    }
    let base = ColorF::from_argb(shadows.first().map(|s| s.color).unwrap_or(Argb(0xFF00_0000)));
    render_image(full_w as u32, full_h as u32, |x, y| {
        let a = accumulated[y as usize * full_w + x as usize].clamp(0.0, 1.0);
        ColorF { r: base.r, g: base.g, b: base.b, a }.to_bgra()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::ThemeId;

    const TRANSPARENT: ColorF = ColorF { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
    const BLACK_40: ColorF = ColorF { r: 0.0, g: 0.0, b: 0.0, a: 0.4 };

    #[test]
    fn flutter_blur_radius_converts_to_skia_sigma() {
        assert!((blur_to_sigma(20.0) - 12.047).abs() < 1e-3);
        assert!((blur_to_sigma(12.0) - 7.428).abs() < 1e-3);
        assert_eq!(blur_to_sigma(0.0), 0.0);
    }

    #[test]
    fn premultiplied_lerp_keeps_color_of_transparent_endpoint_dark() {
        // 透明黑 → 40% 黑：中点仍是纯黑、20% 透明度（预乘空间不产生灰边）。
        let mid = TRANSPARENT.lerp_premultiplied(BLACK_40, 0.5);
        assert!((mid.a - 0.2).abs() < 1e-6);
        assert!(mid.r.abs() < 1e-6 && mid.g.abs() < 1e-6 && mid.b.abs() < 1e-6);
        let white = ColorF { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
        let glass = ColorF::from_argb(ThemeId::InsCream.palette().card).with_alpha(0.78);
        let sheen = glass.lerp_premultiplied(white, 0.26);
        assert!((sheen.a - 0.8372).abs() < 1e-4);
        assert!((sheen.r - 1.0).abs() < 1e-5);
    }

    #[test]
    fn gradient_color_is_piecewise_linear_and_clamped() {
        let stops = [stop(0.35, TRANSPARENT), stop(0.72, BLACK_40)];
        assert_eq!(gradient_color(0.0, &stops), TRANSPARENT);
        assert_eq!(gradient_color(1.0, &stops), BLACK_40);
        assert!((gradient_color(0.535, &stops).a - 0.2).abs() < 1e-6);
        assert_eq!(gradient_color(0.9, &stops), BLACK_40);
        assert_eq!(gradient_color(0.5, &[]).a, 0.0);
    }

    #[test]
    fn gradient_image_projects_pixels_onto_the_axis() {
        // 垂直渐变：t 只随 y 变化。
        let image = gradient_image(2, 10, (0.0, 0.0), (0.0, 10.0), &[stop(0.0, TRANSPARENT), stop(1.0, BLACK_40)]);
        assert_eq!(image.size(0).width.0, 2);
        let bytes = image.as_bytes(0).expect("frame");
        // 第 0 行像素中心 y = 0.5 → t = 0.05 → alpha = 0.02 → round(5.1) = 5。
        assert_eq!(bytes[3], 5);
        // 第 9 行像素中心 y = 9.5 → t = 0.95 → alpha = 0.38 → round(96.9) = 97。
        assert_eq!(bytes[9 * 2 * 4 + 3], 97);
    }

    #[test]
    fn shadow_margin_covers_offset_and_three_sigma() {
        let shadows = [Shadow { dx: 0.0, dy: 10.0, blur: 24.0, color: Argb(0x1A00_0000) }];
        // σ = 14.36；10 + 3σ = 53.07 → ceil + 1 = 55。
        assert_eq!(shadow_margin(&shadows), 55.0);
    }

    #[test]
    fn shadow_image_peaks_inside_and_fades_outside() {
        // 无偏移的投影：形状内部 alpha 最高，边缘外 3σ 处衰减到接近 0。
        let shadows = [Shadow::new(0.0, 0.0, 8.0, Argb(0xFF00_0000))];
        let margin = shadow_margin(&shadows);
        let image = shadow_image(40.0, 40.0, 8.0, &shadows, margin);
        let bytes = image.as_bytes(0).expect("frame");
        let full = 40 + 2 * margin as usize;
        let alpha = |x: usize, y: usize| bytes[(y * full + x) * 4 + 3];
        // 形状中心：最浓（blur 8 → σ≈5.1，40 宽的形状中心覆盖度 ≈ 1）。
        let center = alpha(margin as usize + 20, margin as usize + 20);
        // 形状边缘（半宽 20）外 3σ：接近 0。
        let outside = alpha(
            ((margin as usize + 40 + (3.0 * blur_to_sigma(8.0)) as usize).min(full - 1)),
            margin as usize + 20,
        );
        assert!(center > 240, "center alpha = {center}");
        assert!(outside < 8, "outside alpha = {outside}");
        // 各向同性：水平与垂直方向的衰减一致（检验垂直 pass 的步长）。
        let side_x = alpha(margin as usize + 40 + 10, margin as usize + 20);
        let side_y = alpha(margin as usize + 20, margin as usize + 40 + 10);
        assert!((side_x as i32 - side_y as i32).abs() <= 2, "{side_x} vs {side_y}");
    }
}
