//! CI 无头截图：用 GPUI 的 `HeadlessAppContext` + `WgpuHeadlessRenderer`
//! 把真实渲染出的帧读回为 PNG，并导出场景几何（供断言对账）。
//!
//! 运行方式（Xvfb + 软件 Vulkan，由 Actions workflow 驱动）：
//! ```text
//! STELLARIS_CAPTURE=1 GPUI_CAPTURE_PATH=/path/out.png STELLARIS_TAB=dashboard \
//!   STELLARIS_SAMPLE=1 ./stellaris --capture
//! ```
//! 与上游 CI 一致的三个场景（dashboard / servers / bookmarks）由
//! `STELLARIS_TAB` 切换；`STELLARIS_SAMPLE` 注入样例数据；`STELLARIS_THEME`
//! 可指定主题（默认 insCream）。

use crate::app::StellarisApp;
use crate::theme::Palette;
use gpui::{
    px, AnyWindowHandle, App, AppContext as _, AssetSource, Bounds, HeadlessAppContext, SharedString,
    Size, Window, WindowOptions,
};
use std::path::PathBuf;
use std::sync::Arc;
use stellaris_core::{sample, AppState, ThemeId};

/// 内嵌资源源（与 `assets.rs` 同一套内嵌字节；本模块仅在 test-support 下被调用）。
struct EmbeddedAssets;

impl AssetSource for EmbeddedAssets {
    fn load(&self, path: &str) -> anyhow::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        match path {
            "logo.png" | "assets/logo.png" => Ok(Some(std::borrow::Cow::Borrowed(crate::assets::LOGO_PNG))),
            "scenery/daily.jpg" | "assets/scenery/daily.jpg" => {
                Ok(Some(std::borrow::Cow::Borrowed(crate::assets::SCENERY_JPG)))
            }
            _ => Ok(None),
        }
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

/// 根视图：与真实应用相同的 `StellarisApp`（不额外包裹）。

/// 把字体注册到文本系统（`Noto Sans` 系统字体 + 内嵌 Material Icons）。
fn register_fonts(cx: &mut App) {
    // Material Icons：直接注册进文本系统，保证图标字形按码点解析。
    let fonts: Vec<std::borrow::Cow<'static, [u8]>> =
        vec![std::borrow::Cow::Borrowed(crate::assets::MATERIAL_ICONS_OTF)];
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        eprintln!("[capture] add_fonts failed: {err}");
    }
}

/// 构造截图用初始状态（`STELLARIS_SAMPLE` 注入样例数据）。
pub fn capture_state() -> AppState {
    let mut state = AppState::default();
    state.username = "Lanliy".to_string();
    state.avatar_seed = 3;
    if std::env::var("STELLARIS_SAMPLE").is_ok() || std::env::var("STELLARIS_SAMPLE_SERVERS").is_ok() {
        state.servers = sample::sample_servers();
    }
    if std::env::var("STELLARIS_SAMPLE").is_ok() || std::env::var("STELLARIS_SAMPLE_BOOKMARKS").is_ok() {
        state.bookmarks = sample::sample_bookmarks();
    }
    if let Some(theme) = std::env::var("STELLARIS_THEME").ok() {
        if let Some(id) = parse_theme(&theme) {
            state.settings.theme_index = id.storage_index();
        }
    }
    state
}

fn parse_theme(name: &str) -> Option<ThemeId> {
    match name {
        "insCream" | "cream" => Some(ThemeId::InsCream),
        "elegantGreen" | "green" => Some(ThemeId::ElegantGreen),
        "mistBlue" | "blue" => Some(ThemeId::MistBlue),
        "lavenderGrey" | "lavender" => Some(ThemeId::LavenderGrey),
        "cementGrey" | "grey" => Some(ThemeId::CementGrey),
        "darkCoffee" | "dark" => Some(ThemeId::DarkCoffee),
        "cyber2077" | "cyber" => Some(ThemeId::Cyber2077),
        _ => None,
    }
}

/// 导出场景几何到 stdout（供 CI 断言：图元包围盒 + 画板尺寸）。
fn dump_scene(window: &Window) {
    let scene = window.rendered_scene();
    println!("SCENE quads={} paths={} shadows={}", scene.quads.len(), scene.paths.len(), scene.shadows.len());
    for q in &scene.quads {
        let b = &q.bounds;
        let r = &q.corner_radii;
        println!(
            "Q x={:.1} y={:.1} w={:.1} h={:.1} bw={:.0},{:.0},{:.0},{:.0} r={:.1},{:.1},{:.1},{:.1} #bg={:?}",
            b.origin.x.as_f32(),
            b.origin.y.as_f32(),
            b.size.width.as_f32(),
            b.size.height.as_f32(),
            q.border_widths.top.as_f32(),
            q.border_widths.right.as_f32(),
            q.border_widths.bottom.as_f32(),
            q.border_widths.left.as_f32(),
            r.top_left.as_f32(),
            r.top_right.as_f32(),
            r.bottom_right.as_f32(),
            r.bottom_left.as_f32(),
            q.background,
        );
    }
    // PaintedPath 的 bounds 是私有字段，仅输出路径数量（CI 以 quads 为几何断言主体）。
    println!("PATHS count={}", scene.paths.len());
}

/// 运行无头截图并写出 PNG。返回退出码。
pub fn run_capture() -> anyhow::Result<()> {
    let out_path = std::env::var("GPUI_CAPTURE_PATH")
        .unwrap_or_else(|_| "gpui-capture.png".to_string());
    let out_path = PathBuf::from(out_path);
    let size = Size {
        width: px(940.0),
        height: px(560.0),
    };
    // 无头上下文：CosmicTextSystem + 内嵌资源 + 真实 wgpu 读回渲染器。
    let text_system = Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("Noto Sans"));
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(EmbeddedAssets),
        || gpui_platform::current_headless_renderer(),
    );
    // 内嵌 Material Icons 字体注册进文本系统（图标按码点渲染）。
    cx.update(|cx| register_fonts(cx));
    // 打开 940×560 逻辑窗口（TestPlatform 默认 2x，随后切到 1x）。
    let window = {
        let state = capture_state();
        cx.open_window(size, move |window, cx| {
            cx.new(|cx| StellarisApp::new(state, window, cx))
        })?
    };
    // 首帧已在 open_window_sync 内绘制；再推进一次确保字体与布局就绪。
    cx.run_until_parked();
    // 隐藏渲染时把 scale factor 固定为 1.0（逻辑像素 = 物理像素，
    // 与上游 Flutter 桌面 1x 截图口径一致），保证 940×560 断言像素可复现。
    // TestPlatform 的窗口默认 scale_factor = 2.0，这里通过模拟显示缩放变更切到 1x。
    let handle: AnyWindowHandle = window.into();
    cx.simulate_window_scale_factor_change(handle, 1.0);
    cx.run_until_parked();
    // 手动再绘一帧（让异步图片加载就绪后再截图）。
    cx.update_window(handle, |_, window, cx| {
        window.draw(cx).clear(cx);
    })?;
    cx.run_until_parked();

    // 导出场景几何（写入日志供 CI 断言）。
    cx.update_window(handle, |_, window, _cx| {
        dump_scene(window);
    })?;

    // 读回 PNG。
    let image = cx.capture_screenshot(handle)?;
    let (w, h) = (image.width(), image.height());
    image.save(&out_path)?;
    println!(
        "CAPTURE_OK path={} size={}x{} palette={:?}",
        out_path.display(),
        w,
        h,
        Palette::of(capture_state().theme_id())
    );
    Ok(())
}

/// 便捷：把无头上下文中的窗口缩放到 1x（测试平台默认 2x）。
pub fn _scale_marker(_w: &Window) {}

/// 占位：保持 `WindowOptions` 导入引用（未来接入可见窗口 headless 模式时用）。
#[allow(dead_code)]
pub fn _options_marker() -> WindowOptions {
    WindowOptions::default()
}

/// 占位：`Bounds` 引用。
#[allow(dead_code)]
pub fn _bounds_marker() -> Bounds<gpui::Pixels> {
    Bounds {
        origin: gpui::point(px(0.0), px(0.0)),
        size: Size {
            width: px(940.0),
            height: px(560.0),
        },
    }
}
