//! Git history for the Diagrams tab: list commits, and load an earlier version's graph
//! with what changed from it to the open map. Read-only; see `ark_core::history`.

use std::path::PathBuf;

use ark_core::{
    ark_schema::SystemArchitectureGraph,
    history::{self, Commit, GraphDiff},
};

fn root_of(root: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(root);
    if p.is_dir() {
        Ok(p)
    } else {
        Err(format!("{root} is not a folder"))
    }
}

#[tauri::command]
pub async fn git_log(root: String, limit: usize) -> Result<Vec<Commit>, String> {
    let root = root_of(&root)?;
    tauri::async_runtime::spawn_blocking(move || history::log(&root, limit))
        .await
        .map_err(|e| e.to_string())?
}

/// An earlier version's graph and what changed from it to `now` (the open map).
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    graph: SystemArchitectureGraph,
    diff: GraphDiff,
}

#[tauri::command]
pub async fn graph_at(
    root: String,
    sha: String,
    now: SystemArchitectureGraph,
) -> Result<Version, String> {
    let root = root_of(&root)?;
    tauri::async_runtime::spawn_blocking(move || {
        let graph = history::graph_at(&root, &sha)?;
        let diff = history::diff(&graph, &now);
        Ok(Version { graph, diff })
    })
    .await
    .map_err(|e| e.to_string())?
}
