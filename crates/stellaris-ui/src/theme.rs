//! 运行时主题状态（进程内单例）。

use crate::palette::{Scheme, THEME_IDS, ThemeId};
use std::sync::atomic::{AtomicU8, Ordering};

static THEME_INDEX: AtomicU8 = AtomicU8::new(0);

pub fn set(id: ThemeId) {
    THEME_INDEX.store(id as u8, Ordering::Relaxed);
}

pub fn id() -> ThemeId {
    ThemeId::from_index(THEME_INDEX.load(Ordering::Relaxed) as usize)
}

pub fn palette() -> &'static crate::palette::Palette {
    id().palette()
}

/// 当前主题派生出的 Material 3 `ColorScheme`。
pub fn scheme() -> Scheme {
    palette().scheme()
}

/// 是否深色主题（按页底亮度判断，与 Flutter `_createThemeData` 一致）。
pub fn is_dark() -> bool {
    scheme().is_dark
}

/// 从环境变量读取主题（截图 / 调试用）：`STELLARIS_THEME` 为索引或标签。
pub fn init_from_env() {
    let Ok(raw) = std::env::var("STELLARIS_THEME") else {
        return;
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return;
    }
    if let Ok(index) = raw.parse::<usize>() {
        set(ThemeId::from_index(index));
        return;
    }
    if let Some(id) = THEME_IDS.iter().copied().find(|id| id.label() == raw) {
        set(id);
    }
}
