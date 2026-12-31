//! 网络测速页（上游 `SpeedTestPage`，`Navigator.push(astralPageRoute(...))` 二级页）。
//!
//! 几何逐项对账（`speed_test_page.dart`）：
//! - `AppBar('网络测速')` + `IconButton(refresh_rounded)` + 4；
//! - 四态：节点表加载中（居中进度圈）/ 加载失败（`ErrorState`）/ 空表（`EmptyState`）/ 内容；
//! - 宽屏：`Padding(32, 20, 32, 24)` + `Row[SizedBox(380, 滚动列[NodeCard, 16, MetricsCard, 20, StartButton]), 24, Expanded(ChartCard)]`；
//!   窄屏：`SingleChildScrollView(20, 16, 20, 24)` + 居中 `maxWidth 520` 列
//!   `[NodeCard, 14, MetricsCard, 14, ChartCard(168), 20, StartButton]`；
//! - NodeCard `AstralCard(16, 12, 12, 12)`：`_IconBadge 40 圆` + 14 + 标题/副标题 + 8 + tonal「更换」；
//! - MetricsCard `AstralCard(20, 20, 20, 16)`：`_PhaseSteps` + 18 + 下行 + 14 + 上行
//!   （+ 完成后 12 + Wrap(8/8)[历史 chip, 丢包 chip]；失败时 14 + `_FailureBanner`）；
//! - StartButton：`52` 高 `FilledButton.icon(speed_rounded, '开始测速' / '测速中')`；
//! - ChartCard `AstralCard(20, 16, 20, 16)`：标题行 + 12 + `_AnimatedSpeedChart`
//!   （绘图区 left 44 / right 6 / top 10 / bottom 20，4 档刻度，平滑三次曲线 + 渐变填充）。

use crate::icons::icon;
use crate::theme::{alpha, argb, dims, typography, Palette};
use crate::util::{ui_font_family, W400, W500, W600, W700};
use crate::widgets::card::{card_surface, CARD_RADIUS};
use crate::widgets::headers::icon_glyph;
use crate::widgets::states::empty_state;
use gpui::{
    canvas, div, px, AnyElement, App, Div, IntoElement, LineCap, LineJoin, ParentElement,
    PathBuilder, PathStyle, Point, SharedString, StrokeOptions, Styled, TextAlign, Window,
};
use stellaris_core::speed_test::{
    axis_max_mbps, axis_max_seconds, format_tick, phase_label, series_points, smooth_segments,
    SpeedTestPhase, SpeedTestSample, SpeedTestState,
};
use stellaris_core::AppState;

/// 图表绘图区内边距（上游 `_SpeedChartPainter` 静态常量）。
const CHART_LEFT: f32 = 44.0;
const CHART_RIGHT: f32 = 6.0;
const CHART_TOP: f32 = 10.0;
const CHART_BOTTOM: f32 = 20.0;
const CHART_TICKS: usize = 4;
/// 曲线头部圆点半径。
const HEAD_RADIUS: f32 = 3.5;
/// 线宽。
const SERIES_STROKE: f32 = 2.2;

/// 页面回调：刷新节点表 / 更换节点 / 开始测速 / 返回。
pub type PageCallback = std::rc::Rc<dyn Fn(&mut gpui::Window, &mut gpui::App)>;

/// 页面入口。`pulse` 为图表头部脉冲相位（0..1，由 Shell 动画帧推进；非运行态为 0）。
pub fn render(
    state: &AppState,
    palette: &Palette,
    window_width: f32,
    window_height: f32,
    pulse: f32,
    on_back: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    on_refresh: PageCallback,
    on_pick_node: PageCallback,
    on_start: PageCallback,
) -> Div {
    let st = &state.speed_test;
    let refresh_for_btn = on_refresh.clone();
    let refresh = crate::pages::subpage::icon_button(
        palette,
        "speed-refresh",
        icon::I_REFRESH_ROUNDED,
        None,
        !st.loading,
        move |_ev, w, c| refresh_for_btn(w, c),
    );
    let bar = crate::pages::subpage::app_bar(
        palette,
        "网络测速",
        vec![
            refresh.into_any_element(),
            div().w(px(dims::SPACE4)).into_any_element(),
        ],
        on_back,
    );

    let is_narrow = window_width < crate::theme::BREAKPOINT_NARROW;
    let body: Div = if st.nodes.is_empty() {
        if st.loading {
            centered_body(vec![spinner(palette).into_any_element()])
        } else if let Some(message) = &st.error {
            let retry = on_refresh.clone();
            centered_body(vec![empty_state(
                palette,
                icon::I_ERROR_OUTLINE_ROUNDED,
                64.0,
                "网络测速暂不可用",
                Some(message.as_str()),
                Some((
                    "重试",
                    Some(icon::I_REFRESH_ROUNDED),
                    crate::widgets::states::EmptyActionStyle::Tonal,
                    Box::new(move |w, c| retry(w, c)),
                )),
            )
            .into_any_element()])
        } else {
            centered_body(vec![empty_state(
                palette,
                icon::I_SPEED_OUTLINED,
                64.0,
                "暂无测速节点",
                Some("点右上角刷新重试"),
                None,
            )
            .into_any_element()])
        }
    } else if is_narrow {
        narrow_layout(palette, st, window_height, pulse, on_pick_node.clone(), on_start.clone())
    } else {
        wide_layout(palette, st, pulse, on_pick_node, on_start)
    };

    crate::pages::subpage::sub_page(palette, bar, body)
}

fn centered_body(children: Vec<AnyElement>) -> Div {
    div()
        .flex_1()
        .min_h(px(0.0))
        .flex()
        .items_center()
        .justify_center()
        .children(children)
}

/// 宽屏布局。
fn wide_layout(
    palette: &Palette,
    st: &SpeedTestState,
    pulse: f32,
    on_pick_node: PageCallback,
    on_start: PageCallback,
) -> Div {
    let left = div()
        .id("speed-left-scroll")
        .w(px(380.0))
        .h_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .items_stretch()
        .child(node_card(palette, st, on_pick_node))
        .child(div().h(px(dims::SPACE16)))
        .child(metrics_card(palette, st))
        .child(div().h(px(dims::SPACE20)))
        .child(start_button(palette, st, on_start));
    div()
        .flex_1()
        .min_h(px(0.0))
        .flex()
        .flex_row()
        .items_stretch()
        .pt(px(dims::SPACE20))
        .pl(px(dims::SPACE32))
        .pr(px(dims::SPACE32))
        .pb(px(dims::SPACE24))
        .child(left)
        .child(div().w(px(dims::SPACE24)).h_full())
        .child(div().flex_1().min_w(px(0.0)).h_full().child(chart_card(palette, st, pulse, true, None)))
}

/// 窄屏布局。
fn narrow_layout(
    palette: &Palette,
    st: &SpeedTestState,
    window_height: f32,
    pulse: f32,
    on_pick_node: PageCallback,
    on_start: PageCallback,
) -> Div {
    // padding.vertical = 16 + 24 = 40；最小高度 = 视口 − AppBar − padding.vertical。
    let min_h = (window_height - crate::pages::subpage::TOOLBAR_HEIGHT - 40.0).max(0.0);
    div()
        .id("speed-narrow-scroll")
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .pt(px(dims::SPACE16))
        .pl(px(dims::SPACE20))
        .pr(px(dims::SPACE20))
        .pb(px(dims::SPACE24))
        .flex()
        .flex_col()
        .items_center()
        .child(
            div()
                .w_full()
                .max_w(px(520.0))
                .min_h(px(min_h))
                .flex()
                .flex_col()
                .justify_center()
                .child(node_card(palette, st, on_pick_node))
                .child(div().h(px(14.0)))
                .child(metrics_card(palette, st))
                .child(div().h(px(14.0)))
                .child(chart_card(palette, st, pulse, false, Some(168.0)))
                .child(div().h(px(dims::SPACE20)))
                .child(start_button(palette, st, on_start)),
        )
}

/// `_IconBadge`：直径 `size + 20` 的圆底 + 居中图标。
fn icon_badge(palette: &Palette, codepoint: u32, size: f32, background: gpui::Hsla, foreground: gpui::Hsla) -> Div {
    let _ = palette;
    div()
        .w(px(size + 20.0))
        .h(px(size + 20.0))
        .rounded(px((size + 20.0) / 2.0))
        .bg(background)
        .flex()
        .items_center()
        .justify_center()
        .child(icon_glyph(codepoint, size, foreground))
}

/// `_NodeCard`。
fn node_card(palette: &Palette, st: &SpeedTestState, on_pick_node: PageCallback) -> Div {
    let node = &st.selected;
    let title = node.as_ref().map(|n| n.label()).unwrap_or_else(|| "未选择节点".to_string());
    let subtitle = match node {
        None => "请选择测速节点".to_string(),
        Some(n) => {
            let r = n.region_label();
            if r.is_empty() {
                "测速节点".to_string()
            } else {
                r
            }
        }
    };
    let info = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .items_start()
        .child(
            div()
                .w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_family(ui_font_family())
                .text_size(px(16.0))
                .font_weight(W600)
                .text_color(palette.text_primary)
                .child(SharedString::from(title)),
        )
        .child(div().h(px(dims::SPACE2)))
        .child(
            div()
                .w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_family(ui_font_family())
                .text_size(px(12.0))
                .font_weight(W400)
                .text_color(palette.text_secondary)
                .child(SharedString::from(subtitle)),
        );
    let row = div()
        .flex()
        .flex_row()
        .items_center()
        .pl(px(dims::SPACE16))
        .pt(px(dims::SPACE12))
        .pr(px(dims::SPACE12))
        .pb(px(dims::SPACE12))
        .child(icon_badge(
            palette,
            icon::I_ROUTER_OUTLINED,
            20.0,
            palette.secondary_container(),
            palette.text_primary,
        ))
        .child(div().w(px(14.0)))
        .child(info)
        .child(div().w(px(dims::SPACE8)))
        .child(tonal_button("更换", palette, !st.running, on_pick_node));
    card_surface(palette, CARD_RADIUS, true).child(row)
}

/// `FilledButton.tonal`（`secondaryContainer` 底、`textPrimary` 前景、最小高 48、圆角 16、14 w500）。
fn tonal_button(label: &str, palette: &Palette, enabled: bool, on_click: PageCallback) -> gpui::Stateful<Div> {
    use gpui::{ElementId, InteractiveElement, StatefulInteractiveElement};
    let mut el = div()
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(48.0))
        .px(px(dims::SPACE24))
        .rounded(px(dims::RADIUS_MD))
        .bg(palette.secondary_container())
        .id(ElementId::Name(format!("speed-tonal-{label}").into()))
        .cursor_pointer()
        .child(
            div()
                .font_family(ui_font_family())
                .text_size(px(14.0))
                .font_weight(W500)
                .text_color(palette.text_primary)
                .child(SharedString::from(label.to_string())),
        );
    if enabled {
        let cb = on_click;
        el = el.on_click(move |_ev, w, c| cb(w, c));
    } else {
        el = el.opacity(crate::theme::interaction::DISABLED_OPACITY);
    }
    el
}

/// `_PhaseSteps`：三枚步骤胶囊 + 两条 2px 连接线。
fn phase_steps(palette: &Palette, st: &SpeedTestState) -> Div {
    const LABELS: [&str; 3] = ["延迟", "下行", "上行"];
    const ICONS: [u32; 3] = [icon::I_TIMER_OUTLINED, icon::I_ARROW_DOWNWARD_ROUNDED, icon::I_ARROW_UPWARD_ROUNDED];
    let active = if st.running {
        match st.phase {
            Some(SpeedTestPhase::Latency) => 0,
            Some(SpeedTestPhase::Download) => 1,
            Some(SpeedTestPhase::Upload) => 2,
            None => -1,
        }
    } else {
        -1
    };
    let finished = st.result.as_ref().map(|r| r.ok).unwrap_or(false);

    let mut row = div().flex().flex_row().items_center().w_full();
    for i in 0..3 {
        if i > 0 {
            let on = finished || (active >= 0 && i as i32 <= active);
            row = row.child(
                div()
                    .flex_1()
                    .h(px(2.0))
                    .mx(px(dims::SPACE8))
                    .rounded(px(dims::RADIUS_XS))
                    .bg(if on { palette.accent } else { palette.outline_variant() }),
            );
        }
        let is_active = i as i32 == active;
        let is_done = finished || (active >= 0 && (i as i32) < active);
        let (bg, fg) = if is_active {
            (palette.accent, palette.on_accent)
        } else if is_done {
            (palette.primary_container(), palette.text_primary)
        } else {
            (palette.surface_container_highest(), palette.text_secondary)
        };
        row = row.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .pl(px(dims::SPACE12))
                .pt(px(dims::SPACE8))
                .pr(px(dims::SPACE16))
                .pb(px(dims::SPACE8))
                .rounded(px(dims::RADIUS_PILL))
                .bg(bg)
                .child(icon_glyph(
                    if is_done { icon::I_CHECK_ROUNDED } else { ICONS[i] },
                    16.0,
                    fg,
                ))
                .child(div().w(px(6.0)))
                .child(
                    div()
                        .font_family(ui_font_family())
                        .text_size(px(13.0))
                        .font_weight(if is_active { W700 } else { W500 })
                        .text_color(fg)
                        .child(SharedString::from(LABELS[i])),
                ),
        );
    }
    row
}

/// `_BigMetric`。
fn big_metric(
    palette: &Palette,
    codepoint: u32,
    label: &str,
    value: Option<f64>,
    latency_ms: Option<f64>,
    color: gpui::Hsla,
    container: gpui::Hsla,
    on_container: gpui::Hsla,
    on_color: gpui::Hsla,
    active: bool,
) -> Div {
    let has_value = value.map(|v| v > 0.0).unwrap_or(false);
    let text = if has_value {
        format!("{:.1}", value.unwrap_or(0.0))
    } else {
        "0.0".to_string()
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .child(icon_badge(
            palette,
            codepoint,
            22.0,
            if active { color } else { container },
            if active { on_color } else { on_container },
        ))
        .child(div().w(px(dims::SPACE12)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .items_start()
                .child(
                    div()
                        .font_family(ui_font_family())
                        .text_size(px(12.0))
                        .font_weight(W600)
                        .text_color(palette.text_secondary)
                        .child(SharedString::from(label.to_string())),
                )
                .child(div().h(px(dims::SPACE2)))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_end()
                        .child(
                            div()
                                .font_family(ui_font_family())
                                .text_size(px(24.0))
                                .font_weight(W700)
                                .text_color(if has_value { color } else { alpha(color, 0.25) })
                                .child(SharedString::from(text)),
                        )
                        .child(div().w(px(5.0)))
                        .child(
                            div()
                                .font_family(ui_font_family())
                                .text_size(px(12.0))
                                .font_weight(W400)
                                .text_color(palette.text_secondary)
                                .child(SharedString::from("Mbps")),
                        ),
                ),
        )
        .child(div().w(px(dims::SPACE8)))
        .child(latency_chip(palette, latency_ms))
}

/// `_LatencyChip`。
fn latency_chip(palette: &Palette, latency_ms: Option<f64>) -> Div {
    let has_value = latency_ms.is_some();
    let text = match latency_ms {
        Some(v) => format!("延迟 {:.0} ms", v),
        None => "延迟 —".to_string(),
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .pl(px(dims::SPACE12))
        .pt(px(dims::SPACE8))
        .pr(px(dims::SPACE12))
        .pb(px(dims::SPACE8))
        .rounded(px(dims::RADIUS_PILL))
        .bg(palette.surface_container_highest())
        .child(icon_glyph(icon::I_TIMER_OUTLINED, 14.0, palette.text_secondary))
        .child(div().w(px(6.0)))
        .child(
            div()
                .font_family(ui_font_family())
                .text_size(px(12.0))
                .font_weight(W600)
                .text_color(if has_value {
                    palette.text_primary
                } else {
                    alpha(palette.text_secondary, 0.7)
                })
                .child(SharedString::from(text)),
        )
}

/// 胶囊 chip 通用壳（`_HistoryChip` / `_LossChip`）。
fn chip(
    palette: &Palette,
    codepoint: u32,
    text: String,
    background: gpui::Hsla,
    icon_color: gpui::Hsla,
    text_color: gpui::Hsla,
) -> Div {
    let _ = palette;
    div()
        .flex()
        .flex_row()
        .items_center()
        .pl(px(dims::SPACE12))
        .pt(px(dims::SPACE8))
        .pr(px(dims::SPACE12))
        .pb(px(dims::SPACE8))
        .rounded(px(dims::RADIUS_PILL))
        .bg(background)
        .child(icon_glyph(codepoint, 14.0, icon_color))
        .child(div().w(px(6.0)))
        .child(
            div()
                .font_family(ui_font_family())
                .text_size(px(12.0))
                .font_weight(W600)
                .text_color(text_color)
                .child(SharedString::from(text)),
        )
}

/// `_FailureBanner`。
fn failure_banner(palette: &Palette, message: &str) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .pl(px(dims::SPACE12))
        .pt(px(dims::SPACE12))
        .pr(px(dims::SPACE16))
        .pb(px(dims::SPACE12))
        .rounded(px(dims::RADIUS_SM))
        .bg(palette.error_container())
        .child(icon_glyph(
            icon::I_ERROR_OUTLINE_ROUNDED,
            18.0,
            palette.on_error_container(),
        ))
        .child(div().w(px(10.0)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .font_family(ui_font_family())
                .text_size(px(12.0))
                .font_weight(W400)
                .text_color(palette.on_error_container())
                .child(SharedString::from(message.to_string())),
        )
}

/// `_MetricsCard`。
fn metrics_card(palette: &Palette, st: &SpeedTestState) -> Div {
    let finished = st.result.as_ref().map(|r| r.ok).unwrap_or(false);
    let result = st.result.as_ref();
    let download = if finished {
        result.map(|r| r.download_mbps)
    } else {
        st.latest_of(SpeedTestPhase::Download)
    };
    let upload = if finished {
        result.map(|r| r.upload_mbps)
    } else {
        st.latest_of(SpeedTestPhase::Upload)
    };
    let download_latency = result
        .and_then(|r| r.download_latency_ms)
        .or(st.live_download_latency_ms);
    let upload_latency = result
        .and_then(|r| r.upload_latency_ms)
        .or(st.live_upload_latency_ms);

    let mut col = div()
        .flex()
        .flex_col()
        .items_start()
        .w_full()
        .pl(px(dims::SPACE20))
        .pt(px(dims::SPACE20))
        .pr(px(dims::SPACE20))
        .pb(px(dims::SPACE16))
        .child(phase_steps(palette, st))
        .child(div().h(px(dims::SPACE18)))
        .child(big_metric(
            palette,
            icon::I_ARROW_DOWNWARD_ROUNDED,
            "下行",
            download,
            download_latency,
            palette.accent,
            palette.primary_container(),
            palette.text_primary,
            palette.on_accent,
            st.running && st.phase == Some(SpeedTestPhase::Download),
        ))
        .child(div().h(px(14.0)))
        .child(big_metric(
            palette,
            icon::I_ARROW_UPWARD_ROUNDED,
            "上行",
            upload,
            upload_latency,
            palette.tertiary(),
            palette.tertiary_container(),
            palette.text_secondary,
            palette.on_tertiary(),
            st.running && st.phase == Some(SpeedTestPhase::Upload),
        ));
    if finished {
        col = col.child(div().h(px(dims::SPACE12))).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(dims::SPACE8))
                .children(if st.result_from_history {
                    vec![chip(
                        palette,
                        icon::I_HISTORY_ROUNDED,
                        "上次测速结果".to_string(),
                        palette.tertiary_container(),
                        palette.text_secondary,
                        palette.text_secondary,
                    )
                    .into_any_element()]
                } else {
                    Vec::new()
                })
                .child(loss_chip(palette, result.and_then(|r| r.loss_rate))),
        );
    }
    if let Some(r) = result {
        if !r.ok {
            col = col.child(div().h(px(14.0))).child(failure_banner(
                palette,
                r.error.as_deref().unwrap_or("测速失败"),
            ));
        }
    }
    card_surface(palette, CARD_RADIUS, true).child(col)
}

/// `_LossChip`。
fn loss_chip(palette: &Palette, loss_rate: Option<f64>) -> Div {
    let has_value = loss_rate.is_some();
    let has_loss = loss_rate.map(|v| v > 0.0).unwrap_or(false);
    let text = match loss_rate {
        Some(v) => format!("丢包 {:.1}%", v),
        None => "丢包 —".to_string(),
    };
    chip(
        palette,
        icon::I_NETWORK_CHECK_ROUNDED,
        text,
        if has_loss {
            palette.error_container()
        } else {
            palette.surface_container_highest()
        },
        if has_loss {
            palette.on_error_container()
        } else {
            palette.text_secondary
        },
        if has_loss {
            palette.on_error_container()
        } else if has_value {
            palette.text_primary
        } else {
            alpha(palette.text_secondary, 0.7)
        },
    )
}

/// `_StartButton`：52 高 `FilledButton.icon`。
fn start_button(palette: &Palette, st: &SpeedTestState, on_start: PageCallback) -> gpui::Stateful<Div> {
    use gpui::{ElementId, InteractiveElement, StatefulInteractiveElement};
    let running = st.running;
    let enabled = st.selected.is_some() && !running;
    let mut el = div()
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .h(px(52.0))
        .rounded(px(dims::RADIUS_MD))
        .bg(if enabled { palette.accent } else { alpha(palette.accent, 0.12) })
        .id(ElementId::Name(format!("speed-start").into()))
        .cursor_pointer()
        .child(if running {
            spinner_small(palette.on_accent).into_any_element()
        } else {
            icon_glyph(icon::I_SPEED_ROUNDED, 18.0, palette.on_accent).into_any_element()
        })
        .child(div().w(px(dims::SPACE8)))
        .child(
            div()
                .font_family(ui_font_family())
                .text_size(px(14.0))
                .font_weight(W600)
                .text_color(if enabled { palette.on_accent } else { alpha(palette.accent, 0.38) })
                .child(SharedString::from(if running { "测速中" } else { "开始测速" })),
        );
    if enabled {
        let cb = on_start;
        el = el.on_click(move |_ev, w, c| cb(w, c));
    }
    el
}

/// `_ChartCard`。
fn chart_card(palette: &Palette, st: &SpeedTestState, pulse: f32, fill: bool, chart_height: Option<f32>) -> Div {
    let _legend = |codepoint: u32, color: gpui::Hsla, label: &str| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .child(icon_glyph(codepoint, 15.0, color))
            .child(div().w(px(dims::SPACE4)))
            .child(
                div()
                    .font_family(ui_font_family())
                    .text_size(px(12.0))
                    .font_weight(W400)
                    .text_color(palette.text_tertiary)
                    .child(SharedString::from(label)),
            )
    };
    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .child(
            div()
                .font_family(ui_font_family())
                .text_size(px(14.0))
                .font_weight(W600)
                .text_color(palette.text_primary)
                .child(SharedString::from("实时速率")),
        )
        .child(div().w(px(dims::SPACE16)))
        .child(_legend(icon::I_ARROW_DOWNWARD_ROUNDED, palette.accent, "下行"))
        .child(div().w(px(dims::SPACE12)))
        .child(_legend(icon::I_ARROW_UPWARD_ROUNDED, palette.tertiary(), "上行"))
        .child(div().flex_1())
        .child(
            div()
                .font_family(ui_font_family())
                .text_size(px(12.0))
                .font_weight(W400)
                .text_color(palette.text_secondary)
                .child(SharedString::from(phase_label(if st.running { st.phase } else { None }))),
        );
    let mut chart = speed_chart(palette, st, pulse);
    let chart_wrap: Div = if fill {
        chart = chart.flex_1().min_h(px(0.0));
        div().flex_1().min_h(px(0.0)).w_full().child(chart)
    } else {
        chart = chart.h(px(chart_height.unwrap_or(170.0)));
        div().w_full().child(chart)
    };
    card_surface(palette, CARD_RADIUS, true).child(
        div()
            .flex()
            .flex_col()
            .items_stretch()
            .h_full()
            .pl(px(dims::SPACE20))
            .pt(px(dims::SPACE16))
            .pr(px(dims::SPACE20))
            .pb(px(dims::SPACE16))
            .child(header)
            .child(div().h(px(dims::SPACE12)))
            .child(chart_wrap),
    )
}

/// `_AnimatedSpeedChart` / `_SpeedChartPainter`：网格 + 刻度 + 平滑曲线 + 渐变填充 + 头部脉冲。
fn speed_chart(palette: &Palette, st: &SpeedTestState, pulse: f32) -> Div {
    let samples: Vec<SpeedTestSample> = st.samples.clone();
    let download_color = palette.accent;
    let upload_color = palette.tertiary();
    let grid_color = palette.outline_variant();
    let label_color = palette.text_secondary;
    let active_phase = if st.running { st.phase } else { None };
    let empty_text_color = alpha(label_color, 0.7);

    let canvas_el = canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _state, window: &mut Window, cx: &mut App| {
            let w = bounds.size.width.as_f32();
            let h = bounds.size.height.as_f32();
            let plot_left = bounds.origin.x.as_f32() + CHART_LEFT;
            let plot_top = bounds.origin.y.as_f32() + CHART_TOP;
            let plot_w = w - CHART_LEFT - CHART_RIGHT;
            let plot_h = h - CHART_TOP - CHART_BOTTOM;
            if plot_w <= 12.0 || plot_h <= 12.0 {
                return;
            }
            let plot_bottom = plot_top + plot_h;
            let max_mbps = axis_max_mbps(&samples);
            let max_seconds = axis_max_seconds(&samples);
            let ox = bounds.origin.x.as_f32();
            let oy = bounds.origin.y.as_f32();

            // 网格：outlineVariant@55% 1px；轴线 outlineVariant 1px。
            let grid = alpha(grid_color, 0.55);
            for i in 0..=CHART_TICKS {
                let ratio = i as f32 / CHART_TICKS as f32;
                let y = plot_bottom - plot_h * ratio;
                window.paint_quad(gpui::fill(
                    gpui::Bounds {
                        origin: Point::new(px(plot_left), px(y)),
                        size: gpui::size(px(plot_w), px(1.0)),
                    },
                    grid,
                ));
                paint_text(
                    window,
                    cx,
                    &format_tick(max_mbps * ratio as f64),
                    plot_left - 8.0,
                    y,
                    10.0,
                    W500,
                    label_color,
                    TextAlign::Right,
                );
            }
            window.paint_quad(gpui::fill(
                gpui::Bounds {
                    origin: Point::new(px(plot_left), px(plot_bottom)),
                    size: gpui::size(px(plot_w), px(1.0)),
                },
                grid_color,
            ));
            window.paint_quad(gpui::fill(
                gpui::Bounds {
                    origin: Point::new(px(plot_left), px(plot_top)),
                    size: gpui::size(px(1.0), px(plot_h)),
                },
                grid_color,
            ));
            for i in 0..=CHART_TICKS {
                let ratio = i as f32 / CHART_TICKS as f32;
                let x = plot_left + plot_w * ratio;
                paint_text(
                    window,
                    cx,
                    &format!("{}s", (max_seconds * ratio as f64).round()),
                    x,
                    plot_bottom + 5.0,
                    10.0,
                    W500,
                    label_color,
                    TextAlign::Center,
                );
            }

            // 两条序列（裁剪到绘图区外扩 14px）。
            for (phase, color) in [
                (SpeedTestPhase::Download, download_color),
                (SpeedTestPhase::Upload, upload_color),
            ] {
                let pts = series_points(
                    &samples,
                    phase,
                    plot_left,
                    plot_top,
                    plot_w,
                    plot_h,
                    max_mbps,
                    max_seconds,
                );
                if pts.is_empty() {
                    continue;
                }
                let segs = smooth_segments(&pts);
                let pulse_end = active_phase == Some(phase);

                // 填充：平滑曲线 → 末点落到 plot.bottom → 首点 → 闭合；线性渐变 26% → 2%。
                let mut fill_builder = PathBuilder::fill();
                fill_builder.move_to(Point::new(px(pts[0].x), px(pts[0].y)));
                for s in &segs {
                    fill_builder.cubic_bezier_to(
                        Point::new(px(s.p1.x), px(s.p1.y)),
                        Point::new(px(s.c1.x), px(s.c1.y)),
                        Point::new(px(s.c2.x), px(s.c2.y)),
                    );
                }
                let last = pts[pts.len() - 1];
                fill_builder.line_to(Point::new(px(last.x), px(plot_bottom)));
                fill_builder.line_to(Point::new(px(pts[0].x), px(plot_bottom)));
                fill_builder.close();
                if let Ok(path) = fill_builder.build() {
                    window.paint_path(
                        path,
                        gpui::linear_gradient(
                            180.0,
                            gpui::linear_color_stop(alpha(color, 0.26), 0.0),
                            gpui::linear_color_stop(alpha(color, 0.02), 1.0),
                        ),
                    );
                }

                // 描边：2.2px，圆端 / 圆角。
                let mut stroke_builder = PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: SERIES_STROKE,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                }));
                stroke_builder.move_to(Point::new(px(pts[0].x), px(pts[0].y)));
                for s in &segs {
                    stroke_builder.cubic_bezier_to(
                        Point::new(px(s.p1.x), px(s.p1.y)),
                        Point::new(px(s.c1.x), px(s.c1.y)),
                        Point::new(px(s.c2.x), px(s.c2.y)),
                    );
                }
                if let Ok(path) = stroke_builder.build() {
                    window.paint_path(path, color);
                }

                // 头部：脉冲圆 + 实心圆。
                if pulse_end {
                    let r = HEAD_RADIUS + 9.0 * pulse;
                    paint_circle(window, last.x, last.y, r, alpha(color, 0.28 * (1.0 - pulse)));
                }
                paint_circle(window, last.x, last.y, HEAD_RADIUS, color);
            }
            let _ = (ox, oy);
        },
    )
    .absolute()
    .top(px(0.0))
    .left(px(0.0))
    .size_full();

    let mut root = div().relative().w_full().child(canvas_el);
    if samples.is_empty() {
        root = root.child(
            div()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .font_family(ui_font_family())
                        .text_size(px(typography::MICRO))
                        .font_weight(W500)
                        .text_color(empty_text_color)
                        .child(SharedString::from("开始测速后这里会绘制实时速率曲线")),
                ),
        );
    }
    root
}

/// 在画布上绘制一行文字：`(x, y)` 为锚点，`align` 决定水平对齐；垂直以 `y` 为行中心。
fn paint_text(
    window: &mut Window,
    cx: &mut App,
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    weight: gpui::FontWeight,
    color: gpui::Hsla,
    align: TextAlign,
) {
    let run = gpui::TextRun {
        len: text.len(),
        font: crate::theme::ui_font(weight),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line_height = size * 1.3;
    let line = cx.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None);
    // GPUI 的 `paint` 以 origin 为行盒左上角；右对齐 / 居中用实测宽度换算。
    let width = line.width().as_f32();
    let left = match align {
        TextAlign::Left => x,
        TextAlign::Center => x - width / 2.0,
        TextAlign::Right => x - width,
    };
    let _ = line.paint(
        Point::new(px(left), px(y - line_height / 2.0)),
        px(line_height),
        TextAlign::Left,
        None,
        window,
        cx,
    );
}

/// 画实心圆（两段半圆弧）。
fn paint_circle(window: &mut Window, cx: f32, cy: f32, r: f32, color: gpui::Hsla) {
    let mut b = PathBuilder::fill();
    b.move_to(Point::new(px(cx + r), px(cy)));
    b.arc_to(
        Point::new(px(r), px(r)),
        px(0.0),
        false,
        true,
        Point::new(px(cx - r), px(cy)),
    );
    b.arc_to(
        Point::new(px(r), px(r)),
        px(0.0),
        false,
        true,
        Point::new(px(cx + r), px(cy)),
    );
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// `CircularProgressIndicator`（M3：48×48、4px 描边、accent）。无头截图下为静态 270° 弧。
fn spinner(palette: &Palette) -> Div {
    let color = palette.accent;
    div()
        .w(px(48.0))
        .h(px(48.0))
        .child(
            canvas(
                |_bounds, _window, _cx| {},
                move |bounds, _state, window: &mut Window, _cx| {
                    let cx = bounds.origin.x.as_f32() + bounds.size.width.as_f32() / 2.0;
                    let cy = bounds.origin.y.as_f32() + bounds.size.height.as_f32() / 2.0;
                    let r = bounds.size.width.as_f32() / 2.0 - 4.0;
                    let mut b = PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
                        line_width: 4.0,
                        line_cap: LineCap::Round,
                        ..Default::default()
                    }));
                    b.move_to(Point::new(px(cx), px(cy - r)));
                    b.arc_to(
                        Point::new(px(r), px(r)),
                        px(0.0),
                        false,
                        true,
                        Point::new(px(cx + r), px(cy)),
                    );
                    b.arc_to(
                        Point::new(px(r), px(r)),
                        px(0.0),
                        false,
                        true,
                        Point::new(px(cx), px(cy + r * 0.0 + r)),
                    );
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
}

/// 16×16 小进度圈（按钮内；上游 `SizedBox(16, 16, CircularProgressIndicator(strokeWidth: 2))`）。
fn spinner_small(color: gpui::Hsla) -> Div {
    let _ = argb(0);
    div()
        .w(px(16.0))
        .h(px(16.0))
        .child(
            canvas(
                |_bounds, _window, _cx| {},
                move |bounds, _state, window: &mut Window, _cx| {
                    let cx = bounds.origin.x.as_f32() + bounds.size.width.as_f32() / 2.0;
                    let cy = bounds.origin.y.as_f32() + bounds.size.height.as_f32() / 2.0;
                    let r = bounds.size.width.as_f32() / 2.0 - 2.0;
                    let mut b = PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
                        line_width: 2.0,
                        line_cap: LineCap::Round,
                        ..Default::default()
                    }));
                    b.move_to(Point::new(px(cx), px(cy - r)));
                    b.arc_to(
                        Point::new(px(r), px(r)),
                        px(0.0),
                        false,
                        true,
                        Point::new(px(cx + r), px(cy)),
                    );
                    b.arc_to(
                        Point::new(px(r), px(r)),
                        px(0.0),
                        false,
                        true,
                        Point::new(px(cx), px(cy + r)),
                    );
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
}
