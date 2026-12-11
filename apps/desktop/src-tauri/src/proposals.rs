//! Proposals inbox: changes an AI agent sent through `fknow mcp`, saved under
//! `.fknow/proposals/`. Accepting writes the files; rejecting deletes the proposal.
//! Change requests (Ctrl+K on a box) wait in `.fknow/requests/` for an agent.

use std::path::PathBuf;

use ark_core::{
    ark_schema::SystemArchitectureGraph,
    expect, focus,
    plan::{self, Plan},
    proposal::{self, Proposal},
    request,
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
pub fn proposals_list(root: String) -> Result<Vec<Proposal>, String> {
    Ok(proposal::list(&root_of(&root)?))
}

#[tauri::command]
pub fn proposal_accept(root: String, id: String) -> Result<Vec<String>, String> {
    let root = root_of(&root)?;
    let p = proposal::load(&root, &id).ok_or_else(|| format!("no proposal {id}"))?;
    proposal::accept(&root, &p).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn proposal_reject(root: String, id: String) -> Result<bool, String> {
    Ok(proposal::reject(&root_of(&root)?, &id))
}

/// A change request made with Ctrl+K on a Code map box, and the brief an agent reads.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestOut {
    request: request::ChangeRequest,
    brief: String,
}

fn out(r: request::ChangeRequest) -> RequestOut {
    RequestOut {
        brief: request::text(&r),
        request: r,
    }
}

/// Save a change request on `anchor`. The graph comes from the open map, so nothing is
/// analysed again.
#[tauri::command]
pub fn request_create(
    root: String,
    graph: SystemArchitectureGraph,
    anchor: String,
    prompt: String,
    refines: Option<String>,
) -> Result<RequestOut, String> {
    let root = root_of(&root)?;
    let mut r = request::build(&root, &graph, &anchor, &prompt)?;
    if let Some(id) = refines {
        let p = proposal::load(&root, &id).ok_or("that proposal is gone")?;
        r = request::refining(r, &p);
    }
    request::save(&root, &r).map_err(|e| e.to_string())?;
    Ok(out(r))
}

#[tauri::command]
pub fn requests_list(root: String) -> Result<Vec<RequestOut>, String> {
    Ok(request::list(&root_of(&root)?)
        .into_iter()
        .map(out)
        .collect())
}

#[tauri::command]
pub fn request_close(root: String, id: String) -> Result<bool, String> {
    Ok(request::close(&root_of(&root)?, &id))
}

/// The project's expectations (`.fknow/expectations.json`) checked against the open map.
#[tauri::command]
pub fn expectations_check(
    root: String,
    graph: SystemArchitectureGraph,
) -> Result<Vec<expect::Outcome>, String> {
    let list = expect::load(&root_of(&root)?)?;
    Ok(expect::check_all(&graph, &list))
}

/// "Where would this go?": files where a feature most likely belongs, best first.
#[tauri::command]
pub fn where_would_this_go(
    graph: SystemArchitectureGraph,
    feature: String,
) -> Vec<ark_core::place::Spot> {
    ark_core::place::suggest(&graph, &feature, 6)
}

/// Plans an agent saved with `save_plan` (`.fknow/plans/`).
#[tauri::command]
pub fn plans_list(root: String) -> Result<Vec<Plan>, String> {
    Ok(plan::list(&root_of(&root)?))
}

#[tauri::command]
pub fn plan_done(root: String, id: String, step: usize, done: bool) -> Result<Plan, String> {
    plan::set_done(&root_of(&root)?, &id, step, done)
}

#[tauri::command]
pub fn plan_remove(root: String, id: String) -> Result<bool, String> {
    Ok(plan::remove(&root_of(&root)?, &id))
}

/// What the agent folder holds right now: a cheap stamp the window polls to see that
/// something changed, and the latest "show this" hint.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentState {
    stamp: String,
    focus: Option<focus::Focus>,
}

#[tauri::command]
pub fn agent_state(root: String) -> Result<AgentState, String> {
    let root = root_of(&root)?;
    let mut stamp = String::new();
    for sub in ["plans", "proposals", "requests"] {
        let (mut n, mut newest) = (0u32, 0u128);
        if let Ok(rd) = std::fs::read_dir(root.join(".fknow").join(sub)) {
            for e in rd.flatten() {
                n += 1;
                let t = e
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_millis());
                newest = newest.max(t);
            }
        }
        stamp.push_str(&format!("{sub}:{n}:{newest};"));
    }
    Ok(AgentState {
        stamp,
        focus: focus::read(&root),
    })
}
