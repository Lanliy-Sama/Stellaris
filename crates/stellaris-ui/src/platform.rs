//! 平台判定与运行环境信息（对应 `utils/runtime_platform*.dart`、`client_os_detail_io.dart`）。

/// 截图模式下可用环境变量覆盖平台，复现另一平台的布局。
pub fn is_windows() -> bool {
    match std::env::var("STELLARIS_CAPTURE_PLATFORM").ok().as_deref() {
        Some("windows") => true,
        Some(other) if !other.is_empty() => false,
        _ => cfg!(target_os = "windows"),
    }
}

pub fn is_desktop() -> bool {
    !cfg!(target_os = "android") && !cfg!(target_family = "wasm")
}

pub fn capturing() -> bool {
    std::env::var_os("GPUI_CAPTURE_PATH").is_some()
}

/// 离线模式：截图 / 测试下不发起任何远程请求，界面内容可复现。
pub fn offline() -> bool {
    capturing() || std::env::var_os("STELLARIS_OFFLINE").is_some()
}

/// `Platform.operatingSystem`：`windows` / `macos` / `linux` …
pub fn operating_system() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_family = "wasm") {
        "web"
    } else {
        "linux"
    }
}

/// 首页版本行的系统描述（`ClientRuntimeInfo.operatingSystemVersion`）。
///
/// - Windows：`{ProductName} · {DisplayVersion} · Build {CurrentBuildNumber}`，
///   Build ≥ 22000 时把产品名里的「Windows 10」修正为「Windows 11」；
/// - Linux：`/etc/os-release` 的 `PRETTY_NAME`；
/// - macOS：`macOS {osRelease} (major.minor.patch)`。
///
/// 截图模式可用 `STELLARIS_CAPTURE_OS` 固定文案，便于像素断言。
pub fn operating_system_version() -> String {
    if let Ok(fixed) = std::env::var("STELLARIS_CAPTURE_OS") {
        if !fixed.trim().is_empty() {
            return fixed;
        }
    }
    detailed_os_version().unwrap_or_else(|| std::env::consts::OS.to_owned())
}

fn detailed_os_version() -> Option<String> {
    if cfg!(target_os = "windows") {
        return windows_version();
    }
    if cfg!(target_os = "linux") {
        return linux_pretty_name();
    }
    if cfg!(target_os = "macos") {
        return macos_version();
    }
    None
}

#[cfg(target_os = "windows")]
fn windows_version() -> Option<String> {
    use windows::core::{PCWSTR, w};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};

    fn value(name: PCWSTR) -> Option<String> {
        let mut buffer = vec![0u16; 256];
        let mut size = (buffer.len() * 2) as u32;
        // windows 0.52：返回 WIN32_ERROR（0 = ERROR_SUCCESS）。
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
                name,
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr() as *mut core::ffi::c_void),
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let len = buffer.iter().position(|&unit| unit == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..len]))
    }

    let build: u32 = value(w!("CurrentBuildNumber"))?.trim().parse().ok()?;
    let mut product = value(w!("ProductName"))?.trim().to_owned();
    if build >= 22000 {
        // 微软常不更新注册表里的 ProductName：以 Build 为准修正展示名。
        for variant in ["Windows 10", "windows 10", "WINDOWS 10"] {
            if let Some(at) = product.find(variant) {
                product.replace_range(at..at + variant.len(), "Windows 11");
            }
        }
    }
    let mut parts = vec![product];
    if let Some(display) = value(w!("DisplayVersion")) {
        let display = display.trim();
        if !display.is_empty() {
            parts.push(display.to_owned());
        }
    }
    parts.push(format!("Build {build}"));
    Some(parts.join(" · "))
}

#[cfg(not(target_os = "windows"))]
fn windows_version() -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
fn linux_pretty_name() -> Option<String> {
    let release = std::fs::read_to_string("/etc/os-release").ok()?;
    let pretty = release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .map(|name| name.trim().trim_matches('"').to_owned())?;
    (!pretty.is_empty()).then_some(pretty)
}

#[cfg(not(target_os = "linux"))]
fn linux_pretty_name() -> Option<String> {
    None
}

#[cfg(target_os = "macos")]
fn macos_version() -> Option<String> {
    let output = std::process::Command::new("sw_vers").output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let field = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(&format!("{key}:")))
            .map(|value| value.trim().to_owned())
    };
    let product = field("ProductName")?;
    let version = field("ProductVersion")?;
    Some(format!("{product} {version}"))
}

#[cfg(not(target_os = "macos"))]
fn macos_version() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_overrides_take_precedence() {
        // SAFETY: 测试进程内设置环境变量；本用例不与其他用例并行读取同名变量。
        unsafe {
            std::env::set_var("STELLARIS_CAPTURE_OS", "Windows 11 Pro · 23H2 · Build 22631");
            assert_eq!(operating_system_version(), "Windows 11 Pro · 23H2 · Build 22631");
            std::env::remove_var("STELLARIS_CAPTURE_OS");
        }
    }

    #[test]
    fn detailed_version_is_non_empty_when_available() {
        if let Some(version) = detailed_os_version() {
            assert!(!version.trim().is_empty());
        }
        assert!(!operating_system().is_empty());
    }
}
