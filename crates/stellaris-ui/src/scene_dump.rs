//! 场景导出：把已渲染 `Scene` 的图元写成文本，供 CI 做场景级几何校验。
//!
//! 应用内 GPU 读回使用独立 atlas，会丢掉文字 / 图标 / 图片精灵；但 `Scene` 里仍保留
//! 每个字形与精灵的精确包围盒（逻辑 px × scale），以及全部 quad（底色、边框、圆角）。
//! 据此可以与 Flutter 源码推导出的几何逐项对账。

use gpui::{Hsla, Scene, ScaledPixels};

fn num(value: ScaledPixels) -> f32 {
    value.0
}

fn hex(color: Hsla) -> String {
    let rgba: gpui::Rgba = color.into();
    let channel = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("{:02X}{:02X}{:02X}", channel(rgba.r), channel(rgba.g), channel(rgba.b))
}

/// 导出为逐行文本：`Q`=quad、`S`=阴影、`T`=文字精灵、`P`=彩色精灵（SVG / 位图）、`M`=单色精灵。
pub fn dump(scene: &Scene) -> String {
    let mut out = format!(
        "SCENE quads={} shadows={} paths={} underlines={} mono={} subpixel={} poly={}\n",
        scene.quads.len(),
        scene.shadows.len(),
        scene.paths.len(),
        scene.underlines.len(),
        scene.monochrome_sprites.len(),
        scene.subpixel_sprites.len(),
        scene.polychrome_sprites.len(),
    );
    for (index, quad) in scene.quads.iter().enumerate() {
        let b = &quad.bounds;
        let w = &quad.border_widths;
        let r = &quad.corner_radii;
        let bg: String = format!("{:?}", quad.background).chars().take(96).collect();
        out.push_str(&format!(
            "Q {index} x={:.1} y={:.1} w={:.1} h={:.1} bw={:.0},{:.0},{:.0},{:.0} r={:.1},{:.1},{:.1},{:.1} border={} bg={}\n",
            num(b.origin.x),
            num(b.origin.y),
            num(b.size.width),
            num(b.size.height),
            num(w.top),
            num(w.right),
            num(w.bottom),
            num(w.left),
            num(r.top_left),
            num(r.top_right),
            num(r.bottom_right),
            num(r.bottom_left),
            hex(quad.border_color),
            bg,
        ));
    }
    for (index, shadow) in scene.shadows.iter().enumerate() {
        let b = &shadow.bounds;
        out.push_str(&format!(
            "S {index} x={:.1} y={:.1} w={:.1} h={:.1} blur={:.1} color={}\n",
            num(b.origin.x),
            num(b.origin.y),
            num(b.size.width),
            num(b.size.height),
            num(shadow.blur_radius),
            hex(shadow.color),
        ));
    }
    let mut sprites: Vec<(char, f32, f32, f32, f32, Hsla)> = Vec::new();
    for sprite in &scene.subpixel_sprites {
        sprites.push((
            'T',
            num(sprite.bounds.origin.x),
            num(sprite.bounds.origin.y),
            num(sprite.bounds.size.width),
            num(sprite.bounds.size.height),
            sprite.color,
        ));
    }
    for sprite in &scene.polychrome_sprites {
        sprites.push((
            'P',
            num(sprite.bounds.origin.x),
            num(sprite.bounds.origin.y),
            num(sprite.bounds.size.width),
            num(sprite.bounds.size.height),
            gpui::black(),
        ));
    }
    for sprite in &scene.monochrome_sprites {
        sprites.push((
            'M',
            num(sprite.bounds.origin.x),
            num(sprite.bounds.origin.y),
            num(sprite.bounds.size.width),
            num(sprite.bounds.size.height),
            sprite.color,
        ));
    }
    // 按行（y）再按 x 排序，便于人工对照。
    sprites.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.1.total_cmp(&b.1)));
    for (kind, x, y, w, h, color) in sprites {
        out.push_str(&format!(
            "{kind} x={x:.1} y={y:.1} w={w:.1} h={h:.1} color={}\n",
            hex(color)
        ));
    }
    out
}
