//! 入口：真实窗口（GPUI 平台后端）与 `--capture` 无头截图两种模式。
//!
//! 上游 `lib/main.dart` 的对应关系：
//! - 窗口尺寸 940×560、居中、隐藏系统标题栏（自绘 `DesktopTitleBar`）；
//! - 启动即注册内嵌 Material Icons 字体（替代 Flutter 资源包字体）；
//! - `--capture`：CI 用，走 `HeadlessAppContext` + wgpu 读回（见 `capture.rs`）。

use gpui::{
    point, px, size, App, AppContext as _, Bounds, SharedString, TaskExt as _, TitlebarOptions,
    WindowBounds, WindowOptions,
};
use stellaris_core::AppState;
use stellaris_ui::{capture, StellarisApp};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--capture") || std::env::var("STELLARIS_CAPTURE").is_ok() {
        if let Err(err) = capture::run_capture() {
            eprintln!("capture failed: {err:#}");
            std::process::exit(1);
        }
        return;
    }
    run_app();
}

/// 真实窗口模式。
fn run_app() {
    gpui_platform::application().run(|cx: &mut App| {
        // 注册内嵌 Material Icons 字体。
        let fonts: Vec<std::borrow::Cow<'static, [u8]>> =
            vec![std::borrow::Cow::Borrowed(stellaris_ui::assets::MATERIAL_ICONS_OTF)];
        if let Err(err) = cx.text_system().add_fonts(fonts) {
            eprintln!("[stellaris] add_fonts failed: {err}");
        }

        let bounds = Bounds::centered(
            None,
            size(px(stellaris_ui::WINDOW_WIDTH_HINT), px(stellaris_ui::WINDOW_HEIGHT_HINT)),
            cx,
        );

        // 窗口图标：用内嵌 logo.png 解码（Linux X11 生效）。
        let icon = image::load_from_memory(stellaris_ui::assets::LOGO_PNG)
            .ok()
            .map(|img| std::sync::Arc::new(img.to_rgba8()));

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(SharedString::from(stellaris_ui::APP_NAME)),
                // 隐藏系统标题栏，由 `DesktopTitleBar` 自绘（上游 TitleBarStyle.hidden）。
                appears_transparent: true,
                traffic_light_position: None,
            }),
            icon,
            ..Default::default()
        };

        cx.open_window(options, |window, cx| {
            let state = initial_state();
            cx.new(|cx| StellarisApp::new(state, window, cx))
        })
        .detach_and_log_err(cx);

        cx.activate(true);
    });
}

/// 启动初始状态：昵称 / 头像种子 / 主题（真实持久化由后续数据层接入，
/// 与 `stellaris_core::Store` 形态一致）。
fn initial_state() -> AppState {
    let mut state = AppState::default();
    state.username = "Player".to_string();
    state.avatar_seed = 7;
    state
}

/// 占位：避免 `point` 未使用告警（居中窗口锚点辅助）。
#[allow(dead_code)]
fn _anchor_marker() -> gpui::Point<gpui::Pixels> {
    point(px(0.0), px(0.0))
}
