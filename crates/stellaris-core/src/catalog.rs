//! 游戏目录（上游 `GameCatalog` / `GameInfo.fromRules`）。
//!
//! 上游运行时从 `assets/games/rules.json` 读入游戏规则；这里在编译期内嵌同一份
//! 文件（`include_str!`）并用 serde_json 解析，保证离线与 CI 截图下目录一致。

use serde::Deserialize;

/// 一条游戏目录项（上游 `GameInfo` 的 UI 字段并集）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GameCatalogEntry {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub name_zh: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default = "default_true")]
    pub show_in_picker: bool,
    #[serde(default = "default_sort")]
    pub sort: i32,
}

fn default_color() -> String {
    "#6B7280".to_string()
}
fn default_icon() -> String {
    "sports_esports_outlined".to_string()
}
fn default_true() -> bool {
    true
}
fn default_sort() -> i32 {
    100
}

#[derive(Debug, Clone, Deserialize)]
struct RulesFile {
    #[serde(default)]
    games: Vec<GameCatalogEntry>,
}

impl GameCatalogEntry {
    /// 展示名：有中文名用中文，否则英文名（上游 `displayName`）。
    pub fn display_name(&self) -> String {
        let zh = self.name_zh.trim();
        if !zh.is_empty() {
            zh.to_string()
        } else {
            self.name.trim().to_string()
        }
    }

    /// 解析 `#RRGGBB` 为 0xRRGGBB（上游 `parseGameColor`，失败回退 0x6B7280）。
    pub fn color_rgb(&self) -> u32 {
        let raw = self.color.trim().trim_start_matches('#');
        let hex = if raw.len() == 6 {
            raw.to_string()
        } else if raw.len() == 8 {
            raw[2..].to_string()
        } else {
            return 0x6B7280;
        };
        u32::from_str_radix(&hex, 16).unwrap_or(0x6B7280)
    }

    /// 搜索匹配（上游 `_filtered`）：名称 / 中文名 / id / 描述 不区分大小写包含。
    pub fn matches_query(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        self.name.to_lowercase().contains(&q)
            || self.name_zh.to_lowercase().contains(&q)
            || self.id.to_lowercase().contains(&q)
            || self.description.to_lowercase().contains(&q)
    }
}

/// 内嵌的规则文件原文（与上游 `assets/games/rules.json` 同一份）。
pub const BUNDLED_RULES_JSON: &str = include_str!("../../../assets/games/rules.json");

/// 解析规则文件为目录项列表；解析失败返回空表（调用方回退到占位列表）。
pub fn parse_rules(json: &str) -> Vec<GameCatalogEntry> {
    serde_json::from_str::<RulesFile>(json)
        .map(|f| f.games)
        .unwrap_or_default()
}

/// 内嵌目录（按 `sort` 升序，保持规则文件原顺序作为次序）。
pub fn bundled_catalog() -> Vec<GameCatalogEntry> {
    let mut games = parse_rules(BUNDLED_RULES_JSON);
    games.sort_by_key(|g| g.sort);
    games
}

/// 建房选择器列表（上游 `GameCatalog.pickerItems`，尊重 `show_in_picker`）。
pub fn picker_items(catalog: &[GameCatalogEntry]) -> Vec<&GameCatalogEntry> {
    catalog.iter().filter(|g| g.show_in_picker).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalog_parses_26_games() {
        let games = bundled_catalog();
        assert_eq!(games.len(), 26);
        assert_eq!(games[0].id, "minecraft");
        assert_eq!(games[0].display_name(), "我的世界");
    }

    #[test]
    fn color_parse_and_query_filter() {
        let games = bundled_catalog();
        let stardew = games.iter().find(|g| g.id == "stardew_valley").unwrap();
        assert_eq!(stardew.color_rgb(), 0x5B8C5A);
        assert!(stardew.matches_query("星露谷"));
        assert!(stardew.matches_query("STARDEW"));
        assert!(!stardew.matches_query("zzz"));
    }
}
