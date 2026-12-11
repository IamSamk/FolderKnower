//! Git history: earlier versions of the repository analysed like the current one, and
//! the difference between two graphs (files and functions added, removed and changed,
//! integrity before and after).
//!
//! Reads Git through the `git` command only (`log`, `read-tree`, `checkout-index`): no
//! network, and the working tree and index are never touched. A revision is extracted
//! into the user's cache directory with a private index file, analysed, then deleted;
//! the graph is kept, keyed by tree hash, so the same tree is analysed once.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use ark_schema::{SourceFileNode, SystemArchitectureGraph};
use serde::{Deserialize, Serialize};

use std::sync::{Arc, atomic::AtomicBool};

use crate::{Options, Progress, Stage, analyze, default_cache_path, integrity};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    pub sha: String,
    /// Tree hash: two commits with the same tree have the same graph.
    pub tree: String,
    /// Committer date, ISO 8601.
    pub date: String,
    pub author: String,
    pub subject: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeChange {
    pub id: String,
    pub name: String,
    pub status: Change,
}

/// A commit's integrity score, for the timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    pub sha: String,
    pub score: u32,
    pub grade: String,
}

#[derive(Serialize, Deserialize)]
struct Rated {
    score: u32,
    grade: String,
}

/// What changed between two graphs. Shared by history, proposals and branches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphDiff {
    pub files: Vec<NodeChange>,
    pub functions: Vec<NodeChange>,
    pub integrity_before: u32,
    pub integrity_after: u32,
    pub grade_before: String,
    pub grade_after: String,
}

pub(crate) fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = crate::proc::command("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("git not found: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// Only hex object names reach `git`, so a revision can never be read as an option.
pub(crate) fn valid_sha(s: &str) -> bool {
    (4..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The newest `limit` commits reachable from HEAD, newest first.
pub fn log(root: &Path, limit: usize) -> Result<Vec<Commit>, String> {
    log_from(root, "HEAD", limit)
}

/// The newest `limit` commits reachable from `rev`. The caller passes a revision it
/// resolved itself (a full commit id), never text from the person.
pub(crate) fn log_from(root: &Path, rev: &str, limit: usize) -> Result<Vec<Commit>, String> {
    let n = format!("-n{}", limit.clamp(1, 5000));
    let raw = git(
        root,
        &[
            "log",
            &n,
            "--format=%H%x1f%T%x1f%cI%x1f%an%x1f%s%x1e",
            rev,
            "--",
        ],
    )?;
    Ok(raw
        .split('\u{1e}')
        .filter_map(|rec| {
            let mut it = rec.trim_start_matches('\n').split('\u{1f}');
            Some(Commit {
                sha: it.next()?.to_owned(),
                tree: it.next()?.to_owned(),
                date: it.next()?.to_owned(),
                author: it.next()?.to_owned(),
                subject: it.next()?.trim_end().to_owned(),
            })
        })
        .filter(|c| valid_sha(&c.sha))
        .collect())
}

pub(crate) fn history_dir(root: &Path) -> PathBuf {
    default_cache_path(root)
        .parent()
        .map_or_else(std::env::temp_dir, Path::to_path_buf)
        .join("history")
}

/// The graph of `sha` (a full or short commit id). Cached by tree hash.
pub fn graph_at(root: &Path, sha: &str) -> Result<SystemArchitectureGraph, String> {
    graph_at_run(root, sha, None, &|_| {})
}

/// How far along an analysis is, 0 to 1, from its progress messages: the scan takes the
/// first tenth, parsing the next seven tenths, linking and the rest the last two.
pub fn fraction(p: &Progress) -> f32 {
    let part = if p.total == 0 {
        0.0
    } else {
        (p.done as f32 / p.total as f32).clamp(0.0, 1.0)
    };
    match p.stage {
        Stage::Scan => 0.1 * part,
        Stage::Parse => 0.1 + 0.7 * part,
        Stage::Link => 0.8 + 0.08 * part,
        Stage::Classify => 0.88 + 0.08 * part,
        Stage::Assemble => 0.96 + 0.04 * part,
        Stage::Done => 1.0,
    }
}

/// Like `graph_at`, but reports progress and can be cancelled (set the flag; the call then
/// returns an error saying cancelled). A cached version reports nothing and returns at once.
pub fn graph_at_run(
    root: &Path,
    sha: &str,
    cancel: Option<Arc<AtomicBool>>,
    on: &(dyn Fn(Progress) + Sync),
) -> Result<SystemArchitectureGraph, String> {
    if !valid_sha(sha) {
        return Err(format!("{sha:?} is not a commit id"));
    }
    let tree = git(root, &["rev-parse", &format!("{sha}^{{tree}}")])?
        .trim()
        .to_owned();
    if !valid_sha(&tree) {
        return Err(format!("no tree for {sha}"));
    }
    let dir = history_dir(root);
    let cached = dir.join(format!("{tree}.json"));
    if let Some(g) = std::fs::read_to_string(&cached)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
    {
        remember_score(&dir, &tree, &g);
        return Ok(g);
    }
    let work = dir.join(format!("{tree}.tmp"));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let result = extract_and_analyze(root, &tree, &work, cancel, on);
    let _ = std::fs::remove_dir_all(&work);
    let g = result?;
    if let Ok(s) = serde_json::to_string(&g) {
        let _ = std::fs::write(&cached, s);
    }
    remember_score(&dir, &tree, &g);
    Ok(g)
}

fn rating(g: &SystemArchitectureGraph) -> ark_schema::IntegrityRating {
    g.integrity.clone().unwrap_or_else(|| integrity::rate(g))
}

fn score_file(dir: &Path, tree: &str) -> PathBuf {
    dir.join(format!("{tree}.score.json"))
}

fn remember_score(dir: &Path, tree: &str, g: &SystemArchitectureGraph) {
    let path = score_file(dir, tree);
    if path.exists() {
        return;
    }
    let r = rating(g);
    let rated = Rated {
        score: r.score,
        grade: r.grade,
    };
    if let Ok(s) = serde_json::to_string(&rated) {
        let _ = std::fs::write(path, s);
    }
}

/// Scores already known for these commits (their version was opened or scored before),
/// read from small cache files without running Git or the analyser.
pub fn known_scores(root: &Path, commits: &[Commit]) -> Vec<Score> {
    let dir = history_dir(root);
    commits
        .iter()
        .filter(|c| valid_sha(&c.tree))
        .filter_map(|c| {
            let s = std::fs::read_to_string(score_file(&dir, &c.tree)).ok()?;
            let r: Rated = serde_json::from_str(&s).ok()?;
            Some(Score {
                sha: c.sha.clone(),
                score: r.score,
                grade: r.grade,
            })
        })
        .collect()
}

/// Score one commit, analysing its version first if needed (cached afterwards).
pub fn score_at(root: &Path, sha: &str) -> Result<Score, String> {
    let r = rating(&graph_at(root, sha)?);
    Ok(Score {
        sha: sha.to_owned(),
        score: r.score,
        grade: r.grade,
    })
}

fn extract_and_analyze(
    root: &Path,
    tree: &str,
    work: &Path,
    cancel: Option<Arc<AtomicBool>>,
    on: &(dyn Fn(Progress) + Sync),
) -> Result<SystemArchitectureGraph, String> {
    let index = work.join(".index");
    let files = work.join("files");
    let run = |args: &[&str]| -> Result<(), String> {
        let out = crate::proc::command("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .env("GIT_INDEX_FILE", &index)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
        }
    };
    run(&["read-tree", tree])?;
    let mut prefix = files.to_string_lossy().replace('\\', "/");
    prefix.push('/');
    run(&["checkout-index", "-a", "-f", &format!("--prefix={prefix}")])?;
    let mut opts = Options {
        cache_path: Some(default_cache_path(root)),
        ..Options::default()
    };
    opts.scan.cancel = cancel;
    let (g, _) = analyze(&files, &opts, on).map_err(|e| e.to_string())?;
    Ok(g)
}

fn all_files(g: &SystemArchitectureGraph) -> impl Iterator<Item = &SourceFileNode> {
    g.tiers
        .iter()
        .flat_map(|t| &t.clusters)
        .flat_map(|c| &c.files)
}

fn changes<T>(
    before: &BTreeMap<String, (String, T)>,
    after: &BTreeMap<String, (String, T)>,
    same: impl Fn(&T, &T) -> bool,
) -> Vec<NodeChange> {
    let mut out: Vec<NodeChange> = Vec::new();
    for (id, (name, b)) in before {
        match after.get(id) {
            None => out.push(NodeChange {
                id: id.clone(),
                name: name.clone(),
                status: Change::Removed,
            }),
            Some((_, a)) if !same(b, a) => out.push(NodeChange {
                id: id.clone(),
                name: name.clone(),
                status: Change::Changed,
            }),
            Some(_) => {}
        }
    }
    for (id, (name, _)) in after {
        if !before.contains_key(id) {
            out.push(NodeChange {
                id: id.clone(),
                name: name.clone(),
                status: Change::Added,
            });
        }
    }
    out.sort_by(|a, b| a.status.cmp(&b.status).then_with(|| a.id.cmp(&b.id)));
    out
}

/// What changed from `before` to `after`. A function is changed when its line count,
/// signature or complexity moved (byte offsets alone shift when code above it changes).
pub fn diff(before: &SystemArchitectureGraph, after: &SystemArchitectureGraph) -> GraphDiff {
    let file_map = |g: &SystemArchitectureGraph| -> BTreeMap<String, (String, String)> {
        all_files(g)
            .map(|f| (f.id.clone(), (f.path.clone(), f.content_hash.clone())))
            .collect()
    };
    type FnKey = (u32, String, u32, u32);
    let fn_map = |g: &SystemArchitectureGraph| -> BTreeMap<String, (String, FnKey)> {
        all_files(g)
            .flat_map(|f| &f.functions)
            .map(|x| {
                let key = (
                    x.line_range.1.saturating_sub(x.line_range.0),
                    serde_json::to_string(&x.signature).unwrap_or_default(),
                    x.complexity.cyclomatic,
                    x.complexity.cognitive,
                );
                (x.id.clone(), (x.name.clone(), key))
            })
            .collect()
    };
    let rb = rating(before);
    let ra = rating(after);
    GraphDiff {
        files: changes(&file_map(before), &file_map(after), |a, b| a == b),
        functions: changes(&fn_map(before), &fn_map(after), |a, b| a == b),
        integrity_before: rb.score,
        integrity_after: ra.score,
        grade_before: rb.grade,
        grade_after: ra.grade,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_fraction_only_goes_forward() {
        let p = |stage, done, total| Progress {
            stage,
            message: String::new(),
            done,
            total,
        };
        let steps = [
            fraction(&p(Stage::Scan, 0, 0)),
            fraction(&p(Stage::Scan, 5, 10)),
            fraction(&p(Stage::Parse, 0, 10)),
            fraction(&p(Stage::Parse, 10, 10)),
            fraction(&p(Stage::Link, 1, 1)),
            fraction(&p(Stage::Classify, 1, 1)),
            fraction(&p(Stage::Assemble, 1, 1)),
            fraction(&p(Stage::Done, 0, 0)),
        ];
        assert!(steps.windows(2).all(|w| w[0] <= w[1]), "{steps:?}");
        assert_eq!(steps[7], 1.0);
    }
    use std::process::Command;

    fn sh(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    }

    #[test]
    fn log_graph_at_and_diff() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        sh(d, &["init", "-q"]);
        std::fs::write(d.join("a.py"), "def one():\n    return 1\n").unwrap();
        sh(d, &["add", "."]);
        sh(d, &["commit", "-qm", "first"]);
        std::fs::write(
            d.join("a.py"),
            "def one():\n    if True:\n        return 1\n    return 0\n\ndef two():\n    return 2\n",
        )
        .unwrap();
        sh(d, &["add", "."]);
        sh(d, &["commit", "-qm", "second"]);

        let commits = log(d, 10).unwrap();
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].subject, "second");
        assert_eq!(commits[1].subject, "first");

        let old = graph_at(d, &commits[1].sha).unwrap();
        let new = graph_at(d, &commits[0].sha).unwrap();
        // The working tree is untouched and a second read comes from the cache.
        assert!(
            std::fs::read_to_string(d.join("a.py"))
                .unwrap()
                .contains("two")
        );
        assert_eq!(graph_at(d, &commits[1].sha).unwrap(), old);

        let df = diff(&old, &new);
        let st = |id: &str| df.functions.iter().find(|f| f.id == id).map(|f| f.status);
        assert_eq!(st("fn:a.py#two"), Some(Change::Added));
        assert_eq!(st("fn:a.py#one"), Some(Change::Changed));
        assert_eq!(df.files[0].status, Change::Changed);

        assert!(graph_at(d, "--help").is_err());

        // Both versions were opened, so both scores are known without analysing again.
        let known = known_scores(d, &commits);
        assert_eq!(known.len(), 2);
        assert_eq!(score_at(d, &commits[0].sha).unwrap(), known[0]);
        assert!(known[0].score <= 100 && !known[0].grade.is_empty());
    }
}
