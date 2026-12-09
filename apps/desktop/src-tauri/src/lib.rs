//! Tauri shell: exposes the offline indexer, confined source reads, the ontology
//! catalogue and the optional local-model layer to the UI.

mod ai;
mod footprint;
mod history;
mod preview;
mod proposals;
mod run;
mod slm;
mod telemetry;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use ark_core::{Options, Progress, RunStats, analyze as run_analyze, ark_schema};
use ark_schema::{SystemArchitectureGraph, TierLabel};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AnalyzeResult {
    graph: SystemArchitectureGraph,
    stats: RunStats,
    root: String,
}

#[tauri::command]
async fn analyze(
    app: AppHandle,
    path: String,
    overrides: Option<BTreeMap<String, TierLabel>>,
) -> Result<AnalyzeResult, String> {
    let root = PathBuf::from(&path);
    if !root.is_dir() {
        return Err(format!("{path} is not a folder"));
    }
    let opts = Options {
        overrides: overrides.unwrap_or_default(),
        ..Options::default()
    };
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let progress = |p: Progress| {
            let _ = app2.emit("analyze-progress", p);
        };
        run_analyze(&root, &opts, &progress)
            .map(|(graph, stats)| AnalyzeResult {
                graph,
                stats,
                root: root.to_string_lossy().into_owned(),
            })
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Resolve `rel` inside `root`, refusing anything that escapes it.
fn confined(root: &str, rel: &str) -> Result<PathBuf, String> {
    let root = Path::new(root)
        .canonicalize()
        .map_err(|e| format!("root: {e}"))?;
    let full = root
        .join(rel)
        .canonicalize()
        .map_err(|e| format!("{rel}: {e}"))?;
    if !full.starts_with(&root) {
        return Err("path escapes the analysed folder".to_owned());
    }
    Ok(full)
}

#[tauri::command]
fn read_source(root: String, path: String) -> Result<String, String> {
    let full = confined(&root, &path)?;
    let meta = std::fs::metadata(&full).map_err(|e| e.to_string())?;
    if meta.len() > 4 * 1024 * 1024 {
        return Err("file too large to preview".to_owned());
    }
    let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Concept {
    id: String,
    layer: ark_schema::OntologyLayer,
    concept: String,
    explain: String,
}

#[tauri::command]
fn ontology_catalog() -> Vec<Concept> {
    ark_ontology::Ontology::load()
        .rules
        .into_iter()
        .map(|r| Concept {
            id: r.id,
            layer: r.layer,
            concept: r.concept,
            explain: r.explain,
        })
        .collect()
}

#[tauri::command]
fn export_json(path: String, graph: SystemArchitectureGraph) -> Result<(), String> {
    let json = ark_schema::to_canonical_json(&graph).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

/// Write a downloaded diagram (PNG or SVG bytes) to a path the user picked in the save dialog.
#[tauri::command]
fn save_bytes(path: String, data: Vec<u8>) -> Result<(), String> {
    let ext = std::path::Path::new(&path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if !matches!(ext.as_deref(), Some("png" | "svg")) {
        return Err("only .png and .svg files can be saved".into());
    }
    std::fs::write(path, data).map_err(|e| e.to_string())
}

/// Open a documentation link in the default browser. Only plain https links are accepted.
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("only https links can be opened".into());
    }
    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", &url])
        .status();
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(&url).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = std::process::Command::new("xdg-open").arg(&url).status();
    status.map(|_| ()).map_err(|e| e.to_string())
}

/// Markdown digest of the graph for the clipboard.
#[tauri::command]
fn export_markdown(graph: SystemArchitectureGraph) -> String {
    ark_core::export::markdown(&graph)
}

/// Update info returned to the frontend.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateInfo {
    version: String,
    current_version: String,
    body: Option<String>,
    date: Option<String>,
}

/// Download progress pushed to the UI as `update://progress`.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateProgress {
    downloaded: u64,
    total: Option<u64>,
    done: bool,
}

/// Check the signed `latest.json` on GitHub Releases. `null` when up to date.
#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    let updater = app.updater_builder().build().map_err(|e| e.to_string())?;
    Ok(updater
        .check()
        .await
        .map_err(|e| e.to_string())?
        .map(|u| UpdateInfo {
            version: u.version.clone(),
            current_version: u.current_version.clone(),
            body: u.body.clone(),
            date: u.date.map(|d| d.to_string()),
        }))
}

/// Download (signature-verified by the plugin), install, then relaunch.
/// Progress is streamed to the UI so the pop-up can draw a real bar.
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    let updater = app.updater_builder().build().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Ok(());
    };
    let mut downloaded: u64 = 0;
    let progress = app.clone();
    let finished = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = progress.emit(
                    "update://progress",
                    UpdateProgress {
                        downloaded,
                        total,
                        done: false,
                    },
                );
            },
            move || {
                let _ = finished.emit(
                    "update://progress",
                    UpdateProgress {
                        downloaded: 0,
                        total: None,
                        done: true,
                    },
                );
            },
        )
        .await
        .map_err(|e| e.to_string())?;
    // Windows: the NSIS installer already closed the app. macOS/Linux: relaunch.
    app.restart();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(ai::AiState::default())
        .manage(telemetry::TelemetryState::default())
        .manage(run::RunState::default())
        .invoke_handler(tauri::generate_handler![
            analyze,
            read_source,
            ontology_catalog,
            export_json,
            save_bytes,
            open_url,
            export_markdown,
            check_update,
            install_update,
            slm::slm_status,
            slm::slm_explain,
            slm::slm_choose,
            slm::slm_classify,
            ai::ai_status,
            ai::ai_install,
            ai::ai_remove,
            ai::ai_link,
            ai::ai_find,
            ai::ai_requirements,
            ai::ai_start_narrator,
            ai::ai_decide,
            telemetry::telemetry_system,
            telemetry::telemetry_processes,
            telemetry::telemetry_process,
            telemetry::telemetry_find,
            telemetry::telemetry_runtimes,
            run::run_detect,
            run::run_start,
            run::run_status,
            run::run_stop,
            run::run_ports,
            run::run_containers,
            preview::preview_detect,
            preview::preview_load,
            preview::preview_clear,
            preview::preview_capture,
            preview::inspect_open,
            footprint::footprint_measure,
            proposals::proposals_list,
            proposals::proposal_accept,
            proposals::proposal_reject,
            proposals::request_create,
            proposals::requests_list,
            proposals::request_close,
            proposals::expectations_check,
            proposals::where_would_this_go,
            history::git_log,
            history::graph_at,
            history::git_scores,
            history::score_at,
        ])
        .build(tauri::generate_context!())
        .expect("error while building FolderKnower");
    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            handle.state::<ai::AiState>().shutdown();
        }
    });
}
