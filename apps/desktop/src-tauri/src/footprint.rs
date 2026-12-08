//! Measure the folders the footprint lists, on this computer. Only folders that belong
//! to the analyzed project (its own app data, caches, model downloads, dev folders) are
//! sent here; shared folders like the whole temp directory are never walked.

use std::path::Path;

use ark_core::footprint::{measure, resolve_path};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measured {
    pub path: String,
    /// The folder as found on this computer, when it exists.
    pub resolved: Option<String>,
    pub bytes: Option<u64>,
    /// The walk hit its file budget, so `bytes` is a lower bound.
    pub partial: bool,
}

#[tauri::command]
pub async fn footprint_measure(root: String, paths: Vec<String>) -> Vec<Measured> {
    tauri::async_runtime::spawn_blocking(move || {
        let project = Path::new(&root);
        paths
            .into_iter()
            .take(64)
            .map(|path| {
                let r = resolve_path(&path, project);
                let m = r.as_deref().and_then(|p| measure(p, 200_000));
                Measured {
                    resolved: r.filter(|p| p.exists()).map(|p| p.display().to_string()),
                    bytes: m.map(|x| x.0),
                    partial: m.is_some_and(|x| x.1),
                    path,
                }
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}
