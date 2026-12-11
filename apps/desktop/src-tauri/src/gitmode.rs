//! Git mode for the desktop app: branches, tags, remote address, compare of two commits
//! and cherry-pick. A thin layer over `ark_core::gitmode`; see there for the rules.

use std::path::PathBuf;

use ark_core::{
    ark_schema::SystemArchitectureGraph,
    gitmode::{self, Compare, Picked, Refs, Stable},
    history::{self, Commit, Score},
};

fn root_of(root: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(root);
    if p.is_dir() {
        Ok(p)
    } else {
        Err(format!("{root} is not a folder"))
    }
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitInfo {
    refs: Refs,
    remote: Option<String>,
    /// The remote's web page, when the host is a known one.
    web: Option<String>,
}

/// Branches, tags and the remote address. Errors when the folder is not a Git checkout.
#[tauri::command]
pub async fn git_info(root: String) -> Result<GitInfo, String> {
    let root = root_of(&root)?;
    blocking(move || {
        let refs = gitmode::refs(&root)?;
        let remote = gitmode::remote(&root);
        let web = remote.as_deref().and_then(gitmode::web_page);
        Ok(GitInfo { refs, remote, web })
    })
    .await
}

/// A branch's commits, with the stable marks and the scores already known.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    commits: Vec<Commit>,
    scores: Vec<Score>,
    stable: Vec<Stable>,
}

#[tauri::command]
pub async fn git_branch(root: String, name: String, limit: usize) -> Result<Branch, String> {
    let root = root_of(&root)?;
    blocking(move || {
        let commits = gitmode::log_of(&root, &name, limit)?;
        let scores = history::known_scores(&root, &commits);
        let stable = gitmode::stable(&commits, &gitmode::refs(&root)?, &scores);
        Ok(Branch {
            commits,
            scores,
            stable,
        })
    })
    .await
}

/// Both versions and what changed between them. `base` empty: the head's first parent.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compared {
    before: SystemArchitectureGraph,
    after: SystemArchitectureGraph,
    compare: Compare,
}

#[tauri::command]
pub async fn git_compare(
    root: String,
    base: Option<String>,
    head: String,
) -> Result<Compared, String> {
    let root = root_of(&root)?;
    blocking(move || {
        let base = base.filter(|b| !b.is_empty());
        let (before, after, compare) = gitmode::compare(&root, base.as_deref(), &head)?;
        Ok(Compared {
            before,
            after,
            compare,
        })
    })
    .await
}

/// Store the remote address (never contacted).
#[tauri::command]
pub async fn git_set_remote(root: String, url: String) -> Result<(), String> {
    let root = root_of(&root)?;
    blocking(move || gitmode::set_remote(&root, &url)).await
}

/// What picking a commit would change. Changes nothing.
#[tauri::command]
pub async fn git_pick_preview(root: String, sha: String) -> Result<Compare, String> {
    let root = root_of(&root)?;
    blocking(move || gitmode::pick_preview(&root, &sha)).await
}

/// Pick a commit onto a new branch. `confirmed` is true only after the person pressed
/// the confirm button for this commit.
#[tauri::command]
pub async fn git_pick_apply(root: String, sha: String, confirmed: bool) -> Result<Picked, String> {
    let root = root_of(&root)?;
    blocking(move || gitmode::pick_apply(&root, &sha, confirmed)).await
}
