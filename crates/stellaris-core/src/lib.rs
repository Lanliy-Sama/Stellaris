//! Stellaris 核心域：模型、状态、设置、节日与样例数据。
//!
//! 从上游 AstralGame（Flutter）移植，全部为纯 Rust 依赖；
//! 网络引擎（EasyTier）以独立阶段接入，不阻塞 UI 移植。

pub mod catalog;
pub mod festival;
pub mod models;
pub mod sample;
pub mod settings;
pub mod speed_test;
pub mod state;
pub mod validators;

pub use catalog::{bundled_catalog, picker_items, GameCatalogEntry};
pub use festival::{resolve_festival, Festival, FestivalMood};
pub use models::{
    compare_bookmarks, unique_bookmark_name, Bookmark, GameInfo, PeerEndpoint, RoomInvitePayload,
    ServerEntry,
};
pub use settings::{Settings, ThemeId};
pub use state::{ActiveRoomSession, AppState, ConnectionPhase, RoomMember, SharedStore, Store};

/// 应用显示名（全站统一，上游 'Astral Game' → 'Stellaris Game'）。
pub const APP_NAME: &str = "Stellaris Game";

/// 主窗口基准尺寸（上游 WindowOptions size: Size(940, 560)）。
pub const WINDOW_WIDTH: f64 = 940.0;
pub const WINDOW_HEIGHT: f64 = 560.0;

/// GitHub 仓库（上游 `AppConstants.githubOwner/githubRepo`，改为 Stellaris 仓库）。
pub const GITHUB_OWNER: &str = "Lanliy-Sama";
pub const GITHUB_REPO: &str = "Stellaris";
pub const GITHUB_RELEASES_API_URL: &str =
    "https://api.github.com/repos/Lanliy-Sama/Stellaris/releases?per_page=20";
pub const GITHUB_RELEASES_PAGE: &str = "https://github.com/Lanliy-Sama/Stellaris/releases";
pub const GITHUB_REPO_PAGE: &str = "https://github.com/Lanliy-Sama/Stellaris";
pub const GITHUB_ISSUES_PAGE: &str = "https://github.com/Lanliy-Sama/Stellaris/issues";
pub const GITHUB_GAME_ADAPT_ISSUE_URL: &str =
    "https://github.com/Lanliy-Sama/Stellaris/issues/new?template=game-adapt.yml";
