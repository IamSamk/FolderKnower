//! Connect FolderKnower's MCP server to an AI tool: work out the config entry for Claude
//! Desktop, Claude Code, Cursor, VS Code, Windsurf or Zed, merge it into the tool's config
//! file without touching other servers, and build install deep links where the tool has
//! them. Pure planning lives here so the CLI (`fknow connect`) and the desktop app share it.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use serde::Serialize;
use serde_json::{Map, Value, json};

/// The server name written into every config.
pub const SERVER_NAME: &str = "fknow";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tool {
    ClaudeDesktop,
    ClaudeCode,
    Cursor,
    Vscode,
    Windsurf,
    Zed,
}

pub const TOOLS: [Tool; 6] = [
    Tool::ClaudeDesktop,
    Tool::ClaudeCode,
    Tool::Cursor,
    Tool::Vscode,
    Tool::Windsurf,
    Tool::Zed,
];

impl Tool {
    pub fn id(self) -> &'static str {
        match self {
            Tool::ClaudeDesktop => "claude-desktop",
            Tool::ClaudeCode => "claude-code",
            Tool::Cursor => "cursor",
            Tool::Vscode => "vscode",
            Tool::Windsurf => "windsurf",
            Tool::Zed => "zed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tool::ClaudeDesktop => "Claude Desktop",
            Tool::ClaudeCode => "Claude Code",
            Tool::Cursor => "Cursor",
            Tool::Vscode => "VS Code",
            Tool::Windsurf => "Windsurf",
            Tool::Zed => "Zed",
        }
    }

    /// Parse a tool name, forgiving about case and separators (`VS Code`, `vs-code`, `code`).
    pub fn parse(s: &str) -> Option<Tool> {
        let k: String = s
            .to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        match k.as_str() {
            "claudedesktop" | "desktop" | "claude" => Some(Tool::ClaudeDesktop),
            "claudecode" | "cc" => Some(Tool::ClaudeCode),
            "cursor" => Some(Tool::Cursor),
            "vscode" | "code" | "copilot" => Some(Tool::Vscode),
            "windsurf" | "codeium" => Some(Tool::Windsurf),
            "zed" => Some(Tool::Zed),
            _ => None,
        }
    }
}

/// Where the entry goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// A file inside the repository, safe to commit and share (uses `fknow` from PATH).
    Project,
    /// The tool's own per-user config (uses an absolute command so GUI apps find it).
    User,
}

/// How the tool starts the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launcher {
    /// `fknow` on PATH.
    Bare,
    /// This binary's absolute path.
    Exe(PathBuf),
    /// `npx -y fknow`, for people who installed through npm.
    Npx,
}

impl Launcher {
    /// The launcher for a scope when the person did not choose: PATH for shared project
    /// files, this binary for user files. A binary that lives inside `node_modules` or an
    /// npx cache moves on upgrade, so those fall back to npx.
    pub fn default_for(scope: Scope) -> Launcher {
        if scope == Scope::Project {
            return Launcher::Bare;
        }
        match env::current_exe() {
            Ok(p) => {
                let s = p.to_string_lossy();
                if s.contains("node_modules") || s.contains("_npx") {
                    Launcher::Npx
                } else {
                    Launcher::Exe(p)
                }
            }
            Err(_) => Launcher::Bare,
        }
    }

    fn command_args(&self, repo_arg: &str) -> (String, Vec<String>) {
        let tail = |mut head: Vec<String>| {
            head.push("mcp".into());
            head.push(repo_arg.into());
            head
        };
        match self {
            Launcher::Bare => ("fknow".into(), tail(vec![])),
            Launcher::Exe(p) => (p.to_string_lossy().into_owned(), tail(vec![])),
            Launcher::Npx => {
                let mut head = vec!["-y".to_string(), "fknow".to_string()];
                if cfg!(windows) {
                    head.insert(0, "npx".into());
                    head.insert(0, "/c".into());
                    ("cmd".into(), tail(head))
                } else {
                    ("npx".into(), tail(head))
                }
            }
        }
    }
}

/// What connecting would do, before anything is written.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub tool: Tool,
    pub label: &'static str,
    /// The config file to write, when the tool has one we can edit safely.
    pub file: Option<PathBuf>,
    /// The whole file after the merge (`None` when there is no file to write).
    pub contents: Option<String>,
    /// True when the file already existed (a `.bak` copy is kept before it is changed).
    pub existing: bool,
    /// The entry on its own, to paste by hand.
    pub snippet: String,
    /// A one-click install link for tools that have one.
    pub deep_link: Option<String>,
    /// A shell command that does the same, for tools with a CLI.
    pub shell: Option<String>,
    /// What to do after writing, in one line.
    pub next: String,
}

fn home() -> Result<PathBuf, String> {
    dirs::home_dir().ok_or_else(|| "cannot find your home folder".to_string())
}

/// `%APPDATA%`-style per-user config root of the current OS.
fn config_root() -> Result<PathBuf, String> {
    dirs::config_dir().ok_or_else(|| "cannot find your config folder".to_string())
}

fn claude_desktop_file() -> Result<PathBuf, String> {
    // dirs::config_dir is %APPDATA% on Windows, ~/Library/Application Support on macOS
    // and ~/.config on Linux: exactly where Claude Desktop keeps its config.
    Ok(config_root()?
        .join("Claude")
        .join("claude_desktop_config.json"))
}

fn vscode_user_file() -> Result<PathBuf, String> {
    Ok(config_root()?.join("Code").join("User").join("mcp.json"))
}

/// Merge `entry` under `section.fknow` of an existing JSON config (or a new one).
/// Other servers and other top-level keys are kept; broken JSON is refused rather than
/// overwritten.
pub fn merge_entry(existing: Option<&str>, section: &str, entry: Value) -> Result<String, String> {
    let mut root = match existing.map(str::trim) {
        None | Some("") => Value::Object(Map::new()),
        Some(s) => serde_json::from_str::<Value>(s).map_err(|e| {
            format!("the existing file is not plain JSON ({e}); add the entry by hand instead")
        })?,
    };
    let obj = root
        .as_object_mut()
        .ok_or("the existing file is not a JSON object")?;
    let servers = obj
        .entry(section.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    servers
        .as_object_mut()
        .ok_or_else(|| format!("`{section}` in the existing file is not an object"))?
        .insert(SERVER_NAME.to_string(), entry);
    let mut out = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    out.push('\n');
    Ok(out)
}

fn read_existing(file: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(file) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", file.display())),
    }
}

fn pct(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn entry_json(command: &str, args: &[String], with_type: bool) -> Value {
    if with_type {
        json!({"type": "stdio", "command": command, "args": args})
    } else {
        json!({"command": command, "args": args})
    }
}

/// Plan the connection of `repo` to `tool`. Nothing is written; call [`apply`] for that.
pub fn plan(
    tool: Tool,
    repo: &Path,
    scope: Scope,
    launcher: Option<Launcher>,
) -> Result<Plan, String> {
    let repo = repo
        .canonicalize()
        .map_err(|e| format!("cannot open {}: {e}", repo.display()))?;
    let repo_abs = repo
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string();
    let launcher = launcher.unwrap_or_else(|| Launcher::default_for(scope));

    // Claude Desktop and Windsurf have no notion of a workspace: they need the path.
    // Project files that are committed use each tool's own workspace variable.
    let (file, section, repo_arg, typed): (Option<PathBuf>, &str, String, bool) = match tool {
        Tool::ClaudeDesktop => (
            Some(claude_desktop_file()?),
            "mcpServers",
            repo_abs.clone(),
            false,
        ),
        Tool::Windsurf => (
            Some(
                home()?
                    .join(".codeium")
                    .join("windsurf")
                    .join("mcp_config.json"),
            ),
            "mcpServers",
            repo_abs.clone(),
            false,
        ),
        Tool::Cursor => match scope {
            Scope::Project => (
                Some(repo.join(".cursor").join("mcp.json")),
                "mcpServers",
                "${workspaceFolder}".into(),
                false,
            ),
            Scope::User => (
                Some(home()?.join(".cursor").join("mcp.json")),
                "mcpServers",
                "${workspaceFolder}".into(),
                false,
            ),
        },
        Tool::Vscode => match scope {
            Scope::Project => (
                Some(repo.join(".vscode").join("mcp.json")),
                "servers",
                "${workspaceFolder}".into(),
                true,
            ),
            Scope::User => (
                Some(vscode_user_file()?),
                "servers",
                "${workspaceFolder}".into(),
                true,
            ),
        },
        Tool::ClaudeCode => match scope {
            Scope::Project => (
                Some(repo.join(".mcp.json")),
                "mcpServers",
                ".".into(),
                false,
            ),
            Scope::User => (None, "mcpServers", ".".into(), false),
        },
        // Zed's settings.json allows comments, so it is never rewritten.
        Tool::Zed => (None, "context_servers", repo_abs.clone(), false),
    };

    let (command, args) = launcher.command_args(&repo_arg);
    let entry = if tool == Tool::Zed {
        json!({"command": command, "args": args})
    } else {
        entry_json(&command, &args, typed)
    };
    let snippet = serde_json::to_string_pretty(&json!({ section: { SERVER_NAME: entry.clone() } }))
        .map_err(|e| e.to_string())?;

    let (contents, existing) = match &file {
        Some(f) => {
            let text = read_existing(f)?;
            let merged = merge_entry(text.as_deref(), section, entry.clone())?;
            (Some(merged), text.is_some())
        }
        None => (None, false),
    };

    let quoted: Vec<String> = args.iter().map(|a| shell_quote(a)).collect();
    let shell = match tool {
        Tool::ClaudeCode => {
            let s = if scope == Scope::User {
                " --scope user"
            } else {
                ""
            };
            Some(format!(
                "claude mcp add{s} {SERVER_NAME} -- {} {}",
                shell_quote(&command),
                quoted.join(" ")
            ))
        }
        Tool::Vscode => Some(format!(
            "code --add-mcp {}",
            shell_quote(
                &json!({"name": SERVER_NAME, "command": command, "args": args}).to_string()
            )
        )),
        _ => None,
    };

    let deep_link = match tool {
        Tool::Cursor => {
            let cfg = json!({"command": command, "args": args}).to_string();
            Some(format!(
                "cursor://anysphere.cursor-deeplink/mcp/install?name={SERVER_NAME}&config={}",
                pct(&base64(cfg.as_bytes()))
            ))
        }
        Tool::Vscode => {
            let cfg = json!({"name": SERVER_NAME, "command": command, "args": args}).to_string();
            Some(format!("vscode:mcp/install?{}", pct(&cfg)))
        }
        _ => None,
    };

    let next = match tool {
        Tool::ClaudeDesktop => "Quit Claude Desktop completely and open it again, then look for fknow under the tools icon.",
        Tool::ClaudeCode => "Start `claude` in the project and run /mcp to see fknow.",
        Tool::Cursor => "Open Cursor settings, MCP, and switch fknow on (reload the window if it is not listed).",
        Tool::Vscode => "Open the Command Palette, run MCP: List Servers, and start fknow; trust it when asked.",
        Tool::Windsurf => "Open Windsurf's Cascade panel, click the MCP icon, then Refresh.",
        Tool::Zed => "Paste the snippet into Zed's settings.json (Zed: Open Settings), then restart the agent panel.",
    }
    .to_string();

    Ok(Plan {
        tool,
        label: tool.label(),
        file,
        contents,
        existing,
        snippet,
        deep_link,
        shell,
        next,
    })
}

fn shell_quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:@=+,".contains(c))
    {
        s.to_string()
    } else if cfg!(windows) {
        format!("\"{}\"", s.replace('"', "\\\""))
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Write the planned file. An existing file is copied to `<name>.bak` first. Returns the
/// path written, or `None` when the plan has no file (paste the snippet instead).
pub fn apply(plan: &Plan) -> Result<Option<PathBuf>, String> {
    let (Some(file), Some(contents)) = (&plan.file, &plan.contents) else {
        return Ok(None);
    };
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    if plan.existing {
        let mut bak = file.as_os_str().to_owned();
        bak.push(".bak");
        fs::copy(file, PathBuf::from(bak))
            .map_err(|e| format!("cannot back up {}: {e}", file.display()))?;
    }
    let mut tmp = file.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, contents).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, file).map_err(|e| format!("cannot replace {}: {e}", file.display()))?;
    Ok(Some(file.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_keeps_other_servers_and_keys() {
        let old = r#"{"theme":"dark","mcpServers":{"other":{"command":"x"}}}"#;
        let out = merge_entry(Some(old), "mcpServers", json!({"command": "fknow"})).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["theme"], "dark");
        assert_eq!(v["mcpServers"]["other"]["command"], "x");
        assert_eq!(v["mcpServers"]["fknow"]["command"], "fknow");
    }

    #[test]
    fn merge_replaces_a_stale_fknow_entry() {
        let old = r#"{"mcpServers":{"fknow":{"command":"old"}}}"#;
        let out = merge_entry(Some(old), "mcpServers", json!({"command": "new"})).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["mcpServers"]["fknow"]["command"], "new");
    }

    #[test]
    fn merge_creates_from_nothing_or_empty() {
        for src in [None, Some(""), Some("  \n")] {
            let out = merge_entry(src, "servers", json!({"command": "fknow"})).unwrap();
            assert!(out.ends_with('\n'));
            let v: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(v["servers"]["fknow"]["command"], "fknow");
        }
    }

    #[test]
    fn merge_refuses_broken_or_wrong_shaped_json() {
        assert!(merge_entry(Some("{ // comment\n}"), "servers", json!({})).is_err());
        assert!(merge_entry(Some("[1]"), "servers", json!({})).is_err());
        assert!(merge_entry(Some(r#"{"servers": 3}"#), "servers", json!({})).is_err());
    }

    #[test]
    fn encoders_match_known_values() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(pct("a b{\"}"), "a%20b%7B%22%7D");
    }

    #[test]
    fn tool_names_are_forgiving() {
        assert_eq!(Tool::parse("VS Code"), Some(Tool::Vscode));
        assert_eq!(Tool::parse("claude-desktop"), Some(Tool::ClaudeDesktop));
        assert_eq!(Tool::parse("Claude_Code"), Some(Tool::ClaudeCode));
        assert_eq!(Tool::parse("emacs"), None);
    }

    #[test]
    fn project_plans_use_workspace_variables_and_user_plans_use_paths() {
        let dir = env::temp_dir().join("fk-connect-test");
        fs::create_dir_all(&dir).unwrap();
        let p = plan(Tool::Vscode, &dir, Scope::Project, Some(Launcher::Bare)).unwrap();
        assert!(p.snippet.contains("${workspaceFolder}"));
        assert!(p.snippet.contains("\"type\": \"stdio\""));
        assert!(
            p.deep_link
                .as_deref()
                .unwrap()
                .starts_with("vscode:mcp/install?")
        );
        let d = plan(Tool::ClaudeDesktop, &dir, Scope::User, Some(Launcher::Bare)).unwrap();
        assert!(!d.snippet.contains("${workspaceFolder}"));
        assert!(d.file.unwrap().ends_with("claude_desktop_config.json"));
        let z = plan(Tool::Zed, &dir, Scope::User, Some(Launcher::Bare)).unwrap();
        assert!(z.file.is_none() && z.contents.is_none());
        let c = plan(Tool::Cursor, &dir, Scope::Project, Some(Launcher::Bare)).unwrap();
        assert!(
            c.deep_link
                .unwrap()
                .starts_with("cursor://anysphere.cursor-deeplink/mcp/install?name=fknow&config=")
        );
    }

    #[test]
    fn apply_writes_and_backs_up() {
        let dir = env::temp_dir().join("fk-connect-apply");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let p = plan(Tool::ClaudeCode, &dir, Scope::Project, Some(Launcher::Bare)).unwrap();
        assert!(!p.existing);
        let f = apply(&p).unwrap().unwrap();
        assert!(f.ends_with(".mcp.json"));
        let again = plan(Tool::ClaudeCode, &dir, Scope::Project, Some(Launcher::Bare)).unwrap();
        assert!(again.existing);
        apply(&again).unwrap();
        assert!(dir.join(".mcp.json.bak").exists());
    }
}
