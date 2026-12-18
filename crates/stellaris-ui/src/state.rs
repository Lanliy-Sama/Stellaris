//! 全局应用状态 + SQLite 持久化。
//!
//! 对应旧版 ServiceManager 的各 State 类。JSON 键名与旧库保持一致
//! （`net_config` 用 snake_case，`all_settings` / `theme_settings` 用 camelCase），
//! 因此可以直接打开旧版数据库。落盘路径为安装目录 `/data/astral.db`
//! （可用 `STELLARIS_DATA_DIR` 覆盖；打不开时退化为仅内存，不阻断启动）。

use serde_json::{Value, json};
use stellaris_core::theme::DEFAULT_SEED_PERSISTED;
use stellaris_db::Db;
use std::path::{Path, PathBuf};

/// 连接状态（对应 CoState）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConnState {
    Idle,
    Connecting,
    Connected,
}

/// 一言卡片状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hitokoto {
    Loading,
    Loaded { text: String, from: String },
    Failed(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

/// 网络配置：首页用到的字段单独暴露，其余字段原样保留在 `raw` 里以便回写。
#[derive(Clone, Debug)]
pub struct NetConfig {
    pub ipv4: String,
    pub dhcp: bool,
    pub disable_p2p: bool,
    pub udp_broadcast_relay: bool,
    raw: Value,
}

impl NetConfig {
    /// 与旧版 `_applyNetConfig` 的默认值语义一致（`dhcp: row.dhcp !== false` 等）。
    fn from_row(row: Option<&Value>) -> Self {
        let empty = json!({});
        let row = row.unwrap_or(&empty);
        NetConfig {
            ipv4: str_field(row, "ipv4").to_owned(),
            dhcp: row.get("dhcp").and_then(Value::as_bool).unwrap_or(true),
            disable_p2p: row.get("disable_p2p").and_then(Value::as_bool).unwrap_or(false),
            udp_broadcast_relay: row
                .get("enable_udp_broadcast_relay")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            raw: row.clone(),
        }
    }

    /// 回写到旧库的完整行（保留未涉及字段，补齐旧版固定列）。
    fn to_row(&self, hostname: &str) -> Value {
        let mut row = self.raw.clone();
        if !row.is_object() {
            row = json!({});
        }
        let obj = row.as_object_mut().expect("checked above");
        obj.insert("id".into(), json!(1));
        obj.insert("hostname".into(), json!(hostname));
        obj.insert("ipv4".into(), json!(self.ipv4));
        obj.insert("dhcp".into(), json!(self.dhcp));
        obj.insert("disable_p2p".into(), json!(self.disable_p2p));
        obj.insert("enable_udp_broadcast_relay".into(), json!(self.udp_broadcast_relay));
        row
    }
}

fn str_field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn opt_string(value: &Value, key: &str) -> Option<String> {
    match value.get(key) {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

/// 本机主机名：Windows 用 COMPUTERNAME，类 Unix 用 HOSTNAME，取不到回退应用名。
pub fn local_hostname() -> String {
    for key in ["COMPUTERNAME", "HOSTNAME"] {
        if let Ok(value) = std::env::var(key) {
            if !value.trim().is_empty() {
                return value;
            }
        }
    }
    "Stellaris".to_owned()
}

/// 数据目录：安装目录 `/data`（`STELLARIS_DATA_DIR` 可覆盖）。
pub fn data_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("STELLARIS_DATA_DIR") {
        if !dir.trim().is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.join("data");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// 内核版本串（`number|platform`，见 home.rs 的 `parse_platform_version`）。
/// 真实值由 astral-core 的 `easytier_version()` 提供；网络核心接入前用项目锁定的
/// EasyTier 2.6.4（docs/EASYTIER-VERSION.md）按当前平台拼出。
fn default_kernel_version() -> String {
    let platform = if crate::platform::is_windows() {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    format!("2.6.4|{platform}")
}

/// 数据库文件路径（`<data_dir>/astral.db`）。
pub fn database_path(dir: &Path) -> PathBuf {
    dir.join("astral.db")
}

/// 首次建库种子：默认房间（随机 6 位房间号/密码）与默认服务器（上海电信，默认关闭）。
/// 与旧版 `_initRooms()` / `_initServers()` 的字段完全一致，便于直接打开旧库。
fn seed_rooms_and_servers(db: &Db) {
    let six_digits = || {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0) as u64;
        100000 + (nanos % 900000)
    };
    if db.list_all("rooms").map(|rows| rows.is_empty()).unwrap_or(false) {
        let room = json!({
            "name": "默认房间",
            "encrypted": true,
            "roomName": six_digits().to_string(),
            "password": six_digits().to_string(),
            "messageKey": "",
            "tags": [],
            "servers": [],
            "customParam": "",
            "networkConfigJson": "",
            "sortOrder": 0,
        });
        let _ = db.put_row("rooms", &room);
    }
    if db.list_all("servers").map(|rows| rows.is_empty()).unwrap_or(false) {
        let server = json!({
            "name": "上海电信[可中转]",
            "url": "225284.xyz:11010",
            "enable": false,
            "tcp": true,
            "faketcp": false,
            "udp": false,
            "ws": false,
            "wss": false,
            "quic": false,
            "wg": false,
            "txt": false,
            "srv": false,
            "http": false,
            "https": false,
            "sortOrder": 0,
        });
        let _ = db.put_row("servers", &server);
    }
}

/// 应用状态（进程内单例实体）。
pub struct AppState {
    /// 当前导航页索引（UIState.selectedIndex）。
    pub selected_tab: usize,
    pub connection: ConnState,
    pub player_name: String,
    pub room: Option<String>,
    pub net: NetConfig,
    pub firewall_on: bool,
    pub theme_seed: u32,
    pub theme_mode: ThemeMode,
    pub app_version: String,
    pub kernel_version: String,
    pub latest_version: Option<String>,
    pub hitokoto: Hitokoto,
    /// 连接失败的错误文案（SnackBar 用）。
    pub connect_error: Option<String>,
    /// 连接成功后分配的虚拟 IP。
    pub virtual_ipv4: Option<String>,
    /// 当前网络实例 ID（断开时用）。
    pub instance_id: Option<String>,
    /// 已选房间的完整 JSON（连接时组装配置用）。
    pub selected_room_json: Option<Value>,
    db: Option<Db>,
}

impl AppState {
    /// 打开数据库并装载持久化状态；主题在此初始化（进程内一次）。
    pub fn load() -> Self {
        let db = match data_dir().and_then(|dir| Db::open(dir.join("astral.db")).ok()) {
            Some(db) => {
                eprintln!("[state] database opened");
                Some(db)
            }
            None => {
                eprintln!("[state] database unavailable, running in memory");
                None
            }
        };
        Self::with_db(db)
    }

    fn with_db(db: Option<Db>) -> Self {
        // 首次建库：写入默认房间与默认服务器（与旧版 _initRooms/_initServers 一致）。
        if let Some(db) = db.as_ref() {
            seed_rooms_and_servers(db);
        }
        let settings = db
            .as_ref()
            .and_then(|db| db.get_by_id("all_settings", 1).ok().flatten());
        let settings = settings.as_ref().map(|row| &row.data);
        let net_row = db.as_ref().and_then(|db| db.get_by_id("net_config", 1).ok().flatten());
        let net = NetConfig::from_row(net_row.as_ref().map(|row| &row.data));
        if net_row.is_none() {
            // 首次建库：写入默认行（与旧版 `_initNetworkConfig` 一致）。
            if let Some(db) = db.as_ref() {
                let _ = db.put_with_id("net_config", 1, &net.to_row(&local_hostname()));
            }
        }

        let mut state = AppState {
            selected_tab: 0,
            connection: ConnState::Idle,
            player_name: settings
                .and_then(|s| opt_string(s, "playerName"))
                .unwrap_or_else(local_hostname),
            room: None,
            net,
            firewall_on: false,
            theme_seed: DEFAULT_SEED_PERSISTED,
            theme_mode: ThemeMode::System,
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            kernel_version: default_kernel_version(),
            latest_version: settings.and_then(|s| opt_string(s, "latestVersion")),
            hitokoto: Hitokoto::Loading,
            connect_error: None,
            virtual_ipv4: None,
            instance_id: None,
            selected_room_json: db
                .as_ref()
                .and_then(|db| db.list_all("rooms").ok())
                .and_then(|rows| rows.into_iter().next())
                .map(|row| row.data),
            db,
        };
        state.load_theme();
        state
    }

    /// 读取 `theme_settings` id=1；首次建库写入 0xFFFF5722 / system（见 CONVENTIONS §3）。
    fn load_theme(&mut self) {
        let row = self
            .db
            .as_ref()
            .and_then(|db| db.get_by_id("theme_settings", 1).ok().flatten());
        match row.as_ref().map(|row| &row.data) {
            Some(data) => {
                self.theme_seed = data
                    .get("colorValue")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(DEFAULT_SEED_PERSISTED);
                self.theme_mode = match data.get("themeModeValue").and_then(Value::as_str) {
                    Some("light") => ThemeMode::Light,
                    Some("dark") => ThemeMode::Dark,
                    _ => ThemeMode::System,
                };
            }
            None => {
                self.theme_seed = DEFAULT_SEED_PERSISTED;
                self.theme_mode = ThemeMode::System;
                if let Some(db) = self.db.as_ref() {
                    let _ = db.put_with_id(
                        "theme_settings",
                        1,
                        &json!({
                            "id": 1,
                            "colorValue": DEFAULT_SEED_PERSISTED,
                            "themeModeValue": "system"
                        }),
                    );
                }
            }
        }
        crate::theme::init(
            &format!("#{:06X}", self.theme_seed & 0xFF_FFFF),
            self.theme_mode == ThemeMode::Dark,
        );
    }

    pub fn persist_theme(&self) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        let mode = match self.theme_mode {
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        };
        let _ = db.put_with_id(
            "theme_settings",
            1,
            &json!({ "id": 1, "colorValue": self.theme_seed, "themeModeValue": mode }),
        );
    }

    /// 合并写入 `all_settings` id=1（对应旧版 `_persistSettings(patch)`）。
    pub fn persist_settings(&self, patch: Value) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        let mut row = db
            .get_by_id("all_settings", 1)
            .ok()
            .flatten()
            .map(|row| row.data)
            .unwrap_or_else(|| json!({}));
        if !row.is_object() {
            row = json!({});
        }
        if let (Some(target), Some(source)) = (row.as_object_mut(), patch.as_object()) {
            target.insert("id".into(), json!(1));
            for (key, value) in source {
                target.insert(key.clone(), value.clone());
            }
        }
        let _ = db.put_with_id("all_settings", 1, &row);
    }

    /// 回写 `net_config` id=1（对应旧版 `_persistNetConfig`）。
    pub fn persist_net(&self) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        let _ = db.put_with_id("net_config", 1, &self.net.to_row(&local_hostname()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("stellaris-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn net_config_defaults_match_legacy() {
        let net = NetConfig::from_row(None);
        assert!(net.dhcp);
        assert!(!net.disable_p2p);
        assert!(!net.udp_broadcast_relay);
        assert_eq!(net.ipv4, "");
    }

    #[test]
    fn net_config_round_trip_keeps_unknown_fields() {
        let dir = temp_dir("net");
        let db = Db::open(database_path(&dir)).unwrap();
        db.put_with_id(
            "net_config",
            1,
            &json!({ "id": 1, "dhcp": false, "ipv4": "10.0.0.2", "mtu": 1380, "unknown_future": "x" }),
        )
        .unwrap();
        let state = AppState::with_db(Some(db));
        assert!(!state.net.dhcp);
        assert_eq!(state.net.ipv4, "10.0.0.2");
        state.persist_net();
        let db = Db::open(database_path(&dir)).unwrap();
        let row = db.get_by_id("net_config", 1).unwrap().unwrap();
        assert_eq!(row.data["mtu"], json!(1380));
        assert_eq!(row.data["unknown_future"], json!("x"));
        assert_eq!(row.data["dhcp"], json!(false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn first_run_seeds_defaults() {
        let dir = temp_dir("first-run");
        let state = AppState::with_db(Some(Db::open(database_path(&dir)).unwrap()));
        assert_eq!(state.theme_seed, 0xFFFF5722);
        let db = Db::open(database_path(&dir)).unwrap();
        let theme = db.get_by_id("theme_settings", 1).unwrap().unwrap();
        assert_eq!(theme.data["colorValue"], json!(0xFFFF5722u64));
        assert_eq!(theme.data["themeModeValue"], json!("system"));
        assert!(db.get_by_id("net_config", 1).unwrap().is_some());
        let rooms = db.list_all("rooms").unwrap();
        assert_eq!(rooms.len(), 1);
        assert_eq!(rooms[0].data["name"], json!("默认房间"));
        let servers = db.list_all("servers").unwrap();
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].data["enable"], json!(false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_patch_merges() {
        let dir = temp_dir("patch");
        let state = AppState::with_db(Some(Db::open(database_path(&dir)).unwrap()));
        state.persist_settings(json!({ "playerName": "Kevin" }));
        state.persist_settings(json!({ "closeMinimize": true }));
        let db = Db::open(database_path(&dir)).unwrap();
        let row = db.get_by_id("all_settings", 1).unwrap().unwrap();
        assert_eq!(row.data["playerName"], json!("Kevin"));
        assert_eq!(row.data["closeMinimize"], json!(true));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
