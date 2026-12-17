//! 扁平 i18n：与旧前端 `src/lib/i18n` 行为一致。
//! - 翻译表来自 `public/translations/{zh,en}.json`，364 个扁平叶子键，无嵌套。
//! - `t(key, params)` 用 `{k}` 占位符做全局替换（18 条值含占位符）。
//! - 回退顺序：当前语言 → zh → key 本身。
//! - 默认语言 zh；`set_locale` 只接受 "zh" / "en"，其它值按 zh 处理。

use serde_json::Value;
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

static ZH: OnceLock<HashMap<String, String>> = OnceLock::new();
static EN: OnceLock<HashMap<String, String>> = OnceLock::new();
static LOCALE: RwLock<&'static str> = RwLock::new("zh");

fn load(json: &str) -> HashMap<String, String> {
    let value: Value = serde_json::from_str(json).expect("translation JSON must be valid");
    value
        .as_object()
        .expect("translation root must be a JSON object")
        .iter()
        .filter_map(|(key, val)| val.as_str().map(|s| (key.clone(), s.to_string())))
        .collect()
}

fn maps() -> (&'static HashMap<String, String>, &'static HashMap<String, String>) {
    (
        ZH.get_or_init(|| load(include_str!("../../../public/translations/zh.json"))),
        EN.get_or_init(|| load(include_str!("../../../public/translations/en.json"))),
    )
}

/// 设置当前语言。仅 "en" 生效，其余一律回退到 "zh"。
pub fn set_locale(locale: &str) {
    let mut guard = LOCALE.write().expect("locale lock poisoned");
    *guard = if locale == "en" { "en" } else { "zh" };
}

/// 返回当前语言标识（"zh" 或 "en"）。
pub fn get_locale() -> &'static str {
    *LOCALE.read().expect("locale lock poisoned")
}

/// 查表并按当前语言 → zh → key 回退。
fn lookup(key: &str) -> String {
    let (zh, en) = maps();
    let primary = if get_locale() == "en" { en } else { zh };
    if let Some(value) = primary.get(key) {
        return value.clone();
    }
    if get_locale() != "zh" {
        if let Some(value) = zh.get(key) {
            return value.clone();
        }
    }
    key.to_string()
}

fn interpolate(mut raw: String, params: &[(&str, &str)]) -> String {
    for (key, value) in params {
        raw = raw.replace(&format!("{{{key}}}"), value);
    }
    raw
}

/// 取文案并替换占位符。例：`t("leave_room", &[("name", "Alice")])`。
pub fn t(key: &str, params: &[(&str, &str)]) -> String {
    interpolate(lookup(key), params)
}

/// 无占位符的便捷封装。
pub fn tr(key: &str) -> String {
    t(key, &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reset(locale: &str) {
        set_locale(locale);
    }

    #[test]
    fn both_locales_have_parallel_keys() {
        let (zh, en) = maps();
        assert!(zh.len() > 300, "zh key count unexpectedly small: {}", zh.len());
        assert_eq!(zh.len(), en.len(), "zh/en key sets diverged");
        for key in zh.keys() {
            assert!(en.contains_key(key), "en missing key {key}");
        }
    }

    #[test]
    fn default_locale_is_zh() {
        reset("zh");
        assert_eq!(get_locale(), "zh");
        assert_eq!(tr("firewall"), "防火墙");
    }

    #[test]
    fn english_locale_translates() {
        reset("en");
        assert_eq!(tr("firewall"), "Firewall");
        assert_eq!(tr("nav_home"), "Home");
    }

    #[test]
    fn unknown_locale_falls_back_to_zh() {
        reset("fr");
        assert_eq!(get_locale(), "zh");
        assert_eq!(tr("firewall"), "防火墙");
    }

    #[test]
    fn placeholders_are_replaced() {
        reset("zh");
        assert_eq!(t("leave_room", &[("name", "Alice")]), "退出 Alice");
        reset("en");
        assert_eq!(t("leave_room", &[("name", "Alice")]), "Leave Alice");
        assert_eq!(
            t("listen_invite_title", &[("name", "Bob")]),
            "Bob invited you to listen together"
        );
    }

    #[test]
    fn missing_key_returns_key() {
        reset("en");
        assert_eq!(tr("definitely_not_a_key"), "definitely_not_a_key");
    }
}
