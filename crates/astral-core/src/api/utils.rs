/// 定义自动启动参数常量
pub const AUTOSTART_ARG: &str = "--autostart";

/// 检查是否具有管理员/sudo权限的函数
/// 在非Android系统上可用
#[cfg(not(target_os = "android"))]
pub fn check_sudo() -> bool {
    if elevated_command::Command::is_elevated() {
        return true;
    }
    relaunch_elevated();
    false
}

/// Windows：以 runas 动词非阻塞拉起提权副本，并原样透传全部启动参数。
/// elevated-command 只有阻塞的 output()（内部 ShellExecuteExW +
/// WaitForSingleObject(INFINITE)），而提权后的 Stellaris 是常驻 GUI 进程：
/// 未提权实例会一直等到它退出，表现为双进程并存、未提权实例不退出。
/// 这里既不持有进程句柄也不等待，UAC 确认后立即返回，由调用方结束当前
/// （未提权）进程。用户在 UAC 对话框点“否”（ERROR_CANCELLED）时静默返回；
/// 其他失败（组策略禁用提权等）弹窗说明原因。
#[cfg(target_os = "windows")]
fn relaunch_elevated() {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, SW_SHOWNORMAL,
    };

    /// 路径/字符串 → 以 NUL 结尾的 UTF-16
    fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
        text.encode_wide().chain(std::iter::once(0)).collect()
    }

    /// 参数含空白或引号时按 CommandLineToArgvW 规则加引号转义
    fn quote_arg(arg: &str) -> String {
        let needs_quotes = arg.is_empty() || arg.chars().any(|c| matches!(c, ' ' | '\t' | '"'));
        if !needs_quotes {
            return arg.to_string();
        }
        let mut out = String::from("\"");
        let mut backslashes = 0usize;
        for ch in arg.chars() {
            if ch == '\\' {
                backslashes += 1;
                continue;
            }
            if ch == '"' {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
            } else {
                out.push_str(&"\\".repeat(backslashes));
            }
            backslashes = 0;
            out.push(ch);
        }
        out.push_str(&"\\".repeat(backslashes * 2));
        out.push('"');
        out
    }

    let Ok(exe_path) = std::env::current_exe() else {
        return;
    };
    let exe = wide(exe_path.as_os_str());
    let params: Vec<u16> = std::env::args()
        .skip(1)
        .map(|arg| quote_arg(&arg))
        .collect::<Vec<_>>()
        .join(" ")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // 提权启动的工作目录默认是 System32，显式改回安装目录
    let dir = exe_path
        .parent()
        .map(|parent| wide(parent.as_os_str()))
        .unwrap_or_default();
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();

    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: if params.len() > 1 {
            PCWSTR(params.as_ptr())
        } else {
            PCWSTR::null()
        },
        lpDirectory: if dir.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(dir.as_ptr())
        },
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    if let Err(err) = unsafe { ShellExecuteExW(&mut info) } {
        // HRESULT_FROM_WIN32(ERROR_CANCELLED)
        let cancelled = err.code().0 == (0x8007_0000u32 | ERROR_CANCELLED.0) as i32;
        if !cancelled {
            let text: Vec<u16> = "Stellaris 需要管理员权限才能创建 TUN 虚拟网卡，但提权请求失败。\n\
                                  请右键点击 Stellaris，选择“以管理员身份运行”。\0"
                .encode_utf16()
                .collect();
            let caption: Vec<u16> = "Stellaris\0".encode_utf16().collect();
            unsafe {
                MessageBoxW(
                    HWND::default(),
                    PCWSTR(text.as_ptr()),
                    PCWSTR(caption.as_ptr()),
                    MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST,
                );
            }
        }
    }
}

/// 其他桌面平台：沿用 elevated-command（Tauri 入口当前仅在 Windows 调用本函数）
#[cfg(all(not(target_os = "android"), not(target_os = "windows")))]
fn relaunch_elevated() {
    let exe_path = std::env::current_exe()
        .unwrap_or_default()
        .display()
        .to_string();

    let args: Vec<String> = std::env::args().collect();
    let mut stdcmd = std::process::Command::new(&exe_path);
    if args.contains(&AUTOSTART_ARG.to_owned()) {
        stdcmd.arg(AUTOSTART_ARG);
    }
    elevated_command::Command::new(stdcmd)
        .output()
        .expect("Failed to run elevated command");
}

/// Android 平台的 check_sudo 实现
/// 在 Android 上始终返回 true，因为应用运行在沙箱环境中
#[cfg(target_os = "android")]
pub fn check_sudo() -> bool {
    true
}
