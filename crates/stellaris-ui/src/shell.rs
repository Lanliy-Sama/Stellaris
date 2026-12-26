//! 主壳：桌面标题栏 + 页签内容区 + 悬浮侧栏。
//!
//! 对应 Flutter `ui/shell/shell.dart`（宽屏分支）、`widgets/desktop_title_bar.dart`、
//! `widgets/chrome_bar.dart`、`widgets/window_button.dart`、`shell_tab_pane.dart`。
//!
//! 布局策略：窗口尺寸固定 940×560，内容列用单层绝对定位（left 92，占满剩余），
//! 内部全部流内 + 显式像素尺寸 —— 避免 taffy 嵌套百分比拉伸与 absolute 偏移
//! 重复累计两类问题（详见 run 40–46 的场景导出对账）。

use crate::dashboard::{self, ClickHandler};
use crate::favorites;
use crate::fonts;
use crate::icons;
use crate::motion;
use crate::nav::{self, LeftNav, Liquid, NAV_LABELS};
use crate::palette;
use crate::servers;
use crate::settings;
use crate::theme;
use crate::tokens::*;
use crate::widgets::{self, h_gap, label};
use gpui::{
    Animation, AnimationExt, AnyElement, ClickEvent, Context, ElementId, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Render, Stateful, StatefulInteractiveElement, Styled,
    Window, div, px,
};
use std::sync::Arc;
use std::time::Instant;

/// 桌面窗口标题栏高度（`ChromeBar(minHeight: 44)`）。
pub const TITLE_BAR_HEIGHT: f32 = 44.0;
/// 页签区高度 = 窗口高 - 标题栏。
pub const TAB_BODY_HEIGHT: f32 = WINDOW_HEIGHT - TITLE_BAR_HEIGHT;
/// 内容列宽度 = 窗口宽 - 侧栏占位。
pub const CONTENT_WIDTH: f32 = WINDOW_WIDTH - SIDE_NAV_WIDTH;
/// 窗口控制按钮尺寸（`WindowButton`）。
pub const WINDOW_BUTTON_WIDTH: f32 = 46.0;
pub const WINDOW_BUTTON_HEIGHT: f32 = 32.0;

/// 页签代号：截图 / 调试时 `STELLARIS_TAB` 支持的三种写法之一。
fn tab_index_from_env_name(tab: &str) -> Option<usize> {
    match tab {
        "home" | "dashboard" | "联机" => Some(0),
        "servers" | "服务器" => Some(1),
        "favorites" | "bookmarks" | "收藏" => Some(2),
        "settings" | "设置" => Some(3),
        _ => None,
    }
}

pub struct Shell {
    /// 当前导航页索引。
    pub selected: usize,
    /// 上一次切换前的页面：负责播放退场动画。
    pub previous: Option<usize>,
    pub liquid: Liquid,
    pub username: String,
    /// 页签切换代数：每次 +1，让进出场的动画元素从头播放。
    pub switch_epoch: u64,
    /// 本次切换方向：+1 新页在右，-1 在左。
    pub direction: f32,
    /// 离线截图用示例数据（`STELLARIS_SAMPLE_SERVERS=1`）。
    pub sample_servers: bool,
    /// 离线截图用示例数据（`STELLARIS_SAMPLE_BOOKMARKS=1`）。
    pub sample_bookmarks: bool,
}

impl Shell {
    pub fn new(username: String, cx: &mut Context<Self>) -> Self {
        // 无头截图可指定初始页签：代号（servers）、序号（1）或导航标签（服务器）。
        let selected = std::env::var("STELLARIS_TAB")
            .ok()
            .and_then(|tab| {
                tab_index_from_env_name(&tab)
                    .or_else(|| tab.parse::<usize>().ok())
            })
            .map(|index| index.min(NAV_LABELS.len() - 1))
            .unwrap_or(0);
        let sample_servers = std::env::var("STELLARIS_SAMPLE_SERVERS").as_deref() == Ok("1");
        let sample_bookmarks = std::env::var("STELLARIS_SAMPLE_BOOKMARKS").as_deref() == Ok("1");
        Shell {
            selected,
            previous: None,
            liquid: Liquid::new(NAV_LABELS.len(), selected, cx.reduce_motion()),
            username,
            switch_epoch: 0,
            direction: 1.0,
            sample_servers,
            sample_bookmarks,
        }
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if index == self.selected || index >= NAV_LABELS.len() {
            // 重按当前页：滚动容器移植后在这里回到顶部。
            return;
        }
        self.direction = if index > self.selected { 1.0 } else { -1.0 };
        self.previous = Some(self.selected);
        self.selected = index;
        self.liquid.select(index, Instant::now());
        self.switch_epoch += 1;
        cx.notify();
    }

    /// `DesktopTitleBar`：拖拽区 + 右侧三个 46×32 的窗口按钮。
    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = theme::palette();
        let minimize: ClickHandler = Arc::new(cx.listener(
            |_this: &mut Shell, _event: &ClickEvent, window: &mut Window, _cx: &mut Context<Shell>| {
                window.minimize_window();
            },
        ));
        let zoom: ClickHandler = Arc::new(cx.listener(
            |_this: &mut Shell, _event: &ClickEvent, window: &mut Window, _cx: &mut Context<Shell>| {
                window.zoom_window();
            },
        ));
        let close: ClickHandler = Arc::new(cx.listener(
            |_this: &mut Shell, _event: &ClickEvent, window: &mut Window, _cx: &mut Context<Shell>| {
                window.remove_window();
            },
        ));
        div()
            .w_full()
            .h(px(TITLE_BAR_HEIGHT))
            .flex()
            .items_center()
            .px(px(SPACE_12))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
            .child(h_gap(SPACE_8))
            .child(
                div().flex_1().min_w_0().child(label(
                    "Stellaris Game",
                    palette::TextStyleSpec::new(FONT_BODY, 600.0, 0.0, 0.0),
                    palette.text_primary.hsla(),
                )),
            )
            .child(window_button("win-minimize", icons::REMOVE, 16.0, palette.accent_muted.hsla(), minimize))
            .child(window_button("win-zoom", icons::CROP_SQUARE, 14.0, palette.accent_muted.hsla(), zoom))
            .child(window_button(
                "win-close",
                icons::CLOSE,
                16.0,
                palette.error.with_alpha(0.2),
                close,
            ))
    }

    /// 页签内容区：先画退场的旧页，再把当前页画在最上层（`ShellTabStack`）。
    fn tab_body(&self, window_width: f32, cx: &mut Context<Self>) -> gpui::Div {
        let page_width = window_width - SIDE_NAV_WIDTH;
        let mut body = div().w(px(CONTENT_WIDTH)).h(px(TAB_BODY_HEIGHT)).relative();
        if let Some(previous) = self.previous {
            body = body.child(self.tab_pane(previous, false, page_width, cx));
        }
        body.child(self.tab_pane(self.selected, true, page_width, cx))
    }

    /// 单个页签：首次进入应用时不播放入场动画，之后的切换用 200ms 的串行过渡。
    fn tab_pane(
        &self,
        index: usize,
        active: bool,
        page_width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let content: AnyElement = match index {
            0 => {
                let on_create: ClickHandler = Arc::new(cx.listener(
                    |_this: &mut Shell, _event: &ClickEvent, _window: &mut Window, _cx: &mut Context<Shell>| {
                        // 创建房间对话框在后续里程碑接入。
                    },
                ));
                let on_join: ClickHandler = Arc::new(cx.listener(
                    |_this: &mut Shell, _event: &ClickEvent, _window: &mut Window, _cx: &mut Context<Shell>| {
                        // 加入房间对话框在后续里程碑接入。
                    },
                ));
                dashboard::dashboard_idle(dashboard::Dashboard {
                    username: self.username.clone(),
                    version: env!("CARGO_PKG_VERSION").to_owned(),
                    on_create,
                    on_join,
                    entrance_epoch: 0,
                })
            }
            1 => {
                let on_add: ClickHandler = Arc::new(cx.listener(
                    |_this: &mut Shell, _event: &ClickEvent, _window: &mut Window, _cx: &mut Context<Shell>| {
                        // 添加服务器对话框在后续里程碑接入。
                    },
                ));
                let on_refresh: ClickHandler = Arc::new(cx.listener(
                    |_this: &mut Shell, _event: &ClickEvent, _window: &mut Window, _cx: &mut Context<Shell>| {
                        // 探测流程在后续里程碑接入。
                    },
                ));
                let on_import_export: ClickHandler = Arc::new(cx.listener(
                    |_this: &mut Shell, _event: &ClickEvent, _window: &mut Window, _cx: &mut Context<Shell>| {
                        // 导入 / 导出菜单在后续里程碑接入。
                    },
                ));
                servers::servers_page(servers::ServersView {
                    rows: if self.sample_servers {
                        servers::sample_rows()
                    } else {
                        Vec::new()
                    },
                    probing: false,
                    last_probe_at: None,
                    on_add,
                    on_refresh,
                    on_import_export,
                })
            }
            2 => {
                let on_join: ClickHandler = Arc::new(cx.listener(
                    |_this: &mut Shell, _event: &ClickEvent, _window: &mut Window, _cx: &mut Context<Shell>| {
                        // 加入收藏房间在后续里程碑接入。
                    },
                ));
                let on_open_dashboard: ClickHandler = Arc::new(cx.listener(
                    |_this: &mut Shell, _event: &ClickEvent, _window: &mut Window, _cx: &mut Context<Shell>| {
                        // 空态「去联机页」在后续里程碑接入。
                    },
                ));
                favorites::favorites_page(favorites::FavoritesView {
                    rows: if self.sample_bookmarks {
                        favorites::sample_rows()
                    } else {
                        Vec::new()
                    },
                    on_join,
                    on_open_dashboard,
                })
            }
            3 => settings::settings_page(settings::SettingsView {
                username: self.username.clone(),
                theme_label: theme::id().label().to_owned(),
                on_edit_profile: Arc::new(cx.listener(
                    |_this: &mut Shell, _event: &ClickEvent, _window: &mut Window, _cx: &mut Context<Shell>| {
                        // 编辑资料对话框在后续里程碑接入。
                    },
                )),
            }),
            _ => widgets::placeholder_page(NAV_LABELS[index]),
        };
        let epoch = self.switch_epoch;
        if epoch == 0 {
            return div().size_full().child(content).into_any_element();
        }
        let direction = self.direction;
        div()
            .size_full()
            .with_animation(
                ElementId::from(("tab-pane", (epoch * NAV_LABELS.len() as u64 + index as u64) as usize)),
                Animation::new(MOTION_BASE),
                move |pane, progress| {
                    let (opacity, dx) = motion::tab_pane_transition(progress, active, direction);
                    // 用左右互抵的边距做水平位移，不改变布局盒。
                    pane.opacity(opacity).ml(px(dx * page_width)).mr(px(-dx * page_width))
                },
            )
            .child(content)
            .into_any_element()
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        fonts::resolve(cx);
        let palette = theme::palette();
        let width = f32::from(window.viewport_size().width);
        let shell = cx.weak_entity();
        let on_select: nav::SelectHandler = Arc::new(move |index, _window, cx| {
            let _ = shell.update(cx, |this, cx| this.select(index, cx));
        });
        let on_avatar: ClickHandler = Arc::new(cx.listener(
            |_this: &mut Shell, _event: &ClickEvent, _window: &mut Window, _cx: &mut Context<Shell>| {
                // 编辑资料对话框在后续里程碑接入。
            },
        ));
        div()
            .size_full()
            .font_family(fonts::family())
            .bg(palette.background.hsla())
            .relative()
            // 侧栏占位：真正的侧栏画在上层，让胶囊的投影能越过内容区左边界。
            .child(div().w(px(SIDE_NAV_WIDTH)).h_full().flex_shrink_0())
            .child(
                // 内容列：单层绝对定位（left 92，占满剩余），内部全流内。
                div()
                    .absolute()
                    .top_0()
                    .left(px(SIDE_NAV_WIDTH))
                    .w(px(CONTENT_WIDTH))
                    .h(px(WINDOW_HEIGHT))
                    .flex()
                    .flex_col()
                    .child(self.title_bar(cx))
                    .child(self.tab_body(width, cx)),
            )
            .child(nav::left_nav(LeftNav { liquid: self.liquid, on_select, on_avatar }))
    }
}

/// `WindowButton`：46×32、悬停时整块矩形着色、图标居中。
fn window_button(
    id: &'static str,
    icon_path: &'static str,
    icon_size: f32,
    hover: gpui::Hsla,
    on_click: ClickHandler,
) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(WINDOW_BUTTON_WIDTH))
        .h(px(WINDOW_BUTTON_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .hover(move |style| style.bg(hover))
        .cursor_pointer()
        .on_click(move |event, window, cx| on_click(event, window, cx))
        .child(icons::icon(icon_path, icon_size, theme::palette().text_primary.hsla()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{EASE_IN_CUBIC, EASE_OUT_CUBIC, EXIT_FRACTION};

    /// 首屏各区域的几何，全部由 Flutter 源码的常量推导（窗口 940×560）。
    #[test]
    fn first_screen_geometry_is_derived_from_flutter_constants() {
        // 页面内容区：x 从侧栏占位 92 起，标题栏 44 高。
        assert_eq!(SIDE_NAV_WIDTH, 92.0);
        assert_eq!(TITLE_BAR_HEIGHT, 44.0);
        assert_eq!(TAB_BODY_HEIGHT, 516.0);
        assert_eq!(CONTENT_WIDTH, 848.0);
        // 联机页内边距 (8, 12, 16, 16) + 右侧 4。
        let content_left = SIDE_NAV_WIDTH + PAGE_PADDING_H_WITH_SIDE_NAV;
        let content_right = WINDOW_WIDTH - SPACE_16 - SPACE_4;
        assert_eq!((content_left, content_right), (100.0, 920.0));
        let content_top = TITLE_BAR_HEIGHT + SPACE_12;
        let content_bottom = WINDOW_HEIGHT - SPACE_16;
        assert_eq!((content_top, content_bottom), (56.0, 544.0));
        // 底行 = 胶囊 60；风景卡与底行之间 16。
        let pill_top = content_bottom - dashboard::PILL_HEIGHT;
        assert_eq!(pill_top, 484.0);
        // 风景卡底边 = 底行顶 - 16 → 高 412。
        assert_eq!(pill_top - SPACE_16, 468.0);
        assert_eq!(pill_top - SPACE_16 - content_top, 412.0);
        // 侧栏胶囊：68 宽，4 项 × 64 + 上下 10。
        assert_eq!(nav::CAPSULE_WIDTH, 68.0);
        assert_eq!(nav::CAPSULE_INSET, 12.0);
        // 窗口按钮组右缘 = 窗口右缘 - 12。
        assert_eq!(WINDOW_WIDTH - SPACE_12, 928.0);
        assert_eq!(WINDOW_WIDTH - SPACE_12 - 3.0 * WINDOW_BUTTON_WIDTH, 790.0);
    }

    #[test]
    fn title_text_starts_at_chrome_bar_padding() {
        // Padding 12 + SizedBox 8 = 20，相对标题栏左缘（即侧栏占位之后）。
        assert_eq!(SPACE_12 + SPACE_8, 20.0);
        assert_eq!(SIDE_NAV_WIDTH + SPACE_12 + SPACE_8, 112.0);
    }

    #[test]
    fn tab_env_names_resolve_to_indices() {
        assert_eq!(tab_index_from_env_name("servers"), Some(1));
        assert_eq!(tab_index_from_env_name("服务器"), Some(1));
        assert_eq!(tab_index_from_env_name("favorites"), Some(2));
        assert_eq!(tab_index_from_env_name("settings"), Some(3));
        assert_eq!(tab_index_from_env_name("home"), Some(0));
        assert_eq!(tab_index_from_env_name("bogus"), None);
    }

    #[test]
    fn tab_transition_constants_match_flutter() {
        assert_eq!(EXIT_FRACTION, 0.28);
        assert_eq!(motion::TAB_SLIDE, 0.022);
        assert_eq!(EASE_OUT_CUBIC.transform(1.0), 1.0);
        assert_eq!(EASE_IN_CUBIC.transform(0.0), 0.0);
    }
}
