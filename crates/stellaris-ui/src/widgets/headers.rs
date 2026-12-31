//! 页头与分区标题（上游 `PageHeader` / `SectionHeader`）。
//!
//! 尺寸与颜色逐项对照上游源码：
//! - `PageHeader` 默认 padding 为 (24, 12, 24, 8)，subtitle 用 `bodySmall`
//!   + `textSecondary`；
//! - `SectionHeader` 三种 tone：muted / strong / accent，strong 的计数徽章
//!   为 `accentMuted` 底、胶囊圆角、`labelSmall` + w700 + accent 色。

use crate::icons::icon;
use crate::theme::{self, alpha, dims, Palette};
use crate::util::{text, W600, W700, W800};
use gpui::{
    div, px, AnyElement, Div, Hsla, IntoElement, ParentElement, SharedString, Styled,
};

/// 分区标题语气（上游 `SectionHeaderTone`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionHeaderTone {
    /// 设置页卡片上方的说明性小标题。
    Muted,
    /// 收藏页「置顶 / 全部收藏」等分组标题。
    Strong,
    /// 联机页成员分区标题。
    Accent,
}

/// 图标字形 `Div`：用 Material Icons 字体渲染单字符码点。
pub fn icon_glyph(codepoint: u32, size: f32, color: Hsla) -> Div {
    div()
        .font_family(crate::util::icon_font_family())
        .text_size(px(size))
        .text_color(color)
        .child(SharedString::from(
            crate::icons::icon_char(codepoint).to_string(),
        ))
}

/// 页头（上游 `PageHeader`）：可选副标题 + 可选右侧操作。
pub struct PageHeader {
    pub subtitle: Option<String>,
    pub padding: (f32, f32, f32, f32),
    pub actions: Vec<AnyElement>,
}

impl PageHeader {
    pub fn new(subtitle: Option<String>, padding: (f32, f32, f32, f32)) -> Self {
        Self {
            subtitle,
            padding,
            actions: Vec::new(),
        }
    }

    pub fn action(mut self, el: impl IntoElement) -> Self {
        self.actions.push(el.into_any_element());
        self
    }

    pub fn render(self, palette: &Palette) -> Div {
        let (left, top, right, bottom) = self.padding;
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .pt(px(top))
            .pl(px(left))
            .pr(px(right))
            .pb(px(bottom));
        match &self.subtitle {
            Some(sub) if !sub.is_empty() => {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(12.0))
                        .text_color(palette.text_secondary)
                        .child(SharedString::from(sub.clone())),
                );
            }
            _ => {
                row = row.child(div().flex_1());
            }
        }
        for action in self.actions {
            row = row.child(action);
        }
        row
    }
}

/// 分区标题（上游 `SectionHeader`）。
pub struct SectionHeader {
    pub title: String,
    pub count: Option<usize>,
    pub subtitle: Option<String>,
    pub tone: SectionHeaderTone,
    pub trailing: Option<AnyElement>,
    /// 显式覆盖 padding (l, t, r, b)。
    pub padding: Option<(f32, f32, f32, f32)>,
}

impl SectionHeader {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            count: None,
            subtitle: None,
            tone: SectionHeaderTone::Strong,
            trailing: None,
            padding: None,
        }
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn tone(mut self, tone: SectionHeaderTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing = Some(el.into_any_element());
        self
    }

    pub fn padding(mut self, l: f32, t: f32, r: f32, b: f32) -> Self {
        self.padding = Some((l, t, r, b));
        self
    }

    /// 上游默认 padding（按 tone 取值）。
    pub fn effective_padding(&self) -> (f32, f32, f32, f32) {
        self.padding.unwrap_or(match self.tone {
            SectionHeaderTone::Muted => (
                dims::SPACE4,
                0.0,
                dims::SPACE4,
                dims::SPACE8,
            ),
            SectionHeaderTone::Strong => (
                dims::SPACE2,
                dims::SPACE4,
                dims::SPACE2,
                0.0,
            ),
            SectionHeaderTone::Accent => (dims::SPACE4, 0.0, 0.0, 0.0),
        })
    }

    pub fn render(self, palette: &Palette) -> Div {
        let (l, t, r, b) = self.effective_padding();
        let is_muted = self.tone == SectionHeaderTone::Muted;
        let is_accent = self.tone == SectionHeaderTone::Accent;
        let title_color = if is_muted {
            palette.text_secondary
        } else if is_accent {
            palette.accent
        } else {
            palette.text_primary
        };
        let weight = if is_muted {
            W600
        } else if is_accent {
            W700
        } else {
            W800
        };

        let mut title_row = div().flex().flex_row().items_center();
        title_row = title_row.child(
            div()
                .flex_shrink_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_family(crate::util::ui_font_family())
                .text_size(px(14.0))
                .font_weight(weight)
                .text_color(title_color)
                .child(SharedString::from(self.title.clone())),
        );
        if let Some(count) = self.count {
            title_row = title_row.child(div().w(px(dims::SPACE8)));
            if self.tone == SectionHeaderTone::Strong {
                title_row = title_row.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .px(px(dims::SPACE8))
                        .py(px(dims::SPACE2))
                        .rounded(px(dims::RADIUS_PILL))
                        .bg(palette.accent_muted)
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(11.0))
                        .font_weight(W700)
                        .text_color(palette.accent)
                        .child(SharedString::from(count.to_string())),
                );
            } else {
                title_row = title_row.child(
                    div()
                        .font_family(crate::util::ui_font_family())
                        .text_size(px(11.0))
                        .text_color(palette.text_tertiary)
                        .child(SharedString::from(count.to_string())),
                );
            }
        }

        let mut col = div()
            .flex()
            .flex_col()
            .items_start()
            .child(title_row);
        if let Some(sub) = &self.subtitle {
            col = col.child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(12.0))
                    .text_color(palette.text_secondary)
                    .child(SharedString::from(sub.clone())),
            );
        }

        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .pt(px(t))
            .pl(px(l))
            .pr(px(r))
            .pb(px(b))
            .child(div().flex_1().min_w(px(0.0)).child(col));
        if let Some(trailing) = self.trailing {
            row = row.child(div().w(px(dims::SPACE8))).child(trailing);
        }
        row
    }
}

/// 未使用图标常量占位，避免 `icon` 在仅部分模块引用的构建下被报警告。
#[allow(dead_code)]
pub fn _icon_marker() -> u32 {
    icon::I_CHEVRON_RIGHT_ROUNDED
}

/// `text_color(with alpha)` 转发。
pub fn tint(color: Hsla, a: f32) -> Hsla {
    alpha(color, a)
}

/// 文本主题辅助（供调用方少写 import）。
#[allow(dead_code)]
pub fn _text_marker() -> crate::util::TextStyleSpec {
    text::BODY_SMALL
}

/// 主题常量占位。
#[allow(dead_code)]
pub fn _theme_marker() -> u32 {
    theme::DIALOG_BARRIER
}
