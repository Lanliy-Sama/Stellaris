//! Stellaris Game UI（纯 Rust + GPUI 0.3.0）。
//!
//! 从上游 `AstralNext/AstralGame` 的 Flutter 界面完整移植：
//! - 设计令牌（7 套主题色板 / 尺寸 / 排版 / 动效三档）一比一同值，
//! - 主壳（侧栏 + 顶栏 + 四 Tab）与 4 个一级页面、弹窗、组件按源码逐项还原，
//! - 液体导航物理（弹簧 / 拖拽 / 橡皮筋 / 拉伸压扁）按 Flutter 常量重建，
//! - Material 图标使用 Flutter 官方 `MaterialIcons-Regular.otf` 同一码点。
//!
//! 本文件同时导出供 `main.rs`（真实窗口）与 `capture`（CI 无头截图）使用。

pub mod assets;
pub mod icons;
pub mod theme;
pub mod util;
pub mod widgets;

pub mod app;
pub mod pages;
pub mod liquid;
pub mod routing;
pub mod shell;
pub mod capture;

pub use app::StellarisApp;

/// 应用显示名（上游 'Astral Game' → 'Stellaris Game'）。
pub const APP_NAME: &str = "Stellaris Game";

/// 主窗口基准尺寸（上游 WindowOptions size: Size(940, 560)）。
pub const WINDOW_WIDTH_HINT: f32 = 940.0;
pub const WINDOW_HEIGHT_HINT: f32 = 560.0;
