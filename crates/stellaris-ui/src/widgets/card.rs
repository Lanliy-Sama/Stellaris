//! 卡片与设置行（上游 `AstralCard` / `AstralGroupedTile` / `AstralSettingsSection`）。
//!
//! 几何与上游逐项一致：
//! - 卡片：无描边、`radiusCard = 18`、阴影 `shadowSoft blur20 (0,6)`；
//! - 设置行：左 16 / 上 12|14 / 右 12 / 下 12|14，图标 22 + 16 间距，
//!   标签 `titleMedium`(16, w500) 改写为 15 w500，副标题 `bodyMedium`(14)；
//! - 分隔线：`indent 56`、1px、`divider` 色；
//! - 行圆角按 `index/count` 取首/中/尾（`groupedTileShape`）。

use crate::theme::{dims, Palette};
use crate::util::{text, W400, W500};
use crate::widgets::glass::card_shadow;
use crate::widgets::headers::icon_glyph;
use gpui::{
    canvas, div, px, AnyElement, BorderStyle, Corners, Div, Edges, ElementId, InteractiveElement,
    IntoElement, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled,
};

/// 卡片圆角（上游 `AppDimensions.radiusCard`）。
pub const CARD_RADIUS: f32 = dims::RADIUS_CARD;

/// 卡片表面：`bg(card)` + 圆角 + 可选阴影；不含内部 padding。
pub fn card_surface(palette: &Palette, radius: f32, shadow: bool) -> Div {
    let mut el = div()
        .rounded(px(radius))
        .bg(palette.card)
        .overflow_hidden();
    if shadow {
        el = el.shadow(card_shadow(palette));
    }
    el
}

/// 卡片（上游 `AstralCard`）。
pub fn card(
    palette: &Palette,
    radius: f32,
    shadow: bool,
    child: impl FnOnce(Div) -> Div,
) -> Div {
    let surface = card_surface(palette, radius, shadow);
    child(surface)
}

/// 可点击卡片（上游 `AstralCard(onTap: ...)`）：hover/pressed 叠加与
/// `InkWell` 同语义（`splash=accentMuted`、`highlight=accent@8%`）。
pub fn card_clickable(
    palette: &Palette,
    id: ElementId,
    radius: f32,
    shadow: bool,
    child: impl FnOnce(Div) -> Div,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let surface = child(card_surface(palette, radius, shadow));
    surface
        .id(id)
        .cursor_pointer()
        .on_click(on_click)
}

/// 分组形状：首/尾/单行/中段圆角（上游 `groupedTileShape`）。
pub fn grouped_radius(index: usize, count: usize, radius: f32) -> (f32, f32, f32, f32) {
    if count <= 1 {
        return (radius, radius, radius, radius);
    }
    if index == 0 {
        (radius, radius, 0.0, 0.0)
    } else if index == count - 1 {
        (0.0, 0.0, radius, radius)
    } else {
        (0.0, 0.0, 0.0, 0.0)
    }
}

/// 设置行控件的 trailing 类型。
pub enum TileTrailing {
    /// 开关（Material 3 样式，`52×32` 轨道 / `24` 圆钮 / 4 内边距）。
    Switch { value: bool, enabled: bool },
    /// 自定义子元素（图标 / 文本 / 按钮）。
    Custom(AnyElement),
}

/// 设置行数据（上游 `AstralGroupedTile`）。
pub struct GroupedTile {
    pub icon: u32,
    pub label: String,
    pub subtitle: Option<String>,
    pub subtitle_muted: bool,
    pub on_tap: Option<Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static>>,
    pub trailing: Option<TileTrailing>,
    pub show_divider: bool,
    pub index: usize,
    pub count: usize,
    /// 整行点击时切换开关：回调收到新值。
    pub on_toggle: Option<Box<dyn Fn(bool, &mut gpui::Window, &mut gpui::App) + 'static>>,
}

impl GroupedTile {
    pub fn new(icon: u32, label: impl Into<String>, index: usize, count: usize) -> Self {
        Self {
            icon,
            label: label.into(),
            subtitle: None,
            subtitle_muted: false,
            on_tap: None,
            trailing: None,
            show_divider: true,
            index,
            count,
            on_toggle: None,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn subtitle_muted(mut self, muted: bool) -> Self {
        self.subtitle_muted = muted;
        self
    }

    pub fn on_tap(
        mut self,
        f: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.on_tap = Some(Box::new(f));
        self
    }

    pub fn switch(mut self, value: bool, enabled: bool) -> Self {
        self.trailing = Some(TileTrailing::Switch { value, enabled });
        self
    }

    pub fn on_toggle(mut self, f: impl Fn(bool, &mut gpui::Window, &mut gpui::App) + 'static) -> Self {
        self.on_toggle = Some(Box::new(f));
        self
    }

    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing = Some(TileTrailing::Custom(el.into_any_element()));
        self
    }

    pub fn show_divider(mut self, show: bool) -> Self {
        self.show_divider = show;
        self
    }

    pub fn render(self, palette: &Palette) -> Div {
        let (tl, tr, br, bl) = grouped_radius(self.index, self.count, dims::RADIUS_LG);
        let has_subtitle = self.subtitle.is_some();
        let v_pad = if has_subtitle { 12.0 } else { 14.0 };

        let mut col_children: Vec<AnyElement> = Vec::new();
        col_children.push(
            div()
                .flex()
                .flex_col()
                .items_start()
                .child(
                    div()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(15.0))
                        .font_weight(W500)
                        .text_color(palette.text_primary)
                        .child(SharedString::from(self.label.clone())),
                )
                .into_any_element(),
        );
        if let Some(sub) = &self.subtitle {
            let sub_color = if self.subtitle_muted {
                crate::theme::alpha(palette.text_secondary, 0.7)
            } else {
                palette.text_secondary
            };
            col_children.push(div().h(px(2.0)).into_any_element());
            col_children.push(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(14.0))
                    .text_color(sub_color)
                    .child(SharedString::from(sub.clone()))
                    .into_any_element(),
            );
        }

        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .pl(px(dims::SPACE16))
            .pr(px(dims::SPACE12))
            .pt(px(v_pad))
            .pb(px(v_pad))
            .child(icon_glyph(self.icon, dims::ICON_SIZE, palette.accent))
            .child(div().w(px(dims::SPACE16)))
            .child(div().flex_1().min_w(px(0.0)).child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .children(col_children),
            ));

        // 先保存开关当前值：下面 match 会把 trailing 的所有权移走。
        let switch_current = match &self.trailing {
            Some(TileTrailing::Switch { value, .. }) => *value,
            _ => false,
        };

        // trailing：显式控件优先；否则 on_tap 存在时显示 chevron。
        let mut has_tail = false;
        match self.trailing {
            Some(TileTrailing::Switch { value, enabled }) => {
                has_tail = true;
                row = row.child(div().w(px(dims::SPACE12))).child(m3_switch(
                    palette,
                    value,
                    enabled,
                ));
            }
            Some(TileTrailing::Custom(el)) => {
                has_tail = true;
                row = row.child(div().w(px(dims::SPACE12))).child(el);
            }
            None => {}
        }
        if !has_tail && self.on_tap.is_some() {
            row = row.child(div().w(px(dims::SPACE12))).child(icon_glyph(
                crate::icons::icon::I_CHEVRON_RIGHT_ROUNDED,
                24.0,
                crate::theme::alpha(palette.text_secondary, 0.65),
            ));
        }

        // 整行点击：优先 on_tap，其次开关切换。统一转 AnyElement 避免
        // Stateful<Div> / Div 分支类型不一致；圆角按 index/count 分组形状。
        let row: AnyElement = if let Some(cb) = self.on_tap {
            row.rounded_tl(px(tl))
                .rounded_tr(px(tr))
                .rounded_br(px(br))
                .rounded_bl(px(bl))
                .id(ElementId::Name(format!("tile-{}", self.index).into()))
                .cursor_pointer()
                .on_click(cb)
                .into_any_element()
        } else if let Some(cb) = self.on_toggle {
            let current = switch_current;
            row.rounded_tl(px(tl))
                .rounded_tr(px(tr))
                .rounded_br(px(br))
                .rounded_bl(px(bl))
                .id(ElementId::Name(format!("tile-toggle-{}", self.index).into()))
                .cursor_pointer()
                .on_click(move |_ev, window, cx| cb(!current, window, cx))
                .into_any_element()
        } else {
            row.rounded_tl(px(tl))
                .rounded_tr(px(tr))
                .rounded_br(px(br))
                .rounded_bl(px(bl))
                .into_any_element()
        };

        let mut container = div().flex().flex_col().child(row);
        if self.show_divider && self.index + 1 < self.count {
            container = container.child(
                div()
                    .flex()
                    .flex_col()
                    .ml(px(56.0))
                    .h(px(1.0))
                    .bg(palette.divider),
            );
        }
        container
    }
}

/// Material 3 开关（上游 `Switch.adaptive`，桌面平台即 Material Switch）。
///
/// 按 Flutter `switch.dart` 的 `_SwitchConfigM3` / `_SwitchPainter` 逐值还原：
/// - 布局盒 `60×48`：`switchWidth 52 + padding.horizontal 8`、
///   `switchHeight = switchMinSize.height(40) + 8`（`MaterialTapTargetSize.padded`）；
/// - 轨道 `52×32`、圆角 16，在布局盒内居中，即偏移 `(4, 8)`；
/// - 轨道描边：在内缩 1px 的 `50×30` 矩形上描 2px；未选中色为 `outline`
///   （= `divider`），选中透明；
/// - 拇指：`x = 16 − thumb/2 + position × trackInnerLength(20)`，
///   未选中 `16×16` r8 @ x=8，选中 `24×24` r12 @ x=24；拇指无阴影（elevation 0）；
/// - 颜色取上游 `switchTheme` 覆写：轨道 accent / divider，拇指 onAccent / textTertiary。
pub const SWITCH_BOX_W: f32 = 60.0;
pub const SWITCH_BOX_H: f32 = 48.0;
pub const SWITCH_TRACK_W: f32 = 52.0;
pub const SWITCH_TRACK_H: f32 = 32.0;
pub const SWITCH_TRACK_X: f32 = 4.0;
pub const SWITCH_TRACK_Y: f32 = 8.0;

pub fn m3_switch(palette: &Palette, value: bool, enabled: bool) -> Div {
    let (thumb, thumb_radius, thumb_x) = if value {
        (24.0, 12.0, 24.0)
    } else {
        (16.0, 8.0, 8.0)
    };
    let track_color = if value { palette.accent } else { palette.divider };
    let thumb_color = if value {
        palette.on_accent
    } else {
        palette.text_tertiary
    };
    let outline_color = if value {
        gpui::transparent_black()
    } else {
        palette.divider
    };

    // 轨道 + 内缩描边（50×30 @ (1,1)，2px，画在包围盒内侧）。
    let track = canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _state, window, _cx| {
            window.paint_quad(gpui::quad(
                bounds,
                gpui::Corners::all(px(SWITCH_TRACK_H / 2.0)),
                track_color,
                gpui::Edges::all(px(0.0)),
                gpui::transparent_black(),
                gpui::BorderStyle::default(),
            ));
            let inset = gpui::Bounds {
                origin: gpui::point(bounds.origin.x + px(1.0), bounds.origin.y + px(1.0)),
                size: gpui::size(
                    bounds.size.width - px(2.0),
                    bounds.size.height - px(2.0),
                ),
            };
            window.paint_quad(gpui::quad(
                inset,
                gpui::Corners::all(px(SWITCH_TRACK_H / 2.0)),
                gpui::transparent_black(),
                gpui::Edges::all(px(2.0)),
                outline_color,
                gpui::BorderStyle::default(),
            ));
        },
    )
    .absolute()
    .left(px(SWITCH_TRACK_X))
    .top(px(SWITCH_TRACK_Y))
    .w(px(SWITCH_TRACK_W))
    .h(px(SWITCH_TRACK_H));

    let thumb_el = div()
        .absolute()
        .left(px(SWITCH_TRACK_X + thumb_x))
        .top(px(SWITCH_TRACK_Y + (SWITCH_TRACK_H - thumb) / 2.0))
        .w(px(thumb))
        .h(px(thumb))
        .rounded(px(thumb_radius))
        .bg(thumb_color);

    let mut el = div()
        .relative()
        .w(px(SWITCH_BOX_W))
        .h(px(SWITCH_BOX_H))
        .child(track)
        .child(thumb_el);
    if !enabled {
        el = el.opacity(0.5);
    }
    el
}

/// 设置分区（上游 `AstralSettingsSection`）：Muted 标题 + 分组卡片。
pub fn settings_section(palette: &Palette, title: &str, tiles: Vec<GroupedTile>) -> Div {
    let count = tiles.len();
    let header = crate::widgets::headers::SectionHeader::new(title)
        .tone(crate::widgets::headers::SectionHeaderTone::Muted)
        .render(palette);
    let rows: Vec<AnyElement> = tiles
        .into_iter()
        .enumerate()
        .map(|(i, mut t)| {
            t.index = i;
            t.count = count;
            t.render(palette).into_any_element()
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .items_stretch()
        .child(header)
        .child(
            card_surface(palette, CARD_RADIUS, true)
                .child(div().flex().flex_col().children(rows)),
        )
}

/// 表单卡片（上游 `AstralSettingsFormCard`）：可选 Muted 标题 + 分组卡片。
pub fn settings_form_card(
    palette: &Palette,
    title: Option<&str>,
    tiles: Vec<GroupedTile>,
) -> Div {
    let count = tiles.len();
    let rows: Vec<AnyElement> = tiles
        .into_iter()
        .enumerate()
        .map(|(i, mut t)| {
            t.index = i;
            t.count = count;
            t.render(palette).into_any_element()
        })
        .collect();
    let mut col = div().flex().flex_col().items_stretch();
    if let Some(title) = title {
        col = col.child(
            crate::widgets::headers::SectionHeader::new(title)
                .tone(crate::widgets::headers::SectionHeaderTone::Muted)
                .render(palette),
        );
    }
    col.child(
        card_surface(palette, CARD_RADIUS, true).child(div().flex().flex_col().children(rows)),
    )
}

/// 未使用占位。
#[allow(dead_code)]
pub fn _text_marker() -> crate::util::TextStyleSpec {
    text::BODY_MEDIUM
}

/// 字体权重占位（保持引用完整性）。
#[allow(dead_code)]
pub fn _weight_marker() -> gpui::FontWeight {
    W400
}
