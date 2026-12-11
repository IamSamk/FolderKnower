//! Connect FolderKnower's MCP server to an AI tool (Claude Desktop, Cursor, VS Code, ...).
//! The planning and file merging live in `ark_core::connect`; this is the thin bridge.

use std::path::PathBuf;

use ark_core::connect::{self, Plan, Scope, Tool};

fn parse(tool: &str, global: bool, root: &str) -> Result<(Tool, Scope, PathBuf), String> {
    let t = Tool::parse(tool).ok_or_else(|| format!("unknown tool {tool}"))?;
    let root = PathBuf::from(root);
    if !root.is_dir() {
        return Err(format!("{} is not a folder", root.display()));
    }
    Ok((t, if global { Scope::User } else { Scope::Project }, root))
}

/// What connecting would write, without writing it.
#[tauri::command]
pub fn connect_plan(tool: String, root: String, global: bool) -> Result<Plan, String> {
    let (t, scope, root) = parse(&tool, global, &root)?;
    connect::plan(t, &root, scope, None)
}

/// Write the config entry; returns every file written (none for Zed: paste the snippet).
#[tauri::command]
pub fn connect_apply(tool: String, root: String, global: bool) -> Result<Vec<String>, String> {
    let (t, scope, root) = parse(&tool, global, &root)?;
    let plan = connect::plan(t, &root, scope, None)?;
    Ok(connect::apply(&plan)?
        .into_iter()
        .map(|p| p.display().to_string())
        .collect())
}

/// The AI tools that have used this project's MCP server (from `.fknow/clients.json`).
#[tauri::command]
pub fn connect_status(root: String) -> Vec<connect::ClientSeen> {
    connect::clients(&PathBuf::from(root))
}

/// Open a tool's one-click MCP install link. Only the two known install links are allowed.
#[tauri::command]
pub fn connect_open_link(url: String) -> Result<(), String> {
    let ok = url.starts_with("cursor://anysphere.cursor-deeplink/mcp/install?")
        || url.starts_with("vscode:mcp/install?");
    if !ok
        || url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '"')
    {
        return Err("not an MCP install link".into());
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
