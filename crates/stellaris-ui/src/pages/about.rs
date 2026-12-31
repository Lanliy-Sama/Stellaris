//! 关于页（上游 `AboutPage`，`Navigator.push(astralPageRoute(...))` 二级页）。
//!
//! 几何逐项对账：
//! - `ListView.padding = (pagePaddingH 24, pagePaddingV 20, 24, space24 24)`；
//! - 顶部 `AstralCard(padding: symmetric(vertical: 32))`：徽标 `80×80` 圆角 20、
//!   12 间距、应用名 `headlineMedium`(22 w600)、4 间距、版本行 `bodyMedium`
//!   （有新版本时追加 8 + `primary@12%` / `radiusXs` 徽标「新版本: x」caption 11 w600）、
//!   4 间距、「Astral 游戏客户端」`bodySmall`；
//! - `sectionGap 16` 后 `AstralSettingsFormCard`：手动检查更新 / 手动下载 / 反馈问题。

use crate::icons::icon;
use crate::theme::{alpha, dims, Palette};
use crate::util::{W400, W500, W600};
use crate::widgets::card::{card_surface, settings_form_card, GroupedTile, CARD_RADIUS};
use crate::widgets::headers::icon_glyph;
use crate::widgets::states::empty_state;
use gpui::{
    div, px, AnyElement, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled,
};
use stellaris_core::AppState;

/// 应用名（上游 'Astral Game' → 'Stellaris Game'）。
pub const APP_DISPLAY_NAME: &str = "Stellaris Game";

/// 页面入口（`on_back` 由 Shell 的 `Navigator.pop` 提供）。
pub fn render(
    state: &AppState,
    palette: &Palette,
    on_back: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    on_check_update: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    on_open_download: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    on_open_issues: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Div {
    let _ = state;
    let version = crate::pages::dashboard::APP_VERSION;

    // 徽标 80×80，圆角 radiusLg 20。
    let logo = crate::assets::logo();
    let mut logo_box = div()
        .w(px(80.0))
        .h(px(80.0))
        .rounded(px(dims::RADIUS_LG))
        .overflow_hidden()
        .bg(palette.accent_muted);
    if let Some(img) = logo {
        logo_box = logo_box.child(gpui::img(gpui::ImageSource::Render(img)).size_full());
    }

    // 版本行：`v1.8.4` bodyMedium（本端口无远程更新检查，不显示新版本徽标）。
    let version_row = div().flex().flex_row().items_center().child(
        div()
            .font_family(crate::util::ui_font_family())
            .text_size(px(14.0))
            .font_weight(W400)
            .text_color(palette.text_secondary)
            .line_height(px(14.0 * 1.45))
            .child(SharedString::from(format!("v{version}"))),
    );

    let header_card = card_surface(palette, CARD_RADIUS, true).child(
        div()
            .flex()
            .flex_col()
            .items_center()
            .py(px(dims::SPACE32))
            .child(logo_box)
            .child(div().h(px(dims::SPACE12)))
            .child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(22.0))
                    .font_weight(W600)
                    .text_color(palette.text_primary)
                    .child(SharedString::from(APP_DISPLAY_NAME)),
            )
            .child(div().h(px(dims::SPACE4)))
            .child(version_row)
            .child(div().h(px(dims::SPACE4)))
            .child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(12.0))
                    .font_weight(W400)
                    .text_color(palette.text_tertiary)
                    .child(SharedString::from("Stellaris 游戏客户端")),
            ),
    );

    let tiles = vec![
        GroupedTile::new(icon::I_UPDATE_OUTLINED, "手动检查更新", 0, 3).on_tap(on_check_update),
        GroupedTile::new(icon::I_DOWNLOAD_OUTLINED, "手动下载", 1, 3)
            .on_tap(on_open_download)
            .trailing(icon_glyph(icon::I_OPEN_IN_NEW, 18.0, palette.text_secondary)),
        GroupedTile::new(icon::I_BUG_REPORT_OUTLINED, "反馈问题", 2, 3)
            .on_tap(on_open_issues)
            .trailing(icon_glyph(icon::I_OPEN_IN_NEW, 18.0, palette.text_secondary)),
    ];
    let actions_card = settings_form_card(palette, None, tiles);

    let body: Div = div()
        .id("about-scroll")
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .pt(px(dims::PAGE_PADDING_V))
        .pl(px(dims::PAGE_PADDING_H))
        .pr(px(dims::PAGE_PADDING_H))
        .pb(px(dims::SPACE24))
        .child(header_card)
        .child(div().h(px(dims::SECTION_GAP)))
        .child(actions_card);

    let bar = crate::pages::subpage::app_bar(palette, "关于", Vec::new(), on_back);
    crate::pages::subpage::sub_page(palette, bar, body)
}

/// 未使用占位：保持 `empty_state` 引用（未来更新失败态复用）。
#[allow(dead_code)]
pub fn _empty_marker(palette: &Palette) -> Div {
    let el: AnyElement = empty_state(
        palette,
        icon::I_ERROR_OUTLINE_ROUNDED,
        64.0,
        "",
        None,
        None,
    )
    .into_any_element();
    div().child(el)
}

/// 字重占位。
#[allow(dead_code)]
pub fn _weight_marker() -> gpui::FontWeight {
    W500
}

/// 色彩占位。
#[allow(dead_code)]
pub fn _color_marker(palette: &Palette) -> gpui::Hsla {
    alpha(palette.accent, 0.12)
}
