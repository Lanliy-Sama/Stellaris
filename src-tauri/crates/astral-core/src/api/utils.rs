/// 定义自动启动参数常量
pub const AUTOSTART_ARG: &str = "--autostart";

/// 检查是否具有管理员/sudo权限的函数
/// 在非Android系统上可用
#[cfg(not(target_os = "android"))]
pub fn check_sudo() -> bool {
    let is_elevated = elevated_command::Command::is_elevated();
    if !is_elevated {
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
            // 提权后的新实例是常驻 GUI 进程：必须用 spawn 而非 output，
            // 否则父进程会一直等待子进程退出而卡死。随后本进程应立即退出。
            .spawn()
            .expect("Failed to run elevated command");
    }
    is_elevated
}

/// Android 平台的 check_sudo 实现
/// 在 Android 上始终返回 true，因为应用运行在沙箱环境中
#[cfg(target_os = "android")]
pub fn check_sudo() -> bool {
    true
}
