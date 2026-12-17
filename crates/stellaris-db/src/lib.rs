//! rusqlite 持久层，替代 Tauri 版的 tauri-plugin-sql。
//! 原版（src/lib/db/Db.svelte）把每条记录存成 `(id, data JSON)`，10 张表结构统一。
//! 落盘路径 `<data_root>/astral.db`；data_root 为安装目录 /data。

use rusqlite::{params, Connection, OptionalExtension, Result};
use std::path::Path;

/// 10 张业务表，与 Tauri 版 Db.svelte 完全一致。
pub const TABLES: [&str; 10] = [
    "rooms",
    "servers",
    "all_settings",
    "net_config",
    "theme_settings",
    "mw_rules",
    "mw_groups",
    "mw_events",
    "app_assets",
    "bgm_playlist",
];

/// 一条记录：id 为原版自增主键；data 为任意 JSON 值。
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: i64,
    pub data: serde_json::Value,
}

/// 数据库句柄。所有方法返回 rusqlite::Result；调用方负责错误处理。
pub struct Db {
    conn: Connection,
}

impl Db {
    /// 打开（或创建）数据库并建表。传入内存库 ":memory:" 可用于测试。
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.create_tables()?;
        Ok(db)
    }

    fn create_tables(&self) -> Result<()> {
        for table in TABLES {
            self.conn.execute(
                &format!(
                    "CREATE TABLE IF NOT EXISTS {table} \
                     (id INTEGER PRIMARY KEY, data TEXT NOT NULL)"
                ),
                [],
            )?;
        }
        Ok(())
    }

    /// SELECT id, data FROM <table>，按 id 升序，与原版 listAll 一致。
    pub fn list_all(&self, table: &str) -> Result<Vec<Row>> {
        Self::check_table(table)?;
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT id, data FROM {table} ORDER BY id"))?;
        let rows = stmt.query_map([], |row| {
            let data_str: String = row.get(1)?;
            Ok(Row {
                id: row.get(0)?,
                data: serde_json::from_str(&data_str).unwrap_or(serde_json::Value::Null),
            })
        })?;
        rows.collect()
    }

    /// SELECT id, data FROM <table> WHERE id = ?。
    pub fn get_by_id(&self, table: &str, id: i64) -> Result<Option<Row>> {
        Self::check_table(table)?;
        self.conn
            .query_row(
                &format!("SELECT id, data FROM {table} WHERE id = ?1"),
                params![id],
                |row| {
                    let data_str: String = row.get(1)?;
                    Ok(Row {
                        id: row.get(0)?,
                        data: serde_json::from_str(&data_str).unwrap_or(serde_json::Value::Null),
                    })
                },
            )
            .optional()
    }

    /// INSERT INTO <table> (data) VALUES ($1)，返回新 id。
    pub fn put_row(&self, table: &str, data: &serde_json::Value) -> Result<i64> {
        Self::check_table(table)?;
        let json = data.to_string();
        self.conn.execute(
            &format!("INSERT INTO {table} (data) VALUES (?1)"),
            params![json],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// INSERT OR REPLACE INTO <table> (id, data) VALUES ($1, $2)。
    pub fn put_with_id(&self, table: &str, id: i64, data: &serde_json::Value) -> Result<()> {
        Self::check_table(table)?;
        let json = data.to_string();
        self.conn.execute(
            &format!("INSERT OR REPLACE INTO {table} (id, data) VALUES (?1, ?2)"),
            params![id, json],
        )?;
        Ok(())
    }

    /// INSERT INTO <table> (data) VALUES ($1) 逐条插入，返回新 id 列表。
    pub fn put_many(&self, table: &str, values: &[serde_json::Value]) -> Result<Vec<i64>> {
        let mut ids = Vec::with_capacity(values.len());
        for value in values {
            ids.push(self.put_row(table, value)?);
        }
        Ok(ids)
    }

    /// DELETE FROM <table> WHERE id = ?；id 为 None 时清空整表。
    pub fn delete_row(&self, table: &str, id: Option<i64>) -> Result<usize> {
        Self::check_table(table)?;
        match id {
            Some(id) => self.conn.execute(
                &format!("DELETE FROM {table} WHERE id = ?1"),
                params![id],
            ),
            None => self.conn.execute(&format!("DELETE FROM {table}"), []),
        }
    }

    /// SELECT COUNT(*) FROM <table>。
    pub fn count_rows(&self, table: &str) -> Result<i64> {
        Self::check_table(table)?;
        self.conn.query_row(
            &format!("SELECT COUNT(*) FROM {table}"),
            [],
            |row| row.get(0),
        )
    }

    /// 仅允许白名单表名，避免字符串拼接导致 SQL 注入。
    fn check_table(table: &str) -> Result<()> {
        if TABLES.contains(&table) {
            Ok(())
        } else {
            Err(rusqlite::Error::InvalidQuery)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn creates_all_ten_tables() {
        let db = Db::open(":memory:").unwrap();
        for table in TABLES {
            assert_eq!(db.count_rows(table).unwrap(), 0, "table {table} missing");
        }
    }

    #[test]
    fn crud_roundtrip() {
        let db = Db::open(":memory:").unwrap();
        let id = db.put_row("rooms", &json!({"name": "room-1"})).unwrap();
        assert_eq!(id, 1);
        assert_eq!(
            db.get_by_id("rooms", id).unwrap().unwrap().data,
            json!({"name": "room-1"})
        );
        assert_eq!(db.list_all("rooms").unwrap().len(), 1);
        db.put_with_id("rooms", id, &json!({"name": "room-2"}))
            .unwrap();
        assert_eq!(
            db.get_by_id("rooms", id).unwrap().unwrap().data,
            json!({"name": "room-2"})
        );
        assert_eq!(db.delete_row("rooms", Some(id)).unwrap(), 1);
        assert_eq!(db.count_rows("rooms").unwrap(), 0);
    }

    #[test]
    fn put_many_and_clear() {
        let db = Db::open(":memory:").unwrap();
        let values = vec![json!({"n": 1}), json!({"n": 2}), json!({"n": 3})];
        let ids = db.put_many("servers", &values).unwrap();
        assert_eq!(ids, vec![1, 2, 3]);
        assert_eq!(db.count_rows("servers").unwrap(), 3);
        assert_eq!(db.delete_row("servers", None).unwrap(), 3);
        assert_eq!(db.count_rows("servers").unwrap(), 0);
    }

    #[test]
    fn rejects_unknown_table() {
        let db = Db::open(":memory:").unwrap();
        assert!(db.list_all("not_a_table").is_err());
    }
}
