//! 表单校验（上游 `utils/input_validator.dart` 的 `InputValidator`）。
//!
//! 返回 `Some(错误文案)` 表示不通过，`None` 表示通过；文案与上游逐字一致。

/// 验证 IPv4 地址（可带 `/prefix`）。
pub fn validate_ipv4(value: &str) -> Option<String> {
    if value.is_empty() {
        return Some("请输入 IP 地址".to_string());
    }
    let parts: Vec<&str> = value.split('/').collect();
    if parts.len() > 2 {
        return Some("无效的 IP 地址格式".to_string());
    }
    let ip_part = parts[0];
    if ip_part.is_empty() {
        return Some("请输入 IP 地址".to_string());
    }
    let octets: Vec<&str> = ip_part.split('.').collect();
    if octets.len() != 4 {
        return Some("IPv4 地址必须包含 4 个八位组".to_string());
    }
    for octet in &octets {
        // Dart 的 int.parse 不接受前导 `+`，但接受前导 `0`；这里保持一致。
        if octet.is_empty() || !octet.bytes().all(|b| b.is_ascii_digit()) {
            return Some("无效的 IP 地址".to_string());
        }
        let v: u32 = match octet.parse() {
            Ok(v) => v,
            Err(_) => return Some("无效的 IP 地址".to_string()),
        };
        if v > 255 {
            return Some("每个八位组必须在 0-255 之间".to_string());
        }
    }
    if parts.len() == 2 {
        let mask_part = parts[1];
        if mask_part.is_empty() {
            return Some("请输入子网掩码".to_string());
        }
        let mask: u32 = match mask_part.parse() {
            Ok(v) => v,
            Err(_) => return Some("无效的子网掩码".to_string()),
        };
        if mask > 32 {
            return Some("子网掩码必须在 0-32 之间".to_string());
        }
    }
    None
}

/// 最小 IPv6 解析（上游 `Uri.parseIPv6Address` 的等价判断：仅验证格式，不归一化）。
fn parse_ipv6(text: &str) -> Option<Vec<u16>> {
    // 处理嵌入的 IPv4（如 ::ffff:1.2.3.4）：把末尾的 IPv4 折成两组 u16。
    let (head, tail_v4) = match text.rfind(':') {
        Some(idx) if text[idx + 1..].contains('.') => (&text[..idx], Some(&text[idx + 1..])),
        _ => (text, None),
    };
    let mut groups: Vec<u16> = Vec::new();
    let v4_tail: Option<(u16, u16)> = match tail_v4 {
        Some(v4) => {
            let o: Vec<&str> = v4.split('.').collect();
            if o.len() != 4 {
                return None;
            }
            let mut bytes = [0u8; 4];
            for (i, p) in o.iter().enumerate() {
                bytes[i] = p.parse::<u8>().ok()?;
            }
            Some((((bytes[0] as u16) << 8) | bytes[1] as u16, ((bytes[2] as u16) << 8) | bytes[3] as u16))
        }
        None => None,
    };
    // `::` 只能出现一次。
    let double_colon = head.find("::");
    let (before, after) = match double_colon {
        Some(idx) => (&head[..idx], &head[idx + 2..]),
        None => (head, ""),
    };
    let push = |groups: &mut Vec<u16>, s: &str| -> Option<()> {
        if s.is_empty() {
            return Some(());
        }
        for g in s.split(':') {
            if g.is_empty() || g.len() > 4 || !g.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            groups.push(u16::from_str_radix(g, 16).ok()?);
        }
        Some(())
    };
    push(&mut groups, before)?;
    let before_len = groups.len();
    let mut after_groups = Vec::new();
    push(&mut after_groups, after)?;
    let total_needed = if v4_tail.is_some() { 2 } else { 0 };
    if double_colon.is_some() {
        let fill = 8usize.saturating_sub(before_len + after_groups.len() + total_needed);
        groups.extend(std::iter::repeat(0).take(fill));
    }
    groups.extend(after_groups);
    if let Some((a, b)) = v4_tail {
        groups.push(a);
        groups.push(b);
    }
    if groups.len() == 8 {
        Some(groups)
    } else {
        None
    }
}

/// 验证 IPv6 地址（可带 `/prefix`，如 `fd00::1/120`）。
pub fn validate_ipv6(value: &str) -> Option<String> {
    let v = value.trim();
    if v.is_empty() {
        return Some("请输入 IP 地址".to_string());
    }
    let parts: Vec<&str> = v.split('/').collect();
    if parts.len() > 2 {
        return Some("无效的 IP 地址格式".to_string());
    }
    if parse_ipv6(parts[0]).is_none() {
        return Some("无效的 IPv6 地址".to_string());
    }
    if parts.len() == 2 {
        let mask: u32 = match parts[1].parse() {
            Ok(v) => v,
            Err(_) => return Some("前缀必须在 0-128 之间".to_string()),
        };
        if mask > 128 {
            return Some("前缀必须在 0-128 之间".to_string());
        }
    }
    None
}

/// 验证 CIDR（必须带前缀，如 `192.168.1.0/24`）。
pub fn validate_cidr(value: &str) -> Option<String> {
    let v = value.trim();
    if v.is_empty() {
        return Some("请输入网段，例如 192.168.1.0/24".to_string());
    }
    let parts: Vec<&str> = v.split('/').collect();
    if parts.len() != 2 {
        return Some("格式应为 IP/前缀，例如 192.168.1.0/24".to_string());
    }
    validate_ipv4(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv4_rules_match_upstream_messages() {
        assert_eq!(validate_ipv4(""), Some("请输入 IP 地址".into()));
        assert_eq!(validate_ipv4("1.2.3.4/24/1"), Some("无效的 IP 地址格式".into()));
        assert_eq!(validate_ipv4("1.2.3"), Some("IPv4 地址必须包含 4 个八位组".into()));
        assert_eq!(validate_ipv4("1.2.3.300"), Some("每个八位组必须在 0-255 之间".to_string()));
        assert_eq!(validate_ipv4("1.2.3.x"), Some("无效的 IP 地址".into()));
        assert_eq!(validate_ipv4("1.2.3.4/"), Some("请输入子网掩码".into()));
        assert_eq!(validate_ipv4("1.2.3.4/33"), Some("子网掩码必须在 0-32 之间".into()));
        assert_eq!(validate_ipv4("1.2.3.4/abc"), Some("无效的子网掩码".into()));
        assert_eq!(validate_ipv4("10.1.1.1/24"), None);
        assert_eq!(validate_ipv4("10.1.1.1"), None);
    }

    #[test]
    fn ipv6_rules_match_upstream_messages() {
        assert_eq!(validate_ipv6(""), Some("请输入 IP 地址".into()));
        assert_eq!(validate_ipv6("fd00::1/120/1"), Some("无效的 IP 地址格式".into()));
        assert_eq!(validate_ipv6("zzzz::1"), Some("无效的 IPv6 地址".into()));
        assert_eq!(validate_ipv6("fd00::1/200"), Some("前缀必须在 0-128 之间".into()));
        assert_eq!(validate_ipv6("fd00::1/x"), Some("前缀必须在 0-128 之间".into()));
        assert_eq!(validate_ipv6("fd00::1/120"), None);
        assert_eq!(validate_ipv6("::1"), None);
        assert_eq!(validate_ipv6("2001:db8:0:0:0:0:2:1"), None);
        assert_eq!(validate_ipv6("::ffff:192.0.2.1"), None);
    }

    #[test]
    fn cidr_requires_prefix() {
        assert_eq!(validate_cidr(""), Some("请输入网段，例如 192.168.1.0/24".into()));
        assert_eq!(
            validate_cidr("192.168.1.0"),
            Some("格式应为 IP/前缀，例如 192.168.1.0/24".into())
        );
        assert_eq!(validate_cidr("192.168.1.0/24"), None);
        assert_eq!(validate_cidr("192.168.1.0/40"), Some("子网掩码必须在 0-32 之间".into()));
    }
}
