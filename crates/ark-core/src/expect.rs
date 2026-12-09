//! Expectations: checkable sentences about the graph, kept in `.fknow/expectations.json`
//! and checked on every scan and every proposal.
//!
//! Three kinds, each answered from the graph alone with the path that proves or breaks it:
//! - `reaches`: a function reaches another function (or any function in a file) by calls.
//! - `neverImports`: no file under one path prefix imports a file under another.
//! - `maxComplexity`: every function under a path prefix (or one function) stays at or
//!   under a cyclomatic limit.

use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
};

use ark_schema::{FunctionNode, SourceFileNode, SystemArchitectureGraph};
use serde::{Deserialize, Serialize};

/// Where expectations live, relative to the repository root.
pub const EXPECTATIONS_FILE: &str = ".fknow/expectations.json";

/// Calls followed at most when looking for a path.
const MAX_HOPS: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", deny_unknown_fields)]
pub enum Rule {
    /// `from` and `to` are function ids or names; `to` may also be a file path.
    #[serde(rename_all = "camelCase")]
    Reaches { from: String, to: String },
    /// Path prefixes, e.g. `apps/web/` and `crates/ark-db/`.
    #[serde(rename_all = "camelCase")]
    NeverImports { from: String, to: String },
    /// `target` is a path prefix or a function id or name.
    #[serde(rename_all = "camelCase")]
    MaxComplexity { target: String, cyclomatic: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Expectation {
    /// The sentence as the person wrote it, e.g. "Save reaches the todos store".
    pub text: String,
    #[serde(flatten)]
    pub rule: Rule,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub text: String,
    pub passed: bool,
    /// Why, in one line, e.g. "save -> store -> write (3 calls)".
    pub reason: String,
    /// Node ids on the proving path (passed) or the breaking nodes (failed), in order.
    pub path: Vec<String>,
}

type Fns<'a> = BTreeMap<&'a str, (&'a SourceFileNode, &'a FunctionNode)>;

fn files(g: &SystemArchitectureGraph) -> impl Iterator<Item = &SourceFileNode> {
    g.tiers
        .iter()
        .flat_map(|t| &t.clusters)
        .flat_map(|c| &c.files)
}

fn fns(g: &SystemArchitectureGraph) -> Fns<'_> {
    files(g)
        .flat_map(|f| f.functions.iter().map(move |x| (x.id.as_str(), (f, x))))
        .collect()
}

/// Function ids for an id, a name, or (when `files_ok`) every function in a file path.
fn resolve<'a>(fs: &Fns<'a>, q: &str, files_ok: bool) -> Vec<&'a str> {
    if let Some((id, _)) = fs.get_key_value(q) {
        return vec![id];
    }
    let by_name: Vec<&str> = fs
        .iter()
        .filter(|(_, (_, x))| x.name == q)
        .map(|(id, _)| *id)
        .collect();
    if !by_name.is_empty() || !files_ok {
        return by_name;
    }
    let path = q.trim_start_matches("file:");
    fs.iter()
        .filter(|(_, (f, _))| f.path == path)
        .map(|(id, _)| *id)
        .collect()
}

fn name<'a>(fs: &Fns<'a>, id: &'a str) -> &'a str {
    fs.get(id).map_or(id, |(_, x)| x.name.as_str())
}

fn reaches(fs: &Fns<'_>, text: &str, from: &str, to: &str) -> Outcome {
    let out = |passed, reason: String, path| Outcome {
        text: text.to_owned(),
        passed,
        reason,
        path,
    };
    let starts = resolve(fs, from, false);
    let goals = resolve(fs, to, true);
    if starts.is_empty() {
        return out(false, format!("no function {from:?}"), vec![]);
    }
    if goals.is_empty() {
        return out(false, format!("no function or file {to:?}"), vec![]);
    }
    let mut prev: BTreeMap<&str, Option<&str>> = starts.iter().map(|s| (*s, None)).collect();
    let mut q: VecDeque<(&str, usize)> = starts.iter().map(|s| (*s, 0)).collect();
    while let Some((at, hop)) = q.pop_front() {
        if goals.contains(&at) {
            let mut path = vec![at];
            while let Some(Some(p)) = prev.get(path[path.len() - 1]) {
                path.push(p);
            }
            path.reverse();
            let chain: Vec<&str> = path.iter().map(|i| name(fs, i)).collect();
            return out(
                true,
                format!("{} ({} calls)", chain.join(" -> "), path.len() - 1),
                path.into_iter().map(str::to_owned).collect(),
            );
        }
        if hop >= MAX_HOPS {
            continue;
        }
        let Some((_, f)) = fs.get(at) else { continue };
        for e in &f.calls {
            if let Some((id, _)) = fs.get_key_value(e.target.as_str())
                && !prev.contains_key(id)
            {
                prev.insert(id, Some(at));
                q.push_back((id, hop + 1));
            }
        }
    }
    out(
        false,
        format!(
            "{} never reaches {to} ({} functions reachable)",
            name(fs, starts[0]),
            prev.len()
        ),
        starts.iter().map(|s| (*s).to_owned()).collect(),
    )
}

fn never_imports(g: &SystemArchitectureGraph, text: &str, from: &str, to: &str) -> Outcome {
    let path_of: BTreeMap<&str, &str> =
        files(g).map(|f| (f.id.as_str(), f.path.as_str())).collect();
    let mut bad: Vec<(String, String)> = Vec::new();
    for f in files(g).filter(|f| f.path.starts_with(from)) {
        for e in &f.imports {
            if path_of
                .get(e.target.as_str())
                .is_some_and(|t| t.starts_with(to))
            {
                bad.push((f.id.clone(), e.target.clone()));
            }
        }
    }
    let passed = bad.is_empty();
    Outcome {
        text: text.to_owned(),
        passed,
        reason: bad.first().map_or_else(
            || format!("no file under {from} imports {to}"),
            |(a, b)| {
                format!(
                    "{} imports {}{}",
                    a.trim_start_matches("file:"),
                    b.trim_start_matches("file:"),
                    if bad.len() > 1 {
                        format!(" (+{} more)", bad.len() - 1)
                    } else {
                        String::new()
                    }
                )
            },
        ),
        path: bad.into_iter().flat_map(|(a, b)| [a, b]).collect(),
    }
}

fn max_complexity(fs: &Fns<'_>, text: &str, target: &str, limit: u32) -> Outcome {
    let named = resolve(fs, target, true);
    let ids: Vec<&str> = if named.is_empty() {
        fs.iter()
            .filter(|(_, (f, _))| f.path.starts_with(target))
            .map(|(id, _)| *id)
            .collect()
    } else {
        named
    };
    let mut over: Vec<(&str, u32)> = ids
        .iter()
        .filter_map(|id| {
            let c = fs.get(id)?.1.complexity.cyclomatic;
            (c > limit).then_some((*id, c))
        })
        .collect();
    over.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    Outcome {
        text: text.to_owned(),
        passed: over.is_empty() && !ids.is_empty(),
        reason: if ids.is_empty() {
            format!("nothing matches {target:?}")
        } else if let Some((id, c)) = over.first() {
            format!(
                "{} has cyclomatic {c} > {limit}{}",
                name(fs, id),
                if over.len() > 1 {
                    format!(" (+{} more)", over.len() - 1)
                } else {
                    String::new()
                }
            )
        } else {
            format!("{} functions at or under {limit}", ids.len())
        },
        path: over.into_iter().map(|(id, _)| id.to_owned()).collect(),
    }
}

/// Check one expectation against the graph.
pub fn check(g: &SystemArchitectureGraph, e: &Expectation) -> Outcome {
    let fs = fns(g);
    match &e.rule {
        Rule::Reaches { from, to } => reaches(&fs, &e.text, from, to),
        Rule::NeverImports { from, to } => never_imports(g, &e.text, from, to),
        Rule::MaxComplexity { target, cyclomatic } => {
            max_complexity(&fs, &e.text, target, *cyclomatic)
        }
    }
}

pub fn check_all(g: &SystemArchitectureGraph, list: &[Expectation]) -> Vec<Outcome> {
    list.iter().map(|e| check(g, e)).collect()
}

/// The repository's expectations; none when the file is missing. A file that does not
/// parse is an error, so a typo is not read as "no expectations".
pub fn load(root: &Path) -> Result<Vec<Expectation>, String> {
    match std::fs::read_to_string(root.join(EXPECTATIONS_FILE)) {
        Ok(s) => serde_json::from_str(&s).map_err(|e| format!("{EXPECTATIONS_FILE}: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{EXPECTATIONS_FILE}: {e}")),
    }
}

pub fn save(root: &Path, list: &[Expectation]) -> std::io::Result<()> {
    crate::proposal::fknow_dir(root, ".fknow")?;
    std::fs::write(
        root.join(EXPECTATIONS_FILE),
        serde_json::to_string_pretty(list).unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph() -> (tempfile::TempDir, SystemArchitectureGraph) {
        let dir = tempfile::tempdir().unwrap();
        let w = |p: &str, s: &str| {
            let full = dir.path().join(p);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, s).unwrap();
        };
        w(
            "src/ui/save.ts",
            "import { store } from '../db/store';\nexport function save(x: string) {\n  return store(x);\n}\n",
        );
        w(
            "src/db/store.ts",
            "export function store(x: string) {\n  return write(x);\n}\nfunction write(x: string) {\n  if (x) { return 1; } else if (x === 'a') { return 2; } else if (x === 'b') { return 3; }\n  return 0;\n}\n",
        );
        w(
            "src/ui/view.ts",
            "export function view() {\n  return 1;\n}\n",
        );
        let opts = crate::Options {
            no_cache: true,
            ..crate::Options::default()
        };
        let (g, _) = crate::analyze(dir.path(), &opts, &|_| {}).unwrap();
        (dir, g)
    }

    fn e(rule: Rule) -> Expectation {
        Expectation {
            text: "t".into(),
            rule,
        }
    }

    #[test]
    fn reaches_finds_the_call_path() {
        let (_d, g) = graph();
        let o = check(
            &g,
            &e(Rule::Reaches {
                from: "save".into(),
                to: "write".into(),
            }),
        );
        assert!(o.passed, "{o:?}");
        assert_eq!(o.reason, "save -> store -> write (2 calls)");
        let o = check(
            &g,
            &e(Rule::Reaches {
                from: "view".into(),
                to: "src/db/store.ts".into(),
            }),
        );
        assert!(!o.passed);
    }

    #[test]
    fn never_imports_names_the_import() {
        let (_d, g) = graph();
        let o = check(
            &g,
            &e(Rule::NeverImports {
                from: "src/ui/".into(),
                to: "src/db/".into(),
            }),
        );
        assert!(!o.passed);
        assert!(
            o.reason
                .starts_with("src/ui/save.ts imports src/db/store.ts"),
            "{}",
            o.reason
        );
        let o = check(
            &g,
            &e(Rule::NeverImports {
                from: "src/db/".into(),
                to: "src/ui/".into(),
            }),
        );
        assert!(o.passed);
    }

    #[test]
    fn max_complexity_and_file_round_trip() {
        let (d, g) = graph();
        let o = check(
            &g,
            &e(Rule::MaxComplexity {
                target: "src/db/".into(),
                cyclomatic: 2,
            }),
        );
        assert!(!o.passed);
        assert!(o.reason.starts_with("write has cyclomatic"), "{}", o.reason);
        assert!(load(d.path()).unwrap().is_empty());
        let list = vec![e(Rule::NeverImports {
            from: "a/".into(),
            to: "b/".into(),
        })];
        save(d.path(), &list).unwrap();
        assert_eq!(load(d.path()).unwrap(), list);
        let raw = std::fs::read_to_string(d.path().join(EXPECTATIONS_FILE)).unwrap();
        assert!(raw.contains("\"kind\": \"neverImports\""), "{raw}");
    }
}
