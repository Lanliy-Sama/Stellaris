//! 文本输入框（上游 `TextField` / `TextFormField` 的等价实现）。
//!
//! GPUI 没有内建的“输入框控件”，这里用「聚焦句柄 + 按键事件」实现最小可用版本：
//! - 点击聚焦（`window.focus`）、失焦由调用方管理；
//! - 处理可打印字符（`keystroke.key_char`）与退格；
//! - Enter 触发提交、Escape 触发关闭（由调用方通过 `TextFieldOutcome` 判定）。
//!
//! 视觉几何按上游 Material 3 输入框口径：
//! - 普通框（`InputDecoration(border: OutlineInputBorder())`）：1px `outline` 描边、
//!   圆角 `radiusXs = 8`、内边距 `(12, 12)`、标签 `bodySmall`；
//! - 无边框框（资料弹窗 `TextField`）：容器 `canvas@50%`、圆角 `radiusSm = 12`、
//!   上下 16 内边距、文字 `bodyLarge`(15)。

use crate::theme::{dims, Palette};
use crate::util::{W400, W500};
use gpui::{
    div, px, App, Div, ElementId, FocusHandle, FontWeight, Hsla, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, SharedString, Stateful, StatefulInteractiveElement,
    Styled, Window,
};

/// 输入框按键处理结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextFieldOutcome {
    pub changed: bool,
    pub submitted: bool,
    pub cancel: bool,
}

/// 输入框状态（上游 `TextEditingController` + `FocusNode`）。
pub struct TextFieldState {
    pub text: String,
    pub focus: FocusHandle,
    pub focused: bool,
}

impl TextFieldState {
    /// 新建状态：`cx` 为 `App` 或 `Context<T>`（经 `Deref`）。
    pub fn new(cx: &App, initial: &str) -> Self {
        Self {
            text: initial.to_string(),
            focus: cx.focus_handle(),
            focused: false,
        }
    }

    /// 点击/自动聚焦。
    pub fn focus(&mut self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
        self.focused = true;
    }

    pub fn blur(&mut self, _cx: &mut App) {
        self.focused = false;
    }

    /// 处理一次按键（独立于渲染，可在测试里直接断言）。
    pub fn handle_key(&mut self, ev: &KeyDownEvent, max_len: usize) -> TextFieldOutcome {
        let keystroke = &ev.keystroke;
        let key = keystroke.key.as_str();
        if key == "escape" {
            return TextFieldOutcome {
                cancel: true,
                ..Default::default()
            };
        }
        if key == "enter" || key == "return" {
            return TextFieldOutcome {
                submitted: true,
                ..Default::default()
            };
        }
        if key == "backspace" {
            let changed = self.text.pop().is_some();
            return TextFieldOutcome {
                changed,
                ..Default::default()
            };
        }
        if keystroke.modifiers.control || keystroke.modifiers.platform || keystroke.modifiers.alt {
            return TextFieldOutcome::default();
        }
        if let Some(ch) = &keystroke.key_char {
            if !ch.is_empty() {
                let mut changed = false;
                for c in ch.chars() {
                    if c.is_control() {
                        continue;
                    }
                    if max_len > 0 && self.text.chars().count() >= max_len {
                        break;
                    }
                    self.text.push(c);
                    changed = true;
                }
                return TextFieldOutcome {
                    changed,
                    ..Default::default()
                };
            }
        }
        TextFieldOutcome::default()
    }
}

/// 输入框视觉配置。
pub struct TextFieldStyle<'a> {
    pub palette: &'a Palette,
    pub id: &'static str,
    pub hint: &'a str,
    pub text: &'a str,
    pub focused: bool,
    pub text_size: f32,
    pub weight: FontWeight,
    pub centered: bool,
    /// 是否使用「容器底」样式（资料弹窗的 `canvas@50%` 容器）；否则为描边输入框。
    pub filled: bool,
    /// 容器底部留白（描述框 `contentPadding.vertical = space16`）。
    pub vertical_pad: f32,
    pub focus_handle: &'a FocusHandle,
    pub max_len: usize,
    pub placeholder_color: Hsla,
}

/// 渲染文本输入框。
///
/// 事件三件套（聚焦 / 按键 / 失焦）由调用方注入，便于外层状态机接线。
pub fn text_input(
    style: TextFieldStyle,
    on_focus: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    on_key: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let palette = style.palette;
    let has_text = !style.text.is_empty();
    let color = if has_text {
        palette.text_primary
    } else {
        style.placeholder_color
    };
    let label: String = if has_text {
        style.text.to_string()
    } else {
        style.hint.to_string()
    };

    let mut text_el = div()
        .font_family(crate::util::ui_font_family())
        .text_size(px(style.text_size))
        .font_weight(style.weight)
        .text_color(color)
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .child(SharedString::from(label));
    if style.centered {
        text_el = text_el.w_full().text_center();
    }

    let mut content = div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .min_h(px(style.text_size * 1.5))
        .child(div().flex_1().min_w(px(0.0)).child(text_el));
    if style.focused {
        content = content.child(
            div()
                .w(px(1.5))
                .h(px(style.text_size * 1.35))
                .bg(palette.accent),
        );
    }

    let mut inner = div().w_full().child(content);
    if style.filled {
        inner = inner
            .px(px(dims::SPACE16))
            .py(px(style.vertical_pad));
    } else {
        inner = inner
            .px(px(dims::SPACE12))
            .py(px(style.vertical_pad))
            .rounded(px(dims::RADIUS_XS))
            .border_1()
            .border_color(if style.focused {
                palette.accent
            } else {
                palette.outline_variant()
            });
    }

    div()
        .w_full()
        .id(ElementId::Name(format!("text-field-{}", style.id).into()))
        .track_focus(style.focus_handle)
        .cursor_text()
        .on_click(on_focus)
        .on_key_down(on_key)
        .child(inner)
}

/// 文本样式辅助：`bodyLarge` 15 / w400。
pub fn body_large_weight() -> FontWeight {
    W400
}

/// 标签样式辅助：`labelLarge` 500。
pub fn label_weight() -> FontWeight {
    W500
}

/// 未使用占位。
#[allow(dead_code)]
pub fn _marker(ev: &KeyDownEvent) -> TextFieldOutcome {
    let _ = ev;
    TextFieldOutcome::default()
}

/// 占位：保持 `Div` 引用（防未使用导入警告）。
#[allow(dead_code)]
pub fn _div_marker() -> Div {
    div()
}
