//! GPUI 锚点：复刻 HomePage 的 UserIpBox 卡片，验证编译 + 无头截图 + 像素对齐链路。
//! 数值全部来自 docs/specs/home.md（源码核对版），1px = 1px。
//! 阶段日志用于 CI 诊断：确认 app 初始化 / 字体 / 窗口 / render 是否真的跑起来。

use gpui::{
    App, AppContext, Bounds, Context, DevicePixels, IntoElement, ParentElement, QuitMode, Render,
    SharedString, Size, Styled, Window, WindowBounds, WindowOptions, div, px, size,
};
use gpui::PlatformHeadlessRenderer;
use gpui_platform::application;
use gpui_renderer_wgpu::WgpuHeadlessRenderer;
use std::sync::atomic::{AtomicBool, Ordering};

/// render 只打印一次，避免刷屏。
static RENDER_LOGGED: AtomicBool = AtomicBool::new(false);

/// Material 3 亮色基准色（阶段 2 统一到主题令牌模块）。
const C_PRIMARY: gpui::Hsla = gpui::hsla(0.62, 0.62, 0.49, 1.0);
const C_ON_SURFACE: gpui::Hsla = gpui::hsla(0.0, 0.0, 0.12, 1.0);
const C_SURFACE: gpui::Hsla = gpui::hsla(0.0, 0.0, 0.98, 1.0);
const C_OUTLINE: gpui::Hsla = gpui::hsla(0.0, 0.0, 0.85, 1.0);

struct Anchor {
    title: SharedString,
}

impl Render for Anchor {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if !RENDER_LOGGED.swap(true, Ordering::Relaxed) {
            eprintln!("[gpui-anchor] render called");
        }
        // HomePage：Padding(14,14,14,14) + 卡片 r8 / contentPadding 12
        div()
            .size_full()
            .bg(C_SURFACE)
            .p(px(14.0))
            .font_family("MiSans")
            .child(
                div()
                    .w(px(720.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(C_OUTLINE)
                    .bg(gpui::white())
                    .p(px(12.0))
                    // 标题行：Icon(person, primary, 22) + 8 + 文本 18 w400
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded_full()
                                    .bg(C_PRIMARY),
                            )
                            .child(
                                div()
                                    .text_size(px(18.0))
                                    .text_color(C_ON_SURFACE)
                                    .child(self.title.clone()),
                            ),
                    )
                    .child(div().h(px(14.0)))
                    // 用户名输入框：label 12 + OutlineInputBorder + contentPadding v12 h12
                    .child(
                        div()
                            .w_full()
                            .h(px(56.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(C_PRIMARY)
                            .px(px(12.0))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(C_PRIMARY)
                                    .child("Username"),
                            )
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .text_color(C_ON_SURFACE)
                                    .child("Stellaris"),
                            ),
                    )
                    .child(div().h(px(14.0)))
                    // 房间选择器：label + 值
                    .child(
                        div()
                            .w_full()
                            .h(px(56.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(C_OUTLINE)
                            .px(px(12.0))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(C_PRIMARY)
                                    .child("Select room"),
                            )
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .text_color(C_ON_SURFACE)
                                    .child("Select room"),
                            ),
                    ),
            )
    }
}

fn main() {
    eprintln!("[gpui-anchor] starting");
    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            eprintln!("[gpui-anchor] run closure entered");
            // 加载与 Flutter/Tauri 版相同的 MiSans 字体，保证字形度量一致。
            // 路径相对本源文件 crates/stellaris-ui/src/ 向上三级到仓库根。
            let fonts: Vec<std::borrow::Cow<'static, [u8]>> = vec![
                std::borrow::Cow::Borrowed(include_bytes!("../../../public/fonts/MiSans-Regular.ttf")),
                std::borrow::Cow::Borrowed(include_bytes!("../../../public/fonts/MiSans-Demibold.ttf")),
            ];
            match cx.text_system().add_fonts(fonts) {
                Ok(()) => eprintln!("[gpui-anchor] fonts loaded"),
                Err(error) => eprintln!("[gpui-anchor] font error: {error:#}"),
            }

            let bounds = Bounds::centered(None, size(px(1280.0), px(860.0)), cx);
            let window_task = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| {
                    cx.new(|_| Anchor {
                        title: "User info".into(),
                    })
                },
            );
            eprintln!("[gpui-anchor] window open requested");
            cx.activate(true);

            // CI 无头像素验证：等窗口就绪后用应用内 GPU 读回把真实 Scene 存为 PNG。
            // 目标路径由 GPUI_CAPTURE_PATH 提供（CI 中指向仓库根 gpui-anchor.png）；
            // 未设置时跳过截图（正常桌面使用不走此分支）。
            if let Ok(capture_path) = std::env::var("GPUI_CAPTURE_PATH") {
                eprintln!("[gpui-anchor] capture requested -> {capture_path}");
                cx.spawn(async move |cx: &mut gpui::AsyncApp| {
                    let handle = match window_task.await {
                        Ok(handle) => handle,
                        Err(error) => {
                            eprintln!("[gpui-anchor] window task error: {error:#}");
                            return;
                        }
                    };
                    eprintln!("[gpui-anchor] window ready, drawing scene");
                    let capture_result = cx.update_window(handle.into(), |_root, window, app| {
                        // 产出真实帧并读取已渲染场景（bench-support）。
                        let _ = window.draw(app);
                        let scene = window.rendered_scene();
                        let scale = window.scale_factor();
                        let vp = window.viewport_size();
                        let capture_size = Size {
                            width: DevicePixels((f32::from(vp.width) * scale) as i32),
                            height: DevicePixels((f32::from(vp.height) * scale) as i32),
                        };
                        // headless renderer 用独立 atlas，文字会被丢弃，但几何/底色完整，
                        // 足够做非黑像素断言；文字走 painted_quads 场景级验证（后续里程碑）。
                        let mut renderer = WgpuHeadlessRenderer::new()?;
                        let image = renderer.render_scene_to_image(scene, capture_size)?;
                        image.save(&capture_path)?;
                        Ok::<(), anyhow::Error>(())
                    });
                    match capture_result {
                        Ok(Ok(())) => eprintln!("[gpui-anchor] capture saved: {capture_path}"),
                        Ok(Err(error)) => eprintln!("[gpui-anchor] capture failed: {error:#}"),
                        Err(error) => eprintln!("[gpui-anchor] update_window error: {error:#}"),
                    }
                })
                .detach();
            }
        });
    eprintln!("[gpui-anchor] run returned");
}
