//! Storage view: sort and measure every file in a folder, like a file explorer.
//! Nothing is parsed, so this works on any folder, code or not.

use std::path::PathBuf;

use ark_scan::{ScanOptions, survey::Survey};

#[tauri::command]
pub async fn storage_survey(path: String) -> Result<Survey, String> {
    let root = PathBuf::from(&path);
    if !root.is_dir() {
        return Err(format!("{path} is not a folder"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        ark_scan::survey::survey(&root, &ScanOptions::default()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
