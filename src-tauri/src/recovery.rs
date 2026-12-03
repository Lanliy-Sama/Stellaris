//! SteamHelper 式崩溃快速恢复。主 WebView 心跳停跳（渲染进程 OOM /
//! 卡死）时弹出 Win32 原生恢复窗口：重启 / 退出 / 稍后处理。
//! 原生实现不依赖 WebView，渲染进程崩溃时依然可用。

#[cfg(windows)]
mod platform {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{LazyLock, Mutex};
    use std::time::Instant;
    use tauri::{AppHandle, Manager};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateSolidBrush, GetStockObject, DEFAULT_GUI_FONT, HGDIOBJ,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::*;

    const WM_RECOVERY_ACT: u32 = WM_APP + 21;
    const BTN_RESTART: i32 = 1001;
    const BTN_EXIT: i32 = 1002;
    const BTN_LATER: i32 = 1003;

    pub static LAST_HEARTBEAT: AtomicU64 = AtomicU64::new(0);
    static FIRST_SEEN: AtomicBool = AtomicBool::new(false);
    static SHOWN: AtomicBool = AtomicBool::new(false);
    static CLOCK: LazyLock<Instant> = LazyLock::new(Instant::now);
    static APP: LazyLock<Mutex<Option<AppHandle>>> = LazyLock::new(|| Mutex::new(None));

    fn now_ms() -> u64 {
        CLOCK.elapsed().as_millis() as u64
    }

    pub fn heartbeat() {
        FIRST_SEEN.store(true, Ordering::SeqCst);
        LAST_HEARTBEAT.store(now_ms(), Ordering::SeqCst);
    }

    fn reset_baseline() {
        LAST_HEARTBEAT.store(now_ms(), Ordering::SeqCst);
        SHOWN.store(false, Ordering::SeqCst);
    }

    pub fn start_watchdog(app: AppHandle) {
        if let Ok(mut slot) = APP.lock() {
            *slot = Some(app);
        }
        heartbeat();
        std::thread::spawn(watchdog_loop);
    }

    fn watchdog_loop() {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            if !FIRST_SEEN.load(Ordering::SeqCst) || SHOWN.load(Ordering::SeqCst) {
                continue;
            }
            let elapsed = now_ms().saturating_sub(LAST_HEARTBEAT.load(Ordering::SeqCst));
            if elapsed < 30_000 {
                continue;
            }
            // 主窗口已不存在（正常退出流程）则不再打扰
            let Some(app) = APP.lock().ok().and_then(|g| g.clone()) else { continue };
            if app.get_webview_window("main").is_none() {
                continue;
            }
            SHOWN.store(true, Ordering::SeqCst);
            std::thread::spawn(move || show_dialog(app));
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn show_dialog(app: AppHandle) {
        unsafe {
            let class_name = wide("StellarisRecoveryDialog");
            let instance = HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0);
            let mut class = WNDCLASSW::default();
            class.lpfnWndProc = Some(window_proc);
            class.hInstance = instance;
            class.lpszClassName = PCWSTR(class_name.as_ptr());
            class.hbrBackground = CreateSolidBrush(COLORREF(0x00F5_F6FA));
            class.hIcon = LoadImageW(
                instance,
                PCWSTR(1 as _),
                IMAGE_ICON,
                0,
                0,
                LR_DEFAULTSIZE,
            )
            .map(|h| windows::Win32::UI::WindowsAndMessaging::HICON(h.0))
            .unwrap_or_default();
            if RegisterClassW(&class) == 0 {
                SHOWN.store(false, Ordering::SeqCst);
                return;
            }
            let title = wide("Stellaris 崩溃恢复");
            let text1 = wide("Stellaris 主界面无响应或已崩溃（可能是内存溢出）。");
            let text2 = wide("网络核心仍在后台运行。你可以重启应用以快速恢复。");
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST,
                class.lpszClassName,
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                420,
                190,
                None,
                None,
                instance,
                None,
            );
            if hwnd.0 == 0 {
                SHOWN.store(false, Ordering::SeqCst);
                return;
            }
            let font: HGDIOBJ = GetStockObject(DEFAULT_GUI_FONT);
            let make_child = |id: i32, kind: PCWSTR, label: &str, x: i32, y: i32, w: i32, h: i32| {
                let hwnd = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    kind,
                    PCWSTR(wide(label).as_ptr()),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                    x,
                    y,
                    w,
                    h,
                    hwnd,
                    HMENU(id as _),
                    instance,
                    None,
                );
                let _ = SendMessageW(hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
            };
            make_child(0, PCWSTR(wide("STATIC").as_ptr()), "Stellaris 主界面无响应或已崩溃（可能是内存溢出）。", 24, 28, 350, 20);
            make_child(0, PCWSTR(wide("STATIC").as_ptr()), "网络核心仍在后台运行，可以重启应用快速恢复。", 24, 52, 350, 20);
            make_child(BTN_RESTART, PCWSTR(wide("BUTTON").as_ptr()), "重启应用", 60, 104, 92, 34);
            make_child(BTN_EXIT, PCWSTR(wide("BUTTON").as_ptr()), "退出", 164, 104, 92, 34);
            make_child(BTN_LATER, PCWSTR(wide("BUTTON").as_ptr()), "稍后处理", 268, 104, 92, 34);
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            // 文案存进窗口，WM_APP_ACT 时从窗口取 app
            store_app(hwnd, app);

            let mut message = MSG::default();
            loop {
                let result = GetMessageW(&mut message, None, 0, 0);
                if result.0 <= 0 {
                    break;
                }
                let _ = TranslateMessage(&message);
                let _ = DispatchMessageW(&message);
            }
        }
    }

    static DIALOG_APP: LazyLock<Mutex<Option<(isize, AppHandle)>>> = LazyLock::new(|| Mutex::new(None));
    fn store_app(hwnd: HWND, app: AppHandle) {
        if let Ok(mut slot) = DIALOG_APP.lock() {
            *slot = Some((hwnd.0, app));
        }
    }
    fn take_app(hwnd: HWND) -> Option<AppHandle> {
        DIALOG_APP
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .and_then(|(h, app)| if h == hwnd.0 { Some(app) } else { None })
    }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            WM_COMMAND => {
                let id = (wparam.0 & 0xffff) as i32;
                if id == BTN_RESTART || id == BTN_EXIT {
                    let Some(app) = take_app(hwnd) else { return LRESULT(0) };
                    // 重启：先带 --relaunch 拉起新实例（新实例会等待旧进程释放
                    // 单实例互斥量），随后退出本进程释放互斥量，新实例即可接管。
                    if id == BTN_RESTART {
                        if let Ok(exe) = std::env::current_exe() {
                            let _ = std::process::Command::new(exe)
                                .arg("--relaunch")
                                .spawn();
                        }
                    }
                    app.exit(0);
                } else if id == BTN_LATER {
                    reset_baseline();
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                reset_baseline();
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                SHOWN.store(false, Ordering::SeqCst);
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_RECOVERY_ACT => LRESULT(0),
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

#[cfg(windows)]
pub use platform::{heartbeat, start_watchdog};

#[cfg(not(windows))]
pub fn heartbeat() {}
#[cfg(not(windows))]
pub fn start_watchdog(_app: tauri::AppHandle) {}
