//! 桌面标题栏（上游 `DesktopTitleBar` / `ChromeBar` / `WindowButton`）。
//!
//! 几何逐项对账：
//! - 顶栏 `minHeight = 44`，水平 padding 12，左侧 8 留白；
//! - 标题 `Astral Game` → `Stellaris Game`，`body`(13, w600)、`textPrimary`；
//! - 三颗窗口按钮 `46×32`：最小化 `remove` 16、最大化 `filter_none/crop_square` 14、
//!   关闭 `close` 16；悬停底 `accentMuted`（关闭 `error@20%`）；
//! - 收藏 Tab 中央搜索胶囊 `maxWidth 420`。

use crate::icons::icon;
use crate::theme::{self, dims, Palette};
use crate::util::W600;
use crate::widgets::headers::icon_glyph;
use gpui::{
    div, px, AnyElement, Div, ElementId, InteractiveElement, StatefulInteractiveElement, IntoElement, ParentElement, SharedString, Stateful,
    Styled,
};

/// 标题栏最小高度（上游 `DesktopTitleBar` 的 `minHeight: 44`）。
pub const TITLE_BAR_HEIGHT: f32 = 44.0;

/// 窗口按钮类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowButtonKind {
    Minimize,
    Maximize { is_maximized: bool },
    Close,
}

/// 单个窗口按钮（上游 `WindowButton`：46×32，图标 16/14/16）。
pub fn window_button(
    palette: &Palette,
    kind: WindowButtonKind,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let (codepoint, icon_size, hover_color, id) = match kind {
        WindowButtonKind::Minimize => (
            icon::I_REMOVE,
            16.0,
            palette.accent_muted,
            "win-min",
        ),
        WindowButtonKind::Maximize { is_maximized } => (
            if is_maximized {
                icon::I_FILTER_NONE
            } else {
                icon::I_CROP_SQUARE
            },
            14.0,
            palette.accent_muted,
            "win-max",
        ),
        WindowButtonKind::Close => (
            icon::I_CLOSE,
            16.0,
            theme::alpha(palette.error, 0.2),
            "win-close",
        ),
    };
    let hover_bg = hover_color;
    div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(46.0))
        .h(px(32.0))
        .id(ElementId::Name(id.into()))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click)
        .child(icon_glyph(codepoint, icon_size, palette.text_primary))
}

/// 标题栏中央插槽（收藏页搜索胶囊）。
pub enum TitleBarCenter {
    None,
    BookmarkSearch,
}

/// 桌面标题栏（上游 `DesktopTitleBar`）。
///
/// `on_drag`：鼠标按下非按钮区域时调用 `window.start_window_move()`（Flutter 侧
/// 是 `onPanStart → windowManager.startDragging()`）。
pub struct DesktopTitleBar {
    pub is_maximized: bool,
    pub center: TitleBarCenter,
    /// 窗口控制回调（在调用方注入 `window.minimize_window()` / `zoom_window()` 等）。
    pub on_close: Box<dyn Fn(&mut gpui::Window, &mut gpui::App) + 'static>,
    pub on_minimize: Box<dyn Fn(&mut gpui::Window, &mut gpui::App) + 'static>,
    pub on_toggle_maximize: Box<dyn Fn(&mut gpui::Window, &mut gpui::App) + 'static>,
}

impl DesktopTitleBar {
    pub fn render(self, palette: &Palette) -> Stateful<Div> {
        let trailing = div()
            .flex()
            .flex_row()
            .items_center()
            .child(window_button(
                palette,
                WindowButtonKind::Minimize,
                {
                    let cb = std::rc::Rc::new(self.on_minimize);
                    move |_ev, window, cx| cb(window, cx)
                },
            ))
            .child(window_button(
                palette,
                WindowButtonKind::Maximize {
                    is_maximized: self.is_maximized,
                },
                {
                    let cb = std::rc::Rc::new(self.on_toggle_maximize);
                    move |_ev, window, cx| cb(window, cx)
                },
            ))
            .child(window_button(palette, WindowButtonKind::Close, {
                let cb = std::rc::Rc::new(self.on_close);
                move |_ev, window, cx| cb(window, cx)
            }));

        let center: AnyElement = match self.center {
            TitleBarCenter::None => div()
                .flex_1()
                .min_w(px(0.0))
                .font_family(crate::util::ui_font_family())
                .text_size(px(13.0))
                .font_weight(W600)
                .text_color(palette.text_primary)
                .child(SharedString::from(crate::APP_NAME))
                .into_any_element(),
            TitleBarCenter::BookmarkSearch => {
                // 搜索胶囊由 Shell 在独立位置渲染（需要 FocusHandle / 状态），
                // 这里只占位，由 Shell 用 absolute 层叠加。
                div().flex_1().min_w(px(0.0)).into_any_element()
            }
        };

        div()
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .h(px(TITLE_BAR_HEIGHT))
            .pl(px(dims::SPACE12))
            .pr(px(dims::SPACE12))
            .id("titlebar")
            .on_mouse_down(gpui::MouseButton::Left, |_ev, window, _cx| {
                window.start_window_move();
            })
            .child(div().w(px(dims::SPACE8)))
            .child(center)
            .child(trailing)
    }
}

/// 移动端顶栏（上游 `MobileChromeBar`）：头像胶囊 + 可选中央插槽。
///
/// 桌面 GPUI 构建里只在窄窗口保留；结构与 `ChromeBar` 一致（minHeight 48）。
pub fn mobile_chrome_bar(
    palette: &Palette,
    seed: u32,
    username: &str,
    trailing: AnyElement,
    center: Option<AnyElement>,
) -> Div {
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .min_h(px(48.0))
        .px(px(dims::SPACE12))
        .child(div().w(px(dims::SPACE8)));
    match center {
        Some(center_el) => {
            row = row.child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .max_w(px(420.0))
                            .w_full()
                            .child(center_el),
                    ),
            );
        }
        None => {
            row = row
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(13.0))
                        .font_weight(W600)
                        .text_color(palette.text_primary)
                        .child(SharedString::from(crate::APP_NAME)),
                )
                .child(crate::widgets::avatar::profile_capsule(
                    palette, seed, username, 180.0,
                ));
        }
    }
    row.child(trailing)
}

/// 未使用占位。
#[allow(dead_code)]
pub fn _icon_marker() -> u32 {
    icon::I_CLOSE
}
