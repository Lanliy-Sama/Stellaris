//! 设计令牌：逐值移植自 Flutter 原版的
//! `reference/flutter/lib/config/{app_dimensions,app_typography,app_motion}.dart`。
//!
//! 常量名沿用 Dart 语义（蛇形大写），数值一律为逻辑像素 / 毫秒。
//! 所有界面只允许引用这里的档位，不得散写近似值。

use std::time::Duration;

// ---------------------------------------------------------------- 圆角六档

pub const RADIUS_XS: f32 = 8.0;
pub const RADIUS_SM: f32 = 12.0;
pub const RADIUS_MD: f32 = 16.0;
pub const RADIUS_CARD: f32 = 18.0;
pub const RADIUS_LG: f32 = 20.0;
/// 胶囊：取高度的一半（Flutter 传 999，由尺寸裁到实际半径）。
pub const RADIUS_PILL: f32 = 999.0;

// ---------------------------------------------------------------- 间距八档

pub const SPACE_2: f32 = 2.0;
pub const SPACE_4: f32 = 4.0;
pub const SPACE_8: f32 = 8.0;
pub const SPACE_12: f32 = 12.0;
pub const SPACE_16: f32 = 16.0;
pub const SPACE_20: f32 = 20.0;
pub const SPACE_24: f32 = 24.0;
pub const SPACE_32: f32 = 32.0;

// ---------------------------------------------------------------- 页面留白

pub const PAGE_PADDING_H: f32 = 24.0;
pub const PAGE_PADDING_V: f32 = 20.0;
pub const SECTION_GAP: f32 = 16.0;
/// 宽屏有悬浮侧栏时页面内容左侧的内边距（胶囊自身已留出投影空间）。
pub const PAGE_PADDING_H_WITH_SIDE_NAV: f32 = 8.0;
pub const PAGE_PADDING_H_MOBILE: f32 = 16.0;
pub const PAGE_PADDING_BOTTOM: f32 = 24.0;

/// 桌面侧栏总宽（悬浮胶囊 + 靠近窗口一侧的投影留白）。
pub const SIDE_NAV_WIDTH: f32 = 92.0;
/// 悬浮胶囊底栏 / 侧栏单项的基准高度。
pub const NAV_BAR_HEIGHT: f32 = 64.0;
/// 胶囊内部的上下留白。
pub const NAV_BAR_PADDING: f32 = 10.0;
/// 内容末尾与胶囊上沿之间的呼吸位。
pub const NAV_CONTENT_GAP: f32 = 12.0;
pub const LIST_BOTTOM_WITH_FAB: f32 = 88.0;

/// 可点击图标按钮的最小触控区域（Material 规范 48，视觉 40）。
pub const ICON_BUTTON_SIZE: f32 = 40.0;
pub const ICON_SIZE: f32 = 22.0;

// ---------------------------------------------------------------- 动效节奏

/// 微交互。
pub const MOTION_FAST: Duration = Duration::from_millis(150);
/// 页签切换、搜索胶囊、底部弹层、状态点渐变等常规过渡。
pub const MOTION_BASE: Duration = Duration::from_millis(200);
/// 二级页推入 / 退出。
pub const MOTION_PAGE: Duration = Duration::from_millis(260);
/// 列表项逐个入场的起始延迟乘数。
pub const FADE_STAGGER: Duration = Duration::from_millis(60);
/// 骨架屏 shimmer 一个完整周期。
pub const SHIMMER_PERIOD: Duration = Duration::from_millis(1100);
/// 主题切换水滴揭示的总时长。
pub const MOTION_REVEAL: Duration = Duration::from_millis(580);

// ---------------------------------------------------------------- 字号七档

pub const FONT_MICRO: f32 = 10.0;
pub const FONT_CAPTION: f32 = 11.0;
pub const FONT_LABEL: f32 = 12.0;
pub const FONT_BODY: f32 = 13.0;
pub const FONT_EMPHASIS: f32 = 14.0;
pub const FONT_TITLE: f32 = 15.0;
pub const FONT_HEADING: f32 = 16.0;

/// 窄屏 / 宽屏分界（手机与桌面布局切换）。
pub const BREAKPOINT_NARROW: f32 = 600.0;

/// 桌面主窗口默认尺寸（`window_manager` 的 `WindowOptions.size`）。
pub const WINDOW_WIDTH: f32 = 940.0;
pub const WINDOW_HEIGHT: f32 = 560.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// 与 Dart 源逐值对账：任何一侧改动档位都会在这里暴露。
    #[test]
    fn tokens_match_flutter_source() {
        assert_eq!(
            [RADIUS_XS, RADIUS_SM, RADIUS_MD, RADIUS_CARD, RADIUS_LG, RADIUS_PILL],
            [8.0, 12.0, 16.0, 18.0, 20.0, 999.0]
        );
        assert_eq!(
            [SPACE_2, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_20, SPACE_24, SPACE_32],
            [2.0, 4.0, 8.0, 12.0, 16.0, 20.0, 24.0, 32.0]
        );
        assert_eq!(
            [PAGE_PADDING_H, PAGE_PADDING_V, SECTION_GAP, PAGE_PADDING_H_WITH_SIDE_NAV,
             PAGE_PADDING_H_MOBILE, PAGE_PADDING_BOTTOM, SIDE_NAV_WIDTH, NAV_BAR_HEIGHT,
             NAV_BAR_PADDING, NAV_CONTENT_GAP, LIST_BOTTOM_WITH_FAB, ICON_BUTTON_SIZE,
             ICON_SIZE, BREAKPOINT_NARROW],
            [24.0, 20.0, 16.0, 8.0, 16.0, 24.0, 92.0, 64.0, 10.0, 12.0, 88.0, 40.0, 22.0, 600.0]
        );
        assert_eq!(
            [MOTION_FAST, MOTION_BASE, MOTION_PAGE, FADE_STAGGER, SHIMMER_PERIOD, MOTION_REVEAL],
            [150, 200, 260, 60, 1100, 580].map(Duration::from_millis)
        );
        assert_eq!(
            [FONT_MICRO, FONT_CAPTION, FONT_LABEL, FONT_BODY, FONT_EMPHASIS, FONT_TITLE, FONT_HEADING],
            [10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0]
        );
        assert_eq!([WINDOW_WIDTH, WINDOW_HEIGHT], [940.0, 560.0]);
    }
}
