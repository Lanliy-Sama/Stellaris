//! Stellaris 桌面入口：装载字体、初始化主题与 i18n，打开 960×540 主窗口
//! （与 Flutter / Tauri 原版默认窗口尺寸一致）。
//!
//! CI 无头验证：设置 `GPUI_CAPTURE_PATH` 后，应用用 WgpuHeadlessRenderer 把真实
//! Scene 读回为 PNG，并把场景图元导出到日志做场景级几何校验。
//! 相关环境变量（仅截图模式使用）：`STELLARIS_CAPTURE_LANG`、`STELLARIS_CAPTURE_PLATFORM`。

mod connect;
mod fonts;
mod home;
mod icons;
mod net;
mod platform;
mod scene_dump;
mod shell;
mod state;
mod symbols;
mod theme;
mod widgets;

use crate::state::AppState;
use gpui::{
    App, AppContext, Bounds, DevicePixels, PlatformHeadlessRenderer, QuitMode, Size, WindowBounds,
    WindowOptions, px, size,
};
use gpui_platform::application;
use gpui_renderer_wgpu::WgpuHeadlessRenderer;
use stellaris_core::i18n;

/// 原版默认窗口尺寸（window_manager: 960×540）。
const WINDOW_WIDTH: f32 = 960.0;
const WINDOW_HEIGHT: f32 = 540.0;

fn main() {
    eprintln!("[stellaris] starting");
    // 预热 EasyTier 的 tokio 运行时（对应旧版 setup，避免首次连接卡住主线程）。
    net::init();
    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            eprintln!("[stellaris] run closure entered");

            // 与 Flutter/Tauri 同一份 MiSans 字形文件，保证度量一致。
            let font_bytes: Vec<std::borrow::Cow<'static, [u8]>> = vec![
                std::borrow::Cow::Borrowed(fonts::REGULAR_TTF),
                std::borrow::Cow::Borrowed(fonts::DEMIBOLD_TTF),
            ];
            match cx.text_system().add_fonts(font_bytes) {
                Ok(()) => eprintln!("[stellaris] fonts loaded"),
                Err(error) => eprintln!("[stellaris] font error: {error:#}"),
            }
            // 字重两档（Demibold / Regular 字形）在首次渲染时按实测步进校准，见 fonts.rs。

            if let Ok(lang) = std::env::var("STELLARIS_CAPTURE_LANG") {
                let lang = lang.trim();
                if !lang.is_empty() {
                    i18n::set_locale(lang);
                }
            }
            // 可选的主题覆盖（截图/调试用）：先于此处的 init 生效，数据库里的设置不再覆盖。
            if let Ok(seed) = std::env::var("STELLARIS_THEME_SEED") {
                let dark = std::env::var("STELLARIS_THEME_DARK")
                    .map(|v| v == "1")
                    .unwrap_or(false);
                theme::init(&seed, dark);
            }

            // 全局状态：从安装目录 /data/astral.db 装载（首次建库写入默认主题/网络配置）。
            let app_state = cx.new(|_| AppState::load());

            let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
            let window_task = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                move |_, cx| cx.new(|cx| shell::Shell::new(app_state.clone(), cx)),
            );
            eprintln!("[stellaris] window open requested");
            cx.activate(true);

            // CI 无头像素验证：等窗口就绪后用应用内 GPU 读回把真实 Scene 存为 PNG。
            // 未设置时跳过（正常桌面使用不走此分支）。
            if let Ok(capture_path) = std::env::var("GPUI_CAPTURE_PATH") {
                eprintln!("[stellaris] capture requested -> {capture_path}");
                cx.spawn(async move |cx: &mut gpui::AsyncApp| {
                    let handle = match window_task.await {
                        Ok(handle) => handle,
                        Err(error) => {
                            eprintln!("[stellaris] window task error: {error:#}");
                            return;
                        }
                    };
                    eprintln!("[stellaris] window ready, drawing scene");
                    let capture_result = cx.update_window(handle.into(), |_root, window, app| {
                        // 产出真实帧并读取已渲染场景（bench-support）。
                        let _ = window.draw(app);
                        let scene = window.rendered_scene();
                        eprintln!("{}", scene_dump::dump(scene));
                        let scale = window.scale_factor();
                        let vp = window.viewport_size();
                        let capture_size = Size {
                            width: DevicePixels((f32::from(vp.width) * scale) as i32),
                            height: DevicePixels((f32::from(vp.height) * scale) as i32),
                        };
                        eprintln!(
                            "[stellaris] viewport {:?} scale {}",
                            (f32::from(vp.width), f32::from(vp.height)),
                            scale
                        );
                        // headless renderer 用独立 atlas：文字/图标精灵会被丢弃，但底色、
                        // 边框、圆角、投影等几何完整，足以做区域像素断言。
                        let mut renderer = WgpuHeadlessRenderer::new()?;
                        let image = renderer.render_scene_to_image(scene, capture_size)?;
                        image.save(&capture_path)?;
                        Ok::<(), anyhow::Error>(())
                    });
                    match capture_result {
                        Ok(Ok(())) => eprintln!("[stellaris] capture saved: {capture_path}"),
                        Ok(Err(error)) => eprintln!("[stellaris] capture failed: {error:#}"),
                        Err(error) => eprintln!("[stellaris] update_window error: {error:#}"),
                    }
                })
                .detach();
            }
        });
    eprintln!("[stellaris] run returned");
}
