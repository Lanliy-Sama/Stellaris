//! 已连接房间卡（上游 `ConnectedRoomCard`）。
//!
//! 几何与上游逐项对账：
//! - 卡片 padding 四边 16；
//! - 连接中提示条：padding 12/12、`accentMuted` 底、圆角 `radiusSm 12`、
//!   16 进度圈 + 10 间距 + `bodySmall`(12) `accent` w600 文案；
//! - 主行：游戏封面 56×56（圆角 `radiusSm`，无封面时 `accentMuted` 底 +
//!   `meeting_room` 图标）+ 14 间距 + 名称 `titleMedium`(16) w800，
//!   6 间距后游戏名 `bodySmall`(12) `textSecondary`；
//! - 房间码：`labelSmall`(11) 标题 + 2 间距 + `titleLarge`(22) w800 字距 3，
//!   右侧复制按钮（18 图标 `accent`）；
//! - 操作行：14 间距后 `IconButton` 收藏 + 4 间距 + `FilledButton.tonal` 分享
//!   (flex 1) + 8 间距 + `OutlinedButton` 离开（error@35% 边框、error 前景）。

use crate::icons::icon;
use crate::theme::{self, dims, Palette};
use crate::util::{W500, W600, W700, W800};
use crate::widgets::card::card_surface;
use crate::widgets::headers::icon_glyph;
use gpui::{div, px, Div, IntoElement, ParentElement, SharedString, Styled};
use stellaris_core::AppState;

/// 已连接房间卡。
pub fn connected_room_card(palette: &Palette, state: &AppState, display_name: &str) -> Div {
    let session = state.session.as_ref();
    let game_id = session.map(|s| s.game_id.as_str()).unwrap_or("");
    let game_name = session.map(|s| s.game_name.as_str()).unwrap_or("");
    let code = session
        .and_then(|s| s.short_code.clone())
        .unwrap_or_default();
    let linking = state.is_connecting();

    let mut col = div().flex().flex_col().items_stretch();

    if linking {
        let hint = if code.is_empty() {
            "正在连接组网…".to_string()
        } else {
            "正在连接组网…短码可先分享给好友".to_string()
        };
        col = col
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .px(px(dims::SPACE12))
                    .py(px(dims::SPACE12))
                    .rounded(px(dims::RADIUS_SM))
                    .bg(palette.accent_muted)
                    .child(icon_glyph(
                        icon::I_REFRESH_ROUNDED,
                        16.0,
                        palette.accent,
                    ))
                    .child(div().w(px(10.0)))
                    .child(
                        div()
                            .flex_1()
                            .font_family(crate::util::ui_font_family())
                            .text_size(px(12.0))
                            .font_weight(W600)
                            .text_color(palette.accent)
                            .child(SharedString::from(hint)),
                    ),
            )
            .child(div().h(px(12.0)));
    }

    // 主行：封面 + 信息列
    let mut info = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .items_start()
        .child(
            div()
                .w_full()
                .overflow_hidden()
                .whitespace_normal()
                .line_clamp(2)
                .font_family(crate::util::ui_font_family())
                .text_size(px(16.0))
                .font_weight(W800)
                .text_color(palette.text_primary)
                .child(SharedString::from(display_name.to_string())),
        )
        .child(div().h(px(6.0)))
        .child(
            div()
                .font_family(crate::util::ui_font_family())
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child(SharedString::from(game_name.to_string())),
        );
    if !code.is_empty() {
        info = info
            .child(div().h(px(10.0)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_end()
                    .w_full()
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
                                    .text_size(px(11.0))
                                    .text_color(palette.text_tertiary)
                                    .child(SharedString::from("房间码")),
                            )
                            .child(div().h(px(2.0)))
                            .child(
                                div()
                                    .w_full()
                                    .font_family(crate::util::ui_font_family())
                                    .text_size(px(22.0))
                                    .font_weight(W800)
                                    .text_color(palette.text_primary)
                                    .child(SharedString::from(code.clone())),
                            ),
                    )
                    .child(icon_glyph(icon::I_COPY, 18.0, palette.accent)),
            );
    }

    let cover = game_cover(palette, game_id);

    col = col.child(
        div()
            .flex()
            .flex_row()
            .items_start()
            .child(cover)
            .child(div().w(px(14.0)))
            .child(info),
    );
    col = col.child(div().h(px(14.0)));

    // 操作行：收藏 + 分享 + 离开
    let actions = div()
        .flex()
        .flex_row()
        .items_center()
        .child(icon_glyph(
            icon::I_BOOKMARK_BORDER_ROUNDED,
            24.0,
            palette.accent,
        ))
        .child(div().w(px(4.0)))
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .min_h(px(48.0))
                .rounded(px(dims::RADIUS_MD))
                .bg(palette.secondary_container())
                .child(
                    div()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(14.0))
                        .font_weight(W500)
                        .text_color(palette.text_primary)
                        .child(SharedString::from("分享")),
                ),
        )
        .child(div().w(px(8.0)))
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .min_h(px(44.0))
                .rounded(px(dims::RADIUS_MD))
                .border_1()
                .border_color(theme::alpha(palette.error, 0.35))
                .child(
                    div()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(14.0))
                        .font_weight(W500)
                        .text_color(palette.error)
                        .child(SharedString::from("离开")),
                ),
        );
    col = col.child(actions);

    card_surface(palette, dims::RADIUS_CARD, true).child(
        div()
            .p(px(dims::SPACE16))
            .child(col),
    )
}

/// 游戏封面 56×56（无封面图时 accentMuted 底 + meeting_room 图标）。
fn game_cover(palette: &Palette, _game_id: &str) -> Div {
    div()
        .w(px(56.0))
        .h(px(56.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(dims::RADIUS_SM))
        .bg(palette.accent_muted)
        .child(icon_glyph(
            icon::I_MEETING_ROOM,
            24.0,
            palette.accent,
        ))
}

/// 未使用占位（保持导入引用）。
#[allow(dead_code)]
pub fn _marker() -> gpui::FontWeight {
    W700
}
