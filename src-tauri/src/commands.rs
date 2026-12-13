//! Stellaris Tauri 命令层 —— 把原 Flutter 版 rust/ 网络核心封装为 Tauri 2 命令。
//! 命令名与前端 `src/lib/rust/api.js` 的 invoke 调用一一对应；
//! 返回数据形状与浏览器 Mock 模式完全一致（camelCase）。

use astral_core::api::serde_types::*;
use astral_core::api::{firewall, hops, magic_wall, nat_test, simple};
use serde_json::Value;
use std::net::TcpStream;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

#[cfg(target_os = "android")]
use tauri_plugin_vpn_service::{models::StartVpnRequest, VpnserviceExt};

/* ==================== EasyTier 核心 ==================== */

#[tauri::command]
pub fn easytier_version() -> Result<String, String> {
    // 前端契约："版本号|平台名"（parsePlatformVersion 以 '|' 分隔出平台徽章）
    simple::easytier_version().map(|v| format!("{}|{}", v, std::env::consts::OS))
}

#[tauri::command]
pub async fn get_running_info() -> String {
    simple::get_running_info().await
}

#[tauri::command]
pub async fn get_running_info_for(instance_id: String) -> Result<String, String> {
    let id = uuid::Uuid::parse_str(&instance_id).map_err(|e| e.to_string())?;
    Ok(simple::get_running_info_for(id).await)
}

fn network_status_value(status: simple::KVNetworkStatus) -> Result<Value, String> {
    let dto = NetworkStatusDto {
        total_nodes: status.total_nodes as u64,
        nodes: status
            .nodes
            .iter()
            .map(|n| NodeInfoDto {
                peer_id: n.peer_id,
                hostname: n.hostname.clone(),
                ipv4: n.ipv4.clone(),
                latency_ms: n.latency_ms,
                nat: n.nat.clone(),
                hops: n
                    .hops
                    .iter()
                    .map(|h| NodeHopStatsDto {
                        peer_id: h.peer_id,
                        target_ip: h.target_ip.clone(),
                        latency_ms: h.latency_ms,
                        packet_loss: h.packet_loss,
                        node_name: h.node_name.clone(),
                    })
                    .collect(),
                loss_rate: n.loss_rate,
                connections: n
                    .connections
                    .iter()
                    .map(|c| NodeConnectionStatsDto {
                        conn_type: c.conn_type.clone(),
                        rx_bytes: c.rx_bytes,
                        tx_bytes: c.tx_bytes,
                        rx_packets: c.rx_packets,
                        tx_packets: c.tx_packets,
                    })
                    .collect(),
                tunnel_proto: n.tunnel_proto.clone(),
                conn_type: n.conn_type.clone(),
                rx_bytes: n.rx_bytes,
                tx_bytes: n.tx_bytes,
                version: n.version.clone(),
                cost: n.cost,
                proxy_cidrs: n.proxy_cidrs.clone(),
            })
            .collect(),
    };
    serde_json::to_value(dto).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_network_status() -> Result<Value, String> {
    network_status_value(simple::get_network_status().await)
}

#[tauri::command]
pub async fn get_network_status_for(instance_id: String) -> Result<Value, String> {
    let id = uuid::Uuid::parse_str(&instance_id).map_err(|e| e.to_string())?;
    network_status_value(simple::get_network_status_for(id).await)
}

fn flags_from_dto(flag: FlagsDto) -> simple::FlagsC {
    simple::FlagsC {
        default_protocol: flag.default_protocol,
        dev_name: flag.dev_name,
        enable_encryption: flag.enable_encryption,
        enable_ipv6: flag.enable_ipv6,
        mtu: flag.mtu,
        latency_first: flag.latency_first,
        enable_exit_node: flag.enable_exit_node,
        no_tun: flag.no_tun,
        use_smoltcp: flag.use_smoltcp,
        relay_network_whitelist: flag.relay_network_whitelist,
        disable_p2p: flag.disable_p2p,
        enable_udp_broadcast_relay: flag.enable_udp_broadcast_relay,
        relay_all_peer_rpc: flag.relay_all_peer_rpc,
        disable_udp_hole_punching: flag.disable_udp_hole_punching,
        disable_tcp_hole_punching: flag.disable_tcp_hole_punching,
        multi_thread: flag.multi_thread,
        data_compress_algo: flag.data_compress_algo,
        bind_device: flag.bind_device,
        enable_kcp_proxy: flag.enable_kcp_proxy,
        disable_kcp_input: flag.disable_kcp_input,
        disable_relay_kcp: flag.disable_relay_kcp,
        proxy_forward_by_system: flag.proxy_forward_by_system,
        accept_dns: flag.accept_dns,
        private_mode: flag.private_mode,
        enable_quic_proxy: flag.enable_quic_proxy,
        disable_quic_input: flag.disable_quic_input,
        disable_sym_hole_punching: flag.disable_sym_hole_punching,
        tcp_whitelist: flag.tcp_whitelist,
        udp_whitelist: flag.udp_whitelist,
        socks5_port: flag.socks5_port,
    }
}

fn start_server(config: CreateServerConfig) -> simple::JoinHandle<Result<uuid::Uuid, String>> {
    simple::cmd_log("command: create_server 进入");
    simple::send_udp_to_localhost("[cmd] create_server 进入");
    let flag = flags_from_dto(config.flag);
    simple::create_server(
        config.username,
        config.enable_dhcp,
        config.specified_ip,
        config.room_name,
        config.room_password,
        config.severurl,
        config.onurl,
        config.cidrs,
        Vec::new(),
        flag,
    )
}

/// 创建虚拟网络（fire-and-forget，与原版 JoinHandle 语义一致）。
#[tauri::command]
pub fn create_server(config: CreateServerConfig) -> Result<(), String> {
    let _ = start_server(config);
    simple::cmd_log("command: create_server 即将返回 Ok");
    simple::send_udp_to_localhost("[cmd] create_server 退出");
    Ok(())
}

/// 多房间模式：返回独立实例 UUID，供后续状态查询与关闭。
#[tauri::command]
pub async fn create_server_with_id(config: CreateServerConfig) -> Result<String, String> {
    let id = start_server(config)
        .await
        .map_err(|e| format!("创建实例任务失败: {e:#}"))??;
    Ok(id.to_string())
}

#[tauri::command]
pub async fn close_server() {
    let _ = offload(move || {
        simple::cmd_log("command: close_server 进入");
        simple::send_udp_to_localhost("[cmd] close_server 进入");
        simple::close_server();
        simple::send_udp_to_localhost("[cmd] close_server 退出");
    })
    .await;
}

#[tauri::command]
pub async fn close_server_for(instance_id: String) -> Result<(), String> {
    let id = uuid::Uuid::parse_str(&instance_id).map_err(|e| e.to_string())?;
    simple::close_server_for(id).await
}

#[tauri::command]
pub async fn set_tun_fd(fd: i32) -> Result<(), String> {
    simple::set_tun_fd(fd).await
}

/* ==================== 防火墙 / 跃点 ==================== */

/// 把阻塞型系统/网络调用移出主线程。Tauri 的 sync 命令默认在主线程执行，
/// 防火墙/路由表/网络探测这类毫秒~秒级阻塞调用会直接卡住 UI；
/// 这里统一转发到 spawn_blocking 线程池，命令本身改为 async。
async fn offload<T, F>(task: F) -> Result<T, String>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|e| format!("后台任务调度失败: {e}"))
}

#[tauri::command]
pub async fn get_firewall_status(profile_index: u32) -> Result<bool, String> {
    offload(move || {
        firewall::get_firewall_status(profile_index)
            .map_err(|e| format!("获取防火墙状态失败: {}", e))
    })
    .await?
}

#[tauri::command]
pub async fn set_firewall_status(profile_index: u32, enable: bool) -> Result<(), String> {
    offload(move || {
        firewall::set_firewall_status(profile_index, enable)
            .map_err(|e| format!("设置防火墙状态失败: {}", e))
    })
    .await?
}

#[tauri::command]
pub async fn get_all_interfaces_metrics() -> Vec<(String, u32)> {
    offload(move || hops::get_all_interfaces_metrics().unwrap_or_default())
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub async fn set_interface_metric(interface_name: String, metric: u32) -> Result<(), String> {
    offload(move || hops::set_interface_metric(&interface_name, metric).map_err(|e| e.to_string()))
        .await?
}

/* ==================== NAT 测试 ==================== */

#[tauri::command]
pub async fn test_network_connectivity(stun_server: String) -> Result<Value, String> {
    offload(move || {
        let result = nat_test::test_network_connectivity(stun_server)?;
        let dto = NetworkTestResultDto {
            nat_type_v4: result.nat_type_v4,
            nat_type_v6: result.nat_type_v6,
            ipv4_latency: result.ipv4_latency,
            ipv6_latency: result.ipv6_latency,
        };
        serde_json::to_value(dto).map_err(|e| e.to_string())
    })
    .await?
}

/* ==================== 魔法墙 ==================== */

#[tauri::command]
pub async fn start_magic_wall() -> Result<(), String> {
    offload(move || magic_wall::start_magic_wall()).await?
}

#[tauri::command]
pub async fn stop_magic_wall() -> Result<(), String> {
    offload(move || magic_wall::stop_magic_wall()).await?
}

#[tauri::command]
pub async fn add_magic_wall_rule(rule: magic_wall::MagicWallRule) -> Result<(), String> {
    offload(move || magic_wall::add_magic_wall_rule(rule)).await?
}

#[tauri::command]
pub async fn remove_magic_wall_rule(rule_id: String) -> Result<(), String> {
    offload(move || magic_wall::remove_magic_wall_rule(rule_id)).await?
}

#[tauri::command]
pub async fn update_magic_wall_rule(rule: magic_wall::MagicWallRule) -> Result<(), String> {
    offload(move || magic_wall::update_magic_wall_rule(rule)).await?
}

#[tauri::command]
pub async fn get_magic_wall_status() -> Result<Value, String> {
    offload(move || {
        let status = magic_wall::get_magic_wall_status()?;
        serde_json::to_value(status).map_err(|e| e.to_string())
    })
    .await?
}

/* ==================== 平台工具 ==================== */

/// TCP ping（对应 Dart PingUtil）：超时/失败/>800ms 返回 null。
#[tauri::command]
pub async fn tcp_ping(url: String, timeout_ms: u64) -> Option<u32> {
    tauri::async_runtime::spawn_blocking(move || {
        let (host, port) = parse_host_port(&url);
        let addr = format!("{}:{}", host, port);
        let Ok(addr) = addr.parse() else {
            return None;
        };
        let start = Instant::now();
        let connect_timeout = Duration::from_millis(timeout_ms.min(5000));
        match TcpStream::connect_timeout(&addr, connect_timeout) {
            Ok(_) => {
                let ms = start.elapsed().as_millis() as u32;
                if ms > 800 {
                    None
                } else {
                    Some(ms)
                }
            }
            Err(_) => None,
        }
    })
    .await
    .ok()
    .flatten()
}

fn parse_host_port(url: &str) -> (String, u16) {
    let s = url.trim();
    let no_scheme = s.split_once("://").map(|(_, rest)| rest).unwrap_or(s);
    match no_scheme.rsplit_once(':') {
        Some((host, port)) => (host.to_string(), port.parse().unwrap_or(80)),
        None => (no_scheme.to_string(), 80),
    }
}

/// 创建不显示控制台的命令（Windows CREATE_NO_WINDOW）
fn silent_command(program: &str, args: &[&str]) -> std::process::Command {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}

/// Npcap 驱动检测（对应 ConnectionConnectGuard.hasNpcapDriver）。
/// 注册表/服务查询是子进程阻塞调用，移出主线程。
#[tauri::command]
pub async fn has_npcap_driver() -> bool {
    offload(move || {
        #[cfg(target_os = "windows")]
        {
            use std::path::PathBuf;
            let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
            let candidates = [
                PathBuf::from(&windir).join("System32\\Npcap\\wpcap.dll"),
                PathBuf::from(&windir).join("SysWOW64\\Npcap\\wpcap.dll"),
                PathBuf::from(&windir).join("System32\\drivers\\npcap.sys"),
                PathBuf::from("C:\\Program Files\\Npcap\\NPFInstall.exe"),
                PathBuf::from("C:\\Program Files (x86)\\Npcap\\NPFInstall.exe"),
            ];
            if candidates.iter().any(|p| p.is_file()) {
                return true;
            }
            // 注册表检查
            for key in ["SOFTWARE\\Npcap", "SOFTWARE\\WOW6432Node\\Npcap"] {
                if let Ok(out) = silent_command("reg", &["query", &format!("HKLM\\{}", key)]).output() {
                    if out.status.success() {
                        return true;
                    }
                }
            }
            // 服务检查
            for svc in ["npcap", "npf"] {
                if let Ok(out) = silent_command("sc", &["qc", svc]).output() {
                    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
                    if text.contains("npcap") {
                        return true;
                    }
                }
            }
            false
        }
        #[cfg(not(target_os = "windows"))]
        {
            true
        }
    })
    .await
    .unwrap_or(true)
}

/// Linux：TUN 创建权限探测。EasyTier 建 TUN 设备需要 CAP_NET_ADMIN；
/// 未授权时提前返回可执行的授权指引，而不是让连接在半途以晦涩错误失败。
/// 其他平台恒为 ok（Windows 由入口的提权流程保证，Android 走 VpnService 的 fd）。
#[tauri::command]
pub async fn tun_capability_status() -> Result<Value, String> {
    offload(move || {
        #[cfg(target_os = "linux")]
        {
            let exe = std::env::current_exe()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            // /proc/self/status 的 CapEff 是十六进制能力位掩码，CAP_NET_ADMIN = 12 号位
            let has_cap = std::fs::read_to_string("/proc/self/status")
                .ok()
                .and_then(|text| {
                    text.lines()
                        .find(|line| line.starts_with("CapEff:"))
                        .and_then(|line| line.split_whitespace().nth(1))
                        .and_then(|hex| u64::from_str_radix(hex, 16).ok())
                })
                .map(|caps| caps & (1 << 12) != 0)
                .unwrap_or(false);
            if has_cap {
                Ok(serde_json::json!({ "ok": true }))
            } else {
                Ok(serde_json::json!({
                    "ok": false,
                    "exe": exe,
                    "hint": format!("sudo setcap cap_net_admin,cap_net_raw+eip \"{exe}\""),
                }))
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(serde_json::json!({ "ok": true }))
        }
    })
    .await?
}

/// 前端日志落盘（pushLog 镜像，写 %TEMP%\\astral-cmd.log）。
#[tauri::command]
pub fn frontend_log(msg: String) {
    simple::cmd_log(&format!("[fe] {}", msg));
}

/// 当前用户登录自启动。HKCU Run 不需要管理员权限，且启动参数可与
/// 「启动时最小化」同步更新；旧的 ONSTART/HIGHEST 计划任务会让普通用户设置失败。
#[tauri::command]
pub async fn set_startup(enable: bool, minimize: bool) -> Result<(), String> {
    offload(move || {
        #[cfg(target_os = "windows")]
        {
            const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
            let output = if enable {
                let exe = std::env::current_exe()
                    .map_err(|e| e.to_string())?
                    .to_string_lossy()
                    .to_string();
                let command = if minimize {
                    format!("\"{exe}\" --autostart --minimized")
                } else {
                    format!("\"{exe}\" --autostart")
                };
                silent_command(
                    "reg",
                    &["ADD", RUN_KEY, "/v", "Stellaris", "/t", "REG_SZ", "/d", &command, "/f"],
                )
                .output()
            } else {
                silent_command("reg", &["DELETE", RUN_KEY, "/v", "Stellaris", "/f"]).output()
            };
            match output {
                Ok(o) if o.status.success() => Ok(()),
                Ok(o) => {
                    let message = String::from_utf8_lossy(&o.stderr).trim().to_string();
                    Err(if message.is_empty() {
                        String::from_utf8_lossy(&o.stdout).trim().to_string()
                    } else {
                        message
                    })
                }
                Err(e) => Err(e.to_string()),
            }
        }
        #[cfg(target_os = "linux")]
        {
            // XDG 自启动：~/.config/autostart/<id>.desktop。AppImage 的 current_exe
            // 在临时挂载点里（重启后路径失效），用 APPIMAGE 指回 .AppImage 文件本身。
            let config_root = std::env::var("XDG_CONFIG_HOME")
                .ok()
                .filter(|value| !value.is_empty())
                .or_else(|| std::env::var("HOME").ok().map(|home| format!("{home}/.config")))
                .ok_or_else(|| "无法确定 XDG 配置目录".to_string())?;
            let autostart = format!("{config_root}/autostart");
            std::fs::create_dir_all(&autostart).map_err(|e| format!("创建自启动目录失败: {e}"))?;
            let path = format!("{autostart}/com.kevin.astral.desktop");
            if enable {
                let exe = std::env::var("APPIMAGE")
                    .ok()
                    .filter(|value| !value.is_empty())
                    .or_else(|| {
                        std::env::current_exe()
                            .ok()
                            .map(|p| p.to_string_lossy().into_owned())
                    })
                    .ok_or_else(|| "无法确定程序路径".to_string())?;
                let arguments = if minimize { " --autostart --minimized" } else { " --autostart" };
                let desktop = format!(
                    "[Desktop Entry]\nType=Application\nName=Stellaris\nComment=Stellaris 虚拟局域网\nExec=\"{exe}\"{arguments}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
                );
                std::fs::write(&path, desktop).map_err(|e| format!("写入自启动项失败: {e}"))?;
            } else {
                match std::fs::remove_file(&path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(format!("移除自启动项失败: {e}")),
                }
            }
            Ok(())
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            let _ = (enable, minimize);
            Ok(())
        }
    })
    .await?
}

/// 经被控端明确授权后，由 RemoteDesktopService 转发的白名单输入事件。
/// 该命令不接收任意脚本、进程启动或 shell 内容。
/// 远程会话中高频调用，SendInput 移到后台线程池避免拖慢主线程。
#[tauri::command]
pub async fn remote_desktop_input(event: Value) -> Result<(), String> {
    offload(move || {
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::UI::Input::KeyboardAndMouse::*;
            use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SetCursorPos, SM_CXSCREEN, SM_CYSCREEN};
            let kind = event["kind"].as_str().unwrap_or_default();
            unsafe fn send_mouse(flags: MOUSE_EVENT_FLAGS, data: u32) -> Result<(), String> {
                let input = INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: data, dwFlags: flags, time: 0, dwExtraInfo: 0 },
                    },
                };
                let sent = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
                if sent == 1 { Ok(()) } else { Err("系统拒绝了鼠标输入".into()) }
            }
            unsafe fn send_key(vk: u16, up: bool) -> Result<(), String> {
                let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
                let input = INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 },
                    },
                };
                let sent = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
                if sent == 1 { Ok(()) } else { Err("系统拒绝了键盘输入".into()) }
            }
            match kind {
                "move" => {
                    let x = event["x"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
                    let y = event["y"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
                    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
                    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
                    let px = (x * (width.saturating_sub(1)) as f64).round() as i32;
                    let py = (y * (height.saturating_sub(1)) as f64).round() as i32;
                    unsafe { SetCursorPos(px, py) }.map_err(|e| e.to_string())
                }
                "down" | "up" => {
                    let down = kind == "down";
                    let flags = match (event["button"].as_str().unwrap_or("left"), down) {
                        ("left", true) => MOUSEEVENTF_LEFTDOWN,
                        ("left", false) => MOUSEEVENTF_LEFTUP,
                        ("right", true) => MOUSEEVENTF_RIGHTDOWN,
                        ("right", false) => MOUSEEVENTF_RIGHTUP,
                        ("middle", true) => MOUSEEVENTF_MIDDLEDOWN,
                        ("middle", false) => MOUSEEVENTF_MIDDLEUP,
                        _ => return Err("鼠标按键无效".into()),
                    };
                    unsafe { send_mouse(flags, 0) }
                }
                "wheel" => {
                    let delta = event["delta"].as_f64().unwrap_or(0.0).clamp(-1200.0, 1200.0) as i32;
                    unsafe { send_mouse(MOUSEEVENTF_WHEEL, delta as u32) }
                }
                "keyDown" | "keyUp" => {
                    let vk = event["vk"].as_u64().unwrap_or(0);
                    if !(1..=254).contains(&vk) { return Err("虚拟键码无效".into()); }
                    unsafe { send_key(vk as u16, kind == "keyUp") }
                }
                _ => Err("不支持的远程输入类型".into()),
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = event;
            Err("当前平台暂不支持远程桌面输入".into())
        }
    })
    .await?
}

/// 为一起看创建独立网页窗口；先展示网站，再由前端请求系统画面共享选择器。
#[tauri::command]
pub fn open_watch_window(url: String, app: AppHandle) -> Result<String, String> {
    let parsed: tauri::Url = url.parse().map_err(|e| format!("网站地址无效: {e}"))?;
    let label = format!("watch-{}", uuid::Uuid::new_v4().simple());
    let builder = tauri::WebviewWindowBuilder::new(
        &app,
        &label,
        tauri::WebviewUrl::External(parsed),
    )
    .title("Stellaris 一起看")
    .inner_size(1280.0, 800.0);
    #[cfg(desktop)]
    let builder = builder.center();
    builder.build().map_err(|e| e.to_string())?;
    Ok(label)
}

#[tauri::command]
pub fn close_watch_window(label: String, app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(&label) {
        window.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// 桌面歌词：WebView 覆盖层窗口（透明、无边框、置顶、不抢焦点），
/// 承载 #desktopLyrics 路由页面；鼠标穿透 = set_ignore_cursor_events。
/// 窗口管理 API 仅桌面平台提供（移动端 WebviewWindow 没有
/// decorations/set_always_on_top 等方法），移动端整段编译为 no-op。
#[cfg(desktop)]
static LYRICS_CLICK_THROUGH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(desktop)]
fn apply_lyrics_click_through<R: tauri::Runtime>(
    window: &tauri::WebviewWindow<R>,
) -> Result<(), String> {
    use std::sync::atomic::Ordering;
    window
        .set_ignore_cursor_events(LYRICS_CLICK_THROUGH.load(Ordering::SeqCst))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_desktop_lyrics_enabled(enabled: bool, app: AppHandle) -> Result<(), String> {
    #[cfg(not(desktop))]
    {
        let _ = enabled;
        let _ = &app;
        return Ok(());
    }
    #[cfg(desktop)]
    {
        use tauri::{WebviewUrl, WebviewWindowBuilder};
        let existing = app.get_webview_window("desktop-lyrics");
        if !enabled {
            if let Some(window) = existing {
                window.close().map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        if let Some(window) = existing {
            let _ = window.show();
            let _ = window.set_always_on_top(true);
            apply_lyrics_click_through(&window)?;
            return Ok(());
        }
        // 必须是 async 命令：sync 命令在主线程执行，而
        // WebviewWindowBuilder::build() 创建 WebView2 时要等事件循环泵消息，
        // 在主线程上等待 = 死锁（主窗口整体冻结、歌词窗口永远空白）。
        // async 命令跑在 tokio 工作线程，build() 内部派发到主线程等待即可。
        let window = WebviewWindowBuilder::new(
            &app,
            "desktop-lyrics",
            WebviewUrl::App("index.html#desktopLyrics".into()),
        )
        .title("Stellaris 桌面歌词")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(true)
        .min_inner_size(420.0, 86.0)
        .inner_size(880.0, 116.0)
        .focused(false)
        .focusable(false)
        .build()
        .map_err(|e| e.to_string())?;
        // 吸附主显示器底部居中（近似工作区：留出任务栏高度）
        if let Ok(Some(monitor)) = window.current_monitor() {
            let size = window.outer_size().unwrap_or(tauri::PhysicalSize::new(880, 116));
            let x = monitor.position().x + ((monitor.size().width as i32) - size.width as i32) / 2;
            let y = monitor.position().y + (monitor.size().height as i32) - size.height as i32 - 72;
            let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
        }
        apply_lyrics_click_through(&window)?;
        Ok(())
    }
}

#[tauri::command]
pub async fn set_desktop_lyrics_click_through(enabled: bool, app: AppHandle) -> Result<(), String> {
    #[cfg(not(desktop))]
    {
        let _ = enabled;
        let _ = &app;
        return Ok(());
    }
    #[cfg(desktop)]
    {
        use std::sync::atomic::Ordering;
        LYRICS_CLICK_THROUGH.store(enabled, Ordering::SeqCst);
        if let Some(window) = app.get_webview_window("desktop-lyrics") {
            window.set_ignore_cursor_events(enabled).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// 内存优化：清理**整台电脑**上全部用户进程的多余内存占用。
/// 遍历系统进程快照，对每个可打开的进程调用 EmptyWorkingSet：把工作集里的闲置页
/// 交还系统（物理内存立即下降）。这是可逆操作——应用下次访问被换出的页时按需
/// 从页面文件换回，只多一次缺页中断，不影响任何应用继续运行。
/// 系统进程/受保护进程打不开就跳过；本进程额外做一次 HeapCompact 把末尾空闲块
/// 解除提交（虚拟内存占用也下降）。
/// 返回成功裁剪的进程数，供前端提示。
#[tauri::command]
pub async fn optimize_memory() -> Result<serde_json::Value, String> {
    offload(move || {
        #[cfg(target_os = "windows")]
        {
            match trim_all_processes() {
                Ok(trimmed) => Ok(serde_json::json!({ "success": true, "trimmed": trimmed })),
                Err(e) => Err(e),
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            Ok(serde_json::json!({ "success": true, "trimmed": 0 }))
        }
    })
    .await?
}

/// 对系统内全部进程裁剪工作集；返回成功裁剪的进程数。
/// OpenProcess 用 PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA（EmptyWorkingSet
/// 的最低要求）；系统进程/已退出/受保护的进程打不开直接跳过。
#[cfg(target_os = "windows")]
fn trim_all_processes() -> Result<usize, String> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Memory::{GetProcessHeap, HeapCompact, HEAP_FLAGS};
    use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_QUOTA,
    };

    // 1) 进程快照：收集全部 PID（含本进程，用集合去重防复用）
    let mut pids: Vec<u32> = Vec::new();
    let self_pid = unsafe { GetCurrentProcessId() };
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
            .map_err(|e| format!("创建进程快照失败: {e}"))?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                pids.push(entry.th32ProcessID);
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
    }

    // 2) 逐个裁剪工作集。伪句柄无需关闭；OpenProcess 得到的真实句柄用完即关
    let mut trimmed = 0usize;
    for pid in pids {
        unsafe {
            let process: HANDLE = if pid == self_pid {
                GetCurrentProcess()
            } else {
                match OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA,
                    false,
                    pid,
                ) {
                    Ok(handle) => handle,
                    Err(_) => continue,
                }
            };
            let ok = EmptyWorkingSet(process).is_ok();
            if pid != self_pid {
                let _ = CloseHandle(process);
            }
            if ok {
                trimmed += 1;
            }
        }
    }

    // 3) 本进程自身的堆：合并空闲块并解除末尾空闲块的提交
    unsafe {
        if let Ok(heap) = GetProcessHeap() {
            HeapCompact(heap, HEAP_FLAGS(0));
        }
    }
    Ok(trimmed)
}

/// async：opener 在 Android 上要经插件回 UI 线程，同步命令在主线程里等它
/// 就是自己等自己（与 VPN 命令同一个死锁），所以挪到线程池。
#[tauri::command]
pub async fn open_external(url: String) -> Result<(), String> {
    // 统一走 tauri-plugin-opener（前端 Api.svelte 同样以插件为首选、本命令兜底）：
    // Windows 下 `cmd /C start` 会把 URL 中的 & 当作命令分隔符截断，
    // 对带空格/中文的路径也不可靠；插件直接调用系统关联程序打开。
    offload(move || {
        tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
    })
    .await?
}

/* ==================== Android VPN ==================== */

/// run_mobile_plugin 会阻塞等待 Kotlin 回调，而 Kotlin 侧的 VPN 命令都用
/// runOnUiThread 把结果投回主线程。同步命令跑在主线程上等待，UI 线程任务就永远
/// 执行不到 —— 自己等自己，必然死锁（表现为点连接后整个应用卡死直至 ANR）。
/// 所以这三个命令必须是 async，把阻塞等待挪到线程池。
#[cfg(target_os = "android")]
fn vpn_call<T, F>(task: F) -> tauri::async_runtime::JoinHandle<Result<T, String>>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
}

/// 检查/申请系统 VPN 授权；返回 `{ granted }`。
#[cfg(target_os = "android")]
#[tauri::command]
pub async fn vpn_prepare(app: AppHandle) -> Result<Value, String> {
    vpn_call(move || {
        let status = app.vpnservice()?.prepare_vpn()?;
        serde_json::to_value(status).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("VPN 任务调度失败: {e}"))?
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub fn vpn_prepare(_app: AppHandle) -> Result<Value, String> {
    Err("VPN 服务仅支持 Android".to_string())
}

/// 启动 VpnService 并返回 TUN fd；返回 `{ fd }` 或 `{ errorMsg }`。
#[cfg(target_os = "android")]
#[tauri::command]
pub async fn vpn_start(app: AppHandle, options: Value) -> Result<Value, String> {
    let req: StartVpnRequest = serde_json::from_value(options).map_err(|e| e.to_string())?;
    vpn_call(move || {
        let status = app.vpnservice()?.start_vpn(req)?;
        serde_json::to_value(status).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("VPN 任务调度失败: {e}"))?
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub fn vpn_start(_app: AppHandle, _options: Value) -> Result<Value, String> {
    Err("VPN 服务仅支持 Android".to_string())
}

/// 关闭 VpnService 并回收 TUN。
#[cfg(target_os = "android")]
#[tauri::command]
pub async fn vpn_stop(app: AppHandle) -> Result<(), String> {
    vpn_call(move || app.vpnservice()?.stop_vpn().map(|_| ()))
        .await
        .map_err(|e| format!("VPN 任务调度失败: {e}"))?
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub fn vpn_stop(_app: AppHandle) -> Result<(), String> {
    Ok(())
}

/* ==================== UDP 日志桥 ==================== */

/// 启动 UDP 127.0.0.1:9999 监听，把 Rust 核心推送的中文事件文本
/// 转发为 webview 的 `rust-log` 事件（对应 Flutter 端 LogCapture）。
pub fn start_log_bridge(app: AppHandle) {
    std::thread::spawn(move || {
        use std::net::UdpSocket;
        let socket = match UdpSocket::bind("127.0.0.1:9999") {
            Ok(s) => s,
            Err(e) => {
                eprintln!("日志 UDP 桥绑定失败: {}", e);
                return;
            }
        };
        let mut buf = [0u8; 4096];
        loop {
            match socket.recv_from(&mut buf) {
                Ok((len, _)) => {
                    let text = String::from_utf8_lossy(&buf[..len]).to_string();
                    let _ = app.emit("rust-log", text.clone());
                }
                Err(e) => {
                    eprintln!("日志 UDP 桥接收失败: {}", e);
                }
            }
        }
    });
}
