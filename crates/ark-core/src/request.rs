//! Change requests: a person points at a box in the Code map (Ctrl+K) and asks for a
//! change there. The request carries grounded context (the box's code, its callers and
//! callees, the integrity problems on it) so whoever writes the change, the local model
//! or the user's own agent through `fknow mcp`, starts from facts. The answer is a
//! proposal (`propose_change` with `request`), which closes the request.

use std::path::{Path, PathBuf};

use ark_schema::{FunctionNode, SourceFileNode, SystemArchitectureGraph};
use serde::{Deserialize, Serialize};

/// Where requests live, relative to the repository root.
pub const REQUESTS_DIR: &str = ".fknow/requests";

const MAX_CODE_LINES: usize = 160;
const MAX_NEIGHBORS: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequest {
    pub id: String,
    /// The Code map node the request was made on: a `fn:` or `file:` id.
    pub anchor: String,
    /// What the person asked for, in their words.
    pub prompt: String,
    pub context: RequestContext,
    /// Set when the ask refines an earlier proposal: the answer replaces it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refines: Option<Refines>,
}

/// The proposal a refine request replaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refines {
    pub proposal: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestContext {
    pub name: String,
    /// `path:line` of the anchor.
    pub proof: String,
    /// The anchor's source, cut at a fixed number of lines.
    pub code: String,
    pub callers: Vec<Neighbor>,
    pub callees: Vec<Neighbor>,
    /// Integrity problems on the anchor, e.g. "Complexity: cyclomatic 14 > 10".
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Neighbor {
    pub id: String,
    pub name: String,
    pub proof: String,
}

fn files(g: &SystemArchitectureGraph) -> impl Iterator<Item = &SourceFileNode> {
    g.tiers
        .iter()
        .flat_map(|t| &t.clusters)
        .flat_map(|c| &c.files)
}

fn find_fn<'a>(
    g: &'a SystemArchitectureGraph,
    id: &str,
) -> Option<(&'a SourceFileNode, &'a FunctionNode)> {
    files(g).find_map(|f| f.functions.iter().find(|x| x.id == id).map(|x| (f, x)))
}

fn neighbor(g: &SystemArchitectureGraph, id: &str) -> Neighbor {
    find_fn(g, id).map_or_else(
        || Neighbor {
            id: id.to_owned(),
            name: id.rsplit('#').next().unwrap_or(id).to_owned(),
            proof: String::new(),
        },
        |(f, x)| Neighbor {
            id: x.id.clone(),
            name: x.name.clone(),
            proof: format!("{}:{}", f.path, x.line_range.0),
        },
    )
}

fn lines(root: &Path, path: &str, from: usize, to: usize) -> String {
    let Ok(rel) = crate::proposal::safe_rel(path) else {
        return String::new();
    };
    let text = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
    let to = to.min(from + MAX_CODE_LINES - 1);
    text.lines()
        .skip(from.saturating_sub(1))
        .take(to + 1 - from.max(1))
        .collect::<Vec<_>>()
        .join("\n")
}

fn problems(g: &SystemArchitectureGraph, anchor: &str) -> Vec<String> {
    g.integrity
        .iter()
        .flat_map(|r| &r.dimensions)
        .flat_map(|d| {
            d.offenders
                .iter()
                .filter(|o| o.node_id == anchor)
                .map(move |o| format!("{}: {}", d.label, o.measured))
        })
        .collect()
}

fn id_of(anchor: &str, prompt: &str) -> String {
    blake3::hash(format!("{anchor}\n{prompt}").as_bytes()).to_hex()[..12].to_owned()
}

/// Build a request on `anchor` (a function or file id) from the graph and the files
/// under `root`. Fails when the anchor is not in the graph or the prompt is empty.
pub fn build(
    root: &Path,
    g: &SystemArchitectureGraph,
    anchor: &str,
    prompt: &str,
) -> Result<ChangeRequest, String> {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err("say what to change".into());
    }
    let context = if let Some((f, x)) = find_fn(g, anchor) {
        let cap = |v: Vec<Neighbor>| v.into_iter().take(MAX_NEIGHBORS).collect();
        RequestContext {
            name: x.name.clone(),
            proof: format!("{}:{}", f.path, x.line_range.0),
            code: lines(
                root,
                &f.path,
                x.line_range.0 as usize,
                x.line_range.1 as usize,
            ),
            callers: cap(x.called_by.iter().map(|c| neighbor(g, c)).collect()),
            callees: cap(x.calls.iter().map(|c| neighbor(g, &c.target)).collect()),
            problems: problems(g, anchor),
        }
    } else if let Some(f) = files(g).find(|f| f.id == anchor) {
        RequestContext {
            name: f.path.clone(),
            proof: format!("{}:1", f.path),
            code: lines(root, &f.path, 1, MAX_CODE_LINES),
            callers: Vec::new(),
            callees: f
                .functions
                .iter()
                .take(MAX_NEIGHBORS)
                .map(|x| neighbor(g, &x.id))
                .collect(),
            problems: problems(g, anchor),
        }
    } else {
        return Err(format!("no node {anchor:?} in the graph"));
    };
    Ok(ChangeRequest {
        id: id_of(anchor, prompt),
        anchor: anchor.to_owned(),
        prompt: prompt.to_owned(),
        context,
        refines: None,
    })
}

/// Turn a request into a refinement of proposal `p`: the brief names it, and the
/// answer replaces it. The id changes so the same words on another proposal differ.
pub fn refining(mut r: ChangeRequest, p: &crate::proposal::Proposal) -> ChangeRequest {
    r.id = id_of(&format!("{}\n{}", r.anchor, p.id), &r.prompt);
    r.refines = Some(Refines {
        proposal: p.id.clone(),
        title: p.title.clone(),
    });
    r
}

/// The request as a prompt for an agent: the ask, the grounded context, and how to
/// answer (a proposal, never a direct edit).
pub fn text(r: &ChangeRequest) -> String {
    let c = &r.context;
    let list = |v: &[Neighbor]| {
        if v.is_empty() {
            "  (none)\n".to_owned()
        } else {
            v.iter()
                .map(|n| format!("  - {} ({})\n", n.name, n.proof))
                .collect()
        }
    };
    let mut s = format!(
        "Change request {id} on {name} ({proof})\n\nAsk: {ask}\n\n",
        id = r.id,
        name = c.name,
        proof = c.proof,
        ask = r.prompt
    );
    if let Some(x) = &r.refines {
        s += &format!(
            "This refines proposal {} (\"{}\"): read it with get_proposal, then propose a replacement that keeps what still fits. The new proposal replaces it.\n\n",
            x.proposal, x.title
        );
    }
    s += &format!("Code:\n```\n{}\n```\n\n", c.code);
    s += &format!(
        "Called by:\n{}\nCalls:\n{}",
        list(&c.callers),
        list(&c.callees)
    );
    if !c.problems.is_empty() {
        s += "\nProblems here:\n";
        for p in &c.problems {
            s += &format!("  - {p}\n");
        }
    }
    s += &format!(
        "\nAnswer with the fknow MCP tool propose_change, passing request: \"{}\" and anchor: \"{}\". Do not edit the files directly.\n",
        r.id, r.anchor
    );
    s
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Save under `<root>/.fknow/requests/<id>.json`; returns the path written.
pub fn save(root: &Path, r: &ChangeRequest) -> std::io::Result<PathBuf> {
    let dir = crate::proposal::fknow_dir(root, REQUESTS_DIR)?;
    let path = dir.join(format!("{}.json", r.id));
    std::fs::write(&path, serde_json::to_string_pretty(r).unwrap_or_default())?;
    Ok(path)
}

/// Open requests, newest first.
pub fn list(root: &Path) -> Vec<ChangeRequest> {
    crate::proposal::read_dir_newest(&root.join(REQUESTS_DIR))
}

pub fn load(root: &Path, id: &str) -> Option<ChangeRequest> {
    if !valid_id(id) {
        return None;
    }
    let s = std::fs::read_to_string(root.join(REQUESTS_DIR).join(format!("{id}.json"))).ok()?;
    serde_json::from_str(&s).ok()
}

/// Close a request. Returns whether one was open.
pub fn close(root: &Path, id: &str) -> bool {
    valid_id(id) && std::fs::remove_file(root.join(REQUESTS_DIR).join(format!("{id}.json"))).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> (tempfile::TempDir, SystemArchitectureGraph) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(
            dir.path().join("src/a.ts"),
            "export function login(u: string) {\n  return check(u);\n}\nexport function check(u: string) {\n  return u.length > 0;\n}\n",
        )
        .unwrap();
        let opts = crate::Options {
            no_cache: true,
            ..crate::Options::default()
        };
        let (g, _) = crate::analyze(dir.path(), &opts, &|_| {}).unwrap();
        (dir, g)
    }

    #[test]
    fn grounded_context_and_round_trip() {
        let (dir, g) = repo();
        let r = build(dir.path(), &g, "fn:src/a.ts#login", "add rate limiting").unwrap();
        assert_eq!(r.context.name, "login");
        assert_eq!(r.context.proof, "src/a.ts:1");
        assert!(r.context.code.contains("return check(u);"));
        assert!(!r.context.code.contains("u.length"));
        assert_eq!(r.context.callees[0].name, "check");
        let t = text(&r);
        assert!(t.contains("propose_change") && t.contains(&r.id));

        save(dir.path(), &r).unwrap();
        assert_eq!(list(dir.path()), vec![r.clone()]);
        assert_eq!(load(dir.path(), &r.id), Some(r.clone()));
        assert!(close(dir.path(), &r.id));
        assert!(list(dir.path()).is_empty());
    }

    #[test]
    fn refine_names_the_proposal_it_replaces() {
        let (dir, g) = repo();
        let input = crate::proposal::ProposalInput {
            title: "Rate limit".into(),
            intent: String::new(),
            anchor: None,
            request: None,
            edits: vec![crate::proposal::FileEdit {
                path: "src/a.ts".into(),
                content: None,
                replacements: vec![crate::proposal::Replacement {
                    old_text: "return check(u);".into(),
                    new_text: "return check(u.trim());".into(),
                }],
                delete: false,
            }],
        };
        let p = crate::proposal::check(dir.path(), &g, input).unwrap();
        let plain = build(dir.path(), &g, "fn:src/a.ts#login", "also log it").unwrap();
        let r = refining(plain.clone(), &p);
        assert_ne!(r.id, plain.id);
        assert_eq!(r.refines.as_ref().unwrap().proposal, p.id);
        assert!(text(&r).contains(&format!("refines proposal {}", p.id)));
        assert!(!text(&plain).contains("refines"));
    }

    #[test]
    fn refuses_unknown_anchor_and_empty_prompt() {
        let (dir, g) = repo();
        assert!(build(dir.path(), &g, "fn:nope#x", "x").is_err());
        assert!(build(dir.path(), &g, "file:src/a.ts", "  ").is_err());
        assert!(build(dir.path(), &g, "file:src/a.ts", "split it").is_ok());
        assert!(load(dir.path(), "../x").is_none());
    }
}
