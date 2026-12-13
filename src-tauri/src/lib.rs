//! Stellaris 桌面应用 —— Tauri 2 库入口（桌面 + 移动端共用）。
//! 窗口参数对应原版 window_manager.dart：960×540，最小 200×300，无系统标题栏。

use tauri::{Listener, Manager, WindowEvent};

pub mod commands;
mod music_platform;
mod room_social;
mod media_controls;
mod minecraft_lan;
mod recovery;

/// closeMinimize 共享状态（由前端 set_close_minimize 同步）
pub struct CloseMinimizeState(pub std::sync::Mutex<bool>);

/* ============================================================
 * 自定义背景（v2.6）：磁盘文件 + astralbg:// 自定义协议
 * ------------------------------------------------------------
 * 背景：v2.5 及更早把背景转成 base64 data URL 存 SQLite 并写进 CSS
 * 变量 —— Chromium 对 CSS 自定义属性值存在 ~1.5MB 上限，超过即被
 * 静默丢弃（背景纹丝不动），且巨型字符串在 IPC/SQLite/内存里全线膨胀。
 * v2.6 改为：前端把原始字节按 1MB 分块 base64 经 IPC 流式写入应用
 * 数据目录（bg_write_* 命令），astralbg:// 协议直接从磁盘服务图像 ——
 * 无大小限制、内存占用恒定、GIF 自动逐帧播放、重启即恢复。
 * ============================================================ */

/// 背景写入会话（分块追加中）
struct BgWriteSession {
    file: std::fs::File,
    tmp: std::path::PathBuf,
    final_path: std::path::PathBuf,
}

/// 背景写入会话共享状态
pub struct BgWriteState(pub std::sync::Mutex<Option<BgWriteSession>>);

/// 自定义背景支持的扩展名（与前端 BG_MIME_BY_EXT 对齐，均为 WebView 可渲染格式）
const BG_EXTS: &[&str] = &[
    "jpg", "jpeg", "jfif", "pjpe", "pjp", "png", "apng", "gif", "webp", "bmp", "dib",
    "svg", "ico", "cur", "tif", "tiff", "avif", "heic", "heif", "heics", "jxl",
];

/* ============================================================
 * 数据根目录：安装目录\data 优先（数据随安装目录走）
 * ------------------------------------------------------------
 * 应用持久化数据（背景、BGM、共享文件、下载、账号、SQLite）统一
 * 落在 <安装目录>\data 下。安装目录不可写（如 Program Files 需要
 * 提权）时自动回退系统应用数据目录；首次切换会把旧位置的数据整体
 * 迁移过来，升级不丢历史。会话内缓存：目录可写性不会变化。
 * ============================================================ */

static DATA_ROOT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// 递归复制目录（迁移旧数据用；rename 跨盘失败时兜底）
fn copy_dir_all(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)?.flatten() {
        let to = dst.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir_all(&entry.path(), &to)?;
        } else {
            std::fs::copy(&entry.path(), &to)?;
        }
    }
    Ok(())
}

/// 把旧数据目录（app_data_dir / app_config_dir）整体搬进新根目录；
/// 新位置已有同名内容时跳过，绝不覆盖新数据。
fn migrate_legacy_data(app: &tauri::AppHandle, root: &std::path::Path) {
    use tauri::Manager;
    let legacy_dirs = [
        app.path().app_data_dir().ok(),
        app.path().app_config_dir().ok(),
    ];
    for legacy in legacy_dirs.into_iter().flatten() {
        if legacy == root || !legacy.is_dir() {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&legacy) else {
            continue;
        };
        let _ = std::fs::create_dir_all(root);
        for entry in entries.flatten() {
            let to = root.join(entry.file_name());
            if to.exists() {
                continue;
            }
            if entry.path().is_dir() {
                let _ = std::fs::rename(&entry.path(), &to)
                    .or_else(|_| copy_dir_all(&entry.path(), &to));
            } else {
                let _ = std::fs::rename(&entry.path(), &to).or_else(|_| {
                    std::fs::copy(&entry.path(), &to).map(|_| ())
                });
            }
        }
    }
}

/// 应用数据根目录：<安装目录>\data；安装目录不可写时回退 app_data_dir。
pub fn data_root(app: &tauri::AppHandle) -> std::path::PathBuf {
    DATA_ROOT
        .get_or_init(|| {
            let fallback = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("Stellaris"));
            if let Some(exe_dir) = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            {
                let root = exe_dir.join("data");
                // create_dir_all 对已存在目录即使无写权限也返回 Ok，
                // 必须用探针文件确认真的可写。
                if std::fs::create_dir_all(&root).is_ok() {
                    let probe = root.join(".write_probe");
                    if std::fs::write(&probe, b"ok").is_ok() {
                        let _ = std::fs::remove_file(&probe);
                        migrate_legacy_data(app, &root);
                        return root;
                    }
                }
            }
            fallback
        })
        .clone()
}

/// 前端取数据根目录：SQLite 连接串用绝对路径，落到 data\astral.db。
/// 注意：crate 根模块里的命令必须是私有 fn，pub fn 会与
/// #[tauri::command] 生成的 __cmd__ 宏导出冲突（E0255）。
#[tauri::command]
fn data_root_dir(app: tauri::AppHandle) -> String {
    data_root(&app).to_string_lossy().into_owned()
}

/// 前端存活心跳（崩溃快速恢复）：渲染进程每 5s 调一次，
/// watchdog 检测停跳 30s 后弹原生恢复窗口。
#[tauri::command]
fn frontend_heartbeat() {
    recovery::heartbeat();
}

/// setup 阶段写入应用句柄：panic 钩子靠它把崩溃现场落到数据目录
/// （钩子在 run() 入口安装，早于句柄就绪的 panic 只进 stderr / logcat）。
static PANIC_APP: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();

/// 上一次运行留下的崩溃现场。启动时读出并清空 astral-panic.log，
/// 由前端经 last_crash_report 取走写进日志页 —— 设备上没有 adb 也能看到崩溃原因。
static LAST_RUN_CRASH: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

/// panic 钩子：release 构建没有控制台，panic 信息落应用数据目录 astral-panic.log
/// （Android 的 temp_dir 不可写，必须用应用数据目录），并同步写入 logcat。
/// panic = "abort" 时 hook 先于进程终止执行，任何崩溃现场必留痕。
/// 在 run() 入口安装：插件初始化阶段的 panic 同样能被记录。
fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(std::boxed::Box::new(move |info| {
        let line = format!(
            "[{:?}] {}",
            std::time::SystemTime::now(),
            info.to_string().replace('\n', " | ")
        );
        if let Some(app) = PANIC_APP.get() {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(data_root(app).join("astral-panic.log"))
            {
                use std::io::Write as _;
                let _ = writeln!(f, "{line}");
            }
        }
        #[cfg(target_os = "android")]
        logcat_error(&line);
        default_hook(info);
    }));
}

/// 上一次运行的崩溃现场（None = 上次正常退出或首次运行）
#[tauri::command]
fn last_crash_report() -> Option<String> {
    LAST_RUN_CRASH.get().cloned().flatten()
}

/// 应用数据目录（背景文件所在，确保存在）
fn bg_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = data_root(app);
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建应用数据目录失败: {e}"))?;
    Ok(dir)
}

/// 扩展名 → Content-Type（astralbg 协议响应头）
fn bg_mime(ext: &str) -> &'static str {
    match ext {
        "jpg" | "jpeg" | "jfif" | "pjpe" | "pjp" => "image/jpeg",
        "png" => "image/png",
        "apng" => "image/apng",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" | "dib" => "image/bmp",
        "svg" => "image/svg+xml",
        "ico" | "cur" => "image/x-icon",
        "tif" | "tiff" => "image/tiff",
        "avif" => "image/avif",
        "heic" | "heics" => "image/heic",
        "heif" => "image/heif",
        "jxl" => "image/jxl",
        _ => "application/octet-stream",
    }
}

/// 当前背景文件（custom_background.<ext>，忽略 .tmp）
fn bg_current_file(dir: &std::path::Path) -> Option<(std::path::PathBuf, String)> {
    let entries = std::fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("custom_background.") && !name.ends_with(".tmp") {
            let ext = name["custom_background.".len()..].to_ascii_lowercase();
            return Some((e.path(), ext));
        }
    }
    None
}

/// 背景版本号（mtime 毫秒）：换图后 URL 变化，绕过 WebView 缓存
fn bg_version(path: &std::path::Path) -> u128 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .map(|t| {
            t.duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        })
        .unwrap_or(0)
}

/// astralbg:// 协议响应（磁盘直读，任意大小；缺失→ 404）
fn bg_response(dir: Option<&std::path::Path>) -> http::Response<Vec<u8>> {
    let mut builder = http::Response::builder()
        .header("Cache-Control", "no-store, no-cache, must-revalidate, max-age=0");
    match dir.and_then(bg_current_file) {
        Some((path, ext)) => match std::fs::read(&path) {
            Ok(bytes) => builder
                .header("Content-Type", bg_mime(&ext))
                .body(bytes)
                .unwrap(),
            Err(_) => builder.status(500).body(Vec::new()).unwrap(),
        },
        None => builder
            .status(http::StatusCode::NOT_FOUND)
            .header("Content-Type", "text/plain")
            .body(Vec::new())
            .unwrap(),
    }
}

/// 托盘隐藏命令（前端确认对话框通过后调用）
/// 移动端没有托盘，仅保留命令入口以维持前端调用一致。
#[tauri::command]
fn destroy_tray(app: tauri::AppHandle) {
    #[cfg(desktop)]
    {
        if let Some(tray) = app.tray_by_id("main-tray") {
            let _ = tray.set_visible(false);
        }
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.hide();
        }
    }
    #[cfg(mobile)]
    let _ = &app;
}

/// 系统托盘（对应原版 tray_manager 菜单：显示主界面 / 隐藏托盘 / 退出）
#[cfg(desktop)]
fn setup_tray(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let show = MenuItemBuilder::with_id("tray_show_window", "显示主界面").build(app)?;
    let hide_tray = MenuItemBuilder::with_id("tray_hide", "隐藏托盘").build(app)?;
    let exit = MenuItemBuilder::with_id("tray_exit", "退出").build(app)?;
    let menu = MenuBuilder::new(app)
        .item(&show)
        .separator()
        .item(&hide_tray)
        .separator()
        .item(&exit)
        .build()?;

    let tray = TrayIconBuilder::with_id("main-tray")
        .icon(app.default_window_icon().cloned().unwrap())
        .tooltip("Stellaris")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray_show_window" => {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
            // 隐藏托盘：转交前端弹确认对话框（对应原版 trayHide 确认流程）
            "tray_hide" => {
                use tauri::Emitter;
                let _ = app.emit("tray-hide-request", ());
            }
            "tray_exit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle().clone();
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
        })
        .build(app)?;
    let _ = tray;
    Ok(())
}

#[tauri::command]
fn set_close_minimize(app: tauri::AppHandle, value: bool) {
    let state = app.state::<CloseMinimizeState>();
    let mut guard = state.0.lock().unwrap_or_else(|e| e.into_inner());
    *guard = value;
}

/* ---------- 自定义背景命令（分块流式写入 + 查询 + 清除） ---------- */

/// 开始一次背景写入（ext 为小写扩展名；打断未完成的旧会话）
#[tauri::command]
fn bg_write_begin(app: tauri::AppHandle, ext: String) -> Result<(), String> {
    let ext = ext.to_ascii_lowercase();
    if !BG_EXTS.contains(&ext.as_str()) {
        return Err(format!("不支持的图像格式: .{ext}"));
    }
    let dir = bg_dir(&app)?;
    let tmp = dir.join("custom_background.tmp");
    let bg_state = app.state::<BgWriteState>();
    let mut guard = bg_state
        .0
        .lock()
        .map_err(|e| e.to_string())?;
    *guard = None; // 丢弃未完成的旧会话（句柄关闭）
    let file = std::fs::File::create(&tmp).map_err(|e| format!("创建临时文件失败: {e}"))?;
    *guard = Some(BgWriteSession {
        file,
        tmp,
        final_path: dir.join(format!("custom_background.{ext}")),
    });
    Ok(())
}

/// 追加一块 base64 数据（前端按 1MB 分块）
#[tauri::command]
fn bg_write_append(app: tauri::AppHandle, b64: String) -> Result<(), String> {
    use std::io::Write;
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.as_bytes())
        .map_err(|e| format!("base64 解码失败: {e}"))?;
    let bg_state = app.state::<BgWriteState>();
    let mut guard = bg_state
        .0
        .lock()
        .map_err(|e| e.to_string())?;
    let session = guard.as_mut().ok_or("背景写入会话未开始")?;
    session
        .file
        .write_all(&bytes)
        .map_err(|e| format!("写入背景数据失败: {e}"))?;
    Ok(())
}

/// 结束写入：落盘为正式背景文件（替换其它扩展名的旧背景），返回路径与版本
#[tauri::command]
fn bg_write_end(app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    let bg_state = app.state::<BgWriteState>();
    let mut guard = bg_state
        .0
        .lock()
        .map_err(|e| e.to_string())?;
    let session = guard.take().ok_or("背景写入会话未开始")?;
    let BgWriteSession { file, tmp, final_path } = session;
    drop(file); // 关闭句柄后再改名

    // 删除其它扩展名的旧背景（同扩展名由 rename 覆盖）
    if let Ok(entries) = std::fs::read_dir(bg_dir(&app)?) {
        for e in entries.flatten() {
            let path = e.path();
            if path != tmp && path != final_path {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with("custom_background.") {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
    }
    std::fs::rename(&tmp, &final_path).map_err(|e| format!("背景文件落盘失败: {e}"))?;
    Ok(serde_json::json!({
        "path": final_path.to_string_lossy(),
        "version": bg_version(&final_path).to_string(),
    }))
}

/// 查询当前背景（None = 未设置）：{ path, ext, version }
#[tauri::command]
fn custom_background_info(app: tauri::AppHandle) -> Option<serde_json::Value> {
    let dir = data_root(&app);
    bg_current_file(&dir).map(|(path, ext)| {
        serde_json::json!({
            "path": path.to_string_lossy(),
            "ext": ext,
            "version": bg_version(&path).to_string(),
        })
    })
}

/// 清除背景文件（恢复默认）
#[tauri::command]
fn clear_custom_background(app: tauri::AppHandle) -> Result<(), String> {
    let dir = bg_dir(&app)?;
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("custom_background.") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    Ok(())
}

/* ============================================================
 * 背景音乐（BGM）：歌单音频文件 + astralbgm:// 自定义协议
 * ------------------------------------------------------------
 * 与自定义背景同一套分块写入模式：前端按 1MB 分块 base64 经 IPC
 * 流式写入 data/bgm/<uuid>.<ext>；播放由前端 <audio> 直接
 * 引用 astralbgm:// 协议 URL（磁盘直读，重启即恢复）。
 * 歌单元数据（名称/顺序）存 SQLite bgm_playlist 表，文件本体只认 uuid。
 * ============================================================ */

/// 背景音乐支持的扩展名（WebView 可解码的音频容器）
const BGM_EXTS: &[&str] = &[
    "mp3", "mp4", "m4a", "aac", "flac", "wav", "ogg", "oga", "opus", "weba", "webm",
];

/// 背景音乐写入会话（分块追加中）
pub struct BgmWriteState(pub std::sync::Mutex<Option<BgmWriteSession>>);

struct BgmWriteSession {
    id: String,
    ext: String,
    file: std::fs::File,
    tmp: std::path::PathBuf,
}

/// 背景音乐目录（data_root/bgm，确保存在）
fn bgm_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = data_root(app).join("bgm");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建背景音乐目录失败: {e}"))?;
    Ok(dir)
}

/// 扩展名 → Content-Type（astralbgm 协议响应头）
fn bgm_mime(ext: &str) -> &'static str {
    match ext {
        "mp3" => "audio/mpeg",
        "mp4" | "m4a" | "aac" => "audio/mp4",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/ogg",
        "weba" | "webm" => "audio/webm",
        _ => "application/octet-stream",
    }
}

/// 按 uuid 前缀定位音乐文件（忽略扩展名）
fn bgm_find(dir: &std::path::Path, id: &str) -> Option<(std::path::PathBuf, String)> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if let Some(ext) = name.strip_prefix(&format!("{id}.")) {
            return Some((e.path(), ext.to_ascii_lowercase()));
        }
    }
    None
}

/// astralbgm:// 协议响应（磁盘直读；支持 Range 请求——Chromium 的
/// <audio> 对网络源坚持分段加载，200 全量会拒播；缺失 → 404）
fn bgm_response(dir: Option<&std::path::Path>, id: &str, range: Option<&str>) -> http::Response<Vec<u8>> {
    let mut builder = http::Response::builder()
        .header("Accept-Ranges", "bytes")
        .header("Cache-Control", "no-store, no-cache, must-revalidate, max-age=0");
    let Some((path, ext)) = dir.and_then(|d| bgm_find(d, id)) else {
        astral_core::api::simple::cmd_log(&format!(
            "bgm: 404 id={id} range={range:?} dir={dir:?}"
        ));
        return builder
            .status(http::StatusCode::NOT_FOUND)
            .header("Content-Type", "text/plain")
            .body(Vec::new())
            .unwrap();
    };
    let Ok(bytes) = std::fs::read(&path) else {
        astral_core::api::simple::cmd_log(&format!("bgm: read failed path={path:?}"));
        return builder.status(500).body(Vec::new()).unwrap();
    };
    builder = builder.header("Content-Type", bgm_mime(&ext));
    astral_core::api::simple::cmd_log(&format!(
        "bgm: 200 id={id} ext={ext} range={range:?} len={} ct={}",
        bytes.len(),
        bgm_mime(&ext)
    ));

    // Range: bytes=a-b（Chromium media 管线标准行为；b 可缺省 = 到末尾）
    if let Some(range) = range {
        if let Some(spec) = range.strip_prefix("bytes=") {
            let mut parts = spec.splitn(2, '-');
            let start: u64 = parts
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let end: u64 = parts
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .map(|e| e.min(bytes.len() as u64 - 1))
                .unwrap_or(bytes.len() as u64 - 1);
            if start <= end && (start as usize) < bytes.len() {
                let slice = bytes[start as usize..=(end as usize)].to_vec();
                return builder
                    .status(http::StatusCode::PARTIAL_CONTENT)
                    .header(
                        "Content-Range",
                        format!("bytes {}-{}/{}", start, end, bytes.len()),
                    )
                    .header("Content-Length", slice.len().to_string())
                    .body(slice)
                    .unwrap();
            }
            return builder
                .status(http::StatusCode::RANGE_NOT_SATISFIABLE)
                .header("Content-Range", format!("bytes */{}", bytes.len()))
                .body(Vec::new())
                .unwrap();
        }
    }
    builder
        .header("Content-Length", bytes.len().to_string())
        .body(bytes)
        .unwrap()
}

/// 开始一次音乐文件写入（ext 为小写扩展名；打断未完成的旧会话），返回生成的 uuid
#[tauri::command]
fn bgm_write_begin(app: tauri::AppHandle, ext: String) -> Result<String, String> {
    let ext = ext.to_ascii_lowercase();
    if !BGM_EXTS.contains(&ext.as_str()) {
        return Err(format!("不支持的音频格式: .{ext}"));
    }
    let dir = bgm_dir(&app)?;
    let id = uuid::Uuid::new_v4().to_string();
    let tmp = dir.join(format!("{id}.tmp"));
    let bgm_state = app.state::<BgmWriteState>();
    let mut guard = bgm_state.0.lock().map_err(|e| e.to_string())?;
    *guard = None; // 丢弃未完成的旧会话（句柄关闭）
    let file = std::fs::File::create(&tmp).map_err(|e| format!("创建临时文件失败: {e}"))?;
    *guard = Some(BgmWriteSession { id: id.clone(), ext, file, tmp });
    Ok(id)
}

/// 追加一块 base64 数据（前端按 1MB 分块）
#[tauri::command]
fn bgm_write_append(app: tauri::AppHandle, id: String, b64: String) -> Result<(), String> {
    use std::io::Write;
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.as_bytes())
        .map_err(|e| format!("base64 解码失败: {e}"))?;
    let bgm_state = app.state::<BgmWriteState>();
    let mut guard = bgm_state.0.lock().map_err(|e| e.to_string())?;
    let session = guard.as_mut().ok_or("音乐写入会话未开始")?;
    if session.id != id {
        return Err("音乐写入会话不匹配".to_string());
    }
    session
        .file
        .write_all(&bytes)
        .map_err(|e| format!("写入音乐数据失败: {e}"))?;
    Ok(())
}

/// 结束写入：落盘为 bgm/<id>.<ext>，返回 { id, ext, version }
#[tauri::command]
fn bgm_write_end(app: tauri::AppHandle, id: String) -> Result<serde_json::Value, String> {
    let bgm_state = app.state::<BgmWriteState>();
    let mut guard = bgm_state.0.lock().map_err(|e| e.to_string())?;
    let session = guard.take().ok_or("音乐写入会话未开始")?;
    if session.id != id {
        return Err("音乐写入会话不匹配".to_string());
    }
    let BgmWriteSession { id, ext, file, tmp } = session;
    drop(file); // 关闭句柄后再改名
    let final_path = bgm_dir(&app)?.join(format!("{id}.{ext}"));
    std::fs::rename(&tmp, &final_path).map_err(|e| format!("音乐文件落盘失败: {e}"))?;
    let version = std::fs::metadata(&final_path)
        .and_then(|m| m.modified())
        .map(|t| {
            t.duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        })
        .unwrap_or(0);
    Ok(serde_json::json!({ "id": id, "ext": ext, "version": version.to_string() }))
}

/// 删除音乐文件（按 uuid 前缀匹配任意扩展名）
#[tauri::command]
fn bgm_delete(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let dir = bgm_dir(&app)?;
    if let Some((path, _)) = bgm_find(&dir, &id) {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}


/// 探测到已在运行的实例（互斥量存在）则 SetEvent 唤醒其主窗口（show+focus）
/// 并返回 true。
#[cfg(target_os = "windows")]
fn wake_existing_instance() -> bool {
    use windows::core::w;
    use windows::Win32::System::Threading::{
        CreateEventW, OpenMutexW, SetEvent, SYNCHRONIZATION_ACCESS_RIGHTS,
    };
    unsafe {
        // OpenMutexW 而非 CreateMutexW + 错误码比对：windows 0.52 的 GetLastError
        // 只返回 Result<()>，取不到 ERROR_ALREADY_EXISTS。
        if OpenMutexW(
            SYNCHRONIZATION_ACCESS_RIGHTS(0x00100000), // SYNCHRONIZE
            false,
            w!("Global\\StellarisSingleInstanceMutex"),
        )
        .is_err()
        {
            return false;
        }
        if let Ok(ev) = CreateEventW(None, false, false, w!("Global\\StellarisShowWindowEvent")) {
            let _ = SetEvent(ev);
        }
    }
    true
}

/// 单实例保护（Windows）：探测到已有实例 → 唤醒其主窗口后直接退出，杜绝
/// 双进程双托盘图标与 EasyTier 端口互抢。
#[cfg(target_os = "windows")]
fn enforce_single_instance() {
    use windows::core::w;
    use windows::Win32::System::Threading::CreateMutexW;
    // --relaunch（崩溃恢复"重启应用"）：新实例等待旧进程退出释放互斥量，
    // 最长约 10 秒，避免重启时新实例被单实例保护直接拒绝。
    let relaunch = std::env::args().any(|a| a == "--relaunch");
    let attempts = if relaunch { 20 } else { 1 };
    for attempt in 0..attempts {
        if !wake_existing_instance() {
            break;
        }
        if attempt + 1 >= attempts {
            std::process::exit(0);
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    unsafe {
        let _ = CreateMutexW(None, true, w!("Global\\StellarisSingleInstanceMutex"));
    }
}

/// Android：把一条错误文本写入 logcat（tag: Stellaris）。桌面端无此函数。
#[cfg(target_os = "android")]
fn logcat_error(message: &str) {
    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(
            prio: i32,
            tag: *const std::os::raw::c_char,
            text: *const std::os::raw::c_char,
        ) -> i32;
    }
    let tag = b"Stellaris\0";
    if let Ok(text) = std::ffi::CString::new(message.replace('\0', " ")) {
        unsafe {
            __android_log_write(6, tag.as_ptr() as *const _, text.as_ptr());
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 第一件事：装上 panic 钩子。panic = "abort" 之下，之后任何一步的
    // unwrap / expect 失败都会先经过这里再终止进程，现场不至于完全丢失。
    install_panic_hook();

    // Linux / WebKitGTK：在部分显卡驱动与无 GPU 环境（虚拟机、远程会话）下，
    // DMABUF 渲染路径会导致窗口黑屏或渲染进程随机崩溃 —— Tauri 官方建议在
    // 进程最早期禁用。必须在 WebKit 初始化之前设置才生效。
    #[cfg(target_os = "linux")]
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");

    // Windows 下创建 Wintun TUN 适配器必须管理员权限。安装器虽以管理员
    // 安装（perMachine），但 RunAsUser 启动的应用本身是非提权的——
    // 没有这一步，连接房间时会确定性失败并提示“无法创建TUN”。
    // 必须在单实例保护之前：未提权实例先拉起提权副本并退出，
    // 否则它会占住互斥量让提权副本被当成第二实例拒绝。
    #[cfg(all(target_os = "windows", desktop))]
    {
        // 已有实例在运行（必然是提权的）：直接唤醒它，不必再弹一次 UAC
        if wake_existing_instance() {
            return;
        }
        if !astral_core::api::utils::check_sudo() {
            return;
        }
    }

    // 单实例保护必须在 Tauri 初始化之前（第二实例直接退出）
    #[cfg(target_os = "windows")]
    enforce_single_instance();

    // Tauri 3 的运行时必须显式选择：Builder::default() 是类型擦除的 DynRuntime，
    // 不选则 build 阶段直接返回 RuntimeNotConfigured（panic = abort → 闪退）。
    // 桌面与 Android 一律如此：mobile_entry_point 只生成 JNI 绑定，不会代选运行时。
    let builder = tauri::Builder::default().runtime(tauri_runtime_wry::Wry::default());

    builder
        .plugin(tauri_plugin_sql::Builder::default().build())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_vpn_service::init())
        .manage(CloseMinimizeState(std::sync::Mutex::new(true)))
        .manage(BgWriteState(std::sync::Mutex::new(None)))
        .manage(BgmWriteState(std::sync::Mutex::new(None)))
        /* 自定义背景协议：astralbg://localhost/bg → 磁盘上的当前背景文件。
         * 异步 + 独立线程读盘：百 MB 级 GIF 也不阻塞主线程/渲染。 */
        .register_asynchronous_uri_scheme_protocol("astralbg", |ctx, _request, responder| {
            let dir = data_root(ctx.app_handle());
            std::thread::spawn(move || {
                responder.respond(bg_response(Some(dir.as_path())));
            });
        })
        /* 背景音乐协议：astralbgm://localhost/<uuid> → 磁盘 bgm/<uuid>.<ext>。
         * 异步 + 独立线程读盘，不阻塞主线程/渲染；支持 Range（媒体管线必需）。
         * 注意：文件在 data/bgm/ 子目录（与 astralbg 根目录不同）。 */
        .register_asynchronous_uri_scheme_protocol("astralbgm", |ctx, request, responder| {
            let dir = data_root(ctx.app_handle()).join("bgm");
            let id = request
                .uri()
                .path()
                .trim_start_matches('/')
                .to_string();
            let range = request
                .headers()
                .get("range")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_string());
            std::thread::spawn(move || {
                responder.respond(bgm_response(Some(dir.as_path()), &id, range.as_deref()));
            });
        })
        .invoke_handler(tauri::generate_handler![
            commands::easytier_version,
            commands::frontend_log,
            commands::get_running_info,
            commands::get_running_info_for,
            commands::get_network_status,
            commands::get_network_status_for,
            commands::create_server,
            commands::create_server_with_id,
            commands::close_server,
            commands::close_server_for,
            commands::set_tun_fd,
            commands::get_firewall_status,
            commands::set_firewall_status,
            commands::get_all_interfaces_metrics,
            commands::set_interface_metric,
            commands::test_network_connectivity,
            commands::start_magic_wall,
            commands::stop_magic_wall,
            commands::add_magic_wall_rule,
            commands::remove_magic_wall_rule,
            commands::update_magic_wall_rule,
            commands::get_magic_wall_status,
            commands::tcp_ping,
            commands::has_npcap_driver,
            commands::set_startup,
            commands::remote_desktop_input,
            commands::open_external,
            commands::open_watch_window,
            commands::close_watch_window,
            commands::set_desktop_lyrics_enabled,
            commands::set_desktop_lyrics_click_through,
            commands::vpn_prepare,
            commands::vpn_start,
            commands::vpn_stop,
            commands::tun_capability_status,
            set_close_minimize,
            destroy_tray,
            bg_write_begin,
            bg_write_append,
            bg_write_end,
            custom_background_info,
            clear_custom_background,
            data_root_dir,
            frontend_heartbeat,
            last_crash_report,
            commands::optimize_memory,
            bgm_write_begin,
            bgm_write_append,
            bgm_write_end,
            bgm_delete,
            music_platform::music_login_start,
            music_platform::music_login_state,
            music_platform::music_logout,
            music_platform::music_status,
            music_platform::music_playlists,
            music_platform::music_playlist_tracks,
            music_platform::music_search,
            music_platform::music_play_url,
            music_platform::music_lyrics,
            room_social::room_social_start,
            room_social::room_social_stop,
            room_social::room_social_send,
            room_social::room_social_peers,
            room_social::music_stream_offer,
            room_social::local_music_stream_offer,
            room_social::room_file_write_begin,
            room_social::room_file_write_append,
            room_social::room_file_write_end,
            room_social::room_file_offer,
            room_social::room_file_download,
            room_social::room_music_stream_url,
            room_social::room_media_listener_start,
            room_social::room_media_send,
            media_controls::smtc_update,
            minecraft_lan::minecraft_lan_games,
        ])
        .setup(|app| {
            // SteamHelper 式崩溃快速恢复：前端 5s 心跳，停跳 30s 弹原生恢复窗
            recovery::start_watchdog(app.handle().clone());
            // panic 钩子（已在 run() 入口安装）从这一刻起把现场落进数据目录；
            // 同时把上一次运行留下的崩溃现场取走，供前端写进日志页。
            {
                let _ = PANIC_APP.set(app.handle().clone());
                let panic_log = data_root(app.handle()).join("astral-panic.log");
                let previous = std::fs::read_to_string(&panic_log)
                    .ok()
                    .map(|text| text.trim_end().to_string())
                    .filter(|text| !text.is_empty());
                let _ = std::fs::write(&panic_log, "");
                let _ = LAST_RUN_CRASH.set(previous);
            }

            // 预热 astral-core 的 tokio 运行时（曾在命令线程首次初始化时卡死）
            astral_core::api::simple::preinit_runtime();
            minecraft_lan::init();
            // 房间协作端口入站放行（提权后防火墙不再弹询问，见 room_social.rs）
            #[cfg(target_os = "windows")]
            room_social::ensure_firewall_rules();

                // --selftest：后端全链路自测（构建配置 -> create_server -> 核心启动检查），
                // 结果写入 %TEMP%\\astral-cmd.log 后自动退出。绕开 UI，用于确定性交付验证。
                if std::env::args().any(|a| a == "--selftest") {
                    std::thread::spawn(|| {
                        use astral_core::api::simple;
                        simple::cmd_log("selftest: 启动，2 秒后提交 create_server");
                        std::thread::sleep(std::time::Duration::from_secs(2));
                        let flag = simple::FlagsC {
                            default_protocol: "tcp".into(),
                            dev_name: "stellaris".into(),
                            enable_encryption: true,
                            enable_ipv6: false,
                            mtu: 1420,
                            latency_first: false,
                            enable_exit_node: false,
                            no_tun: true,
                            use_smoltcp: false,
                            relay_network_whitelist: "*".into(),
                            disable_p2p: false,
                            enable_udp_broadcast_relay: false,
                            relay_all_peer_rpc: false,
                            disable_udp_hole_punching: false,
                            disable_tcp_hole_punching: false,
                            multi_thread: false,
                            data_compress_algo: 1,
                            bind_device: false,
                            enable_kcp_proxy: false,
                            disable_kcp_input: false,
                            disable_relay_kcp: false,
                            proxy_forward_by_system: false,
                            accept_dns: false,
                            private_mode: false,
                            enable_quic_proxy: false,
                            disable_quic_input: false,
                            disable_sym_hole_punching: false,
                            tcp_whitelist: String::new(),
                            udp_whitelist: String::new(),
                            socks5_port: 0,
                        };
                        let _ = simple::create_server(
                            "selftest".into(),
                            true,
                            String::new(),
                            "astral-test".into(),
                            "astral-test".into(),
                            vec!["tcp://127.0.0.1:11010".into()],
                            vec![],
                            Vec::new(),
                            Vec::new(),
                            flag,
                        );
                        simple::cmd_log("selftest: create_server 已提交，等待核心启动");
                        std::thread::sleep(std::time::Duration::from_secs(8));
                        let running = simple::rt_block_on_is_running();
                        simple::cmd_log(&format!("selftest: is_easytier_running = {}", running));
                        simple::cmd_log("selftest: 结束，进程退出");
                        std::process::exit(if running { 0 } else { 1 });
                    });
                }

            // UDP 9999 日志桥（对应 Flutter LogCapture）
            commands::start_log_bridge(app.handle().clone());

            // 诊断开关：ASTRAL_DEVTOOLS=1 时打开 WebView2 DevTools（发布默认关闭）
            if std::env::var("ASTRAL_DEVTOOLS").as_deref() == Ok("1") {
                #[cfg(feature = "devtools")]
                if let Some(win) = app.get_webview_window("main") {
                    win.open_devtools();
                }
            }

			// 系统托盘（对应原版 tray_manager：显示主界面 / 隐藏托盘 / 退出）。
			// Linux 无托盘守护进程（部分 WM / 容器环境）时创建会失败：
			// 记录后继续启动，托盘只是辅助入口，不能让整个应用起不来。
			#[cfg(desktop)]
			if let Err(error) = setup_tray(app) {
				astral_core::api::simple::cmd_log(&format!("托盘初始化失败（忽略，继续启动）: {error}"));
			}

            // 单实例唤醒线程：第二实例 SetEvent → 显示+聚焦主窗口
            #[cfg(target_os = "windows")]
            {
                use windows::core::w;
                use windows::Win32::Foundation::WAIT_OBJECT_0;
                use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
                if let Ok(ev) = unsafe { CreateEventW(None, false, false, w!("Global\\StellarisShowWindowEvent")) } {
                    let handle = app.handle().clone();
                    std::thread::spawn(move || {
                        loop {
                            let r = unsafe { WaitForSingleObject(ev, INFINITE) };
                            if r != WAIT_OBJECT_0 {
                                break;
                            }
                            if let Some(win) = handle.get_webview_window("main") {
                                let _ = win.unminimize();
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
                    });
                }
            }

            // 只有开机启动且用户开启「启动时最小化」才隐藏；手动带 --autostart
            // 或未开启 minimize 时均正常显示窗口。
            let autostart = std::env::args().any(|a| a == "--autostart");
            let start_minimized = std::env::args().any(|a| a == "--minimized");
            if autostart && start_minimized {
                #[cfg(desktop)]
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // 关闭行为（对应 MainScreen.onWindowClose + closeMinimize 设置）
            #[cfg(desktop)]
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let state = app.state::<CloseMinimizeState>();
                let close_minimize = state.0.lock().map(|g| *g).unwrap_or(true);
                if close_minimize {
                    // 最小化到托盘：只隐藏窗口
                    let _ = window.hide();
                    api.prevent_close();
                }
                // 否则放行真正退出
            }
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|error| {
            // 启动失败不能静默退出：现场写进 panic 日志（下次启动经 last_crash_report
            // 回传到日志页），Android 上再打一行 logcat 便于 adb 排查。
            let message = format!("Stellaris 启动失败: {error}");
            #[cfg(target_os = "android")]
            logcat_error(&message);
            if let Some(app) = PANIC_APP.get() {
                let _ = std::fs::write(data_root(app).join("astral-panic.log"), format!("{message}\n"));
            }
            eprintln!("{message}");
            std::process::exit(1);
        });
}
