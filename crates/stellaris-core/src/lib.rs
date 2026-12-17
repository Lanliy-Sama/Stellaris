//! 纯 Rust 业务层：i18n、主题令牌、以及从 tauri 分支导入的 astral-core 真实 API。
//! 不含 Tauri IPC / WebKit / JS 依赖。

pub mod i18n;
pub mod theme;

/// 兼容旧骨架的占位函数；阶段 3 导入真实 API 后可移除。
pub fn placeholder() -> &'static str {
    "stellaris-core"
}
