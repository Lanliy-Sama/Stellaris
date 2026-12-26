//! Stellaris Game 桌面入口：打开 940×560 主窗口（与 Flutter 原版默认尺寸一致，
//! 隐藏系统标题栏，由界面自绘），装载主题与字体。
//!
//! CI 无头验证：设置 `GPUI_CAPTURE_PATH` 后，应用用 WgpuHeadlessRenderer 把真实
//! Scene 读回为 PNG，并把场景图元导出到日志做场景级几何校验。
//! 相关环境变量（仅截图 / 调试用）：
//! - `STELLARIS_CAPTURE_PLATFORM`：覆盖平台判定（复现另一平台的布局）；
//! - `STELLARIS_CAPTURE_OS`：固定首页版本行的系统文案；
//! - `STELLARIS_TAB`：初始页签（序号、代号或导航标签，截图复现用）；
//! - `STELLARIS_SAMPLE_SERVERS`：置 1 时服务器页填充离线示例数据；
//! - `STELLARIS_SAMPLE_BOOKMARKS`：置 1 时收藏页填充离线示例数据；
//! - `STELLARIS_THEME`：主题索引或标签；
//! - `STELLARIS_OFFLINE`：不发起任何远程请求。

mod assets;
mod dashboard;
mod favorites;
mod fonts;
mod icons;
mod icons_data;
mod motion;
mod nav;
mod paint;
mod palette;
mod platform;
mod scene_dump;
mod servers;
mod settings;
mod shell;
mod theme;
mod tokens;
mod widgets;

use gpui::{
    App, AppContext, Bounds, DevicePixels, PlatformHeadlessRenderer, QuitMode, Size, TitlebarOptions,
    WindowBounds, WindowOptions, px, size,
};
use gpui_platform::application;
use gpui_renderer_wgpu::WgpuHeadlessRenderer;

fn main() {
    eprintln!("[stellaris] starting v{}", env!("CARGO_PKG_VERSION"));
    theme::init_from_env();
    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            eprintln!("[stellaris] run closure entered");
            fonts::resolve(cx);
            eprintln!(
                "[stellaris] platform={} offline={} theme={} tab={:?}",
                platform::operating_system(),
                platform::offline(),
                theme::id().label(),
                std::env::var("STELLARIS_TAB").ok(),
            );

            // 首次启动且从未设置昵称：Flutter 会先引导设置头像与昵称；该对话框在后续里程碑接入。
            let username = String::new();

            let bounds = Bounds::centered(
                None,
                size(px(tokens::WINDOW_WIDTH), px(tokens::WINDOW_HEIGHT)),
                cx,
            );
            let window_task = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(tokens::BREAKPOINT_NARROW), px(440.0))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Stellaris Game".into()),
                        // 对应 window_manager 的 `TitleBarStyle.hidden`。
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                move |_, cx| cx.new(|cx| shell::Shell::new(username, cx)),
            );
            eprintln!("[stellaris] window open requested");
            cx.activate(true);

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
                    // 入场动画（胶囊 260ms）与图片精灵需要多帧渲染推进到终态；
                    // 断言针对静止终态，先连续渲染约 0.7s 再读回。
                    for frame in 0..12 {
                        let drawn = cx.update_window(handle.into(), |_root, window, app| {
                            let _ = window.draw(app);
                        });
                        if drawn.is_err() {
                            eprintln!("[stellaris] draw failed at frame {frame}");
                            return;
                        }
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(60))
                            .await;
                    }
                    let capture_result = cx.update_window(handle.into(), |_root, window, app| {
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
                        // headless renderer 用独立 atlas：文字 / 图标 / 图片精灵会被丢弃，但底色、
                        // 边框、圆角等几何完整，足以做区域像素断言；文字位置用场景导出校验。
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
