//! 共享 UI 组件：与上游 `lib/ui/widgets/*` 一一对应的纯 Rust / GPUI 实现。

pub mod glass;

/// `lib/ui/widgets/avatar_widget.dart`：头像容器（圆形 / 圆角方形）。
pub mod avatar;

/// `lib/ui/widgets/page_header.dart` + `section_header.dart`。
pub mod headers;

/// `lib/ui/widgets/astral_card.dart` + `astral_grouped_tile.dart` + `astral_settings_section.dart`。
pub mod card;

/// `lib/ui/widgets/desktop_title_bar.dart` + `chrome_bar.dart` + `window_button.dart`。
pub mod titlebar;

/// `lib/ui/widgets/empty_state.dart` + `page_navigator.dart`。
pub mod states;

/// `lib/ui/widgets/navigation/liquid_nav.dart`（液体指示器绘制）。
pub mod liquid_indicator;

/// `lib/ui/widgets/navigation/left_nav.dart` + `bottom_nav.dart`。
pub mod nav;

/// `lib/ui/widgets/dashboard_create_join_pill.dart` + `glass_icon_button.dart`。
pub mod buttons;

/// `lib/ui/widgets/dashboard_scenery_card.dart`（每日风景卡）。
pub mod scenery;

/// `lib/ui/widgets/dashboard_connected_room_card.dart`（已连接房间卡）。
pub mod room_card;

/// 弹窗（确认 / 创建房间 / 名输入等）与主题水滴揭示遮罩。
pub mod dialogs;

/// 对话框几何底座（`showDialog` / `Dialog` / `AlertDialog` 的等价实现）。
pub mod dialog;

/// 文本输入框（`TextField` / `TextFormField` 的等价实现，带 IME 输入）。
pub mod text_field;

/// 弹窗实现层：确认 / 分享 / 收藏命名与编辑 / 建房 / 加入 / 资料 / 头像 / 主题 / 选收藏 / 虚拟IP / Linux 权限。
pub mod overlays;

/// 节日彩蛋层（上游 `festival_badge.dart` + `festival_particles.dart`）。
pub mod festival;

