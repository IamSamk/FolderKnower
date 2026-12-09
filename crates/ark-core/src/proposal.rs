//! Proposed changes: an edit someone (a person, the local model or an AI agent) wants to
//! make, parsed before and after so it can be drawn as boxes instead of a text diff.
//!
//! Nothing here writes a source file. A proposal is saved under `.fknow/proposals/` and
//! applied only when a person accepts it.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path, PathBuf},
};

use ark_link::{file_id, fn_id};
use ark_parse::{FnFact, parse_file};
use ark_scan::Language;
use ark_schema::{FunctionNode, Signature, SourceFileNode, SystemArchitectureGraph};
use serde::{Deserialize, Serialize};

use crate::integrity::{self, IntegrityRating};

/// Where proposals live, relative to the repository root.
pub const PROPOSALS_DIR: &str = ".fknow/proposals";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProposalInput {
    /// Short title, e.g. "Add rate limiting to login".
    pub title: String,
    /// Why, in a sentence or two.
    #[serde(default)]
    pub intent: String,
    /// The Code map node the change was asked for on (Ctrl+K anchor), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
    /// The change request this answers (`.fknow/requests/<id>.json`); saving the
    /// proposal closes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    pub edits: Vec<FileEdit>,
}

/// One file's edit: whole new contents, exact-once replacements, or a delete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileEdit {
    /// Repository-relative path with `/` separators.
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replacements: Vec<Replacement>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub delete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Replacement {
    /// Must occur exactly once in the file as it stands when applied.
    pub old_text: String,
    pub new_text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeStatus {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    pub file_id: String,
    pub path: String,
    pub status: ChangeStatus,
    pub lines_added: u32,
    pub lines_removed: u32,
    /// Lines where the new text no longer parses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub syntax_errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FnChange {
    /// The Code map id (`fn:path#qualname`).
    pub id: String,
    pub name: String,
    pub status: ChangeStatus,
    /// `path:line` in the new text (old text for a removal).
    pub proof: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cyclomatic_before: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cyclomatic_after: Option<u32>,
    /// Parameter list changed: callers may need editing too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signature_changed: bool,
    /// The function's code before and after (cut at a fixed size), for the side panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_after: Option<String>,
}

/// Longest function body kept for before/after viewing.
const MAX_CODE: usize = 6000;

fn snippet(src: &str, f: &FnFact) -> Option<String> {
    let b = body(src, f);
    if b.is_empty() {
        return None;
    }
    let mut end = b.len().min(MAX_CODE);
    while !b.is_char_boundary(end) {
        end -= 1;
    }
    Some(b[..end].to_owned())
}

/// A call the proposal adds, from a new or changed function to a known one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewCall {
    pub from: String,
    pub to: String,
    /// Line of the call in the new text.
    pub line: u32,
}

/// An expectation checked before and after a proposal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpectationChange {
    pub text: String,
    pub before: bool,
    pub after: bool,
    /// Why it holds or breaks after the change.
    pub reason: String,
}

/// A caller that may break: it calls a function the proposal removes or re-signs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtRisk {
    pub caller: String,
    pub callee: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    /// blake3 of the input and the base graph, first 12 hex chars: the same edit on the
    /// same code always gets the same id.
    pub id: String,
    pub title: String,
    pub intent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
    /// `content_root` of the graph the proposal was checked against.
    pub base: String,
    pub files: Vec<FileChange>,
    pub functions: Vec<FnChange>,
    pub at_risk: Vec<AtRisk>,
    pub integrity_before: u32,
    pub integrity_after: u32,
    pub grade_before: String,
    pub grade_after: String,
    /// Calls the change adds (new arrows on the Code map).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub new_calls: Vec<NewCall>,
    /// Each expectation in `.fknow/expectations.json`, checked before and after.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expectations: Vec<ExpectationChange>,
    /// Resulting text per path (`None` for a delete), so accepting needs no re-apply.
    pub result: BTreeMap<String, Option<String>>,
    /// blake3 of each file as the proposal saw it (`None`: did not exist). Accepting
    /// refuses when a file has changed since.
    #[serde(default)]
    pub before: BTreeMap<String, Option<String>>,
    pub input: ProposalInput,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ProposalError {
    #[error("path {0:?} is outside the repository")]
    OutsideRepo(String),
    #[error("{path}: replacement {index} matches {count} times; it must match exactly once")]
    NotUnique {
        path: String,
        index: usize,
        count: usize,
    },
    #[error("{0}: give content, replacements or delete (only one)")]
    BadEdit(String),
    #[error("{0}: cannot read: {1}")]
    Read(String, String),
    #[error("no edits")]
    Empty,
    #[error("{0} changed since the proposal was made; check it again")]
    Stale(String),
    #[error("{0}: cannot write: {1}")]
    Write(String, String),
}

/// Reject absolute paths, `..`, and anything under `.git` or `.fknow`.
pub fn safe_rel(path: &str) -> Result<PathBuf, ProposalError> {
    let p = Path::new(path);
    let bad = p.is_absolute()
        || path.contains('\\')
        || p.components().any(|c| !matches!(c, Component::Normal(_)))
        || p.components()
            .next()
            .is_some_and(|c| matches!(c.as_os_str().to_str(), Some(".git" | ".fknow")));
    if bad || path.is_empty() {
        Err(ProposalError::OutsideRepo(path.to_owned()))
    } else {
        Ok(p.to_path_buf())
    }
}

fn apply(before: Option<&str>, e: &FileEdit) -> Result<Option<String>, ProposalError> {
    let kinds = usize::from(e.content.is_some())
        + usize::from(!e.replacements.is_empty())
        + usize::from(e.delete);
    if kinds != 1 {
        return Err(ProposalError::BadEdit(e.path.clone()));
    }
    if e.delete {
        return Ok(None);
    }
    if let Some(c) = &e.content {
        return Ok(Some(c.clone()));
    }
    let mut text = before
        .ok_or_else(|| ProposalError::Read(e.path.clone(), "file does not exist".into()))?
        .to_owned();
    for (index, r) in e.replacements.iter().enumerate() {
        let count = if r.old_text.is_empty() {
            0
        } else {
            text.matches(r.old_text.as_str()).count()
        };
        if count != 1 {
            return Err(ProposalError::NotUnique {
                path: e.path.clone(),
                index,
                count,
            });
        }
        text = text.replacen(r.old_text.as_str(), &r.new_text, 1);
    }
    Ok(Some(text))
}

/// Lines only in `a` and lines only in `b` (multiset), a cheap stand-in for a diff count.
fn line_delta(a: &str, b: &str) -> (u32, u32) {
    let mut m: BTreeMap<&str, i64> = BTreeMap::new();
    for l in a.lines() {
        *m.entry(l).or_default() -= 1;
    }
    for l in b.lines() {
        *m.entry(l).or_default() += 1;
    }
    let added = m.values().filter(|v| **v > 0).sum::<i64>();
    let removed = -m.values().filter(|v| **v < 0).sum::<i64>();
    (added as u32, removed as u32)
}

fn body<'a>(src: &'a str, f: &FnFact) -> &'a str {
    src.get(f.byte_start as usize..f.byte_end as usize)
        .unwrap_or_default()
}

fn sig(f: &FnFact) -> Vec<(&str, Option<&str>)> {
    f.params
        .iter()
        .map(|p| (p.name.as_str(), p.ty.as_deref()))
        .collect()
}

fn to_node(path: &str, f: &FnFact, old: Option<&FunctionNode>) -> FunctionNode {
    FunctionNode {
        id: fn_id(path, &f.qualname),
        name: f.name.clone(),
        visibility: f.visibility,
        line_range: (f.line_start, f.line_end),
        byte_range: (f.byte_start, f.byte_end),
        signature: Signature {
            parameters: Vec::new(),
            return_type: f.return_type.clone(),
        },
        complexity: f.complexity.clone(),
        ontology_tags: Vec::new(),
        inferred_role: None,
        live_telemetry: None,
        flow: None,
        calls: old.map(|o| o.calls.clone()).unwrap_or_default(),
        called_by: old.map(|o| o.called_by.clone()).unwrap_or_default(),
    }
}

/// Check a proposal against `graph` (built from `root`). Reads the current files; writes
/// nothing.
pub fn check(
    root: &Path,
    graph: &SystemArchitectureGraph,
    input: ProposalInput,
) -> Result<Proposal, ProposalError> {
    if input.edits.is_empty() {
        return Err(ProposalError::Empty);
    }
    let before_rating = integrity::rate_at(graph, root);
    let mut after = graph.clone();
    let index: BTreeMap<&str, &SourceFileNode> = graph
        .tiers
        .iter()
        .flat_map(|t| t.clusters.iter())
        .flat_map(|c| c.files.iter())
        .map(|f| (f.path.as_str(), f))
        .collect();
    let callers_of: BTreeMap<&str, &[String]> = index
        .values()
        .flat_map(|f| f.functions.iter())
        .map(|f| (f.id.as_str(), f.called_by.as_slice()))
        .collect();

    // Apply edits in order; a later edit to the same path sees the earlier result.
    let mut result: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut original: BTreeMap<String, Option<String>> = BTreeMap::new();
    for e in &input.edits {
        let rel = safe_rel(&e.path)?;
        if !original.contains_key(&e.path) {
            let full = root.join(&rel);
            let text = match std::fs::read_to_string(&full) {
                Ok(t) => Some(t),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
                Err(err) => return Err(ProposalError::Read(e.path.clone(), err.to_string())),
            };
            original.insert(e.path.clone(), text);
        }
        let current = result
            .get(&e.path)
            .cloned()
            .unwrap_or_else(|| original[&e.path].clone());
        let next = apply(current.as_deref(), e)?;
        result.insert(e.path.clone(), next);
    }

    let mut files = Vec::new();
    let mut functions = Vec::new();
    let mut at_risk = BTreeSet::new();
    let mut new_calls: BTreeSet<NewCall> = BTreeSet::new();
    let mut graph_by_name: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for f in graph
        .tiers
        .iter()
        .flat_map(|t| &t.clusters)
        .flat_map(|c| &c.files)
        .flat_map(|f| &f.functions)
    {
        graph_by_name
            .entry(f.name.as_str())
            .or_default()
            .push(f.id.as_str());
    }
    for (path, new) in &result {
        let old = original[path].as_deref();
        if old == new.as_deref() {
            continue;
        }
        let (added, removed) = line_delta(old.unwrap_or(""), new.as_deref().unwrap_or(""));
        let status = match (old, new) {
            (None, Some(_)) => ChangeStatus::Added,
            (Some(_), None) => ChangeStatus::Removed,
            _ => ChangeStatus::Changed,
        };
        let lang = Language::from_path(path);
        let parse = |s: Option<&str>| match (lang, s) {
            (Some(l), Some(s)) => parse_file(l, path, s).functions,
            _ => Vec::new(),
        };
        let old_fns = parse(old);
        let mut syntax_errors = Vec::new();
        let new_fns = match (lang, new.as_deref()) {
            (Some(l), Some(s)) => {
                let facts = parse_file(l, path, s);
                syntax_errors = facts
                    .syntax_errors
                    .iter()
                    .map(|e| format!("{path}:{}: {}", e.line, e.text))
                    .collect();
                facts.functions
            }
            _ => Vec::new(),
        };
        files.push(FileChange {
            file_id: file_id(path),
            path: path.clone(),
            status,
            lines_added: added,
            lines_removed: removed,
            syntax_errors,
        });
        let by_q = |v: &[FnFact]| -> BTreeMap<String, FnFact> {
            v.iter().map(|f| (f.qualname.clone(), f.clone())).collect()
        };
        let (om, nm) = (by_q(&old_fns), by_q(&new_fns));
        for (q, nf) in &nm {
            let id = fn_id(path, q);
            // Calls this function makes that it did not make before: drawn as new arrows.
            let before: BTreeSet<&str> = om
                .get(q)
                .map(|o| o.calls.iter().map(|c| c.callee.as_str()).collect())
                .unwrap_or_default();
            for c in nf
                .calls
                .iter()
                .filter(|c| !before.contains(c.callee.as_str()))
            {
                let local: Vec<&FnFact> = nm.values().filter(|x| x.name == c.callee).collect();
                let to = match (local.as_slice(), graph_by_name.get(c.callee.as_str())) {
                    ([one], _) => Some(fn_id(path, &one.qualname)),
                    ([], Some(ids)) if ids.len() == 1 => Some(ids[0].to_owned()),
                    _ => None,
                };
                if let Some(to) = to.filter(|t| *t != id) {
                    new_calls.insert(NewCall {
                        from: id.clone(),
                        to,
                        line: c.line,
                    });
                }
            }
            match om.get(q) {
                None => functions.push(FnChange {
                    id,
                    name: nf.name.clone(),
                    status: ChangeStatus::Added,
                    proof: format!("{path}:{}", nf.line_start),
                    cyclomatic_before: None,
                    cyclomatic_after: Some(nf.complexity.cyclomatic),
                    signature_changed: false,
                    code_before: None,
                    code_after: snippet(new.as_deref().unwrap_or(""), nf),
                }),
                Some(of) => {
                    let same_body =
                        body(old.unwrap_or(""), of) == body(new.as_deref().unwrap_or(""), nf);
                    if same_body {
                        continue;
                    }
                    let signature_changed = sig(of) != sig(nf);
                    if signature_changed {
                        for c in callers_of.get(id.as_str()).copied().unwrap_or_default() {
                            at_risk.insert(AtRisk {
                                caller: c.clone(),
                                callee: id.clone(),
                                reason: format!("{} takes different parameters now", nf.name),
                            });
                        }
                    }
                    functions.push(FnChange {
                        id,
                        name: nf.name.clone(),
                        status: ChangeStatus::Changed,
                        proof: format!("{path}:{}", nf.line_start),
                        cyclomatic_before: Some(of.complexity.cyclomatic),
                        cyclomatic_after: Some(nf.complexity.cyclomatic),
                        signature_changed,
                        code_before: snippet(old.unwrap_or(""), of),
                        code_after: snippet(new.as_deref().unwrap_or(""), nf),
                    });
                }
            }
        }
        for (q, of) in &om {
            if nm.contains_key(q) {
                continue;
            }
            let id = fn_id(path, q);
            for c in callers_of.get(id.as_str()).copied().unwrap_or_default() {
                at_risk.insert(AtRisk {
                    caller: c.clone(),
                    callee: id.clone(),
                    reason: format!("{} is removed", of.name),
                });
            }
            functions.push(FnChange {
                id,
                name: of.name.clone(),
                status: ChangeStatus::Removed,
                proof: format!("{path}:{}", of.line_start),
                cyclomatic_before: Some(of.complexity.cyclomatic),
                cyclomatic_after: None,
                signature_changed: false,
                code_before: snippet(old.unwrap_or(""), of),
                code_after: None,
            });
        }

        // Patch the after-graph so the integrity delta reflects the new functions.
        let mut placed = false;
        for t in &mut after.tiers {
            for c in &mut t.clusters {
                if let Some(pos) = c.files.iter().position(|f| &f.path == path) {
                    placed = true;
                    match new {
                        None => {
                            c.files.remove(pos);
                        }
                        Some(text) => {
                            let f = &mut c.files[pos];
                            let olds: BTreeMap<String, FunctionNode> =
                                f.functions.drain(..).map(|x| (x.id.clone(), x)).collect();
                            f.functions = new_fns
                                .iter()
                                .map(|x| to_node(path, x, olds.get(&fn_id(path, &x.qualname))))
                                .collect();
                            f.lines = text.lines().count() as u32;
                        }
                    }
                }
            }
        }
        if !placed
            && let (Some(text), Some(l)) = (new, lang)
            && let Some(c) = after
                .tiers
                .iter_mut()
                .flat_map(|t| t.clusters.iter_mut())
                .next()
        {
            c.files.push(SourceFileNode {
                id: file_id(path),
                path: path.clone(),
                language: l.name().to_owned(),
                content_hash: blake3::hash(text.as_bytes()).to_hex().to_string(),
                lines: text.lines().count() as u32,
                tier_confidence: 0.0,
                role: None,
                imports: Vec::new(),
                functions: new_fns.iter().map(|x| to_node(path, x, None)).collect(),
                packages: Vec::new(),
            });
        }
    }
    functions.sort_by(|a, b| a.status.cmp(&b.status).then_with(|| a.id.cmp(&b.id)));
    let after_rating: IntegrityRating = integrity::rate_with(&after, &|p: &str| {
        let text = match result.get(p) {
            Some(new) => new.clone(),
            None => std::fs::read_to_string(root.join(p)).ok(),
        };
        p.ends_with(".rs") && text.is_some_and(|s| integrity::has_inline_tests(&s))
    });

    let expectations = crate::expect::load(root)
        .unwrap_or_default()
        .iter()
        .map(|e| {
            let now = crate::expect::check(&after, e);
            ExpectationChange {
                text: e.text.clone(),
                before: crate::expect::check(graph, e).passed,
                after: now.passed,
                reason: now.reason,
            }
        })
        .collect();

    let mut h = blake3::Hasher::new();
    h.update(graph.content_root.as_bytes());
    h.update(serde_json::to_string(&input).unwrap_or_default().as_bytes());
    let id = h.finalize().to_hex()[..12].to_owned();

    Ok(Proposal {
        id,
        title: input.title.clone(),
        intent: input.intent.clone(),
        anchor: input.anchor.clone(),
        base: graph.content_root.clone(),
        files,
        functions,
        at_risk: at_risk.into_iter().collect(),
        integrity_before: before_rating.score,
        integrity_after: after_rating.score,
        grade_before: before_rating.grade,
        grade_after: after_rating.grade,
        new_calls: new_calls.into_iter().collect(),
        expectations,
        before: original
            .iter()
            .map(|(p, t)| (p.clone(), t.as_deref().map(hash)))
            .collect(),
        result,
        input,
    })
}

fn hash(s: &str) -> String {
    blake3::hash(s.as_bytes()).to_hex().to_string()
}

/// Write a proposal's files, then delete the proposal. Refuses, writing nothing, when
/// any file differs from what the proposal saw. Returns the paths written or deleted.
pub fn accept(root: &Path, p: &Proposal) -> Result<Vec<String>, ProposalError> {
    for path in p.result.keys() {
        let rel = safe_rel(path)?;
        let now = std::fs::read_to_string(root.join(rel)).ok();
        let expected = p.before.get(path).cloned().flatten();
        if p.before.is_empty() || now.as_deref().map(hash) != expected {
            return Err(ProposalError::Stale(path.clone()));
        }
    }
    let mut done = Vec::new();
    for (path, text) in &p.result {
        let full = root.join(safe_rel(path)?);
        let r = match text {
            Some(t) => full
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&full, t)),
            None => std::fs::remove_file(&full),
        };
        r.map_err(|e| ProposalError::Write(path.clone(), e.to_string()))?;
        done.push(path.clone());
    }
    reject(root, &p.id);
    Ok(done)
}

/// Delete a saved proposal. Returns whether one was there.
pub fn reject(root: &Path, id: &str) -> bool {
    id.bytes().all(|b| b.is_ascii_hexdigit())
        && !id.is_empty()
        && std::fs::remove_file(root.join(PROPOSALS_DIR).join(format!("{id}.json"))).is_ok()
}

/// What `.fknow/.gitignore` keeps out of git: proposals and requests are local, while
/// `expectations.json` is meant to be committed.
const FKNOW_IGNORE: &str = "proposals/\nrequests/\n";

/// Create `<root>/<sub>` (under `.fknow`), keeping proposals and requests out of git.
/// An older ignore-everything file (`*`) is replaced so expectations can be committed.
pub(crate) fn fknow_dir(root: &Path, sub: &str) -> std::io::Result<PathBuf> {
    let dir = root.join(sub);
    std::fs::create_dir_all(&dir)?;
    let ignore = root.join(".fknow/.gitignore");
    let old = std::fs::read_to_string(&ignore).ok();
    if old.is_none() || old.as_deref() == Some("*\n") {
        std::fs::write(&ignore, FKNOW_IGNORE)?;
    }
    Ok(dir)
}

/// Every `*.json` in `dir` that parses as `T`, newest first (modification time, then
/// file name).
pub(crate) fn read_dir_newest<T: serde::de::DeserializeOwned>(dir: &Path) -> Vec<T> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<(std::time::SystemTime, PathBuf, T)> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| {
            let t = e.metadata().and_then(|m| m.modified()).ok()?;
            let p = serde_json::from_str(&std::fs::read_to_string(e.path()).ok()?).ok()?;
            Some((t, e.path(), p))
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    v.into_iter().map(|(_, _, p)| p).collect()
}

/// Save under `<root>/.fknow/proposals/<id>.json`; returns the path written.
pub fn save(root: &Path, p: &Proposal) -> std::io::Result<PathBuf> {
    let path = fknow_dir(root, PROPOSALS_DIR)?.join(format!("{}.json", p.id));
    std::fs::write(&path, serde_json::to_string_pretty(p).unwrap_or_default())?;
    Ok(path)
}

/// Saved proposals, newest first (by file modification time, then id).
pub fn list(root: &Path) -> Vec<Proposal> {
    read_dir_newest(&root.join(PROPOSALS_DIR))
}

/// One saved proposal by id. Ids are hex, so a bad id cannot name another path.
pub fn load(root: &Path, id: &str) -> Option<Proposal> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let s = std::fs::read_to_string(root.join(PROPOSALS_DIR).join(format!("{id}.json"))).ok()?;
    serde_json::from_str(&s).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_escapes() {
        assert!(safe_rel("../x").is_err());
        assert!(safe_rel("/etc/passwd").is_err());
        assert!(safe_rel(".git/config").is_err());
        assert!(safe_rel("a/../../b").is_err());
        assert!(safe_rel("src/a.ts").is_ok());
    }

    #[test]
    fn replacement_must_be_unique() {
        let e = FileEdit {
            path: "a.py".into(),
            content: None,
            replacements: vec![Replacement {
                old_text: "x".into(),
                new_text: "y".into(),
            }],
            delete: false,
        };
        assert!(matches!(
            apply(Some("x x"), &e),
            Err(ProposalError::NotUnique { count: 2, .. })
        ));
        assert_eq!(apply(Some("x"), &e).unwrap().as_deref(), Some("y"));
    }

    #[test]
    fn functions_added_removed_changed() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("m.py"),
            "def keep():\n    return 1\n\ndef gone():\n    return 2\n\ndef edit(a):\n    return a\n",
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("caller.py"),
            "from m import gone, edit\n\ndef use():\n    gone()\n    edit(1)\n",
        )
        .unwrap();
        let opts = crate::Options {
            no_cache: true,
            ..crate::Options::default()
        };
        let (g, _) = crate::analyze(tmp.path(), &opts, &|_| {}).unwrap();
        let input = ProposalInput {
            title: "t".into(),
            intent: String::new(),
            anchor: None,
            request: None,
            edits: vec![FileEdit {
                path: "m.py".into(),
                content: Some(
                    "def keep():\n    return 1\n\ndef edit(a, b):\n    if a:\n        return b\n    return a\n\ndef fresh():\n    pass\n"
                        .into(),
                ),
                replacements: Vec::new(),
                delete: false,
            }],
        };
        let p = check(tmp.path(), &g, input.clone()).unwrap();
        let st: BTreeMap<&str, ChangeStatus> = p
            .functions
            .iter()
            .map(|f| (f.name.as_str(), f.status))
            .collect();
        assert_eq!(st.get("fresh"), Some(&ChangeStatus::Added));
        assert_eq!(st.get("gone"), Some(&ChangeStatus::Removed));
        let gone = p.functions.iter().find(|f| f.name == "gone").unwrap();
        assert!(p.new_calls.iter().all(|c| c.from != c.to));
        assert!(
            gone.code_before
                .as_deref()
                .is_some_and(|c| c.contains("return 2"))
        );
        assert!(gone.code_after.is_none());
        assert_eq!(st.get("edit"), Some(&ChangeStatus::Changed));
        assert!(!st.contains_key("keep"));
        assert!(
            p.functions
                .iter()
                .any(|f| f.name == "edit" && f.signature_changed)
        );
        // Same input, same code: same id. The file on disk is untouched.
        assert_eq!(check(tmp.path(), &g, input).unwrap().id, p.id);
        assert!(
            std::fs::read_to_string(tmp.path().join("m.py"))
                .unwrap()
                .contains("gone")
        );
        save(tmp.path(), &p).unwrap();
        assert_eq!(list(tmp.path()).len(), 1);
        assert_eq!(load(tmp.path(), &p.id).unwrap().id, p.id);
        assert!(load(tmp.path(), "../x").is_none());

        // A file edited after the proposal: accept refuses and writes nothing.
        std::fs::write(tmp.path().join("m.py"), "def keep():\n    return 9\n").unwrap();
        assert!(matches!(
            accept(tmp.path(), &p),
            Err(ProposalError::Stale(_))
        ));
        // Fresh proposal on the current text: accept writes it and removes the proposal.
        let p2 = check(
            tmp.path(),
            &g,
            ProposalInput {
                title: "t2".into(),
                intent: String::new(),
                anchor: None,
                request: None,
                edits: vec![FileEdit {
                    path: "m.py".into(),
                    content: None,
                    replacements: vec![Replacement {
                        old_text: "9".into(),
                        new_text: "10".into(),
                    }],
                    delete: false,
                }],
            },
        )
        .unwrap();
        save(tmp.path(), &p2).unwrap();
        assert_eq!(accept(tmp.path(), &p2).unwrap(), vec!["m.py".to_owned()]);
        assert!(
            std::fs::read_to_string(tmp.path().join("m.py"))
                .unwrap()
                .contains("10")
        );
        assert!(load(tmp.path(), &p2.id).is_none());
        assert!(reject(tmp.path(), &p.id));
    }

    #[test]
    fn new_calls_become_arrows() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("a.py"),
            "def a():\n    return 1\n\ndef b():\n    return 2\n",
        )
        .unwrap();
        let opts = crate::Options {
            no_cache: true,
            ..crate::Options::default()
        };
        let (g, _) = crate::analyze(tmp.path(), &opts, &|_| {}).unwrap();
        let input = ProposalInput {
            title: "t".into(),
            intent: String::new(),
            anchor: None,
            request: None,
            edits: vec![FileEdit {
                path: "a.py".into(),
                content: None,
                replacements: vec![Replacement {
                    old_text: "return 1".into(),
                    new_text: "return b()".into(),
                }],
                delete: false,
            }],
        };
        let p = check(tmp.path(), &g, input).unwrap();
        assert_eq!(
            p.new_calls,
            vec![NewCall {
                from: "fn:a.py#a".into(),
                to: "fn:a.py#b".into(),
                line: 2
            }]
        );
    }
}
