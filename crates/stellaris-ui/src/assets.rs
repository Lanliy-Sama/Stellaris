//! 内嵌资源：Logo 与默认风景图（与 Flutter `assets/` 同一份文件）。
//!
//! 解码在首次使用时同步完成并缓存；输出 GPUI 要求的 BGRA `RenderImage`。

use crate::paint::cached_image;
use gpui::RenderImage;
use image::{Frame, ImageBuffer, ImageFormat, ImageReader, Rgba};
use std::io::Cursor;
use std::sync::Arc;

pub static LOGO_PNG: &[u8] = include_bytes!("../../../assets/logo.png");
pub static SCENERY_JPEG: &[u8] = include_bytes!("../../../assets/scenery/daily.jpg");

/// 解码 → RGBA → 交换 R/B 成 BGRA（GPUI 的 `RenderImage` 约定）。
fn decode(bytes: &[u8], format: ImageFormat) -> Option<Arc<RenderImage>> {
    let decoded = ImageReader::with_format(Cursor::new(bytes), format).decode().ok()?;
    let mut rgba = decoded.into_rgba8();
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![Frame::new(rgba)])))
}

/// 品牌徽标（侧栏左上角 56×56）。
pub fn logo() -> Arc<RenderImage> {
    cached_image("logo".to_owned(), || {
        decode(LOGO_PNG, ImageFormat::Png).unwrap_or_else(placeholder)
    })
}

/// 每日风景卡的本地兜底图（无网络 / 首次启动时展示）。
pub fn scenery() -> Arc<RenderImage> {
    cached_image("scenery".to_owned(), || {
        decode(SCENERY_JPEG, ImageFormat::Jpeg).unwrap_or_else(placeholder)
    })
}

/// 解码失败时的 1×1 透明图，保证界面不因资源问题崩溃。
fn placeholder() -> Arc<RenderImage> {
    let buffer = ImageBuffer::from_pixel(1, 1, Rgba([0, 0, 0, 0]));
    Arc::new(RenderImage::new(vec![Frame::new(buffer)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_assets_decode() {
        assert!(decode(LOGO_PNG, ImageFormat::Png).is_some(), "logo.png must decode");
        let scenery = decode(SCENERY_JPEG, ImageFormat::Jpeg).expect("daily.jpg must decode");
        let size = scenery.size(0);
        assert!(size.width.0 > 0 && size.height.0 > 0);
    }
}
