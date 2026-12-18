//! 应用外壳：状态栏(36px) + 左侧导航(80px) + 内容区。
//! 对应旧版 MainScreen（StatusBar + LeftNav + IndexedStack）。
//!
//! 导航项可点击，切换 `AppState.selected_tab`；首页以外的页面暂以占位页呈现，
//! 随后的里程碑逐页替换。

use crate::fonts;
use crate::home::HomePage;
use crate::icons;
use crate::state::AppState;
use crate::theme::{self, scheme, with_alpha};
use crate::widgets::{icon_btn, text};
use gpui::{
    AnyElement, AppContext, ClickEvent, Context, Entity, InteractiveElement, IntoElement,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window, div, px,
};
use stellaris_core::i18n::tr;

const NAV_IDS: [&str; 5] = ["nav-home", "nav-room", "nav-tools", "nav-servers", "nav-settings"];

/// 导航项：(未选中图标, 选中图标, 标签)。与旧版 navigationItems 顺序一致。
fn nav_items() -> [(&'static str, &'static str, String); 5] {
    [
        (icons::HOME_OUTLINED, icons::HOME, tr("nav_home")),
        (icons::ROOM_PREFERENCES_OUTLINED, icons::ROOM_PREFERENCES, tr("nav_room")),
        (icons::BUILD_OUTLINED, icons::BUILD, "工具".to_owned()),
        (icons::DNS_OUTLINED, icons::DNS, tr("nav_server")),
        (icons::SETTINGS_OUTLINED, icons::SETTINGS, tr("nav_settings")),
    ]
}

pub struct Shell {
    state: Entity<AppState>,
    home: Entity<HomePage>,
}

impl Shell {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        // 选中页等状态变化时重渲染。
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let home = cx.new(|cx| HomePage::new(state.clone(), cx));
        Shell { state, home }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 首次渲染即按实测步进选定两档 MiSans 字形（排版测量需要 Window）。
        fonts::ensure_calibrated(window);
        let t = theme::current();
        let selected = self.state.read(cx).selected_tab;
        let content: AnyElement = if selected == 0 {
            self.home.clone().into_any_element()
        } else {
            placeholder_page(selected).into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(t.surface())
            .child(status_bar())
            .child(
                div().flex_1().min_h_0().flex()
                    .child(left_nav(selected, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .relative()
                            .overflow_hidden()
                            .child(content),
                    ),
            )
    }
}

/// 状态栏：36px、primaryContainer 底、左 padding 16；标题 18/w700；
/// 右侧依次 主题模式 / 取色 / 语言 / 最小化 / 最大化 / 关闭（各 40×40）。
fn status_bar() -> impl IntoElement {
    let t = theme::current();
    let on = t.on_primary_container();
    div()
        .h(px(36.0))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .bg(t.primary_container())
        .pl(px(16.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .child(text("Stellaris", 18.0, 20.0, t.primary(), true)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .flex_shrink_0()
                .child(icon_btn(icons::AUTO_MODE, 20.0, on))
                .child(icon_btn(icons::COLOR_LENS, 20.0, on))
                .child(icon_btn(icons::LANGUAGE, 20.0, on))
                .child(icon_btn(icons::REMOVE, 20.0, on))
                .child(icon_btn(icons::CROP_SQUARE, 20.0, on))
                .child(icon_btn(icons::CLOSE, 20.0, on)),
        )
}

/// 左侧导航：80px 宽、surface 底、右描边 1px outline、顶部 padding 14；
/// 项高 64、外边距 4×8、选中块 primaryContainer r12；图标 24 + 4 + 标签 14/w700；
/// 悬停底色 onSurface@8%。
fn left_nav(selected: usize, cx: &mut Context<Shell>) -> impl IntoElement {
    let t = theme::current();
    let hover_bg = with_alpha(scheme().on_surface, 0.08);
    let mut list = div().flex().flex_col().relative();
    for (index, (icon, active_icon, label)) in nav_items().into_iter().enumerate() {
        let is_selected = index == selected;
        let fg = if is_selected { t.primary() } else { t.on_surface_variant() };
        let indicator: Option<AnyElement> = is_selected.then(|| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bottom_0()
                .rounded(px(12.0))
                .bg(t.primary_container())
                .into_any_element()
        });
        let on_click = cx.listener(
            move |this: &mut Shell, _event: &ClickEvent, _window, cx: &mut Context<Shell>| {
                this.state.update(cx, |state, cx| {
                    state.selected_tab = index;
                    cx.notify();
                });
            },
        );
        list = list.child(
            div()
                .id(NAV_IDS[index])
                .h(px(64.0))
                .mx(px(8.0))
                .my(px(4.0))
                .flex_shrink_0()
                .relative()
                .rounded(px(12.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |style| style.bg(hover_bg))
                .on_click(on_click)
                .children(indicator)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(4.0))
                        .child(icons::icon(
                            if is_selected { active_icon } else { icon },
                            24.0,
                            fg,
                        ))
                        .child(text(label, 14.0, 20.0, fg, true)),
                ),
        );
    }
    div()
        .w(px(80.0))
        .h_full()
        .flex_shrink_0()
        .bg(t.surface())
        .border_r_1()
        .border_color(t.outline())
        .pt(px(14.0))
        .child(list)
}

/// 尚未移植页面的占位（页面底色与外壳一致，避免切换时闪白）。
fn placeholder_page(index: usize) -> impl IntoElement {
    let t = theme::current();
    let s = *scheme();
    let title = nav_items()[index].2.clone();
    div()
        .size_full()
        .bg(t.surface())
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .child(text(title, 24.0, 32.0, t.on_surface_variant(), true))
        .child(text("页面移植中…", 14.0, 20.0, with_alpha(s.on_surface, 0.6), false))
}
