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

/// Another config file written alongside the main one.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtraFile {
    pub file: PathBuf,
    pub contents: String,
    pub existing: bool,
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
    /// More config files of the same tool that are in use on this computer (Claude Desktop
    /// from the Microsoft Store keeps its own copy); each is written too.
    pub extra: Vec<ExtraFile>,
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

/// Every Claude Desktop config location that is in use, the one to show first leading.
/// `roaming` is `%APPDATA%` (`~/Library/Application Support`, `~/.config`); `local` is
/// `%LOCALAPPDATA%` on Windows, where the Microsoft Store build keeps a private copy of
/// the Roaming folder under `Packages\Claude_*\LocalCache\Roaming`. A location counts as
/// in use when its `Claude` folder exists; with none, the standard path is used.
fn claude_desktop_candidates(roaming: &Path, local: Option<&Path>) -> Vec<PathBuf> {
    let name = "claude_desktop_config.json";
    let mut found = Vec::new();
    if let Some(local) = local
        && let Ok(rd) = fs::read_dir(local.join("Packages"))
    {
        let mut pkgs: Vec<PathBuf> = rd
            .filter_map(Result::ok)
            .filter(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                n.starts_with("Claude_") || n.contains(".Claude_")
            })
            .map(|e| e.path())
            .collect();
        pkgs.sort();
        for pkg in pkgs {
            let dir = pkg.join("LocalCache").join("Roaming").join("Claude");
            if dir.is_dir() {
                found.push(dir.join(name));
            }
        }
    }
    let std_dir = roaming.join("Claude");
    if std_dir.is_dir() || found.is_empty() {
        found.push(std_dir.join(name));
    }
    found
}

fn claude_desktop_files() -> Result<Vec<PathBuf>, String> {
    let local = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    Ok(claude_desktop_candidates(&config_root()?, local.as_deref()))
}

fn vscode_user_file() -> Result<PathBuf, String> {
    Ok(config_root()?.join("Code").join("User").join("mcp.json"))
}

/// Merge `entry` under `section.fknow` of an existing JSON config (or a new one).
/// Other servers and other top-level keys are kept; broken JSON is refused rather than
/// overwritten.
pub fn merge_entry(existing: Option<&str>, section: &str, entry: Value) -> Result<String, String> {
    let cleaned = existing.map(strip_jsonc);
    let mut root = match cleaned.as_deref().map(str::trim) {
        None | Some("") => Value::Object(Map::new()),
        Some(s) => serde_json::from_str::<Value>(s).map_err(|e| {
            format!(
                "the existing file is not valid JSON even when comments and trailing commas are \
                 allowed ({e}); add the entry by hand instead"
            )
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

/// Turn JSONC (what VS Code, Cursor and Zed accept) into plain JSON: drop a byte-order
/// mark, `//` and `/* */` comments and trailing commas, leaving strings untouched.
pub fn strip_jsonc(src: &str) -> String {
    let c: Vec<char> = src.trim_start_matches('\u{feff}').chars().collect();
    let mut out = String::with_capacity(c.len());
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '"' => {
                out.push('"');
                i += 1;
                while i < c.len() {
                    out.push(c[i]);
                    if c[i] == '\\' && i + 1 < c.len() {
                        out.push(c[i + 1]);
                        i += 2;
                        continue;
                    }
                    i += 1;
                    if c[i - 1] == '"' {
                        break;
                    }
                }
            }
            '/' if c.get(i + 1) == Some(&'/') => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            '/' if c.get(i + 1) == Some(&'*') => {
                i += 2;
                while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) {
                    i += 1;
                }
                i += 2;
                out.push(' ');
            }
            ',' => {
                let mut j = i + 1;
                loop {
                    while j < c.len() && c[j].is_whitespace() {
                        j += 1;
                    }
                    if c.get(j) == Some(&'/') && c.get(j + 1) == Some(&'/') {
                        while j < c.len() && c[j] != '\n' {
                            j += 1;
                        }
                    } else if c.get(j) == Some(&'/') && c.get(j + 1) == Some(&'*') {
                        j += 2;
                        while j < c.len() && !(c[j] == '*' && c.get(j + 1) == Some(&'/')) {
                            j += 1;
                        }
                        j += 2;
                    } else {
                        break;
                    }
                }
                if !matches!(c.get(j), Some('}' | ']')) {
                    out.push(',');
                }
                i += 1;
            }
            ch => {
                out.push(ch);
                i += 1;
            }
        }
    }
    out
}

fn read_existing(file: &Path) -> Result<Option<String>, String> {
    let bytes = match fs::read(file) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot read {}: {e}", file.display())),
    };
    // PowerShell's `>` writes UTF-16 with a byte-order mark; read that too.
    if let [a, b, rest @ ..] = bytes.as_slice()
        && ((*a, *b) == (0xFF, 0xFE) || (*a, *b) == (0xFE, 0xFF))
    {
        let le = *a == 0xFF;
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|p| {
                if le {
                    u16::from_le_bytes([p[0], p[1]])
                } else {
                    u16::from_be_bytes([p[0], p[1]])
                }
            })
            .collect();
        return String::from_utf16(&units)
            .map(Some)
            .map_err(|_| format!("{} is not valid text", file.display()));
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| format!("{} is not valid UTF-8 text", file.display()))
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
    let mut extra_paths: Vec<PathBuf> = Vec::new();
    let (file, section, repo_arg, typed): (Option<PathBuf>, &str, String, bool) = match tool {
        Tool::ClaudeDesktop => {
            let mut all = claude_desktop_files()?;
            let first = all.remove(0);
            extra_paths = all;
            (Some(first), "mcpServers", repo_abs.clone(), false)
        }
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
    let mut extra = Vec::new();
    for f in extra_paths {
        let text = read_existing(&f)?;
        extra.push(ExtraFile {
            contents: merge_entry(text.as_deref(), section, entry.clone())?,
            existing: text.is_some(),
            file: f,
        });
    }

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
        Tool::ClaudeDesktop => "Quit Claude Desktop completely (right-click its tray icon, Quit; closing the window is not enough), open it again, then look for fknow under the + button, Connectors.",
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
        extra,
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

fn write_one(file: &Path, contents: &str, existing: bool) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    if existing {
        let mut bak = file.as_os_str().to_owned();
        bak.push(".bak");
        fs::copy(file, PathBuf::from(bak))
            .map_err(|e| format!("cannot back up {}: {e}", file.display()))?;
    }
    let mut tmp = file.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, contents).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, file).map_err(|e| format!("cannot replace {}: {e}", file.display()))
}

/// Write the planned files (the main one and any extras). Each existing file is copied to
/// `<name>.bak` first. Returns every path written; empty when the plan has no file (paste
/// the snippet instead).
pub fn apply(plan: &Plan) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    if let (Some(file), Some(contents)) = (&plan.file, &plan.contents) {
        write_one(file, contents, plan.existing)?;
        written.push(file.clone());
    }
    for x in &plan.extra {
        write_one(&x.file, &x.contents, x.existing)?;
        written.push(x.file.clone());
    }
    Ok(written)
}

/// Where `fknow mcp` notes which AI tools have talked to it, relative to the repository.
pub const CLIENTS_FILE: &str = ".fknow/clients.json";

/// An AI tool that has used this repository's MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientSeen {
    /// The name the tool announced (`cursor-vscode`, `claude-ai`, ...).
    pub name: String,
    /// A readable name: Cursor, Claude Desktop, VS Code, ...
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub version: String,
    /// Unix seconds of the last request from this tool.
    pub last_seen: u64,
    pub first_seen: u64,
}

/// A readable name for what an MCP client calls itself.
pub fn client_label(name: &str) -> String {
    let n = name.to_ascii_lowercase();
    let label = if n.contains("cursor") {
        "Cursor"
    } else if n.contains("windsurf") || n.contains("codeium") {
        "Windsurf"
    } else if n.contains("claude-code") || n.contains("claude code") {
        "Claude Code"
    } else if n.contains("claude") {
        "Claude Desktop"
    } else if n.contains("zed") {
        "Zed"
    } else if n.contains("vscode") || n.contains("visual studio code") || n == "code" {
        "VS Code"
    } else {
        return name.to_string();
    };
    label.to_string()
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn read_clients(root: &Path) -> Vec<ClientSeen> {
    fs::read_to_string(root.join(CLIENTS_FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Note that `name` just used the MCP server for `root`. Kept in `.fknow/clients.json`
/// (git-ignored) so the app can show "Connected: Cursor, last seen 2m ago".
pub fn record_client(root: &Path, name: &str, version: &str) -> std::io::Result<()> {
    let dir = crate::proposal::fknow_dir(root, ".fknow")?;
    let ignore = dir.join(".gitignore");
    let text = fs::read_to_string(&ignore).unwrap_or_default();
    if !text.lines().any(|l| l.trim() == "clients.json") {
        let mut t = text;
        if !t.is_empty() && !t.ends_with('\n') {
            t.push('\n');
        }
        t.push_str("clients.json\n");
        fs::write(&ignore, t)?;
    }
    let now = now_secs();
    let mut all = read_clients(root);
    match all.iter_mut().find(|c| c.name == name) {
        Some(c) => {
            c.last_seen = now;
            if !version.is_empty() {
                c.version = version.to_string();
            }
        }
        None => all.push(ClientSeen {
            name: name.to_string(),
            label: client_label(name),
            version: version.to_string(),
            last_seen: now,
            first_seen: now,
        }),
    }
    let body = serde_json::to_string_pretty(&all).map_err(std::io::Error::other)?;
    let tmp = dir.join("clients.json.tmp");
    fs::write(&tmp, body)?;
    fs::rename(&tmp, root.join(CLIENTS_FILE))
}

/// The AI tools that have used this repository's MCP server, most recent first.
pub fn clients(root: &Path) -> Vec<ClientSeen> {
    let mut all = read_clients(root);
    for c in &mut all {
        if c.label.is_empty() {
            c.label = client_label(&c.name);
        }
    }
    all.sort_by_key(|c| std::cmp::Reverse(c.last_seen));
    all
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
        assert!(merge_entry(Some("{ nope }"), "servers", json!({})).is_err());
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
        let f = apply(&p).unwrap().remove(0);
        assert!(f.ends_with(".mcp.json"));
        let again = plan(Tool::ClaudeCode, &dir, Scope::Project, Some(Launcher::Bare)).unwrap();
        assert!(again.existing);
        apply(&again).unwrap();
        assert!(dir.join(".mcp.json.bak").exists());
    }

    #[test]
    fn merge_accepts_bom_comments_and_trailing_commas() {
        let old = "\u{feff}// my servers\n{\n  /* block */ \"mcpServers\": {\n    \"a\": {\"command\": \"x//y\", \"args\": [\"1\",],},\n  },\n}\n";
        let out = merge_entry(Some(old), "mcpServers", json!({"command": "fknow"})).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["mcpServers"]["a"]["command"], "x//y");
        assert_eq!(v["mcpServers"]["a"]["args"][0], "1");
        assert_eq!(v["mcpServers"]["fknow"]["command"], "fknow");
        // a file that is only a BOM, or only comments, is the same as empty
        for src in ["\u{feff}", "// nothing\n", "/* x */"] {
            assert!(
                merge_entry(Some(src), "servers", json!({})).is_ok(),
                "{src:?}"
            );
        }
    }

    #[test]
    fn claude_desktop_prefers_the_store_copy_and_keeps_the_standard_one() {
        let base = env::temp_dir().join("fk-claude-cands");
        let _ = fs::remove_dir_all(&base);
        let roaming = base.join("Roaming");
        let local = base.join("Local");
        // nothing exists: the standard path
        let none = claude_desktop_candidates(&roaming, Some(&local));
        assert_eq!(
            none,
            vec![roaming.join("Claude").join("claude_desktop_config.json")]
        );
        // store build present
        let store = local
            .join("Packages")
            .join("Claude_pzs8sxrjxfjjc")
            .join("LocalCache")
            .join("Roaming")
            .join("Claude");
        fs::create_dir_all(&store).unwrap();
        let one = claude_desktop_candidates(&roaming, Some(&local));
        assert_eq!(one, vec![store.join("claude_desktop_config.json")]);
        // both present: store first, then standard
        fs::create_dir_all(roaming.join("Claude")).unwrap();
        let both = claude_desktop_candidates(&roaming, Some(&local));
        assert_eq!(both.len(), 2);
        assert_eq!(both[0], store.join("claude_desktop_config.json"));
    }

    #[test]
    fn heartbeat_records_and_lists_clients() {
        let dir = env::temp_dir().join("fk-heartbeat");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(clients(&dir).is_empty());
        record_client(&dir, "cursor-vscode", "1.2").unwrap();
        record_client(&dir, "cursor-vscode", "1.3").unwrap();
        record_client(&dir, "claude-ai", "0.9").unwrap();
        let all = clients(&dir);
        assert_eq!(all.len(), 2);
        let cur = all.iter().find(|c| c.name == "cursor-vscode").unwrap();
        assert_eq!(
            (cur.label.as_str(), cur.version.as_str()),
            ("Cursor", "1.3")
        );
        assert_eq!(client_label("claude-ai"), "Claude Desktop");
        assert_eq!(client_label("claude-code"), "Claude Code");
        assert_eq!(client_label("Visual Studio Code"), "VS Code");
        assert_eq!(client_label("weird"), "weird");
        let ignore = fs::read_to_string(dir.join(".fknow/.gitignore")).unwrap();
        assert_eq!(ignore.matches("clients.json").count(), 1);
    }
}
