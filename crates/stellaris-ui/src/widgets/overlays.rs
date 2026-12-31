//! 对话框实现层：全部 `showDialog` / `showModalBottomSheet` 入口的 GPUI 等价实现。
//!
//! 每个函数返回整屏绝对定位的浮层 `Div`（遮罩 + 居中卡片 / 底部弹层），由 `Shell`
//! 叠在页面与导航之上；关闭 / 动作 / 按键全部通过 [`OverlayCtx`] 回调给 Shell。
//!
//! 几何全部来自 `widgets::dialog` 的 Material 3 口径与 `theme::dims` 令牌：
//! - 遮罩 `0x59000000`；
//! - `AlertDialog` 标题 `(24, 24, 24, 8)`、内容 `(24, 16, 24, 24)`、
//!   动作 `(24, 8, 24, 24)`，按钮间距 8；
//! - 弹窗表面 `card` + `radiusLg 20` + `shadowLift (0,24) blur48`；
//! - `InputDecoration`：`canvas` 填充、圆角 16、聚焦 1.5px accent 描边、
//!   内边距 `(16, 14, 16, 12)`、标签 `textSecondary`、提示 `textTertiary`。

use crate::icons::icon;
use crate::routing::{
    AvatarEditorSpec, BookmarkEditSpec, BookmarkNameSpec, BookmarkPickerSpec, ConfirmSpec, FestivalCardSpec,
    CreateRoomSpec, EditProfileSpec, JoinRoomSpec, LinuxCapabilitySpec, NoticeSpec, Overlay,
    ShareSpec, SpeedNodePickerSpec, ThemePickerSpec, VirtualIpSpec, VpnRouteEditSpec,
};
use crate::theme::{alpha, argb, dims, Palette};
use crate::util::{W400, W500, W600, W700, W800};
use crate::widgets::avatar::avatar_placeholder;
use crate::widgets::dialog::{
    alert_dialog, barrier, centered, dialog_close_button, dialog_surface, field_container, h_gap,
    v_gap, DialogCallback,
};
use crate::widgets::headers::icon_glyph;
use gpui::{
    div, px, AnyElement, Div, ElementId, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled,
};
use std::rc::Rc;
use stellaris_core::{speed_test::SpeedTestNode, Bookmark, GameCatalogEntry, ThemeId};

/// 弹窗关闭回调：`action` 为确认动作名，取消 / 遮罩关闭时为 None。
pub type OverlayAction = DialogCallback;

/// 按键回调：`kind` 为 `backspace` / `char` / `submit` / `escape`，`ch` 仅 `char` 时有值。
pub type KeyAction = Rc<dyn Fn(&str, Option<char>, &mut gpui::Window, &mut gpui::App)>;

/// 渲染浮层所需的上下文（由 Shell 提供）。
pub struct OverlayCtx<'a> {
    pub palette: &'a Palette,
    pub window_width: f32,
    pub window_height: f32,
    /// 当前输入缓冲（打开带输入框的弹窗时由 Shell 预填）。
    pub text: &'a str,
    pub focus: &'a FocusHandle,
    pub focused: bool,
    pub on_close: OverlayAction,
    /// 动作回调（`confirm` / `submit` / `toggle_pin` / `pick` 等，由 Shell 按 Overlay 解释）。
    pub on_action: Rc<dyn Fn(&str, &mut gpui::Window, &mut gpui::App)>,
    pub on_key: KeyAction,
    /// 节日粒子动画相位（0..1，10s 循环）。
    pub festival_progress: f32,
}

/// 节日祝福卡片（上游 `showFestivalCard` → `FestivalCard`）：遮罩 + 居中 320 宽卡片。
pub fn festival_card(ctx: &OverlayCtx, spec: &FestivalCardSpec) -> Div {
    let palette = ctx.palette;
    let close_cb = ctx.close_cb();
    let barrier_cb = ctx.close_cb();
    let card = crate::widgets::festival::festival_card(
        palette,
        spec.icon_codepoint,
        spec.color_rgb,
        spec.mood,
        spec.name,
        &spec.greeting,
        ctx.festival_progress,
        move |_ev, w, c| close_cb(None, w, c),
    );
    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .child(barrier(palette, "festival-card", true, Some(barrier_cb)))
        .child(card)
}

impl<'a> OverlayCtx<'a> {
    /// 关闭按钮 / 取消按钮用的回调。
    fn close_cb(&self) -> OverlayAction {
        self.on_close.clone()
    }

    /// 生成 `text_field_box` 的按键分发：Enter → submit、Escape → escape、
    /// Backspace → backspace、可打印字符 → char。
    fn key_handler(&self) -> impl Fn(&gpui::KeyDownEvent, &mut gpui::Window, &mut gpui::App) + 'static {
        let on_key = self.on_key.clone();
        move |ev, w, c| {
            let ks = &ev.keystroke;
            let kind = match ks.key.as_str() {
                "enter" | "return" => "submit",
                "escape" => "escape",
                "backspace" => "backspace",
                _ => "",
            };
            if !kind.is_empty() {
                on_key(kind, None, w, c);
                return;
            }
            if ks.modifiers.control || ks.modifiers.platform || ks.modifiers.alt {
                return;
            }
            if let Some(ch) = ks.key_char.as_deref().and_then(|s| s.chars().next()) {
                if !ch.is_control() {
                    on_key("char", Some(ch), w, c);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 基础文本 / 按钮样式
// ---------------------------------------------------------------------------

/// `bodyMedium` 14 行高 1.45 `textSecondary`。
fn body_medium(palette: &Palette, text: &str) -> Div {
    div()
        .font_family(crate::util::ui_font_family())
        .text_size(px(14.0))
        .font_weight(W400)
        .text_color(palette.text_secondary)
        .line_height(px(14.0 * 1.45))
        .child(SharedString::from(text.to_string()))
}

/// `headlineSmall` 24 w700 行高 1.25（M3 `AlertDialog` 默认标题样式）。
fn headline_small(palette: &Palette, text: &str) -> Div {
    div()
        .font_family(crate::util::ui_font_family())
        .text_size(px(24.0))
        .font_weight(W700)
        .text_color(palette.text_primary)
        .line_height(px(24.0 * 1.25))
        .child(SharedString::from(text.to_string()))
}

fn dialog_title(palette: &Palette, text: &str) -> Div {
    headline_small(palette, text)
}

/// `TextButton`：accent 前景、14 w500、最小高 44、圆角 16。
fn text_btn(
    palette: &Palette,
    id: &'static str,
    label: &str,
    enabled: bool,
    on_click: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let mut el = div()
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(44.0))
        .px(px(12.0))
        .rounded(px(dims::RADIUS_MD))
        .id(ElementId::Name(format!("dlg-text-{id}").into()))
        .cursor_pointer()
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .font_weight(W500)
                .text_color(palette.accent)
                .child(SharedString::from(label.to_string())),
        );
    if enabled {
        el = el.on_click(move |_ev, window, cx| on_click(window, cx));
    } else {
        el = el.opacity(crate::theme::interaction::DISABLED_OPACITY);
    }
    el
}

/// `FilledButton`：accent 底、onAccent 前景、最小高 48、圆角 16、14 w500。
fn filled_btn(
    palette: &Palette,
    id: &'static str,
    label: &str,
    enabled: bool,
    on_click: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let mut el = div()
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(48.0))
        .px(px(24.0))
        .rounded(px(dims::RADIUS_MD))
        .bg(if enabled {
            palette.accent
        } else {
            alpha(palette.accent, 0.12)
        })
        .id(ElementId::Name(format!("dlg-filled-{id}").into()))
        .cursor_pointer()
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .font_weight(W500)
                .text_color(if enabled {
                    palette.on_accent
                } else {
                    alpha(palette.accent, 0.38)
                })
                .child(SharedString::from(label.to_string())),
        );
    if enabled {
        el = el.on_click(move |_ev, window, cx| on_click(window, cx));
    }
    el
}

/// `FilledButton.tonal`：`secondaryContainer` 底、`textPrimary` 前景。
fn tonal_btn(
    palette: &Palette,
    id: &'static str,
    label: &str,
    enabled: bool,
    on_click: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let mut el = div()
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(48.0))
        .px(px(24.0))
        .rounded(px(dims::RADIUS_MD))
        .bg(palette.secondary_container())
        .id(ElementId::Name(format!("dlg-tonal-{id}").into()))
        .cursor_pointer()
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .font_weight(W500)
                .text_color(palette.text_primary)
                .child(SharedString::from(label.to_string())),
        );
    if enabled {
        el = el.on_click(move |_ev, window, cx| on_click(window, cx));
    } else {
        el = el.opacity(crate::theme::interaction::DISABLED_OPACITY);
    }
    el
}

/// `InputDecoration` 主题口径的输入框（单行；`multiline` 时允许换行并限 4 行高）。
#[allow(clippy::too_many_arguments)]
fn text_field_box(
    ctx: &OverlayCtx,
    id: &'static str,
    label: &str,
    hint: &str,
    prefix_icon: Option<u32>,
    multiline: bool,
    error: Option<&str>,
) -> Stateful<Div> {
    let palette = ctx.palette;
    let value = ctx.text;
    let focused = ctx.focused;
    let mut box_el = div()
        .flex()
        .flex_col()
        .items_stretch()
        .w_full()
        .pt(px(10.0))
        .px(px(16.0))
        .pb(px(8.0))
        .rounded(px(dims::RADIUS_MD))
        .bg(palette.canvas)
        .border_1()
        .border_color(if focused { palette.accent } else { argb(0x00000000) });
    if let Some(code) = prefix_icon {
        // 前缀图标占位：InputDecoration.prefixIcon（24 图标，48 宽槽）。
        box_el = box_el.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .child(
                    div()
                        .w(px(16.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon_glyph(code, 22.0, palette.text_secondary)),
                ),
        );
    }
    // 浮动标签（聚焦 accent，否则 textSecondary）。
    box_el = box_el.child(
        div()
            .font_family(crate::util::ui_font_family())
            .text_size(px(12.0))
            .font_weight(W400)
            .text_color(if focused { palette.accent } else { palette.text_secondary })
            .line_height(px(12.0 * 1.3))
            .child(SharedString::from(label.to_string())),
    );
    let text = if value.is_empty() { hint } else { value };
    let color = if value.is_empty() {
        palette.text_tertiary
    } else {
        palette.text_primary
    };
    let mut text_el = div()
        .flex_1()
        .min_w(px(0.0))
        .font_family(crate::util::ui_font_family())
        .text_size(px(15.0))
        .font_weight(W400)
        .line_height(px(15.0 * 1.5))
        .text_color(color)
        .child(SharedString::from(text.to_string()));
    if multiline {
        text_el = text_el.max_h(px(15.0 * 1.5 * 4.0 + 2.0));
    } else {
        text_el = text_el.whitespace_nowrap().overflow_hidden().text_ellipsis();
    }
    box_el = box_el.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .min_h(px(22.0))
            .pt(px(4.0))
            .child(text_el)
            .child(if focused {
                div().w(px(1.5)).h(px(18.0)).bg(palette.accent).into_any_element()
            } else {
                div().into_any_element()
            }),
    );
    if let Some(err) = error {
        box_el = box_el.child(
            div()
                .pt(px(4.0))
                .font_family(crate::util::ui_font_family())
                .text_size(px(12.0))
                .font_weight(W400)
                .text_color(palette.error)
                .child(SharedString::from(err.to_string())),
        );
    }
    let on_focus = ctx.on_action.clone();
    box_el
        .id(ElementId::Name(format!("dlg-field-{id}").into()))
        .track_focus(ctx.focus)
        .cursor_text()
        .on_click(move |_ev, w, c| on_focus("focus", w, c))
        .on_key_down(ctx.key_handler())
}

// ---------------------------------------------------------------------------
// 1. 确认弹窗（上游 showConfirmDialog）
// ---------------------------------------------------------------------------

pub fn confirm(ctx: &OverlayCtx, spec: &ConfirmSpec) -> Div {
    let palette = ctx.palette;
    let close_cancel = ctx.close_cb();
    let close_barrier = ctx.close_cb();
    let on_action = ctx.on_action.clone();
    let body = vec![body_medium(palette, &spec.content).into_any_element()];
    let actions = vec![
        {
            let cb = close_cancel;
            text_btn(palette, "confirm-cancel", &spec.cancel_label, true, move |w, c| {
                cb(None, w, c);
            })
            .into_any_element()
        },
        {
            let cb = on_action;
            filled_btn(palette, "confirm-ok", &spec.confirm_label, true, move |w, c| {
                cb("confirm", w, c);
            })
            .into_any_element()
        },
    ];
    alert_dialog(
        palette,
        "confirm",
        true,
        Some(close_barrier),
        dialog_title(palette, &spec.title),
        None,
        body,
        actions,
        Some(420.0),
    )
}

// ---------------------------------------------------------------------------
// 2. 单按钮通知（上游各处 AlertDialog 单动作形态；已离开房间 / 授权完成 / 知道了）
// ---------------------------------------------------------------------------

pub fn notice(ctx: &OverlayCtx, spec: &NoticeSpec) -> Div {
    let palette = ctx.palette;
    let close_barrier = ctx.close_cb();
    let close_ok = ctx.close_cb();
    let body = vec![body_medium(palette, &spec.message).into_any_element()];
    let actions = vec![{
        let cb = close_ok;
        filled_btn(palette, "notice-ok", &spec.button_label, true, move |w, c| {
            cb(None, w, c);
        })
        .into_any_element()
    }];
    alert_dialog(
        palette,
        "notice",
        true,
        Some(close_barrier),
        dialog_title(palette, &spec.title),
        None,
        body,
        actions,
        Some(420.0),
    )
}

// ---------------------------------------------------------------------------
// 3. 分享房间（上游 showShareRoomDialog）
// ---------------------------------------------------------------------------

pub fn share_room(ctx: &OverlayCtx, spec: &ShareSpec) -> Div {
    let palette = ctx.palette;
    let desc = if spec.via_short {
        "发给好友这条链接即可加入。短码服务不可用时会自动改用离线链接。"
    } else if spec.short_code_disabled {
        "已关闭短码服务，已生成离线邀请链接。好友点开即可加入。"
    } else {
        "短码服务不可用，已生成离线邀请链接。好友点开即可加入。"
    };
    let url_text = if spec.url.is_empty() {
        "（无法生成邀请）"
    } else {
        spec.url.as_str()
    };
    let bookmark_cb = ctx.on_action.clone();
    let star_hover = palette.accent_muted;
    let star = div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(40.0))
        .h(px(40.0))
        .rounded(px(dims::RADIUS_PILL))
        .id("share-bookmark")
        .cursor_pointer()
        .hover(move |s| s.bg(star_hover))
        .on_click(move |_ev, w, c| bookmark_cb("bookmark", w, c))
        .child(icon_glyph(icon::I_BOOKMARK_BORDER_ROUNDED, 22.0, palette.accent))
        .into_any_element();
    let body = vec![
        body_medium(palette, desc).into_any_element(),
        v_gap(16.0).into_any_element(),
        div()
            .font_family(crate::util::ui_font_family())
            .text_size(px(14.0))
            .font_weight(W600)
            .text_color(palette.text_primary)
            .child(SharedString::from(url_text.to_string()))
            .into_any_element(),
    ];
    let close_a = ctx.close_cb();
    let close_b = ctx.close_cb();
    let share_cb = ctx.on_action.clone();
    let share_enabled = !spec.url.is_empty();
    let actions = vec![
        {
            let cb = close_a;
            text_btn(palette, "share-close", "关闭", true, move |w, c| {
                cb(None, w, c);
            })
            .into_any_element()
        },
        {
            let cb = share_cb;
            filled_btn(palette, "share-ok", "分享", share_enabled, move |w, c| {
                cb("share", w, c);
            })
            .into_any_element()
        },
    ];
    alert_dialog(
        palette,
        "share",
        true,
        Some(close_b),
        dialog_title(palette, "分享房间"),
        Some(star),
        body,
        actions,
        Some(420.0),
    )
}

// ---------------------------------------------------------------------------
// 4. 收藏命名（上游 showBookmarkNameDialog）
// ---------------------------------------------------------------------------

pub fn bookmark_name(ctx: &OverlayCtx, spec: &BookmarkNameSpec) -> Div {
    let palette = ctx.palette;
    let close_a = ctx.close_cb();
    let close_b = ctx.close_cb();
    let submit_cb = ctx.on_action.clone();
    let field = text_field_box(ctx, "bookmark-name", "名字", "", None, false, None);
    let body = vec![field.into_any_element()];
    let actions = vec![
        {
            let cb = close_a;
            text_btn(palette, "bname-cancel", &spec.cancel_label, true, move |w, c| {
                cb(None, w, c);
            })
            .into_any_element()
        },
        {
            let cb = submit_cb;
            filled_btn(palette, "bname-save", "保存", true, move |w, c| {
                cb("submit", w, c);
            })
            .into_any_element()
        },
    ];
    alert_dialog(
        palette,
        "bookmark-name",
        true,
        Some(close_b),
        dialog_title(palette, "收藏房间"),
        None,
        body,
        actions,
        Some(420.0),
    )
}

// ---------------------------------------------------------------------------
// 5. 编辑收藏（上游 BookmarkEditorDialog）
// ---------------------------------------------------------------------------

pub fn bookmark_edit(ctx: &OverlayCtx, spec: &BookmarkEditSpec) -> Div {
    let palette = ctx.palette;
    let close_a = ctx.close_cb();
    let close_b = ctx.close_cb();
    let toggle_cb = ctx.on_action.clone();
    let submit_cb = ctx.on_action.clone();
    let field = text_field_box(ctx, "bookmark-edit-name", "名字", "", None, false, None);
    let pin_row = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .id("bookmark-pin-row")
        .cursor_pointer()
        .on_click(move |_ev, w, c| toggle_cb("toggle_pin", w, c))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(16.0))
                .font_weight(W400)
                .text_color(palette.text_primary)
                .child(SharedString::from("置顶")),
        )
        .child(crate::widgets::card::m3_switch(palette, spec.bookmark.pinned, true));
    let body = vec![
        field.into_any_element(),
        v_gap(12.0).into_any_element(),
        pin_row.into_any_element(),
    ];
    let actions = vec![
        {
            let cb = close_a;
            text_btn(palette, "bedit-cancel", "取消", true, move |w, c| {
                cb(None, w, c);
            })
            .into_any_element()
        },
        {
            let cb = submit_cb;
            filled_btn(palette, "bedit-save", "保存", true, move |w, c| {
                cb("submit", w, c);
            })
            .into_any_element()
        },
    ];
    alert_dialog(
        palette,
        "bookmark-edit",
        true,
        Some(close_b),
        dialog_title(palette, "编辑收藏"),
        None,
        body,
        actions,
        Some(420.0),
    )
}

// ---------------------------------------------------------------------------
// 6. 创建房间（上游 showCreateRoomDialog）
// ---------------------------------------------------------------------------

/// 游戏图标回退块（上游 `GameLogo._fallback`：`color@18%` 底 + `color@35%` 描边 +
/// 居中图标 `color`，尺寸 `size`，圆角 `size * 0.22`）。
pub fn game_logo_fallback(game: &GameCatalogEntry, size: f32) -> Div {
    let color = argb(0xFF000000 | game.color_rgb());
    div()
        .w(px(size))
        .h(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.22))
        .bg(alpha(color, 0.18))
        .border_1()
        .border_color(alpha(color, 0.35))
        .child(icon_glyph(game_icon_codepoint(&game.icon), size * 0.52, color))
}

/// 游戏图标名 → 码点（上游 `resolveGameIcon` 的 18 项映射 + 默认）。
pub fn game_icon_codepoint(name: &str) -> u32 {
    match name.trim() {
        "terrain" => icon::I_TERRAIN,
        "forest" => icon::I_FOREST,
        "ac_unit" => icon::I_AC_UNIT,
        "pets" => icon::I_PETS,
        "precision_manufacturing" => icon::I_PRECISION_MANUFACTURING,
        "grass" => icon::I_GRASS,
        "factory" => icon::I_FACTORY,
        "outdoors" => icon::I_OUTDOOR_GRILL,
        "coronavirus" => icon::I_CORONAVIRUS,
        "nightlight" => icon::I_NIGHTLIGHT,
        "warning" => icon::I_WARNING_AMBER_ROUNDED,
        "hardware" => icon::I_HANDYMAN,
        "sailing" => icon::I_SAILING,
        "military_tech" => icon::I_MILITARY_TECH,
        "sports_esports" => icon::I_SPORTS_ESPORTS,
        "sports_esports_outlined" => icon::I_SPORTS_ESPORTS_OUTLINED,
        "videogame_asset" => icon::I_VIDEOGAME_ASSET,
        "extension" => icon::I_EXTENSION,
        "auto_awesome" => icon::I_AUTO_AWESOME,
        _ => icon::I_SPORTS_ESPORTS_OUTLINED,
    }
}

/// `showCreateRoomDialog`：大弹窗（标题 + 关闭、搜索框、游戏列表、取消 / 创建并连接）。
pub fn create_room(ctx: &OverlayCtx, spec: &CreateRoomSpec) -> Div {
    let palette = ctx.palette;
    // maxW = width < 560 ? width - 32 : 520；maxH = height * 0.82 clamp(420, 720)
    let max_w = if ctx.window_width < 560.0 {
        ctx.window_width - 32.0
    } else {
        520.0
    };
    let sheet_h = (ctx.window_height * 0.82).clamp(420.0, 720.0);

    let query = ctx.text.trim().to_lowercase();
    let filtered: Vec<&GameCatalogEntry> = spec
        .catalog
        .iter()
        .filter(|g| {
            query.is_empty()
                || g.name.to_lowercase().contains(&query)
                || g.name_zh.to_lowercase().contains(&query)
                || g.id.to_lowercase().contains(&query)
                || g.description.to_lowercase().contains(&query)
        })
        .collect();
    let selected_id = spec.selected_id.clone().or_else(|| filtered.first().map(|g| g.id.clone()));
    let selection_valid = filtered.iter().any(|g| Some(&g.id) == selected_id.as_ref());

    let close_x = dialog_close_button(palette, "create", ctx.close_cb());
    let title_row = div()
        .flex()
        .flex_row()
        .items_center()
        .pt(px(16.0))
        .pl(px(20.0))
        .pr(px(12.0))
        .pb(px(8.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .font_family(crate::util::ui_font_family())
                .text_size(px(22.0))
                .font_weight(W800)
                .text_color(palette.text_primary)
                .child(SharedString::from("创建房间")),
        )
        .child(close_x);

    // 搜索框：`padding (20, 0, 20, 8)`，InputDecoration 主题（canvas 填充 + 圆角 16 + prefixIcon search）。
    let search_field = div()
        .pl(px(20.0))
        .pr(px(20.0))
        .pb(px(8.0))
        .child(text_field_box(ctx, "create-search", "", "搜索游戏", Some(icon::I_SEARCH), false, None));

    // 列表 / 空态
    let list_el: AnyElement = if filtered.is_empty() {
        let adapt_cb = ctx.on_action.clone();
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .flex_1()
            .min_h(px(0.0))
            .child(body_medium(palette, "没有匹配的游戏"))
            .child(v_gap(12.0))
            .child({
                let cb = adapt_cb;
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_h(px(48.0))
                    .px(px(24.0))
                    .rounded(px(dims::RADIUS_MD))
                    .bg(palette.secondary_container())
                    .id("create-adapt")
                    .cursor_pointer()
                    .on_click(move |_ev, w, c| cb("request_adapt", w, c))
                    .child(icon_glyph(icon::I_OPEN_IN_NEW, 18.0, palette.text_primary))
                    .child(h_gap(8.0))
                    .child(
                        div()
                            .font_family(crate::util::ui_font_family())
                            .text_size(px(14.0))
                            .font_weight(W500)
                            .text_color(palette.text_primary)
                            .child(SharedString::from("请求适配")),
                    )
            })
            .into_any_element()
    } else {
        let mut col = div()
            .flex()
            .flex_col()
            .items_stretch()
            .pt(px(4.0))
            .pl(px(8.0))
            .pr(px(8.0))
            .pb(px(8.0));
        for g in &filtered {
            let selected = Some(&g.id) == selected_id.as_ref();
            let select_cb = ctx.on_action.clone();
            let id_sel = g.id.clone();
            let desc = g.description.trim().to_string();
            let mut row = div()
                .flex()
                .flex_row()
                .items_center()
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(dims::RADIUS_XS))
                .bg(if selected {
                    alpha(palette.accent, 0.14)
                } else {
                    argb(0x00000000)
                })
                .child(game_logo_fallback(g, 40.0))
                .child(h_gap(12.0))
                .child(
                    div()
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
                                .font_family(crate::util::ui_font_family())
                                .text_size(px(14.0))
                                .font_weight(W700)
                                .text_color(palette.text_primary)
                                .child(SharedString::from(g.display_name())),
                        )
                        .children(if desc.is_empty() {
                            Vec::new()
                        } else {
                            vec![
                                v_gap(2.0).into_any_element(),
                                div()
                                    .w_full()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .font_family(crate::util::ui_font_family())
                                    .text_size(px(12.0))
                                    .font_weight(W400)
                                    .text_color(palette.text_secondary)
                                    .child(SharedString::from(desc))
                                    .into_any_element(),
                            ]
                        }),
                );
            if selected {
                row = row.child(icon_glyph(icon::I_CHECK_ROUNDED, 20.0, palette.accent));
            }
            col = col.child(
                row.id(ElementId::Name(format!("game-tile-{}", g.id).into()))
                    .cursor_pointer()
                    .on_click(move |_ev, w, c| select_cb(&format!("select:{}", id_sel), w, c)),
            );
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .id("create-room-list")
            .overflow_y_scroll()
            .child(col)
            .into_any_element()
    };

    let close_c = ctx.close_cb();
    let submit_cb = ctx.on_action.clone();
    let footer = div()
        .flex()
        .flex_row()
        .items_center()
        .pt(px(8.0))
        .pl(px(16.0))
        .pr(px(16.0))
        .pb(px(16.0))
        .child(div().flex_1())
        .child({
            let cb = close_c;
            text_btn(palette, "create-cancel", "取消", true, move |w, c| {
                cb(None, w, c);
            })
        })
        .child(h_gap(8.0))
        .child({
            let cb = submit_cb;
            filled_btn(palette, "create-submit", "创建并连接", selection_valid, move |w, c| {
                cb("submit", w, c)
            })
        });

    let card = div()
        .flex()
        .flex_col()
        .items_stretch()
        .w(px(max_w))
        .h(px(sheet_h))
        .rounded(px(dims::RADIUS_LG))
        .bg(palette.card)
        .overflow_hidden()
        .shadow(vec![gpui::BoxShadow::new(
            px(0.0),
            px(24.0),
            palette.shadow_lift,
        )
        .blur_radius(px(48.0))])
        .child(title_row)
        .child(search_field)
        .child(list_el)
        .child(footer);

    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .child(barrier(palette, "create-room", true, Some(ctx.close_cb())))
        .child(centered(card, 16.0, 20.0))
}

// ---------------------------------------------------------------------------
// 7. 加入房间（上游 dashboard_page.dart 内联 AlertDialog）
// ---------------------------------------------------------------------------

pub fn join_room(ctx: &OverlayCtx, spec: &JoinRoomSpec) -> Div {
    let palette = ctx.palette;
    let close_a = ctx.close_cb();
    let close_b = ctx.close_cb();
    let join_tmp = ctx.on_action.clone();
    let join_save = ctx.on_action.clone();
    let field = text_field_box(
        ctx,
        "join-code",
        "邀请链接 / 短码",
        "粘贴 next.astral.fun/j 链接，或短码",
        None,
        true,
        None,
    );
    let mut body = vec![field.into_any_element()];
    if let Some(err) = &spec.error {
        body.push(v_gap(8.0).into_any_element());
        body.push(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(12.0))
                .font_weight(W400)
                .text_color(palette.error)
                .child(SharedString::from(err.clone()))
                .into_any_element(),
        );
    }
    let actions = vec![
        {
            let cb = close_a;
            text_btn(palette, "join-cancel", "取消", true, move |w, c| {
                cb(None, w, c);
            })
            .into_any_element()
        },
        {
            let cb = join_save;
            tonal_btn(palette, "join-save", "收藏并加入", true, move |w, c| {
                cb("join_save", w, c);
            })
            .into_any_element()
        },
        {
            let cb = join_tmp;
            filled_btn(palette, "join-temp", "临时加入", true, move |w, c| {
                cb("join_temp", w, c);
            })
            .into_any_element()
        },
    ];
    alert_dialog(
        palette,
        "join-room",
        true,
        Some(close_b),
        dialog_title(palette, "加入房间"),
        None,
        body,
        actions,
        Some(420.0),
    )
}

// ---------------------------------------------------------------------------
// 8. 编辑资料（上游 showEditProfileDialog）
// ---------------------------------------------------------------------------

pub fn edit_profile(ctx: &OverlayCtx, spec: &EditProfileSpec) -> Div {
    let palette = ctx.palette;
    let onboarding = spec.onboarding;
    let close_barrier = ctx.close_cb();
    let submit_cb = ctx.on_action.clone();
    let name = ctx.text;

    // 头像 92（`AvatarWidget(size: 92, showBorder: false)`）+ 右下相机徽标
    let avatar_block = div()
        .relative()
        .child(avatar_placeholder(palette, 0, if name.is_empty() { "P" } else { name }, 92.0, false, 0.0))
        .child(
            div()
                .absolute()
                .right(px(-4.0))
                .bottom(px(-4.0))
                .p(px(8.0))
                .rounded(px(dims::RADIUS_PILL))
                .bg(palette.accent)
                .border(px(3.0))
                .border_color(palette.card)
                .child(icon_glyph(icon::I_CAMERA_ALT_ROUNDED, 16.0, palette.on_accent)),
        );

    let title_text = if onboarding { "完善你的资料" } else { "编辑资料" };
    let desc_text = "昵称会显示给同一房间的玩家\n点击头像可裁剪，支持动图（最大 2MB）";
    let field = text_field_box(ctx, "profile-name", "", "输入昵称", None, false, None);

    let submit_label = if onboarding { "开始使用" } else { "保存" };
    let submit_btn = {
        let cb = submit_cb;
        filled_btn(palette, "profile-save", submit_label, true, move |w, c| {
            cb("submit", w, c);
        })
    }
    .w_full()
    .h(px(50.0));

    let dismiss_label = if onboarding { "稍后再说" } else { "取消" };
    let dismiss_btn = {
        let cb = ctx.close_cb();
        text_btn(palette, "profile-cancel", dismiss_label, true, move |w, c| {
            cb(None, w, c);
        })
    }
    .w_full();

    let card = dialog_surface(palette, Some(400.0)).child(
        div()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(32.0))
            .px(px(32.0))
            .pb(px(16.0))
            .child(avatar_block)
            .child(v_gap(22.0))
            .child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(24.0))
                    .font_weight(W700)
                    .text_color(palette.text_primary)
                    .line_height(px(24.0 * 1.25))
                    .child(SharedString::from(title_text)),
            )
            .child(v_gap(8.0))
            .child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(14.0))
                    .font_weight(W400)
                    .text_color(palette.text_secondary)
                    .line_height(px(14.0 * 1.4))
                    .text_center()
                    .child(SharedString::from(desc_text)),
            )
            .child(v_gap(26.0))
            .child(field_container(palette, field))
            .child(v_gap(24.0))
            .child(submit_btn)
            .child(v_gap(4.0))
            .child(dismiss_btn),
    );

    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .child(barrier(
            palette,
            "edit-profile",
            !onboarding,
            Some(close_barrier),
        ))
        .child(centered(card, 24.0, 32.0))
}

// ---------------------------------------------------------------------------
// 9. 头像裁剪（上游 showAvatarEditor）
// ---------------------------------------------------------------------------

pub fn avatar_editor(ctx: &OverlayCtx, spec: &AvatarEditorSpec) -> Div {
    let palette = ctx.palette;
    let close_barrier = ctx.close_cb();
    let desc = if spec.animated {
        "拖动调整位置，双指或滑杆缩放，动图会保留动画"
    } else {
        "拖动调整位置，双指或滑杆缩放"
    };
    let viewport = div()
        .w_full()
        .aspect_ratio(1.0)
        .rounded(px(dims::RADIUS_LG))
        .bg(argb(0xFF000000))
        .overflow_hidden();
    let slider = div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .child(icon_glyph(icon::I_ZOOM_OUT_ROUNDED, 18.0, palette.text_tertiary))
        .child(h_gap(8.0))
        .child(
            div()
                .flex_1()
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(palette.canvas)
                .child(
                    div()
                        .h(px(4.0))
                        .rounded(px(2.0))
                        .bg(palette.accent)
                        .w(px(((spec.scale - 1.0) / 3.0).clamp(0.0, 1.0) * 120.0)),
                ),
        )
        .child(h_gap(8.0))
        .child(icon_glyph(icon::I_ZOOM_IN_ROUNDED, 18.0, palette.text_tertiary));

    let cancel_btn = {
        let cb = ctx.close_cb();
        text_btn(palette, "avatar-cancel", "取消", true, move |w, c| {
            cb(None, w, c);
        })
    }
    .flex_1();
    let confirm_btn = {
        let cb = ctx.on_action.clone();
        filled_btn(palette, "avatar-ok", "完成", true, move |w, c| {
            cb("submit", w, c);
        })
    }
    .flex_1();

    let card = dialog_surface(palette, Some(400.0)).child(
        div()
            .flex()
            .flex_col()
            .items_stretch()
            .pt(px(24.0))
            .px(px(24.0))
            .pb(px(16.0))
            .child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(16.0))
                    .font_weight(W700)
                    .text_color(palette.text_primary)
                    .text_center()
                    .child(SharedString::from("编辑头像")),
            )
            .child(v_gap(6.0))
            .child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(12.0))
                    .font_weight(W400)
                    .text_color(palette.text_secondary)
                    .line_height(px(12.0 * 1.4))
                    .text_center()
                    .child(SharedString::from(desc)),
            )
            .child(v_gap(18.0))
            .child(viewport)
            .child(v_gap(8.0))
            .child(slider)
            .child(v_gap(8.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .w_full()
                    .child(cancel_btn)
                    .child(h_gap(12.0))
                    .child(confirm_btn),
            ),
    );

    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .child(barrier(palette, "avatar-editor", true, Some(close_barrier)))
        .child(centered(card, 24.0, 24.0))
}

// ---------------------------------------------------------------------------
// 10. 主题选择底部弹层（上游 showAppThemePickerSheet）
// ---------------------------------------------------------------------------

pub fn theme_picker(ctx: &OverlayCtx, spec: &ThemePickerSpec) -> Div {
    let palette = ctx.palette;
    let sheet_h = (ctx.window_height * 0.72).clamp(360.0, ctx.window_height * 0.92);
    let themes = ThemeId::ALL;
    let count = themes.len();
    let mut list = div()
        .flex()
        .flex_col()
        .items_stretch()
        .rounded(px(dims::RADIUS_CARD))
        .bg(palette.card)
        .overflow_hidden();
    for (i, t) in themes.iter().enumerate() {
        let (tl, tr, br, bl) = crate::widgets::card::grouped_radius(i, count, dims::RADIUS_XS);
        let current = *t == spec.current;
        let pick_cb = ctx.on_action.clone();
        let theme = *t;
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .pl(px(16.0))
            .pr(px(24.0))
            .py(px(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(
                        div()
                            .font_family(crate::util::ui_font_family())
                            .text_size(px(16.0))
                            .font_weight(W400)
                            .text_color(palette.text_primary)
                            .child(SharedString::from(t.label().to_string())),
                    )
                    .child(
                        div()
                            .font_family(crate::util::ui_font_family())
                            .text_size(px(14.0))
                            .font_weight(W400)
                            .text_color(palette.text_secondary)
                            .child(SharedString::from(t.subtitle().to_string())),
                    ),
            );
        if current {
            row = row.child(icon_glyph(icon::I_CHECK_ROUNDED, 24.0, palette.accent));
        }
        let row = row
            .rounded_tl(px(tl))
            .rounded_tr(px(tr))
            .rounded_br(px(br))
            .rounded_bl(px(bl))
            .id(ElementId::Name(format!("theme-pick-{}", i).into()))
            .cursor_pointer()
            .on_click(move |_ev, w, c| pick_cb(&format!("theme:{}", theme.storage_index()), w, c));
        list = list.child(row);
        if i + 1 < count {
            list = list.child(div().ml(px(16.0)).h(px(1.0)).bg(palette.divider));
        }
    }
    let sheet = div()
        .flex()
        .flex_col()
        .items_stretch()
        .w_full()
        .h(px(sheet_h))
        .rounded_tl(px(dims::RADIUS_LG))
        .rounded_tr(px(dims::RADIUS_LG))
        .bg(palette.card)
        .pt(px(8.0))
        .pl(px(16.0))
        .pr(px(16.0))
        .pb(px(16.0))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(16.0))
                .font_weight(W500)
                .text_color(palette.text_primary)
                .child(SharedString::from("选择主题")),
        )
        .child(v_gap(8.0))
        .child(div().flex_1().min_h(px(0.0)).id("theme-sheet-scroll").overflow_y_scroll().child(list));

    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .child(barrier(palette, "theme-picker", true, Some(ctx.close_cb())))
        .child(div().absolute().left(px(0.0)).right(px(0.0)).bottom(px(0.0)).child(sheet))
}

// ---------------------------------------------------------------------------
// 11. 收藏选择器（上游 _showBookmarkPickerDialog）
// ---------------------------------------------------------------------------

pub fn bookmark_picker(ctx: &OverlayCtx, bookmarks: &[Bookmark], spec: &BookmarkPickerSpec) -> Div {
    let palette = ctx.palette;
    let close_barrier = ctx.close_cb();
    let mut list = div()
        .flex()
        .flex_col()
        .items_stretch()
        .id("bookmark-picker-list")
        .overflow_y_scroll();
    for b in bookmarks {
        let selected = Some(b.id) == spec.current_id;
        let pick_cb = ctx.on_action.clone();
        let id = b.id;
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .py(px(8.0))
            .child(
                div()
                    .w(px(40.0))
                    .h(px(40.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(dims::RADIUS_XS))
                    .bg(palette.accent_muted)
                    .child(icon_glyph(icon::I_SPORTS_ESPORTS, 20.0, palette.text_secondary)),
            )
            .child(h_gap(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(16.0))
                    .font_weight(W400)
                    .text_color(palette.text_primary)
                    .child(SharedString::from(b.display_name())),
            );
        if selected {
            row = row.child(icon_glyph(icon::I_CHECK_ROUNDED, 24.0, palette.accent));
        }
        list = list.child(
            row.id(ElementId::Name(format!("bookmark-pick-{}", b.id).into()))
                .cursor_pointer()
                .on_click(move |_ev, w, c| pick_cb(&format!("bookmark:{}", id), w, c)),
        );
    }
    let body = vec![div().h(px(420.0)).max_h(px(420.0)).child(list).into_any_element()];
    let actions = vec![{
        let cb = ctx.close_cb();
        text_btn(palette, "bpick-cancel", "取消", true, move |w, c| {
            cb(None, w, c);
        })
        .into_any_element()
    }];
    alert_dialog(
        palette,
        "bookmark-picker",
        true,
        Some(close_barrier),
        dialog_title(palette, "选择启动后进入的房间"),
        None,
        body,
        actions,
        Some(420.0),
    )
}

// ---------------------------------------------------------------------------
// 12. 虚拟 IP / IPv6 编辑（上游 _editVirtualIp / _editVirtualIpv6）
// ---------------------------------------------------------------------------

pub fn virtual_ip(ctx: &OverlayCtx, spec: &VirtualIpSpec) -> Div {
    let palette = ctx.palette;
    let close_barrier = ctx.close_cb();
    let (title, label, hint, prefix_icon) = if spec.ipv6 {
        ("编辑虚拟 IPv6 地址", "IPv6", "例如：fd00::1/120", icon::I_PUBLIC_OUTLINED)
    } else {
        ("编辑虚拟网络 IP", "IPv4", "例如：10.1.1.1/24", icon::I_LAN_OUTLINED)
    };
    let field = text_field_box(
        ctx,
        "virtual-ip",
        label,
        hint,
        Some(prefix_icon),
        false,
        spec.error.as_deref(),
    );
    let body = vec![field.into_any_element()];
    let actions = vec![
        {
            let cb = ctx.close_cb();
            text_btn(palette, "vip-cancel", "取消", true, move |w, c| {
                cb(None, w, c);
            })
            .into_any_element()
        },
        {
            let cb = ctx.on_action.clone();
            filled_btn(palette, "vip-save", "保存", true, move |w, c| {
                cb("submit", w, c);
            })
            .into_any_element()
        },
    ];
    alert_dialog(
        palette,
        "virtual-ip",
        true,
        Some(close_barrier),
        dialog_title(palette, title),
        None,
        body,
        actions,
        Some(420.0),
    )
}

// ---------------------------------------------------------------------------
// 13. 添加 / 编辑 VPN 路由（上游 VpnRoutesPage._editRoute）
// ---------------------------------------------------------------------------

pub fn vpn_route_edit(ctx: &OverlayCtx, spec: &VpnRouteEditSpec) -> Div {
    let palette = ctx.palette;
    let close_barrier = ctx.close_cb();
    let (title, confirm_label) = match spec.index {
        None => ("添加 VPN 路由", "添加"),
        Some(_) => ("编辑 VPN 路由", "保存"),
    };
    let field = text_field_box(ctx, "vpn-route-cidr", "CIDR", "例如 192.168.1.0/24", None, false, spec.error.as_deref());
    let body = vec![field.into_any_element()];
    let actions = vec![
        {
            let cb = ctx.close_cb();
            text_btn(palette, "vpn-cancel", "取消", true, move |w, c| {
                cb(None, w, c);
            })
            .into_any_element()
        },
        {
            let cb = ctx.on_action.clone();
            filled_btn(palette, "vpn-save", confirm_label, true, move |w, c| {
                cb("submit", w, c);
            })
            .into_any_element()
        },
    ];
    alert_dialog(
        palette,
        "vpn-route-edit",
        true,
        Some(close_barrier),
        dialog_title(palette, title),
        None,
        body,
        actions,
        Some(420.0),
    )
}

// ---------------------------------------------------------------------------
// 14. 测速节点选择底部弹层（上游 _NodePickerSheet）
// ---------------------------------------------------------------------------

/// `_IconBadge`（size + 20 圆底）。
fn icon_badge(codepoint: u32, size: f32, background: gpui::Hsla, foreground: gpui::Hsla) -> Div {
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

/// `showModalBottomSheet(showDragHandle: true, isScrollControlled: true)` + `FractionallySizedBox(heightFactor: 0.75)`。
pub fn speed_node_picker(
    ctx: &OverlayCtx,
    spec: &SpeedNodePickerSpec,
    nodes: &[SpeedTestNode],
    selected_endpoint: &str,
) -> Div {
    let palette = ctx.palette;
    let sheet_h = ctx.window_height * 0.75;
    let query = spec.query.trim().to_lowercase();
    let filtered: Vec<&SpeedTestNode> = nodes
        .iter()
        .filter(|n| {
            query.is_empty()
                || n.label().to_lowercase().contains(&query)
                || n.ip.contains(&query)
                || n.region_label().to_lowercase().contains(&query)
        })
        .collect();

    let mut list = div().flex().flex_col().items_stretch().pb(px(12.0)).id("speed-node-list").overflow_y_scroll();
    if filtered.is_empty() {
        list = list.child(
            div().flex().items_center().justify_center().p(px(24.0)).child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(16.0))
                    .font_weight(W400)
                    .text_color(palette.text_primary)
                    .child(SharedString::from("没有匹配的节点")),
            ),
        );
    }
    for (i, n) in filtered.iter().enumerate() {
        let selected = n.endpoint() == selected_endpoint;
        let pick_cb = ctx.on_action.clone();
        let endpoint = n.endpoint();
        // M3 ListTile：contentPadding (16, 24)，两行高 72，leading 24 宽槽（此处为 38 圆徽标），
        // horizontalTitleGap 16，trailing check_circle_rounded。
        let row = div()
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .h(px(72.0))
            .pl(px(16.0))
            .pr(px(24.0))
            .id(ElementId::Name(format!("speed-node-{i}").into()))
            .cursor_pointer()
            .hover({
                let hover_bg = alpha(palette.accent, crate::theme::interaction::HOVER_OPACITY);
                move |s| s.bg(hover_bg)
            })
            .on_click(move |_ev, w, c| pick_cb(&format!("node:{}", endpoint), w, c))
            .child(icon_badge(
                icon::I_DNS_OUTLINED,
                18.0,
                if selected { palette.accent } else { palette.surface_container_highest() },
                if selected { palette.on_accent } else { palette.text_secondary },
            ))
            .child(h_gap(16.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .items_start()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(crate::util::ui_font_family())
                            .text_size(px(15.0))
                            .font_weight(W400)
                            .line_height(px(15.0 * 1.5))
                            .text_color(palette.text_primary)
                            .child(SharedString::from(n.label())),
                    )
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(crate::util::ui_font_family())
                            .text_size(px(14.0))
                            .font_weight(W400)
                            .line_height(px(14.0 * 1.45))
                            .text_color(palette.text_primary)
                            .child(SharedString::from(n.region_label())),
                    ),
            )
            .child(if selected {
                icon_glyph(icon::I_CHECK_CIRCLE_ROUNDED, 24.0, palette.accent).into_any_element()
            } else {
                div().w(px(24.0)).into_any_element()
            });
        list = list.child(row);
    }

    let focus_cb = ctx.on_action.clone();
    let sheet = div()
        .flex()
        .flex_col()
        .items_stretch()
        .w_full()
        .h(px(sheet_h))
        .rounded_tl(px(dims::RADIUS_LG))
        .rounded_tr(px(dims::RADIUS_LG))
        .bg(palette.card)
        // 拖动把手（`showDragHandle: true`）：M3 `_BottomSheetDefaultsM3` 把手 32×4 圆角，距顶 16。
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .pt(px(16.0))
                .child(div().w(px(32.0)).h(px(4.0)).rounded(px(2.0)).bg(palette.text_secondary)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .pl(px(24.0))
                .pr(px(24.0))
                .pt(px(0.0))
                .pb(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(16.0))
                        .font_weight(W600)
                        .text_color(palette.text_primary)
                        .child(SharedString::from("选择测速节点")),
                )
                .child(
                    div()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(12.0))
                        .font_weight(W400)
                        .text_color(palette.text_secondary)
                        .child(SharedString::from(format!("共 {} 个", nodes.len()))),
                ),
        )
        .child(
            div().px(px(20.0)).child(
                // M3 SearchBar：高 52、全圆角、`surfaceContainerHighest@60%`、leading search_rounded 24。
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .w_full()
                    .h(px(52.0))
                    .rounded(px(26.0))
                    .bg(alpha(palette.surface_container_highest(), 0.6))
                    .pl(px(12.0))
                    .pr(px(16.0))
                    .id("speed-node-search")
                    .track_focus(ctx.focus)
                    .cursor_text()
                    .on_click(move |_ev, w, c| focus_cb("focus", w, c))
                    .on_key_down(ctx.key_handler())
                    .child(icon_glyph(icon::I_SEARCH_ROUNDED, 24.0, palette.text_secondary))
                    .child(h_gap(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(crate::util::ui_font_family())
                            .text_size(px(16.0))
                            .font_weight(W400)
                            .text_color(if spec.query.is_empty() {
                                palette.text_secondary
                            } else {
                                palette.text_primary
                            })
                            .child(SharedString::from(if spec.query.is_empty() {
                                "搜索节点 / 地区".to_string()
                            } else {
                                spec.query.clone()
                            })),
                    ),
            ),
        )
        .child(v_gap(8.0))
        .child(div().flex_1().min_h(px(0.0)).child(list));

    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .child(barrier(palette, "speed-node-picker", true, Some(ctx.close_cb())))
        .child(div().absolute().left(px(0.0)).right(px(0.0)).bottom(px(0.0)).child(sheet))
}

// ---------------------------------------------------------------------------
// 15. Linux 能力提示（上游 showLinuxCapabilityPrompt）
// ---------------------------------------------------------------------------

pub fn linux_capability(ctx: &OverlayCtx, spec: &LinuxCapabilitySpec) -> Div {
    let palette = ctx.palette;
    let text = if spec.startup {
        "Linux 上创建虚拟网卡需要 CAP_NET_ADMIN 权限，当前进程没有该权限，加入房间后会一直拿不到虚拟 IP。\n\n点击「立即授权」会弹出系统密码框：把 cap_net_admin / cap_net_raw 赋给本程序（必要时把随包动态库目录写入 /etc/ld.so.conf.d/stellaris-game.conf），完成后请重启应用。"
    } else {
        "Linux 上创建虚拟网卡需要 CAP_NET_ADMIN 权限。点击「立即授权」会弹出系统密码框：把 cap_net_admin / cap_net_raw 赋给本程序（必要时把随包动态库目录写入 /etc/ld.so.conf.d/stellaris-game.conf），完成后请重启应用。"
    };
    let close_barrier = ctx.close_cb();
    let grant_cb = ctx.on_action.clone();
    let body = vec![body_medium(palette, text).into_any_element()];
    let actions = vec![
        {
            let cb = ctx.close_cb();
            text_btn(palette, "linux-later", "以后再说", true, move |w, c| {
                cb(None, w, c);
            })
            .into_any_element()
        },
        {
            let cb = grant_cb;
            filled_btn(palette, "linux-grant", "立即授权", true, move |w, c| {
                cb("grant", w, c);
            })
            .into_any_element()
        },
    ];
    alert_dialog(
        palette,
        "linux-cap",
        true,
        Some(close_barrier),
        dialog_title(palette, "需要网络权限"),
        None,
        body,
        actions,
        Some(420.0),
    )
}

// ---------------------------------------------------------------------------
// 统一入口
// ---------------------------------------------------------------------------

/// 按当前 `Overlay` 渲染对应浮层（无浮层时返回 None）。
/// `selected_endpoint` 为测速页当前选中节点的 `ip:port`。
pub fn render_overlay(
    ctx: &OverlayCtx,
    overlay: &Overlay,
    bookmarks: &[Bookmark],
    nodes: &[SpeedTestNode],
    selected_endpoint: &str,
) -> Option<Div> {
    Some(match overlay {
        Overlay::None => return None,
        Overlay::Confirm(spec) => confirm(ctx, spec),
        Overlay::Notice(spec) => notice(ctx, spec),
        Overlay::ForceEndNotice(notice) => notice(
            ctx,
            &NoticeSpec {
                title: "已离开房间".to_string(),
                message: notice.clone(),
                button_label: "知道了".to_string(),
            },
        ),
        Overlay::ShareRoom(spec) => share_room(ctx, spec),
        Overlay::BookmarkName(spec) => bookmark_name(ctx, spec),
        Overlay::BookmarkEdit(spec) => bookmark_edit(ctx, spec),
        Overlay::CreateRoom(spec) => create_room(ctx, spec),
        Overlay::JoinRoom(spec) => join_room(ctx, spec),
        Overlay::EditProfile(spec) => edit_profile(ctx, spec),
        Overlay::AvatarEditor(spec) => avatar_editor(ctx, spec),
        Overlay::ThemePicker(spec) => theme_picker(ctx, spec),
        Overlay::BookmarkPicker(spec) => bookmark_picker(ctx, bookmarks, spec),
        Overlay::VirtualIp(spec) => virtual_ip(ctx, spec),
        Overlay::VpnRouteEdit(spec) => vpn_route_edit(ctx, spec),
        Overlay::SpeedNodePicker(spec) => speed_node_picker(ctx, spec, nodes, selected_endpoint),
        Overlay::LinuxCapability(spec) => linux_capability(ctx, spec),
        Overlay::FestivalCard(spec) => festival_card(ctx, spec),
    })
}
