//! 网络核心桥接：把 astral-core 的纯 Rust 网络能力接到 GPUI 的 `AppState`。
//!
//! astral-core 自带 tokio 运行时（`create_server` 在其上 spawn 实例任务）。这里：
//! - 连接在独立 std 线程上进行，用当前线程 tokio 运行时驱动它的 async 函数，
//!   不阻塞 GPUI 主线程；
//! - 结果通过 `AsyncApp::update` 回传到 `AppState`（15s 超时轮询虚拟 IP 判连通，
//!   对应旧版 RoomConnections.connectRoom 的语义）；
//! - 取消用原子标志 + `close_server()`。

use crate::connect::ConnectConfig;
use crate::state::{AppState, ConnState};
use astral_core::api::simple as core;
use gpui::{App, Entity};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// 连接超时（与旧版一致）。
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// 连通性轮询间隔。
const POLL_INTERVAL: Duration = Duration::from_millis(1000);

/// 启动时初始化网络核心（对应旧版 setup：preinit_runtime + init_app）。
pub fn init() {
    core::preinit_runtime();
    core::init_app();
    match core::easytier_version() {
        Ok(version) => eprintln!("[net] kernel version {version}"),
        Err(error) => eprintln!("[net] kernel version unavailable: {error}"),
    }
}

/// EasyTier 内核版本串。
pub fn kernel_version() -> String {
    core::easytier_version().unwrap_or_default()
}

/// 防火墙是否开启：profile 1/2/3 全部开启才算开启（与旧版一致）。
pub fn firewall_status() -> bool {
    (1..=3).all(|profile| matches!(core::get_firewall_status(profile), Ok(true)))
}

/// 设置三个 profile 的防火墙开关；失败回滚由调用方处理。
pub fn set_firewall(enable: bool) -> Result<(), String> {
    for profile in 1..=3 {
        core::set_firewall_status(profile, enable).map_err(|e| format!("{e:#}"))?;
    }
    Ok(())
}

/// 发起连接：状态置为 connecting，后台线程完成握手后回写 connected / idle。
pub fn connect(state: Entity<AppState>, cx: &mut App, config: ConnectConfig) {
    state.update(cx, |state, cx| {
        state.connection = ConnState::Connecting;
        state.connect_error = None;
        cx.notify();
    });
    let cancel = Arc::new(AtomicBool::new(false));
    CANCEL.swap(Arc::clone(&cancel));
    let async_cx = cx.to_async();
    std::thread::spawn(move || {
        let outcome = run_connect(config, Arc::clone(&cancel));
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let _ = async_cx.update(|cx| {
            state.update(cx, |state, cx| {
                match outcome {
                    Ok((ipv4, instance)) => {
                        state.connection = ConnState::Connected;
                        state.virtual_ipv4 = Some(ipv4.to_string());
                        state.instance_id = Some(instance.to_string());
                        state.connect_error = None;
                    }
                    Err(message) => {
                        state.connection = ConnState::Idle;
                        state.virtual_ipv4 = None;
                        state.instance_id = None;
                        state.connect_error = Some(message);
                    }
                }
                cx.notify();
            });
        });
    });
}

/// 取消连接 / 断开：置取消标志并关闭实例。
pub fn disconnect(state: Entity<AppState>, cx: &mut App) {
    CANCEL.store(true, Ordering::Relaxed);
    core::close_server();
    state.update(cx, |state, cx| {
        state.connection = ConnState::Idle;
        state.virtual_ipv4 = None;
        state.instance_id = None;
        state.connect_error = None;
        cx.notify();
    });
}

static CANCEL: CancelFlag = CancelFlag {
    flag: std::sync::Mutex::new(None),
};

struct CancelFlag {
    flag: std::sync::Mutex<Option<Arc<AtomicBool>>>,
}

impl CancelFlag {
    fn swap(&self, new: Arc<AtomicBool>) {
        if let Ok(mut guard) = self.flag.lock() {
            *guard = Some(new);
        }
    }
    fn store(&self, value: bool) {
        if let Ok(guard) = self.flag.lock() {
            if let Some(flag) = guard.as_ref() {
                flag.store(value, Ordering::Relaxed);
            }
        }
    }
}

/// 解析 `get_running_info_for` 的 JSON：`my_node_info.virtual_ipv4.address.addr`
/// （u32，主机序数值；非 0 即已分配）。
fn virtual_ipv4(info_json: &str) -> Option<u32> {
    let value: serde_json::Value = serde_json::from_str(info_json).ok()?;
    value
        .get("my_node_info")?
        .get("virtual_ipv4")?
        .get("address")?
        .get("addr")?
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
}

/// 在独立线程上执行：create_server → 轮询虚拟 IP（15s）→ 成功/失败。
fn run_connect(
    config: ConnectConfig,
    cancel: Arc<AtomicBool>,
) -> Result<(std::net::Ipv4Addr, uuid::Uuid), String> {
    let ConnectConfig {
        username,
        enable_dhcp,
        specified_ip,
        room_name,
        room_password,
        severurl,
        onurl,
        cidrs,
        flag,
    } = config;
    let handle = core::create_server(
        username,
        enable_dhcp,
        specified_ip,
        room_name,
        room_password,
        severurl,
        onurl,
        cidrs,
        Vec::new(),
        flag,
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("创建运行时失败: {e}"))?;
    runtime.block_on(async {
        let instance = match handle.await {
            Ok(Ok(instance)) => instance,
            Ok(Err(error)) => return Err(error),
            Err(error) => return Err(format!("连接任务异常结束: {error}")),
        };
        let deadline = std::time::Instant::now() + CONNECT_TIMEOUT;
        while std::time::Instant::now() < deadline {
            if cancel.load(Ordering::Relaxed) {
                let _ = core::close_server_for(instance).await;
                return Err("已取消".to_owned());
            }
            tokio::time::sleep(POLL_INTERVAL).await;
            let info = core::get_running_info_for(instance).await;
            if let Some(addr) = virtual_ipv4(&info).filter(|addr| *addr != 0) {
                return Ok((std::net::Ipv4Addr::from(addr), instance));
            }
        }
        let _ = core::close_server_for(instance).await;
        Err("连接超时，请检查网络后重试，并确认房间与服务器配置无误".to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_virtual_ipv4_from_running_info() {
        let json = r#"{"my_node_info":{"virtual_ipv4":{"address":{"addr":167772162},"network_length":24}}}"#;
        assert_eq!(virtual_ipv4(json), Some(167772162));
        assert_eq!(virtual_ipv4("null"), None);
    }
}
