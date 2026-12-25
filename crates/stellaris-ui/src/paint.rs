//! 光栅绘制工具：多色标线性渐变位图与高斯投影。
//!
//! GPUI 0.3.0 的渐变（样式层与场景层）都只支持两个色标，而原版有多处三色标
//! 渐变（玻璃胶囊 0 / 0.58 / 1，风景卡遮罩 0.35 / 0.72 / 1）。这里按 Skia
//! 的求值方式在 CPU 上逐像素求值，生成 BGRA 位图后用 `paint_image` 绘制
//! （支持圆角裁剪），与 Flutter 逐像素一致。

use crate::palette::Argb;
use gpui::{RenderImage, Svg, Styled, px, svg};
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

/// 高斯投影图层：画布比元素每边大 `margin`，用 feGaussianBlur 复刻 Skia 的衰减，
/// 并用 mask 挖掉元素自身区域，因此放在元素前后绘制都可以。
///
/// （GPUI 原生阴影是平滑阶跃衰减，边缘处过重且外扩过远，与 Flutter 形状不同。）
pub fn shadow_svg(
    w: f32,
    h: f32,
    radius: f32,
    shadows: &[Shadow],
    margin: f32,
) -> Svg {
    let full_w = w + 2.0 * margin;
    let full_h = h + 2.0 * margin;
    let mut defs = String::new();
    let mut rects = String::new();
    for (index, layer) in shadows.iter().enumerate() {
        let filter = if layer.blur > 0.0 {
            defs.push_str(&format!(
                "<filter id=\"f{index}\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\" \
color-interpolation-filters=\"sRGB\"><feGaussianBlur stdDeviation=\"{:.3}\"/></filter>",
                blur_to_sigma(layer.blur)
            ));
            format!(" filter=\"url(#f{index})\"")
        } else {
            String::new()
        };
        let x = margin + layer.dx;
        let y = margin + layer.dy;
        rects.push_str(&format!(
            "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" rx=\"{radius:.2}\" \
fill=\"#{:02X}{:02X}{:02X}\" fill-opacity=\"{:.3}\"{filter}/>",
            ((layer.color.0 >> 16) & 0xFF) as usize,
            ((layer.color.0 >> 8) & 0xFF) as usize,
            (layer.color.0 & 0xFF) as usize,
            layer.color.alpha(),
        ));
    }
    let doc = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{full_w:.2}\" height=\"{full_h:.2}\" \
viewBox=\"0 0 {full_w:.2} {full_h:.2}\"><defs>{defs}\
<mask id=\"cut\"><rect width=\"{full_w:.2}\" height=\"{full_h:.2}\" fill=\"#fff\"/>\
<rect x=\"{margin:.2}\" y=\"{margin:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" rx=\"{radius:.2}\" fill=\"#000\"/>\
</mask></defs><g mask=\"url(#cut)\">{rects}</g></svg>"
    );
    svg()
        .data(doc.as_bytes())
        .w(px(full_w))
        .h(px(full_h))
        .flex_shrink_0()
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
}
