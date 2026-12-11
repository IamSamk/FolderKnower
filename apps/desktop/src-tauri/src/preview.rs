//! Live UI map: detect the viewable frontend, crop its rendered elements in a headless
//! browser, and open a page in an inspect window. Crops are cached per project in the app
//! cache dir, never in the user's repository.

use std::{
    net::{SocketAddr, TcpStream},
    path::PathBuf,
    time::Duration,
};

use ark_preview::{FrontendTarget, PreviewSet, UiRef};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detected {
    pub targets: Vec<TargetRow>,
    pub browser: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetRow {
    #[serde(flatten)]
    pub target: FrontendTarget,
    /// Absolute folder, for the runner.
    pub cwd: String,
    /// Something answers on the target's port right now.
    pub listening: bool,
    pub url: String,
}

fn listening(port: u16) -> bool {
    let a: SocketAddr = ([127, 0, 0, 1], port).into();
    TcpStream::connect_timeout(&a, Duration::from_millis(150)).is_ok()
}

#[tauri::command]
pub fn preview_detect(root: String) -> Detected {
    let root = PathBuf::from(root);
    let targets = ark_preview::detect(&root)
        .into_iter()
        .map(|t| TargetRow {
            cwd: root.join(&t.dir).to_string_lossy().into_owned(),
            listening: listening(t.port),
            url: format!("http://localhost:{}", t.port),
            target: t,
        })
        .collect();
    Detected {
        targets,
        browser: ark_preview::cdp::find_browser().map(|p| p.display().to_string()),
    }
}

fn cache_path(app: &AppHandle, root: &str) -> Result<PathBuf, String> {
    let dir = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    Ok(ark_preview::cache_file(&dir, std::path::Path::new(root)))
}

#[tauri::command]
pub fn preview_load(app: AppHandle, root: String) -> Option<PreviewSet> {
    let p = cache_path(&app, &root).ok()?;
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

#[tauri::command]
pub fn preview_clear(app: AppHandle, root: String) -> Result<(), String> {
    let p = cache_path(&app, &root)?;
    if p.is_file() {
        std::fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Open the pages of a running frontend, crop every element, cache the result.
/// `pages` empty: `/` plus static client routes of `dir`.
#[tauri::command]
pub async fn preview_capture(
    app: AppHandle,
    root: String,
    dir: String,
    url: String,
    pages: Vec<String>,
    ui: Vec<UiRef>,
) -> Result<PreviewSet, String> {
    if !ark_preview::is_local(&url) {
        return Err("Only pages on this computer (localhost) can be opened.".into());
    }
    let cache = cache_path(&app, &root)?;
    let _ = app.emit(
        "preview-progress",
        serde_json::json!({ "page": "Opening a headless browser…", "index": -1, "total": 0 }),
    );
    tauri::async_runtime::spawn_blocking(move || {
        let rootp = PathBuf::from(&root);
        let pages = if pages.is_empty() {
            let t = ark_preview::detect(&rootp)
                .into_iter()
                .find(|t| t.dir == dir)
                .ok_or("That frontend is no longer in the project.")?;
            ark_preview::client_routes(&rootp, &t, 12)
        } else {
            pages
        };
        let set = ark_preview::capture(&url, &pages, &ui, |i, n| {
            let _ = app.emit(
                "preview-progress",
                serde_json::json!({ "page": pages[i], "index": i, "total": n }),
            );
        })
        .map_err(|e| e.to_string())?;
        if let Some(d) = cache.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&cache, serde_json::to_string(&set).unwrap_or_default());
        Ok(set)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Open `url` in an inspect window: hover shows tag, size and source line; a click is sent
/// to the main window as `inspect-pick`. The page gets no app permissions: picks arrive as a
/// blocked navigation to `folderknower.pick`.
#[tauri::command]
pub fn inspect_open(app: AppHandle, url: String) -> Result<(), String> {
    if !ark_preview::is_local(&url) {
        return Err("Only pages on this computer (localhost) can be inspected.".into());
    }
    let parsed: tauri::Url = url.parse().map_err(|e| format!("{e}"))?;
    if let Some(w) = app.get_webview_window("inspect") {
        let _ = w.navigate(parsed);
        let _ = w.set_focus();
        return Ok(());
    }
    let handle = app.clone();
    WebviewWindowBuilder::new(&app, "inspect", WebviewUrl::External(parsed))
        .title("FolderKnower · Inspect")
        .inner_size(1180.0, 820.0)
        .initialization_script(ark_preview::INSPECT_JS)
        .on_navigation(move |u| {
            if u.host_str() == Some("folderknower.pick") {
                let q: serde_json::Map<String, serde_json::Value> = u
                    .query_pairs()
                    .map(|(k, v)| (k.into_owned(), serde_json::Value::String(v.into_owned())))
                    .collect();
                let _ = handle.emit_to("main", "inspect-pick", q);
                if let Some(m) = handle.get_webview_window("main") {
                    let _ = m.set_focus();
                }
                return false;
            }
            // Stay on this computer.
            ark_preview::is_local(u.as_str()) || u.scheme() == "about"
        })
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}
