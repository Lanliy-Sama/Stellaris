//! 联机页（空闲态）：每日风景卡 + 版本信息 + 「创建 / 加入」胶囊。
//!
//! 对应 Flutter `pages/dashboard_page.dart`（宽屏）、`pages/dashboard_wide_layout.dart`、
//! `widgets/dashboard_home_panel.dart`（`_IdleHome`）、`dashboard_scenery_card.dart`、
//! `dashboard_create_join_pill.dart`。
//!
//! 布局策略：窗口尺寸固定 940×560，内容区（820×488）内全部使用流内 + 显式像素
//! 高度（风景卡 412、间隔 16、底行 60），与 Flutter `Expanded` 的结果逐像素一致；
//! 这样只有一个 absolute 层级（风景卡内部的图片/遮罩/文案），避开 taffy 嵌套
//! 绝对定位的偏移重复累计问题（run 42–46 场景导出对账的结论）。

use crate::assets;
use crate::icons;
use crate::motion;
use crate::paint::{self, GradientStop, Shadow};
use crate::palette::{self, text, Argb};
use crate::platform;
use crate::shell::TAB_BODY_HEIGHT;
use crate::theme;
use crate::tokens::*;
use crate::widgets::{self, h_gap, label, label_ellipsis, v_gap};
use gpui::{
    Animation, AnimationExt, AnyElement, Bounds, ClickEvent, ElementId, InteractiveElement,
    IntoElement, ObjectFit, ParentElement, Pixels, SharedString, StatefulInteractiveElement,
    Styled, StyledImage, canvas, div, img, point, px, size,
};
use std::sync::Arc;

pub type ClickHandler = Arc<dyn Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App)>;

/// 风景卡遮罩（自上而下）：透明到 35%，40% 黑到 72%，70% 黑到底。
pub const SCENERY_OVERLAY: [(f32, Argb); 3] = [
    (0.35, Argb(0x0000_0000)),
    (0.72, Argb(0x6600_0000)),
    (1.0, Argb(0xB300_0000)),
];

/// 底行高度（版本信息与胶囊同一行，底部对齐）。
pub const PILL_HEIGHT: f32 = 60.0;
/// 风景卡与底行的间隔（`SizedBox(height: 16)`）。
pub const SCENERY_BOTTOM_GAP: f32 = SPACE_16;
/// 风景卡宽度：内容区宽（940 - 侧栏占位 92 - 左 8 - 右 16 - 主体右 4 = 820）。
pub const SCENERY_WIDTH: f32 =
    WINDOW_WIDTH - SIDE_NAV_WIDTH - PAGE_PADDING_H_WITH_SIDE_NAV - SPACE_16 - SPACE_4;
/// 页面内容区高度：页签区 516 - 上内边距 12 - 下内边距 16。
pub const CONTENT_BLOCK_HEIGHT: f32 = TAB_BODY_HEIGHT - SPACE_12 - SPACE_16;
/// 风景卡高度：内容区高 488 - 底行 60 - 间隔 16（Flutter `Expanded` 的结果）。
pub const SCENERY_HEIGHT: f32 = CONTENT_BLOCK_HEIGHT - PILL_HEIGHT - SCENERY_BOTTOM_GAP;
/// 风景卡文案块宽度：卡宽 820 - 左右各 20。
pub const SCENERY_TEXT_WIDTH: f32 = SCENERY_WIDTH - 2.0 * SPACE_20;
/// 风景卡文案块顶部：卡高 412 - 底边距 20 - 文案块高（28.8 + 8 + 18.9）。
///
/// Flutter 用 `Positioned(bottom: 20)` 锚底；这里换算成 top 定位，避开
/// absolute bottom 的偏移累计问题，结果逐像素一致。
pub const SCENERY_TEXT_TOP: f32 =
    SCENERY_HEIGHT - SPACE_20 - (24.0 * 1.2 + SPACE_8 + 14.0 * 1.35);

pub struct Dashboard {
    pub username: String,
    pub version: String,
    pub on_create: ClickHandler,
    pub on_join: ClickHandler,
    /// 「创建 / 加入」胶囊入场动画的元素 id 代数。
    pub entrance_epoch: usize,
}

/// 宽屏联机页：页面内边距 `(8, 12, 20, 16)`（原版主体右侧 4 并入右内边距）。
pub fn dashboard_idle(dash: Dashboard) -> AnyElement {
    let username = if dash.username.trim().is_empty() {
        "Player"
    } else {
        dash.username.trim()
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .pl(px(PAGE_PADDING_H_WITH_SIDE_NAV))
        .pt(px(SPACE_12))
        .pr(px(SPACE_16 + SPACE_4))
        .pb(px(SPACE_16))
        .child(scenery_card(username).w_full().h(px(SCENERY_HEIGHT)).flex_shrink_0())
        .child(v_gap(SCENERY_BOTTOM_GAP))
        .child(bottom_row(&dash).w_full().h(px(PILL_HEIGHT)).flex_shrink_0())
        .into_any_element()
}

/// `DailySceneryCard`：圆角 20、图片等比裁切铺满、自上而下的压暗遮罩、左下角文案。
fn scenery_card(username: &str) -> gpui::Div {
    let overlay = canvas(
        |bounds: Bounds<Pixels>, _window: &mut gpui::Window, _cx: &mut gpui::App| {
            let width = f32::from(bounds.size.width).max(1.0).round() as u32;
            let height = f32::from(bounds.size.height).max(1.0).round() as u32;
            paint::cached_image(format!("scenery-overlay:{width}x{height}"), || {
                paint::gradient_image(
                    width,
                    height,
                    (0.0, 0.0),
                    (0.0, height as f32),
                    &overlay_stops(),
                )
            })
        },
        move |bounds: Bounds<Pixels>, image, window: &mut gpui::Window, _cx: &mut gpui::App| {
            let image_size = image.size(0);
            let _ = window.paint_image(
                bounds,
                Bounds {
                    origin: point(px(0.0), px(0.0)),
                    size: size(px(image_size.width.0 as f32), px(image_size.height.0 as f32)),
                },
                px(0.0).into(),
                image,
                0,
                false,
            );
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();

    let white = Argb::rgb(255, 255, 255);
    div()
        .relative()
        .rounded(px(RADIUS_LG))
        .overflow_hidden()
        .child(
            img(assets::scenery())
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .object_fit(ObjectFit::Cover),
        )
        .child(overlay)
        .child(
            div()
                .absolute()
                .left(px(SPACE_20))
                .top(px(SCENERY_TEXT_TOP))
                .w(px(SCENERY_TEXT_WIDTH))
                .flex()
                .flex_col()
                .child(label(
                    format!("欢迎，{username}"),
                    // headlineSmall：改字重 w800、字距 0.2、行高 1.2。
                    palette::TextStyleSpec::new(24.0, 800.0, 0.2, 1.2),
                    white.hsla(),
                ))
                .child(v_gap(SPACE_8))
                .child(label(
                    "准备好开一局了吗？",
                    palette::TextStyleSpec::new(14.0, 400.0, 0.25, 1.35),
                    white.with_alpha(0.88),
                )),
        )
}

fn overlay_stops() -> Vec<GradientStop> {
    let mut stops = vec![paint::stop(0.0, paint::ColorF::from_argb(SCENERY_OVERLAY[0].1))];
    stops.extend(
        SCENERY_OVERLAY
            .iter()
            .map(|(position, color)| paint::stop(*position, paint::ColorF::from_argb(*color))),
    );
    stops
}

/// 版本信息（左）与「创建 / 加入」胶囊（右）同一行，底部对齐。
fn bottom_row(dash: &Dashboard) -> gpui::Div {
    let palette = theme::palette();
    div()
        .h(px(PILL_HEIGHT))
        .flex()
        .items_end()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h(px(PILL_HEIGHT))
                .flex()
                .flex_col()
                .justify_end()
                .child(label(
                    format!("v{}", dash.version),
                    text::LABEL_MEDIUM,
                    palette.text_secondary.hsla(),
                ))
                .child(v_gap(SPACE_4))
                .child(label_ellipsis(
                    SharedString::from(platform::operating_system_version()),
                    text::LABEL_SMALL,
                    palette.text_tertiary.hsla(),
                )),
        )
        .child(h_gap(SPACE_16))
        .child(create_join_pill(dash))
}

/// `CreateJoinPill`：入场时淡入（`motionPage` / easeOutCubic）。
///
/// Flutter 的位移/缩放走 Transform（不参与布局）；GPUI 0.3.0 无 transform，
/// 位移需要定位 hack 会破坏布局确定性，先保留淡入，位移后续用自绘层补。
fn create_join_pill(dash: &Dashboard) -> gpui::Div {
    let palette = theme::palette();
    let create = Arc::clone(&dash.on_create);
    let join = Arc::clone(&dash.on_join);
    let on_accent = palette.on_accent.hsla();
    let accent_hover = palette::mix(palette.accent, palette.on_accent, palette::HOVER_OPACITY);
    let create_half = div()
        .id("pill-create")
        .flex_shrink_0()
        .min_h(px(44.0))
        .rounded(px(22.0))
        .bg(palette.accent.hsla())
        .px(px(SPACE_16))
        .py(px(SPACE_12))
        .flex()
        .items_center()
        .hover(move |style| style.bg(accent_hover))
        .cursor_pointer()
        .on_click(move |event, window, cx| create(event, window, cx))
        .child(icons::icon(icons::ADD_CIRCLE_OUTLINE, 18.0, on_accent))
        .child(h_gap(6.0))
        .child(label(
            "创建",
            palette::TextStyleSpec::new(FONT_EMPHASIS, 700.0, 0.3, 20.0 / 14.0),
            on_accent,
        ));
    let text_secondary = palette.text_secondary.hsla();
    let accent_muted = palette.accent_muted.hsla();
    let join_half = div()
        .id("pill-join")
        .flex_shrink_0()
        .min_h(px(44.0))
        .rounded(px(22.0))
        .px(px(SPACE_12))
        .py(px(SPACE_12))
        .flex()
        .items_center()
        .hover(move |style| style.bg(accent_muted))
        .cursor_pointer()
        .on_click(move |event, window, cx| join(event, window, cx))
        .child(icons::icon(icons::PERSON_ADD_ALT_1_OUTLINED, 16.0, text_secondary))
        .child(h_gap(6.0))
        .child(label(
            "加入",
            palette::TextStyleSpec::new(FONT_EMPHASIS, 600.0, 0.3, 20.0 / 14.0),
            text_secondary,
        ));
    let body = div()
        .rounded(px(PILL_HEIGHT / 2.0))
        .bg(palette.card.hsla())
        .pl(px(SPACE_8))
        .pr(px(SPACE_12))
        .py(px(SPACE_8))
        .flex()
        .items_center()
        .child(create_half)
        .child(h_gap(SPACE_4))
        .child(join_half);
    let pill = widgets::shadowed(
        PILL_HEIGHT / 2.0,
        &[Shadow::new(0.0, 6.0, 20.0, palette.shadow_soft)],
        body,
    );
    let entrance = Animation::new(MOTION_PAGE).with_easing(motion::pill_entrance);
    div()
        .h(px(PILL_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_end()
        .child(pill.with_animation(
            ElementId::from(("pill-entrance", dash.entrance_epoch)),
            entrance,
            |pill, progress| pill.opacity(progress),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pill_geometry_matches_flutter() {
        // 外层留白 8 + 可点区 44 + 8 = 60；胶囊半径取高度一半。
        assert_eq!(PILL_HEIGHT, 60.0);
        assert_eq!(SPACE_8 + 44.0 + SPACE_8, 60.0);
        assert_eq!(SCENERY_BOTTOM_GAP, 16.0);
    }

    #[test]
    fn scenery_geometry_matches_flutter() {
        // 内容区 820×488 = 页签区 848×516 - 内边距 (8, 12, 20, 16)。
        assert_eq!(SCENERY_WIDTH, 820.0);
        assert_eq!(CONTENT_BLOCK_HEIGHT, 488.0);
        assert_eq!(crate::shell::TITLE_BAR_HEIGHT + TAB_BODY_HEIGHT, 560.0);
        // 风景卡 = 488 - 60 - 16 = 412。
        assert_eq!(SCENERY_HEIGHT, 412.0);
        assert_eq!(SCENERY_TEXT_WIDTH, 780.0);
        // 文案块高 = 24×1.2 + 8 + 14×1.35 = 55.7；底边距 20 → 顶 = 412 - 20 - 55.7。
        assert!((SCENERY_TEXT_TOP - 336.3).abs() < 1e-4);
    }

    #[test]
    fn scenery_overlay_stops_are_clamped_before_the_first_stop() {
        let stops = overlay_stops();
        assert_eq!(stops.len(), 4);
        assert_eq!(stops[0].position, 0.0);
        assert_eq!(stops[1].position, 0.35);
        assert_eq!(stops[3].position, 1.0);
        assert_eq!(stops[3].color, paint::ColorF::from_argb(Argb(0xB300_0000)));
    }
}
