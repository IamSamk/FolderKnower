//! Git mode: branches, tags, the remote address, a compare of any two commits, which
//! commits look stable, and cherry-pick.
//!
//! Built on `history` (which reads Git through the `git` command only). Everything here
//! is read-only except `set_remote` (stores an address, never contacts it) and
//! `pick_apply` (works in a separate worktree on a new branch, so the checkout the person
//! has open is never touched). Text from the person never reaches `git` as a revision:
//! names are looked up in the repository's own ref list and commits are hex ids.

use std::path::{Path, PathBuf};
use std::sync::{Arc, atomic::AtomicBool};

use ark_schema::SystemArchitectureGraph;
use serde::{Deserialize, Serialize};

use crate::Progress;
use crate::history::{self, Commit, GraphDiff, Score, git, valid_sha};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ref {
    pub name: String,
    /// The commit the ref points at (tags are followed to their commit).
    pub sha: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refs {
    /// The checked-out branch, or None when HEAD is detached.
    pub current: Option<String>,
    pub head: String,
    pub branches: Vec<Ref>,
    pub tags: Vec<Ref>,
}

/// Branches (local and remote-tracking) and tags, with the commit each points at.
pub fn refs(root: &Path) -> Result<Refs, String> {
    let head = git(root, &["rev-parse", "HEAD"])?.trim().to_owned();
    let current = git(root, &["symbolic-ref", "--short", "-q", "HEAD"])
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let raw = git(
        root,
        &[
            "for-each-ref",
            "--format=%(refname)%1f%(objectname)%1f%(*objectname)",
            "refs/heads",
            "refs/remotes",
            "refs/tags",
        ],
    )?;
    let mut branches = Vec::new();
    let mut tags = Vec::new();
    for line in raw.lines() {
        let mut it = line.split('\u{1f}');
        let (Some(full), Some(obj), peeled) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        let sha = peeled.filter(|p| !p.is_empty()).unwrap_or(obj);
        if !valid_sha(sha) {
            continue;
        }
        let r = |prefix: &str| Ref {
            name: full.trim_start_matches(prefix).to_owned(),
            sha: sha.to_owned(),
        };
        if full.starts_with("refs/heads/") {
            branches.push(r("refs/heads/"));
        } else if full.starts_with("refs/remotes/") {
            let b = r("refs/remotes/");
            if !b.name.ends_with("/HEAD") {
                branches.push(b);
            }
        } else if full.starts_with("refs/tags/") {
            tags.push(r("refs/tags/"));
        }
    }
    Ok(Refs {
        current,
        head,
        branches,
        tags,
    })
}

/// Resolve a branch or tag name, or a commit id, to a full commit id. Only names the
/// repository lists are accepted, so nothing else can be read as a Git option.
pub fn resolve(root: &Path, name: &str) -> Result<String, String> {
    if name == "HEAD" {
        return Ok(refs(root)?.head);
    }
    let all = refs(root)?;
    if let Some(r) = all
        .branches
        .iter()
        .chain(&all.tags)
        .find(|r| r.name == name)
    {
        return Ok(r.sha.clone());
    }
    if valid_sha(name) {
        let full = git(
            root,
            &["rev-parse", "--verify", "-q", &format!("{name}^{{commit}}")],
        )?;
        let full = full.trim();
        if valid_sha(full) {
            return Ok(full.to_owned());
        }
    }
    Err(format!("{name:?} is not a branch, tag or commit here"))
}

/// The newest `limit` commits of a branch, tag or commit, newest first.
pub fn log_of(root: &Path, name: &str, limit: usize) -> Result<Vec<Commit>, String> {
    history::log_from(root, &resolve(root, name)?, limit)
}

/// The first parent of a commit, if it has one.
pub fn parent_of(root: &Path, sha: &str) -> Result<Option<String>, String> {
    let full = resolve(root, sha)?;
    let raw = git(root, &["rev-list", "--parents", "-n1", &full])?;
    Ok(raw.split_whitespace().nth(1).map(str::to_owned))
}

// ---- remote ---------------------------------------------------------------------

/// The remote's address, preferring `origin`.
pub fn remote(root: &Path) -> Option<String> {
    let names = git(root, &["remote"]).ok()?;
    let name = if names.lines().any(|n| n.trim() == "origin") {
        "origin"
    } else {
        names.lines().next()?.trim()
    };
    let url = git(root, &["config", "--get", &format!("remote.{name}.url")]).ok()?;
    let url = url.trim();
    (!url.is_empty()).then(|| url.to_owned())
}

/// Whether `url` looks like a Git address: https, http, ssh, git, or `user@host:path`.
pub fn valid_remote(url: &str) -> bool {
    let u = url.trim();
    if u.is_empty() || u.len() > 300 || u.starts_with('-') || u.chars().any(char::is_whitespace) {
        return false;
    }
    for scheme in ["https://", "http://", "ssh://", "git://"] {
        if let Some(rest) = u.strip_prefix(scheme) {
            return rest.contains('.') || rest.starts_with("localhost");
        }
    }
    // scp style: git@github.com:owner/repo.git
    match u.split_once(':') {
        Some((host, path)) => host.contains('@') && host.contains('.') && !path.is_empty(),
        None => false,
    }
}

/// Store the remote address as `origin` (add, or change it if one exists). Never
/// contacts the address.
pub fn set_remote(root: &Path, url: &str) -> Result<(), String> {
    let url = url.trim();
    if !valid_remote(url) {
        return Err(
            "That does not look like a Git address. Try https://github.com/owner/repo".into(),
        );
    }
    let has_origin = git(root, &["remote"])?
        .lines()
        .any(|n| n.trim() == "origin");
    let verb = if has_origin { "set-url" } else { "add" };
    git(root, &["remote", verb, "origin", "--", url]).map(|_| ())
}

/// The web page for a remote on a known host (GitHub, GitLab, Bitbucket, Codeberg), so a
/// commit can link to `<page>/commit/<sha>`.
pub fn web_page(url: &str) -> Option<String> {
    let u = url.trim();
    let (host, path) = if let Some(rest) = u
        .strip_prefix("git@")
        .or_else(|| u.strip_prefix("ssh://git@"))
    {
        rest.split_once(':').or_else(|| rest.split_once('/'))?
    } else {
        let rest = u
            .strip_prefix("https://")
            .or_else(|| u.strip_prefix("http://"))?;
        let rest = rest.split_once('@').map_or(rest, |(_, r)| r);
        rest.split_once('/')?
    };
    const HOSTS: [&str; 4] = ["github.com", "gitlab.com", "bitbucket.org", "codeberg.org"];
    if !HOSTS.contains(&host) {
        return None;
    }
    let path = path.trim_end_matches('/').trim_end_matches(".git");
    (path.split('/').count() >= 2).then(|| format!("https://{host}/{path}"))
}

// ---- compare --------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Compare {
    pub base: String,
    pub head: String,
    /// What changed from `base` to `head`.
    pub diff: GraphDiff,
}

/// Both versions' graphs and what changed from `base` to `head`. `base` None means the
/// head commit's first parent (an empty project when it is the first commit).
pub fn compare(
    root: &Path,
    base: Option<&str>,
    head: &str,
) -> Result<(SystemArchitectureGraph, SystemArchitectureGraph, Compare), String> {
    compare_run(root, base, head, None, &|_| {})
}

/// `compare` with progress (0 to 1 over both versions) and a cancel flag.
pub fn compare_run(
    root: &Path,
    base: Option<&str>,
    head: &str,
    cancel: Option<Arc<AtomicBool>>,
    report: &(dyn Fn(f32) + Sync),
) -> Result<(SystemArchitectureGraph, SystemArchitectureGraph, Compare), String> {
    let head_sha = resolve(root, head)?;
    let base_sha = match base {
        Some(b) => Some(resolve(root, b)?),
        None => parent_of(root, &head_sha)?,
    };
    let parts: f32 = if base_sha.is_some() { 2.0 } else { 1.0 };
    // The analyser's stages are not strictly in order; the bar only ever moves forward.
    let best = std::sync::Mutex::new(0.0_f32);
    let forward = |f: f32| {
        let mut b = best.lock().unwrap_or_else(|e| e.into_inner());
        if f > *b {
            *b = f;
            report(f);
        }
    };
    let step = |i: f32| move |p: Progress| forward((i + history::fraction(&p)) / parts);
    let after = history::graph_at_run(root, &head_sha, cancel.clone(), &step(0.0))?;
    forward(1.0 / parts);
    let before = match &base_sha {
        Some(b) => history::graph_at_run(root, b, cancel, &step(1.0))?,
        None => empty_like(&after),
    };
    forward(1.0);
    let diff = history::diff(&before, &after);
    Ok((
        before,
        after,
        Compare {
            base: base_sha.unwrap_or_default(),
            head: head_sha,
            diff,
        },
    ))
}

fn empty_like(g: &SystemArchitectureGraph) -> SystemArchitectureGraph {
    let mut e = g.clone();
    for t in &mut e.tiers {
        t.clusters.clear();
    }
    e.integrity = None;
    e
}

// ---- stable versions ------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stable {
    pub sha: String,
    /// Why this commit counts as stable, in plain words.
    pub reason: String,
}

/// Which commits look stable. A release tag always counts, then a branch tip, then a
/// commit scored A or B that is not followed within a week by a drop of 10 or more.
/// `commits` is newest first. Only scores passed in are used; none is made up.
pub fn stable(commits: &[Commit], refs: &Refs, scores: &[Score]) -> Vec<Stable> {
    let score_of = |sha: &str| scores.iter().find(|s| s.sha == sha);
    let mut out: Vec<Stable> = Vec::new();
    for c in commits {
        let tag = refs.tags.iter().find(|t| t.sha == c.sha);
        let tip = refs.branches.iter().find(|b| b.sha == c.sha);
        let reason = if let Some(t) = tag {
            Some(format!("release tag {}", t.name))
        } else if let Some(b) = tip {
            Some(format!("tip of {}", b.name))
        } else {
            score_of(&c.sha)
                .filter(|s| matches!(s.grade.as_str(), "A" | "B"))
                .filter(|s| !drops_soon(commits, c, s.score, &score_of))
                .map(|s| format!("integrity {} {}, holds for a week", s.grade, s.score))
        };
        if let Some(reason) = reason {
            out.push(Stable {
                sha: c.sha.clone(),
                reason,
            });
        }
    }
    out
}

/// True when a newer commit within 7 days has a score 10 or more lower.
fn drops_soon<'a>(
    commits: &[Commit],
    c: &Commit,
    score: u32,
    score_of: &impl Fn(&str) -> Option<&'a Score>,
) -> bool {
    let Some(t0) = epoch_day(&c.date) else {
        return false;
    };
    commits
        .iter()
        .take_while(|n| n.sha != c.sha)
        .filter(|n| epoch_day(&n.date).is_some_and(|t| t - t0 <= 7))
        .filter_map(|n| score_of(&n.sha))
        .any(|n| n.score + 10 <= score)
}

/// Whole days since 1970 for an ISO date (`YYYY-MM-DD...`), good enough for a week.
fn epoch_day(iso: &str) -> Option<i64> {
    let y: i64 = iso.get(0..4)?.parse().ok()?;
    let m: i64 = iso.get(5..7)?.parse().ok()?;
    let d: i64 = iso.get(8..10)?.parse().ok()?;
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

// ---- cherry-pick ----------------------------------------------------------------

/// What a cherry-pick would change: the commit's own change, versus its parent.
pub fn pick_preview(root: &Path, sha: &str) -> Result<Compare, String> {
    pick_preview_run(root, sha, None, &|_| {})
}

/// `pick_preview` with progress and a cancel flag.
pub fn pick_preview_run(
    root: &Path,
    sha: &str,
    cancel: Option<Arc<AtomicBool>>,
    report: &(dyn Fn(f32) + Sync),
) -> Result<Compare, String> {
    refuse_merge(root, sha)?;
    compare_run(root, None, sha, cancel, report).map(|(_, _, c)| c)
}

fn refuse_merge(root: &Path, sha: &str) -> Result<(), String> {
    let full = resolve(root, sha)?;
    let raw = git(root, &["rev-list", "--parents", "-n1", &full])?;
    if raw.split_whitespace().count() > 2 {
        return Err("That is a merge commit. Pick the commits it merged instead.".into());
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Picked {
    /// The new branch that holds the picked commit on top of HEAD.
    pub branch: String,
    pub sha: String,
}

/// Cherry-pick `sha` onto a new branch `fknow/pick-<short id>` made from HEAD. It works in
/// a separate worktree, so the open checkout (and any changes in it) stay as they are. On
/// a conflict nothing is kept: the worktree and branch are removed and the colliding files
/// are named in the error. `confirmed` must be true: the caller sets it only after the
/// person pressed the confirm button.
pub fn pick_apply(root: &Path, sha: &str, confirmed: bool) -> Result<Picked, String> {
    if !confirmed {
        return Err("A cherry-pick needs the person's confirmation first.".into());
    }
    refuse_merge(root, sha)?;
    let full = resolve(root, sha)?;
    let base = format!("fknow/pick-{}", &full[..7]);
    let all = refs(root)?;
    let mut branch = base.clone();
    let mut n = 2;
    while all.branches.iter().any(|b| b.name == branch) {
        branch = format!("{base}-{n}");
        n += 1;
    }
    let dir: PathBuf = history::history_dir(root).join(format!("pick-{}", &full[..12]));
    let _ = std::fs::remove_dir_all(&dir);
    if let Some(p) = dir.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let dir_s = dir.to_string_lossy().into_owned();
    git(
        root,
        &["worktree", "add", "-q", "-b", &branch, &dir_s, "HEAD"],
    )?;
    let cleanup = |drop_branch: bool| {
        let _ = git(root, &["worktree", "remove", "--force", &dir_s]);
        let _ = std::fs::remove_dir_all(&dir);
        if drop_branch {
            let _ = git(root, &["branch", "-D", &branch]);
        }
    };
    // A commit needs a committer. Use the person's own setting; only when none is set
    // (a fresh machine), fall back to a neutral name so the pick can still be made.
    let has = |key: &str| git(root, &["config", "--get", key]).is_ok_and(|v| !v.trim().is_empty());
    let mut args: Vec<&str> = Vec::new();
    if !has("user.name") {
        args.extend(["-c", "user.name=FolderKnower"]);
    }
    if !has("user.email") {
        args.extend(["-c", "user.email=folderknower@localhost"]);
    }
    args.extend(["cherry-pick", "-x", &full]);
    match git(&dir, &args) {
        Ok(_) => {
            let new = git(&dir, &["rev-parse", "HEAD"]).map(|s| s.trim().to_owned());
            cleanup(false);
            Ok(Picked { branch, sha: new? })
        }
        Err(e) => {
            let clash = git(&dir, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default();
            let _ = git(&dir, &["cherry-pick", "--abort"]);
            cleanup(true);
            let files: Vec<&str> = clash.lines().collect();
            Err(if files.is_empty() {
                e
            } else {
                format!(
                    "The change collides with this branch in: {}",
                    files.join(", ")
                )
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn sh(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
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
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn commit(d: &Path, file: &str, body: &str, msg: &str) {
        std::fs::write(d.join(file), body).unwrap();
        sh(d, &["add", "."]);
        sh(d, &["commit", "-qm", msg]);
    }

    fn repo() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        sh(tmp.path(), &["init", "-q", "-b", "main"]);
        tmp
    }

    #[test]
    fn refs_tags_and_resolve() {
        let t = repo();
        let d = t.path();
        commit(d, "a.py", "def one():\n    return 1\n", "first");
        sh(d, &["tag", "-a", "v1", "-m", "release"]);
        sh(d, &["branch", "side"]);
        let r = refs(d).unwrap();
        assert_eq!(r.current.as_deref(), Some("main"));
        assert_eq!(r.tags[0].name, "v1");
        assert_eq!(
            r.tags[0].sha, r.head,
            "an annotated tag points at its commit"
        );
        assert_eq!(r.branches.len(), 2);
        assert_eq!(resolve(d, "side").unwrap(), r.head);
        assert!(resolve(d, "--help").is_err());
        assert!(resolve(d, "nope").is_err());
    }

    #[test]
    fn remote_set_and_read() {
        let t = repo();
        let d = t.path();
        assert_eq!(remote(d), None);
        assert!(set_remote(d, "not a url").is_err());
        assert!(set_remote(d, "--upload-pack=x").is_err());
        set_remote(d, "https://github.com/owner/repo.git").unwrap();
        assert_eq!(
            remote(d).as_deref(),
            Some("https://github.com/owner/repo.git")
        );
        set_remote(d, "git@github.com:owner/other.git").unwrap();
        assert_eq!(remote(d).as_deref(), Some("git@github.com:owner/other.git"));
    }

    #[test]
    fn remote_shapes_and_web_page() {
        for ok in [
            "https://github.com/a/b",
            "git@gitlab.com:a/b.git",
            "ssh://git@host.io/a/b",
            "git://x.org/a",
        ] {
            assert!(valid_remote(ok), "{ok}");
        }
        for bad in ["", "foo", "-x", "https://", "a b", "C:\\repo"] {
            assert!(!valid_remote(bad), "{bad}");
        }
        assert_eq!(
            web_page("git@github.com:o/r.git").as_deref(),
            Some("https://github.com/o/r")
        );
        assert_eq!(
            web_page("https://user@gitlab.com/o/r/").as_deref(),
            Some("https://gitlab.com/o/r")
        );
        assert_eq!(web_page("https://example.com/o/r"), None);
    }

    #[test]
    fn compare_defaults_to_parent() {
        let t = repo();
        let d = t.path();
        commit(d, "a.py", "def one():\n    return 1\n", "first");
        commit(
            d,
            "a.py",
            "def one():\n    return 1\n\ndef two():\n    return 2\n",
            "second",
        );
        let (_, _, c) = compare(d, None, "main").unwrap();
        let st = |id: &str| {
            c.diff
                .functions
                .iter()
                .find(|f| f.id == id)
                .map(|f| f.status)
        };
        assert_eq!(st("fn:a.py#two"), Some(history::Change::Added));
        // The first commit compares against an empty project: everything is added.
        let first = log_of(d, "main", 10).unwrap().pop().unwrap();
        let (_, _, c0) = compare(d, None, &first.sha).unwrap();
        assert!(c0.base.is_empty());
        assert!(
            c0.diff
                .functions
                .iter()
                .all(|f| f.status == history::Change::Added)
        );
    }

    #[test]
    fn compare_reports_progress_and_can_be_cancelled() {
        use std::sync::Mutex;
        let t = repo();
        let d = t.path();
        let nonce = d.to_string_lossy().len() + d.file_name().map_or(0, |n| n.len());
        commit(
            d,
            "a.py",
            &format!("def one_{nonce}_{}():\n    return 1\n", d.display())
                .replace(['/', '.', '-'], "_"),
            "first",
        );
        let seen = Mutex::new(Vec::new());
        let r = compare_run(d, None, "main", None, &|f| seen.lock().unwrap().push(f));
        assert!(r.is_ok());
        let v = seen.lock().unwrap().clone();
        assert_eq!(v.last(), Some(&1.0));
        assert!(v.windows(2).all(|w| w[0] <= w[1]), "{v:?}");

        commit(
            d,
            "a.py",
            &format!("def two_{}():\n    return 2\n", d.display()).replace(['/', '.', '-'], "_"),
            "second",
        );
        let stop = Arc::new(AtomicBool::new(true));
        let e = compare_run(d, None, "main", Some(stop), &|_| {}).unwrap_err();
        assert!(e.to_lowercase().contains("cancelled"), "{e}");
    }

    #[test]
    fn stable_marks() {
        let c = |sha: &str, date: &str| Commit {
            sha: sha.into(),
            tree: sha.into(),
            date: date.into(),
            author: "a".into(),
            subject: "s".into(),
        };
        // Newest first.
        let commits = [
            c("dddd", "2026-01-20T00:00:00Z"),
            c("cccc", "2026-01-10T00:00:00Z"),
            c("bbbb", "2026-01-09T00:00:00Z"),
            c("aaaa", "2026-01-01T00:00:00Z"),
        ];
        let refs = Refs {
            current: Some("main".into()),
            head: "dddd".into(),
            branches: vec![Ref {
                name: "main".into(),
                sha: "dddd".into(),
            }],
            tags: vec![Ref {
                name: "v1".into(),
                sha: "aaaa".into(),
            }],
        };
        let sc = |sha: &str, score: u32, grade: &str| Score {
            sha: sha.into(),
            score,
            grade: grade.into(),
        };
        let scores = [sc("bbbb", 92, "A"), sc("cccc", 70, "C")];
        let s = stable(&commits, &refs, &scores);
        let has = |sha: &str| s.iter().find(|x| x.sha == sha).map(|x| x.reason.clone());
        assert_eq!(has("aaaa").as_deref(), Some("release tag v1"));
        assert_eq!(has("dddd").as_deref(), Some("tip of main"));
        // bbbb scored A but cccc, a day later, is 22 lower: not stable.
        assert_eq!(has("bbbb"), None);
        assert_eq!(has("cccc"), None);
        assert_eq!(epoch_day("1970-01-02T00:00:00Z"), Some(1));
    }

    #[test]
    fn cherry_pick_on_new_branch_and_conflict() {
        let t = repo();
        let d = t.path();
        commit(d, "a.py", "def one():\n    return 1\n", "first");
        sh(d, &["switch", "-q", "-c", "feat"]);
        commit(d, "b.py", "def two():\n    return 2\n", "add two");
        let two = log_of(d, "feat", 1).unwrap().remove(0);
        commit(d, "a.py", "def one():\n    return 11\n", "change one");
        let one = log_of(d, "feat", 1).unwrap().remove(0);
        sh(d, &["switch", "-q", "main"]);
        // A dirty file in the open checkout must survive.
        std::fs::write(d.join("a.py"), "def one():\n    return 1\n# mine\n").unwrap();

        let pre = pick_preview(d, &two.sha).unwrap();
        assert_eq!(pre.diff.files[0].status, history::Change::Added);
        assert!(
            pick_apply(d, &two.sha, false).is_err(),
            "needs confirmation"
        );

        let p = pick_apply(d, &two.sha, true).unwrap();
        assert_eq!(p.branch, format!("fknow/pick-{}", &two.sha[..7]));
        assert!(
            refs(d)
                .unwrap()
                .branches
                .iter()
                .any(|b| b.name == p.branch && b.sha == p.sha)
        );
        assert_eq!(refs(d).unwrap().current.as_deref(), Some("main"));
        assert!(!d.join("b.py").exists(), "the open checkout is untouched");
        assert!(
            std::fs::read_to_string(d.join("a.py"))
                .unwrap()
                .contains("# mine")
        );

        // Picking the same commit again gets a fresh branch name.
        let again = pick_apply(d, &two.sha, true).unwrap();
        assert_eq!(again.branch, format!("{}-2", p.branch));

        // `change one` edits a line that main (after the pick of nothing) still has: no
        // conflict. Make main diverge so it collides.
        sh(d, &["checkout", "--", "a.py"]);
        commit(d, "a.py", "def one():\n    return 5\n", "main edits one");
        let before = refs(d).unwrap().branches.len();
        let e = pick_apply(d, &one.sha, true).unwrap_err();
        assert!(e.contains("a.py"), "{e}");
        assert_eq!(
            refs(d).unwrap().branches.len(),
            before,
            "a failed pick leaves no branch"
        );
    }
}
