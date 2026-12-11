//! `.fknow/focus.json`: what the person's AI tool asked FolderKnower to show next (a plan,
//! a proposal, or a stretch of git history). The desktop app watches `.fknow`, reads this
//! file and opens the matching view. It is a hint, never an instruction to change code.

use std::path::Path;

use serde::{Deserialize, Serialize};

pub const FOCUS_FILE: &str = ".fknow/focus.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Focus {
    /// `plan`, `proposal` or `history`.
    pub kind: String,
    /// Plan or proposal id; unused for history.
    #[serde(default)]
    pub id: String,
    /// History only: commits to compare (`from` older). `to` empty means HEAD.
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
    /// Unix milliseconds, so the app can tell a new ask from one it already showed.
    pub at: u64,
}

pub fn write(root: &Path, kind: &str, id: &str, from: &str, to: &str) -> Result<Focus, String> {
    if !["plan", "proposal", "history"].contains(&kind) {
        return Err("kind must be plan, proposal or history".into());
    }
    let hex = |s: &str| s.bytes().all(|b| b.is_ascii_hexdigit());
    if !hex(id) || !hex(from) || !hex(to) {
        return Err("ids and commits must be hex".into());
    }
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let f = Focus {
        kind: kind.into(),
        id: id.into(),
        from: from.into(),
        to: to.into(),
        at,
    };
    std::fs::create_dir_all(root.join(".fknow")).map_err(|e| e.to_string())?;
    std::fs::write(
        root.join(FOCUS_FILE),
        serde_json::to_string(&f).unwrap_or_default(),
    )
    .map_err(|e| e.to_string())?;
    Ok(f)
}

pub fn read(root: &Path) -> Option<Focus> {
    serde_json::from_str(&std::fs::read_to_string(root.join(FOCUS_FILE)).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_validation() {
        let dir = std::env::temp_dir().join(format!("fk-focus-{}", std::process::id()));
        let f = write(&dir, "plan", "ab12", "", "").unwrap();
        assert_eq!(read(&dir), Some(f));
        assert!(write(&dir, "plan", "../x", "", "").is_err());
        assert!(write(&dir, "other", "", "", "").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
