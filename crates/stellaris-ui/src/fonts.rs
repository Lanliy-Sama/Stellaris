//! 字体：与 Flutter 原版同一套解析规则。
//!
//! 原版 `AppFonts.family = 'Noto Sans'`，回退链为
//! `Noto Sans SC → Microsoft YaHei → Microsoft YaHei UI → 微软雅黑`。
//! GPUI 的样式层只能指定一个主字体，而中西文混排的逐字形回退顺序取决于系统枚举，
//! 因此这里按同一优先级解析出一个「同时覆盖拉丁与中日韩」的字体族，
//! 保证每个字形都来自确定的字体。

use gpui::{App, SharedString};
use std::sync::OnceLock;

/// 候选顺序即 Flutter 的回退顺序（都能覆盖中英文）。
pub const CANDIDATES: [&str; 5] = [
    "Noto Sans SC",
    "Microsoft YaHei",
    "Microsoft YaHei UI",
    "微软雅黑",
    "Noto Sans CJK SC",
];

static FAMILY: OnceLock<SharedString> = OnceLock::new();

/// 解析主字体族（进程内一次）。未命中任何候选时用系统 UI 字体。
pub fn resolve(cx: &App) -> &'static str {
    FAMILY.get_or_init(|| {
        let names = cx.text_system().all_font_names();
        let pick = CANDIDATES
            .iter()
            .find(|candidate| names.iter().any(|name| name.eq_ignore_ascii_case(candidate)))
            .map(|candidate| candidate.to_string())
            .unwrap_or_else(|| ".SystemUIFont".to_owned());
        eprintln!("[fonts] family={pick} installed={}", names.len());
        pick.into()
    })
}

/// 已解析的主字体族；解析前为系统 UI 字体。
pub fn family() -> SharedString {
    FAMILY.get().cloned().unwrap_or_else(|| ".SystemUIFont".into())
}
