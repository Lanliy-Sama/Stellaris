//! 每日风景卡（上游 `DashboardSceneryCard` 的无状态视觉端口）。
//!
//! Flutter 版通过 `AlcyWallpaperService` 拉远程壁纸并缓存；本端口在离线/无头
//! 环境下使用内嵌默认风景图（`assets/scenery/daily.jpg`），并保留上游同款
//! 文字区、渐变遮罩与节日叠层位置（节日数据在 `stellaris_core::festival`）。

pub use crate::pages::dashboard::scenery_card;
