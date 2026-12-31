//! 头像组件（上游 `AvatarWidget` / `ProfileCapsule`）。
//!
//! 上游按 `avatar_seed` 渲染生成的渐变头像；GPUI 版用确定性 Morandi 色 + 首字母
//! 还原同一观感（无真实图片时不会出现空白）。真实头像字节路径由 `avatar_bytes`
//! 留出接口。

use crate::theme::Palette;
use crate::util::W600;
use gpui::{
    div, px, AnyElement, Div, FontWeight, Hsla, InteractiveElement, StatefulInteractiveElement, IntoElement, ParentElement, SharedString, Styled,
};

/// 头像形状（上游 `AvatarShape`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarShape {
    Circle,
    RoundedSquare,
}

/// 根据种子选择 Morandi 色并生成稳定首字母头像。
pub fn avatar_colors(palette: &Palette, seed: u32) -> (Hsla, Hsla) {
    let idx = (seed as usize) % palette.morandi.len();
    let bg = palette.morandi[idx];
    // 前景色：在 Morandi 底上取主题主文本色，保持可读对比。
    (bg, palette.text_primary)
}

/// 头像显示：圆形/圆角方形底 + 首字母。
///
/// 上游在没有头像字节时显示 `Icons.person` 占位；这里默认显示首字母，
/// 仍保留 `placeholder` 参数可切换 Material 图标码点。
pub fn avatar(
    palette: &Palette,
    seed: u32,
    label: &str,
    size: f32,
    shape: AvatarShape,
    show_border: bool,
    border_width: f32,
) -> Div {
    let (bg, fg) = avatar_colors(palette, seed);
    let initial: String = label
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "P".to_string());
    let radius = match shape {
        AvatarShape::Circle => size / 2.0,
        AvatarShape::RoundedSquare => size * 0.25,
    };
    let mut el = div()
        .w(px(size))
        .h(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius))
        .bg(bg);
    if show_border {
        el = el.border(px(border_width)).border_color(palette.divider);
    }
    el.child(
        div()
            .font_family(crate::util::ui_font_family())
            .text_size(px(size * 0.42))
            .font_weight(W600)
            .text_color(fg)
            .child(SharedString::from(initial)),
    )
}

/// 上游默认 `AvatarWidget()` 的占位形态：`primaryContainer` 圆形底 +
/// `outline` 边框 + `person` 图标（`onPrimaryContainer` = textPrimary）。
pub fn avatar_placeholder(
    palette: &Palette,
    _seed: u32,
    _label: &str,
    size: f32,
    show_border: bool,
    border_width: f32,
) -> Div {
    let mut el = div()
        .w(px(size))
        .h(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size / 2.0))
        .bg(palette.primary_container());
    if show_border {
        el = el.border(px(border_width)).border_color(palette.divider);
    }
    el.child(crate::widgets::headers::icon_glyph(
        crate::icons::icon::I_PERSON,
        size * 0.5,
        palette.text_primary,
    ))
}

/// 44pt 成员头像（上游 `_UserAvatar`：accentMuted 圆底 + person 图标）。
pub fn member_avatar(palette: &Palette, size: f32) -> Div {
    div()
        .w(px(size))
        .h(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size / 2.0))
        .bg(palette.accent_muted)
        .child(crate::widgets::headers::icon_glyph(
            crate::icons::icon::I_PERSON_ROUNDED,
            24.0,
            palette.text_tertiary,
        ))
}

/// 点击回调包装：返回自带 cursor_pointer 的 `Stateful<Div>`。
pub fn avatar_clickable(
    palette: &Palette,
    seed: u32,
    label: &str,
    size: f32,
    shape: AvatarShape,
    show_border: bool,
    border_width: f32,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<Div> {
    avatar(palette, seed, label, size, shape, show_border, border_width)
        .id("avatar")
        .cursor_pointer()
        .on_click(on_click)
}

/// 头像 + 昵称的玻璃胶囊（上游 `ProfileCapsule`）。
///
/// 上游用 `GlassCapsule` 做底座；这里调用 `glass::glass_capsule` 保持一致。
pub fn profile_capsule(
    palette: &Palette,
    seed: u32,
    username: &str,
    max_width: f32,
) -> Div {
    let inner = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .pl(px(4.0))
        .pr(px(16.0))
        .py(px(4.0))
        .max_w(px(max_width))
        .child(avatar(
            palette,
            seed,
            username,
            30.0,
            AvatarShape::Circle,
            false,
            0.0,
        ))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(13.0))
                .font_weight(W600)
                .text_color(palette.text_primary)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(SharedString::from(username.to_string())),
        );
    crate::widgets::glass::glass_capsule(palette, 999.0, |b| b.child(inner))
}

/// 未使用的字体权重占位（保持模块内引用的完整性）。
#[allow(dead_code)]
pub fn _weight_marker(w: FontWeight) -> FontWeight {
    w
}

/// 便捷：把一个 `Div` 转成 `AnyElement`（某些列表混排时使用）。
pub fn any(el: Div) -> AnyElement {
    el.into_any_element()
}
