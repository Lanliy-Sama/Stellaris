//! 应用外壳：状态栏(36px) + 左侧导航(80px) + 内容区。
//! 对应旧版 MainScreen（StatusBar + LeftNav + IndexedStack）。

use crate::fonts;
use crate::home::{HomeState, HomePage};
use crate::icons;
use crate::theme;
use crate::widgets::{icon_btn, text};
use gpui::{
    AnyElement, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use stellaris_core::i18n::tr;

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
    pub selected: usize,
    home: Entity<HomePage>,
}

impl Shell {
    pub fn new(state: HomeState, cx: &mut Context<Self>) -> Self {
        Shell {
            selected: 0,
            home: cx.new(|_| HomePage::new(state)),
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // 首次渲染即按实测步进选定两档 MiSans 字形（排版测量需要 Window）。
        fonts::ensure_calibrated(window);
        let t = theme::current();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(t.surface())
            .child(status_bar())
            .child(
                div().flex_1().min_h_0().flex()
                    .child(left_nav(self.selected))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .relative()
                            .overflow_hidden()
                            .child(self.home.clone()),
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
/// 项高 64、外边距 4×8、选中块 primaryContainer r12；图标 24 + 4 + 标签 14/w700。
fn left_nav(selected: usize) -> impl IntoElement {
    let t = theme::current();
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
        list = list.child(
            div()
                .h(px(64.0))
                .mx(px(8.0))
                .my(px(4.0))
                .flex_shrink_0()
                .relative()
                .rounded(px(12.0))
                .flex()
                .items_center()
                .justify_center()
                .children(indicator)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(4.0))
                        .child(icons::icon(if is_selected { active_icon } else { icon }, 24.0, fg))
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
