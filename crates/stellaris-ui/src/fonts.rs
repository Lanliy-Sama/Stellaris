//! 字体装载与字重自校准。
//!
//! 旧版 CSS 把 MiSans-Demibold 注册为 400/500、MiSans-Regular 注册为 800，
//! 于是 CSS 字重 ≤500 落到 Demibold、≥600 落到 Regular（复刻 Flutter pubspec 怪癖）。
//! 各平台字体后端（DirectWrite / CoreText / cosmic-text）对 family 命名与权重
//! 匹配规则不同，所以这里不硬编码组合，而是启动时用已知步进宽度实测：
//! `o` 的步进 Regular=576/1000、Demibold=611/1000（unitsPerEm=1000），
//! 探针 `o`×20 @100px → Regular 1152px / Demibold 1222px。

use gpui::{App, Font, FontWeight, SharedString, Styled, TextRun, px};
use std::sync::OnceLock;

pub const FAMILY: &str = "MiSans";
pub const FAMILY_DEMIBOLD: &str = "MiSans Demibold";

pub const REGULAR_TTF: &[u8] = include_bytes!("../../../public/fonts/MiSans-Regular.ttf");
pub const DEMIBOLD_TTF: &[u8] = include_bytes!("../../../public/fonts/MiSans-Demibold.ttf");

const PROBE: &str = "oooooooooooooooooooo";
const PROBE_SIZE: f32 = 100.0;
const EXPECT_REGULAR: f32 = 1152.0;
const EXPECT_DEMIBOLD: f32 = 1222.0;
const TOLERANCE: f32 = 24.0;

/// 一个已解析的字体规格（family + 请求字重）。
#[derive(Clone, Debug)]
pub struct FontSpec {
    pub family: SharedString,
    pub weight: FontWeight,
}

impl FontSpec {
    fn new(family: &str, weight: f32) -> Self {
        FontSpec {
            family: SharedString::from(family.to_owned()),
            weight: FontWeight(weight),
        }
    }
}

/// 正文（CSS ≤500 → Demibold 字形）与强调（CSS ≥600 → Regular 字形）两档。
#[derive(Clone, Debug)]
pub struct Fonts {
    pub body: FontSpec,
    pub strong: FontSpec,
}

static FONTS: OnceLock<Fonts> = OnceLock::new();

fn defaults() -> Fonts {
    Fonts {
        body: FontSpec::new(FAMILY_DEMIBOLD, 400.0),
        strong: FontSpec::new(FAMILY, 400.0),
    }
}

fn measure(cx: &App, family: &str, weight: f32) -> f32 {
    let runs = [TextRun {
        len: PROBE.len(),
        font: Font {
            family: SharedString::from(family.to_owned()),
            weight: FontWeight(weight),
            ..Default::default()
        },
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }];
    f32::from(
        cx.text_system()
            .shape_line(PROBE.to_owned().into(), px(PROBE_SIZE), &runs, None)
            .width(),
    )
}

/// 装载字体并校准两档字形；返回给 CI 日志看的诊断信息。
pub fn init(cx: &App) -> Fonts {
    let report: Vec<String> = cx
        .text_system()
        .all_font_names()
        .into_iter()
        .filter(|name| name.contains("MiSans"))
        .collect();

    let mut fonts = defaults();
    let strong_width = measure(cx, FAMILY, 400.0);
    if (strong_width - EXPECT_REGULAR).abs() <= TOLERANCE {
        fonts.strong = FontSpec::new(FAMILY, 400.0);
    }
    // 依次尝试能解析到 Demibold 的组合，以实测步进为准。
    let candidates: [(&str, f32); 5] = [
        (FAMILY, 600.0),
        (FAMILY_DEMIBOLD, 400.0),
        (FAMILY, 700.0),
        (FAMILY, 500.0),
        (FAMILY, 900.0),
    ];
    let mut widths = Vec::new();
    for (family, weight) in candidates {
        let width = measure(cx, family, weight);
        widths.push(format!("{family}@{weight:.0}={width:.1}"));
        if (width - EXPECT_DEMIBOLD).abs() <= TOLERANCE {
            fonts.body = FontSpec::new(family, weight);
            break;
        }
    }
    eprintln!(
        "[fonts] families={report:?} regular={strong_width:.1} body={:?} strong={:?} probes={}",
        fonts.body,
        fonts.strong,
        widths.join(",")
    );
    let _ = FONTS.set(fonts.clone());
    fonts
}

pub fn get() -> &'static Fonts {
    FONTS.get_or_init(defaults)
}

/// 给任意可样式化元素套用 MiSans 的两档字形。
pub trait MiSans: Styled + Sized {
    /// CSS 字重 ≤500 的正文（实际字形 Demibold）。
    fn mi_body(self) -> Self {
        let spec = &get().body;
        self.font_family(spec.family.clone()).font_weight(spec.weight)
    }

    /// CSS 字重 ≥600 的强调（实际字形 Regular）。
    fn mi_strong(self) -> Self {
        let spec = &get().strong;
        self.font_family(spec.family.clone()).font_weight(spec.weight)
    }
}

impl<T: Styled> MiSans for T {}
