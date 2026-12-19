mod discovery;
mod import;
mod models;
mod store;

use std::fs;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use models::{
    BrowserSource, HistoryPage, HistoryQuery, ImportSummary, Stats,
};
use store::Store;

fn data_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|err| format!("无法获取应用数据目录: {err}"))?;
    fs::create_dir_all(&dir)
        .map_err(|err| format!("无法创建应用数据目录 {}: {err}", dir.display()))?;
    Ok(dir.join("pathkeep_lite.db"))
}

fn open_store(app: &AppHandle) -> Result<Store, String> {
    Store::open(&data_path(app)?)
}

#[tauri::command]
fn scan_sources(app: AppHandle) -> Result<Vec<BrowserSource>, String> {
    let store = open_store(&app)?;
    let stats = store.source_stats()?;
    let discovered = discovery::discover_sources();

    let sources = discovered
        .into_iter()
        .map(|source| {
            let stat = stats.get(&source.id);
            BrowserSource {
                id: source.id,
                browser: source.browser,
                profile: source.profile,
                db_path: source.db_path,
                imported_count: stat.map(|value| value.imported_count).unwrap_or(0),
                last_import_ms: stat.and_then(|value| value.last_import_ms),
            }
        })
        .collect();

    Ok(sources)
}

#[tauri::command]
fn import_browser_history(app: AppHandle) -> Result<ImportSummary, String> {
    let path = data_path(&app)?;
    let mut store = Store::open(&path)?;
    let discovered = discovery::discover_sources();
    let temp_root = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("import-tmp");

    Ok(import::import_all(&mut store, &discovered, &temp_root))
}

#[tauri::command]
fn search_history(app: AppHandle, request: HistoryQuery) -> Result<HistoryPage, String> {
    let store = open_store(&app)?;
    store.search(&request)
}

#[tauri::command]
fn get_stats(app: AppHandle) -> Result<Stats, String> {
    let store = open_store(&app)?;
    store.stats()
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    open_url_in_default_browser(&url)
}

fn normalize_external_url(url: &str) -> Result<&str, String> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err("仅支持打开 http 或 https 链接".to_string());
    }
    if trimmed.chars().any(|ch| ch.is_control()) {
        return Err("链接包含无效控制字符".to_string());
    }
    Ok(trimmed)
}

#[cfg(windows)]
fn open_url_in_default_browser(url: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let target = normalize_external_url(url)?;
    let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let target: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (result as isize) <= 32 {
        Err("无法调用系统默认浏览器".to_string())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn open_url_in_default_browser(_url: &str) -> Result<(), String> {
    Err("PathKeep Lite 仅支持 Windows".to_string())
}

#[tauri::command]
fn clear_local_index(app: AppHandle) -> Result<(), String> {
    let store = open_store(&app)?;
    store.clear()
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            scan_sources,
            import_browser_history,
            search_history,
            get_stats,
            clear_local_index,
            open_external_url
        ])
        .run(tauri::generate_context!())
        .expect("PathKeep Lite 启动失败");
}
