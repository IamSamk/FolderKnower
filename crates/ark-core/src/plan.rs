//! Plans: an agent (through `fknow mcp`, `/fkplan`) lays out the steps of a coming change
//! before any code exists. Each step names the places it touches (a function id, a file
//! path, or something new) so the Code map can light them up, down to a single function.
//! A plan is saved as `.fknow/plans/<id>.json`; steps link to proposals once written.

use std::path::Path;

use ark_schema::{SourceFileNode, SystemArchitectureGraph};
use serde::{Deserialize, Serialize};

pub const PLANS_DIR: &str = ".fknow/plans";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum StepKind {
    Add,
    #[default]
    Change,
    Remove,
    Check,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub title: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub kind: StepKind,
    /// Function ids (`fn:path#name`), file ids or repository paths. A target that is not
    /// in the graph is shown as new.
    #[serde(default)]
    pub targets: Vec<String>,
    /// The proposal that carries out this step, once written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<String>,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub intent: String,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanInput {
    pub title: String,
    #[serde(default)]
    pub intent: String,
    pub steps: Vec<Step>,
    /// Replace this plan (keeps its id and which steps are done).
    #[serde(default)]
    pub replaces: Option<String>,
}

/// A target resolved against the graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resolved {
    pub target: String,
    /// The Code map node id when the target exists, else `None` (a new thing).
    pub node: Option<String>,
    pub proof: Option<String>,
}

fn files(g: &SystemArchitectureGraph) -> impl Iterator<Item = &SourceFileNode> {
    g.tiers
        .iter()
        .flat_map(|t| &t.clusters)
        .flat_map(|c| &c.files)
}

/// Where each target of a step lives in the graph.
pub fn resolve(g: &SystemArchitectureGraph, step: &Step) -> Vec<Resolved> {
    step.targets
        .iter()
        .map(|t| {
            let bare = t.strip_prefix("file:").unwrap_or(t);
            let hit = files(g).find_map(|f| {
                if let Some(x) = f.functions.iter().find(|x| x.id == *t) {
                    return Some((x.id.clone(), format!("{}:{}", f.path, x.line_range.0)));
                }
                (f.path == bare).then(|| (f.id.clone(), f.path.clone()))
            });
            Resolved {
                target: t.clone(),
                node: hit.as_ref().map(|h| h.0.clone()),
                proof: hit.map(|h| h.1),
            }
        })
        .collect()
}

/// Build a plan from input: validates, assigns a stable id.
pub fn make(root: &Path, input: PlanInput) -> Result<Plan, String> {
    if input.title.trim().is_empty() {
        return Err("title is required".into());
    }
    if input.steps.is_empty() || input.steps.iter().any(|s| s.title.trim().is_empty()) {
        return Err("a plan needs at least one step, and every step a title".into());
    }
    let mut steps = input.steps;
    let id = match input.replaces.as_deref() {
        Some(old) => {
            let prev = load(root, old).ok_or_else(|| format!("no plan {old:?} to replace"))?;
            for s in &mut steps {
                if let Some(p) = prev.steps.iter().find(|p| p.title == s.title) {
                    s.done |= p.done;
                    if s.proposal.is_none() {
                        s.proposal.clone_from(&p.proposal);
                    }
                }
            }
            prev.id
        }
        None => {
            let seed = format!(
                "{}\n{}",
                input.title,
                steps
                    .iter()
                    .map(|s| s.title.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            blake3::hash(seed.as_bytes()).to_hex()[..12].to_owned()
        }
    };
    Ok(Plan {
        id,
        title: input.title,
        intent: input.intent,
        steps,
    })
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn save(root: &Path, p: &Plan) -> std::io::Result<std::path::PathBuf> {
    let dir = root.join(PLANS_DIR);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{}.json", p.id));
    std::fs::write(&path, serde_json::to_string_pretty(p).unwrap_or_default())?;
    Ok(path)
}

pub fn load(root: &Path, id: &str) -> Option<Plan> {
    if !valid_id(id) {
        return None;
    }
    serde_json::from_str(
        &std::fs::read_to_string(root.join(PLANS_DIR).join(format!("{id}.json"))).ok()?,
    )
    .ok()
}

/// Saved plans, newest first.
pub fn list(root: &Path) -> Vec<Plan> {
    crate::proposal::read_dir_newest(&root.join(PLANS_DIR))
}

/// Delete a plan. Returns whether one was there.
pub fn remove(root: &Path, id: &str) -> bool {
    valid_id(id) && std::fs::remove_file(root.join(PLANS_DIR).join(format!("{id}.json"))).is_ok()
}

/// Mark one step done (or not). Returns the updated plan.
pub fn set_done(root: &Path, id: &str, step: usize, done: bool) -> Result<Plan, String> {
    let mut p = load(root, id).ok_or_else(|| format!("no plan {id:?}"))?;
    p.steps.get_mut(step).ok_or("no such step")?.done = done;
    save(root, &p).map_err(|e| e.to_string())?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(title: &str) -> PlanInput {
        PlanInput {
            title: title.into(),
            intent: String::new(),
            steps: vec![Step {
                title: "a".into(),
                note: String::new(),
                kind: StepKind::Add,
                targets: vec!["src/a.rs".into()],
                proposal: None,
                done: false,
            }],
            replaces: None,
        }
    }

    #[test]
    fn id_is_stable_and_round_trips() {
        let dir = std::env::temp_dir().join(format!("fk-plan-{}", std::process::id()));
        let a = make(&dir, input("x")).unwrap();
        assert_eq!(a.id, make(&dir, input("x")).unwrap().id);
        save(&dir, &a).unwrap();
        assert_eq!(load(&dir, &a.id), Some(a.clone()));
        assert!(set_done(&dir, &a.id, 0, true).unwrap().steps[0].done);
        let mut r = input("x2");
        r.replaces = Some(a.id.clone());
        let b = make(&dir, r).unwrap();
        assert_eq!(b.id, a.id);
        assert!(b.steps[0].done);
        assert!(remove(&dir, &a.id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_empty() {
        let mut i = input("x");
        i.steps.clear();
        assert!(make(Path::new("."), i).is_err());
        assert!(load(Path::new("."), "../x").is_none());
    }
}
