//! 内嵌资源：应用徽标（用户提供的 256×256 图标）与每日风景默认图。
//!
//! 上游从 `assets/logo.png`、`assets/scenery/daily.jpg` 读入资源包；这里在
//! 编译期用 `include_bytes!` 内嵌，并同步解码成 `RenderImage`（BGRA 预乘），
//! 避免无头截图时依赖异步资源加载。

use gpui::{ImageId, RenderImage};
use std::sync::Arc;
use std::sync::OnceLock;

/// 应用徽标 PNG（256×256，用户提供的图标转出）。
pub const LOGO_PNG: &[u8] = include_bytes!("../../../assets/logo.png");
/// 每日风景默认图（JPEG）。
pub const SCENERY_JPG: &[u8] = include_bytes!("../../../assets/scenery/daily.jpg");
/// Material Icons 字体（Flutter 官方 `fonts.zip` 同一份 OTF，含全部变体）。
pub const MATERIAL_ICONS_OTF: &[u8] = include_bytes!("../../../assets/fonts/MaterialIcons-Regular.otf");

/// 把 RGBA 图像数据转为 GPUI 期望的 BGRA 帧数据（与 gpui 内部 `decode_static_image` 一致）。
fn decode_to_render_image(bytes: &[u8]) -> Option<RenderImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let mut data = img.into_rgba8();
    for pixel in data.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Some(RenderImage::new(vec![image::Frame::new(data)]))
}

/// 应用徽标（缓存一次）。
pub fn logo() -> Option<Arc<RenderImage>> {
    static CACHE: OnceLock<Option<Arc<RenderImage>>> = OnceLock::new();
    CACHE
        .get_or_init(|| decode_to_render_image(LOGO_PNG).map(Arc::new))
        .clone()
}

/// 每日风景默认图（缓存一次）。
pub fn scenery() -> Option<Arc<RenderImage>> {
    static CACHE: OnceLock<Option<Arc<RenderImage>>> = OnceLock::new();
    CACHE
        .get_or_init(|| decode_to_render_image(SCENERY_JPG).map(Arc::new))
        .clone()
}

/// 未使用占位：保留 ImageId 类型引用，避免清理导入时误删。
#[allow(dead_code)]
pub fn _image_id_marker() -> ImageId {
    ImageId(0)
}
