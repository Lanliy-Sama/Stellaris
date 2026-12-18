//! 平台与运行环境判定。
//!
//! CI 像素对比在 Linux 上进行，而基准截图（docs/screenshots）摄于 Windows。
//! 为使同一份代码能按 Windows 布局渲染以逐像素对比，提供仅用于截图的覆盖开关
//! `STELLARIS_CAPTURE_PLATFORM=windows`；正常桌面运行不读取该变量。

/// 旧版 `Platform.isWindows()`：仅 Windows 显示「广播转发」「防火墙」开关行。
pub fn is_windows() -> bool {
    match std::env::var("STELLARIS_CAPTURE_PLATFORM") {
        Ok(value) if value.eq_ignore_ascii_case("windows") => true,
        Ok(value) if !value.trim().is_empty() => false,
        _ => cfg!(target_os = "windows"),
    }
}

/// 是否处于 CI 截图模式（设置了 `GPUI_CAPTURE_PATH`）。
pub fn capturing() -> bool {
    std::env::var("GPUI_CAPTURE_PATH").is_ok()
}
