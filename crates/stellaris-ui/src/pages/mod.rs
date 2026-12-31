//! 四个一级页面（上游 `lib/ui/pages/*`）：联机 / 服务器 / 收藏 / 设置。
//!
//! 布局几何逐项对照上游源码：
//! - 宽屏页边距：左 `pagePaddingHWithSideNav = 8`、右 16 / 24；
//! - 联机页：空闲 = 风景卡（flex 吃满剩余）+ 收藏预览 + 版本/系统/胶囊；
//!   已连接 = 左 6 成员面板 + 16 间距 + 右 3 房间卡/开放游戏；
//! - 服务器页：页头（副标题 + 刷新/导入导出/添加）+ 服务器卡列表；
//! - 收藏页：页头 + 置顶/全部网格（`maxCrossAxisExtent 180`、`ratio 0.74`、
//!   行/列间距 12、圆角 18）；
//! - 设置页：页头 + 账号卡 + 外观/应用/网络/其他分组卡片。
//!
//! `festival_progress` 为节日粒子相位（上游 `FestivalParticles` 的 10s 循环控制器），
//! 由 Shell 的动画帧推进后传入首页风景卡。

pub mod dashboard;
pub mod servers;
pub mod bookmarks;
pub mod settings;

/// 二级页骨架（M3 `AppBar` / `IconButton` / `ListTile`）。
pub mod subpage;

/// 二级页：关于 / 网络测速 / 自定义 VPN 路由（`Navigator.push(astralPageRoute(...))`）。
pub mod about;
pub mod speed_test;
pub mod vpn_routes;

use crate::theme::Palette;
use gpui::{div, px, Div, IntoElement, ParentElement, Styled};
use stellaris_core::AppState;

/// 页面渲染上下文：由 Shell 的动画帧推进后传入。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageCtx {
    /// 节日粒子相位（0..1，10s 循环）。
    pub festival_progress: f32,
    /// 当前页签自进入以来的秒数（`FadeInSection` 的入场时间轴）。
    pub page_age: f32,
}

impl PageCtx {
    /// 上游 `FadeInSection(order)` 的可见比例：总时长 `motionPage 260ms + fadeStagger 60ms × order`，
    /// 整体 `easeOutCubic`，再按 `(eased × total − delay) / duration` 夹取；纵向位移 `(1 − ratio) × 12`。
    pub fn fade_in_ratio(&self, order: u32) -> f32 {
        let delay_ms = 60.0 * order as f32;
        let duration_ms = 260.0;
        let total_ms = duration_ms + delay_ms;
        if total_ms <= 0.0 {
            return 1.0;
        }
        let raw = (self.page_age * 1000.0 / total_ms).clamp(0.0, 1.0);
        let eased = crate::shell::ease_out_cubic(raw);
        ((eased * total_ms - delay_ms) / duration_ms).clamp(0.0, 1.0)
    }

    /// 入场纵向位移（像素）。
    pub fn fade_in_offset(&self, order: u32) -> f32 {
        (1.0 - self.fade_in_ratio(order)) * 12.0
    }

    /// 是否仍在入场动画中。
    pub fn fade_in_animating(&self, max_order: u32) -> bool {
        self.fade_in_ratio(max_order) < 1.0
    }
}

/// 按页签渲染页面（0 联机 / 1 服务器 / 2 收藏 / 3 设置）。
pub fn render_page(
    tab: usize,
    state: &AppState,
    palette: &Palette,
    window_width: f32,
    page: &PageCtx,
    cx: &mut gpui::Context<crate::shell::Shell>,
) -> Div {
    let is_narrow = window_width < crate::theme::BREAKPOINT_NARROW;
    match tab {
        1 => servers::render(state, palette, is_narrow, cx),
        2 => bookmarks::render(state, palette, is_narrow, cx),
        3 => settings::render(state, palette, is_narrow, page, cx),
        _ => dashboard::render(state, palette, is_narrow, page.festival_progress, cx),
    }
}

/// `FadeInSection` 的等价包装：按 `order` 错开，透明度 + 上移 12px。
pub fn fade_section(pcx: &PageCtx, order: u32, child: impl IntoElement) -> Div {
    let ratio = pcx.fade_in_ratio(order);
    let offset = (1.0 - ratio) * 12.0;
    div()
        .relative()
        .top(px(offset))
        .opacity(ratio)
        .child(child)
}

/// 页面根容器：撑满 + 背景。
pub fn page_root(palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .size_full()
        .bg(palette.background)
}
