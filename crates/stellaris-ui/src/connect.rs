//! 连接配置 —— 对应旧版 ServiceManager._buildServerConfig(room) 的输出。
//! 组装规则逐条对齐旧版：
//! - 房间网络配置覆盖（roomConfig 的字段优先）；
//! - 非法 IP 强制 DHCP；
//! - 服务器 URL：房间服务器在前 + 全局启用服务器去重；
//! - 协议展开顺序固定：tcp/faketcp/udp/ws/wss/quic/wg/txt/srv/http/https；
//! - 监听列表过滤 [::]；
//! - 30 个运行标志，socks5Port = enableSocks5 ? port : 0，白名单固定 '*'。

use serde::{Deserialize, Serialize};

/// 运行标志（与 astral-core `FlagsC` 字段一一对应）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Flags {
    pub default_protocol: String,
    pub dev_name: String,
    pub enable_encryption: bool,
    pub enable_ipv6: bool,
    pub mtu: u32,
    pub latency_first: bool,
    pub enable_exit_node: bool,
    pub no_tun: bool,
    pub use_smoltcp: bool,
    pub relay_network_whitelist: String,
    pub disable_p2p: bool,
    pub enable_udp_broadcast_relay: bool,
    pub relay_all_peer_rpc: bool,
    pub disable_udp_hole_punching: bool,
    pub disable_tcp_hole_punching: bool,
    pub disable_sym_hole_punching: bool,
    pub multi_thread: bool,
    pub data_compress_algo: i32,
    pub bind_device: bool,
    pub enable_kcp_proxy: bool,
    pub disable_kcp_input: bool,
    pub disable_relay_kcp: bool,
    pub proxy_forward_by_system: bool,
    pub accept_dns: bool,
    pub private_mode: bool,
    pub enable_quic_proxy: bool,
    pub disable_quic_input: bool,
    pub tcp_whitelist: String,
    pub udp_whitelist: String,
    pub socks5_port: u16,
}

/// 连接配置（create_server 的参数）。
#[derive(Clone, Debug)]
pub struct ConnectConfig {
    pub username: String,
    pub enable_dhcp: bool,
    pub specified_ip: String,
    pub room_name: String,
    pub room_password: String,
    pub severurl: Vec<String>,
    pub onurl: Vec<String>,
    pub cidrs: Vec<String>,
    pub flag: Flags,
}

/// 协议展开顺序（与旧版 `_expandServerUrls` 一致，顺序固定不可改）。
const PROTOCOLS: [&str; 11] = [
    "tcp", "faketcp", "udp", "ws", "wss", "quic", "wg", "txt", "srv", "http", "https",
];

/// 服务器对象的最小形状（JSON 行，字段与旧库一致）。
#[derive(Clone, Debug, Deserialize)]
pub struct ServerRow {
    pub url: String,
    pub enable: bool,
    #[serde(default)]
    pub tcp: bool,
    #[serde(default)]
    pub faketcp: bool,
    #[serde(default)]
    pub udp: bool,
    #[serde(default)]
    pub ws: bool,
    #[serde(default)]
    pub wss: bool,
    #[serde(default)]
    pub quic: bool,
    #[serde(default)]
    pub wg: bool,
    #[serde(default)]
    pub txt: bool,
    #[serde(default)]
    pub srv: bool,
    #[serde(default)]
    pub http: bool,
    #[serde(default)]
    pub https: bool,
}

impl ServerRow {
    fn enabled(&self, proto: &str) -> bool {
        match proto {
            "tcp" => self.tcp,
            "faketcp" => self.faketcp,
            "udp" => self.udp,
            "ws" => self.ws,
            "wss" => self.wss,
            "quic" => self.quic,
            "wg" => self.wg,
            "txt" => self.txt,
            "srv" => self.srv,
            "http" => self.http,
            "https" => self.https,
            _ => false,
        }
    }
}

/// 展开单个服务器的 URL：`proto://url`，顺序按 PROTOCOLS 固定。
pub fn expand_server_urls(server: &ServerRow) -> Vec<String> {
    PROTOCOLS
        .iter()
        .filter(|proto| server.enabled(proto))
        .map(|proto| format!("{proto}://{}", server.url))
        .collect()
}

/// IPv4 校验（可选 /mask，4 段 0-255，mask 0-32），与旧版 `isValidIPv4WithMask` 一致。
pub fn valid_ipv4(ip: &str) -> bool {
    let mut parts = ip.split('/');
    let address = match parts.next() {
        Some(value) if !value.is_empty() => value,
        _ => return false,
    };
    let octets: Vec<&str> = address.split('.').collect();
    if octets.len() != 4 {
        return false;
    }
    if !octets.iter().all(|octet| {
        !octet.is_empty()
            && octet.chars().all(|c| c.is_ascii_digit())
            && octet.parse::<u8>().is_ok()
    }) {
        return false;
    }
    match parts.next() {
        Some(mask) => {
            !mask.is_empty()
                && mask.chars().all(|c| c.is_ascii_digit())
                && mask.parse::<u8>().map(|m| m <= 32).unwrap_or(false)
                && parts.next().is_none()
        }
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv4_validation() {
        assert!(valid_ipv4("10.0.0.2"));
        assert!(valid_ipv4("192.168.1.1/24"));
        assert!(!valid_ipv4("256.0.0.1"));
        assert!(!valid_ipv4("10.0.0"));
        assert!(!valid_ipv4("10.0.0.1/33"));
        assert!(!valid_ipv4(""));
    }

    #[test]
    fn protocol_order_is_fixed() {
        let server = ServerRow {
            url: "example.com:11010".into(),
            enable: true,
            tcp: true,
            faketcp: false,
            udp: true,
            ws: false,
            wss: false,
            quic: false,
            wg: false,
            txt: false,
            srv: false,
            http: true,
            https: false,
        };
        assert_eq!(
            expand_server_urls(&server),
            vec![
                "tcp://example.com:11010",
                "udp://example.com:11010",
                "http://example.com:11010",
            ]
        );
    }
}
