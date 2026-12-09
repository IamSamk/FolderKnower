//! Codebase integrity rating: a deterministic 0-100 score with an A-E grade.
//!
//! Five dimensions, each the share of code that passes one fixed rule, so every lost
//! point points at a line. Nothing here reads files or runs a model: it is a pure
//! function of the graph.

use std::collections::{BTreeMap, BTreeSet};

pub use ark_schema::{
    IntegrityDimension as Dimension, IntegrityHotspot as Hotspot, IntegrityOffender,
    IntegrityRating,
};
use ark_schema::{NonCodeKind, Severity, SourceFileNode, SystemArchitectureGraph};
use ark_structure::is_test_path;

pub const MAX_CYCLOMATIC: u32 = 10;
pub const MAX_COGNITIVE: u32 = 15;
pub const MAX_NESTING: u32 = 4;
pub const MAX_FN_LINES: u32 = 60;
pub const MAX_FILE_LINES: u32 = 600;
pub const MAX_FAN_OUT: usize = 20;
/// Offenders listed per dimension.
const TOP: usize = 10;

/// An offender while ranking; `badness` orders them and is then dropped.
struct Offender {
    node_id: String,
    proof: String,
    measured: String,
    fix: String,
    badness: f64,
}

pub fn grade(score: u32) -> &'static str {
    match score {
        90.. => "A",
        80..=89 => "B",
        70..=79 => "C",
        55..=69 => "D",
        _ => "E",
    }
}

fn source_files(g: &SystemArchitectureGraph) -> Vec<&SourceFileNode> {
    let mut v: Vec<&SourceFileNode> = g
        .tiers
        .iter()
        .flat_map(|t| t.clusters.iter())
        .flat_map(|c| c.files.iter())
        .filter(|f| !is_test_path(&f.path) && !f.path.ends_with("/tests.rs"))
        .collect();
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v.dedup_by(|a, b| a.id == b.id);
    v
}

fn pct(passed: f64, total: f64) -> u32 {
    if total <= 0.0 {
        100
    } else {
        ((passed / total) * 100.0).round().clamp(0.0, 100.0) as u32
    }
}

fn finish(mut offenders: Vec<Offender>) -> Vec<IntegrityOffender> {
    offenders.sort_by(|a, b| {
        b.badness
            .total_cmp(&a.badness)
            .then_with(|| a.node_id.cmp(&b.node_id))
    });
    offenders.truncate(TOP);
    offenders
        .into_iter()
        .map(|o| IntegrityOffender {
            node_id: o.node_id,
            proof: o.proof,
            measured: o.measured,
            fix: o.fix,
        })
        .collect()
}

/// Rust keeps unit tests in the file (`#[cfg(test)]`) or in a `mod tests;` next to it,
/// which no import edge shows.
pub fn has_inline_tests(src: &str) -> bool {
    src.lines().any(|l| {
        let l = l.trim();
        l.starts_with("#[cfg(test)]") || l == "#[test]" || l == "mod tests;"
    })
}

/// Rate a graph, reading Rust files under `root` to find their inline tests.
/// Adds an "Expectations" dimension when `.fknow/expectations.json` holds any.
pub fn rate_at(g: &SystemArchitectureGraph, root: &std::path::Path) -> IntegrityRating {
    let r = rate_with(g, &|path: &str| {
        path.ends_with(".rs")
            && std::fs::read_to_string(root.join(path)).is_ok_and(|s| has_inline_tests(&s))
    });
    let list = crate::expect::load(root).unwrap_or_default();
    with_expectations(r, &crate::expect::check_all(g, &list))
}

/// Weighted mean of the dimensions' scores, rounded.
fn overall(dimensions: &[Dimension]) -> u32 {
    let w: u32 = dimensions.iter().map(|d| d.weight).sum();
    if w == 0 {
        return 0;
    }
    let total: f64 = dimensions
        .iter()
        .map(|d| f64::from(d.weight) * f64::from(d.score))
        .sum();
    (total / f64::from(w)).round() as u32
}

/// Add the share of the project's expectations that hold as a sixth dimension (weight
/// 15). No expectations, no dimension: the rating is unchanged.
pub fn with_expectations(
    mut r: IntegrityRating,
    outcomes: &[crate::expect::Outcome],
) -> IntegrityRating {
    if outcomes.is_empty() {
        return r;
    }
    let passed = outcomes.iter().filter(|o| o.passed).count();
    let offenders = outcomes
        .iter()
        .filter(|o| !o.passed)
        .take(TOP)
        .map(|o| IntegrityOffender {
            node_id: o.path.first().cloned().unwrap_or_default(),
            proof: EXPECT_FILE.into(),
            measured: format!("{}: {}", o.text, o.reason),
            fix: "Change the code so it holds again, or update the expectation if the design changed.".into(),
        })
        .collect();
    r.dimensions.push(Dimension {
        id: "expectations".into(),
        label: "Expectations".into(),
        weight: 15,
        score: pct(passed as f64, outcomes.len() as f64),
        rule: format!("Each sentence in {EXPECT_FILE} holds."),
        passed: passed as u32,
        total: outcomes.len() as u32,
        offenders,
    });
    r.score = overall(&r.dimensions);
    r.grade = grade(r.score).to_owned();
    r
}

const EXPECT_FILE: &str = crate::expect::EXPECTATIONS_FILE;

/// Rate a graph alone (no inline-test lookup).
pub fn rate(g: &SystemArchitectureGraph) -> IntegrityRating {
    rate_with(g, &|_| false)
}

/// Rate a graph. Deterministic: the same graph and files always give the same rating.
/// `inline_tested(path)` says whether a source file holds its own tests.
pub fn rate_with(
    g: &SystemArchitectureGraph,
    inline_tested: &dyn Fn(&str) -> bool,
) -> IntegrityRating {
    let files = source_files(g);
    let nfiles = files.len() as f64;
    let nfns: usize = files.iter().map(|f| f.functions.len()).sum();
    // Per-file lost share in each dimension, for hotspots.
    let mut cost: BTreeMap<String, BTreeMap<&'static str, f64>> = BTreeMap::new();
    let mut add_cost = |file: &str, dim: &'static str, weight: u32, units: f64, of: f64| {
        if of > 0.0 {
            *cost
                .entry(file.to_owned())
                .or_default()
                .entry(dim)
                .or_insert(0.0) += f64::from(weight) * units / of;
        }
    };
    let file_ids: BTreeSet<&str> = files.iter().map(|f| f.id.as_str()).collect();
    // Borrow-friendly copies of file ids with 'static lifetime-free keys.
    let id_of = |id: &str| -> Option<&str> { file_ids.get(id).copied() };

    // Correctness.
    let mut worst: BTreeMap<&str, (bool, u32, String, u32)> = BTreeMap::new();
    if let Some(h) = &g.health {
        for i in &h.issues {
            let Some(fid) = id_of(&i.file_id) else {
                continue;
            };
            let e = worst
                .entry(fid)
                .or_insert((false, 0, String::new(), i.line));
            let is_err = i.severity == Severity::Error;
            if e.2.is_empty() || (is_err && !e.0) {
                e.0 |= is_err;
                e.2.clone_from(&i.message);
                e.3 = i.line;
            }
            e.1 += 1;
        }
    }
    let mut lost = 0.0;
    let mut offenders = Vec::new();
    for (fid, (is_err, n, msg, line)) in &worst {
        let units = if *is_err { 1.0 } else { 0.5 };
        lost += units;
        add_cost(fid, "correctness", 30, units, nfiles);
        offenders.push(Offender {
            node_id: (*fid).to_owned(),
            proof: format!("{}:{line}", fid.trim_start_matches("file:")),
            measured: format!(
                "{n} problem{}: {msg}",
                if *n == 1 { "" } else { "s" }
            ),
            fix: "Run `fknow check` and fix the errors first; nothing else matters if the file does not load.".into(),
            badness: units * 10.0 + f64::from(*n),
        });
    }
    let correctness = Dimension {
        id: "correctness".into(),
        label: "Correctness".into(),
        weight: 30,
        score: pct(nfiles - lost, nfiles),
        rule: "No error-level problem in the file (a warning costs half).".into(),
        passed: (nfiles - worst.len() as f64).max(0.0) as u32,
        total: nfiles as u32,
        offenders: finish(offenders),
    };

    // Complexity and size (per function).
    let mut cx_pass = 0usize;
    let mut size_pass = 0usize;
    let mut cx_off = Vec::new();
    let mut size_off = Vec::new();
    for f in &files {
        for func in &f.functions {
            let c = &func.complexity;
            let over_c = c.cyclomatic > MAX_CYCLOMATIC
                || c.cognitive > MAX_COGNITIVE
                || c.max_nesting > MAX_NESTING;
            let proof = format!("{}:{}", f.path, func.line_range.0);
            if over_c {
                add_cost(&f.id, "complexity", 25, 1.0, nfns as f64);
                cx_off.push(Offender {
                    node_id: func.id.clone(),
                    proof: proof.clone(),
                    measured: format!(
                        "{}: cyclomatic {}, cognitive {}, nesting {}",
                        func.name, c.cyclomatic, c.cognitive, c.max_nesting
                    ),
                    fix: "Split the branches into named helpers or return early to flatten the nesting.".into(),
                    badness: f64::from(c.cyclomatic) / f64::from(MAX_CYCLOMATIC)
                        + f64::from(c.cognitive) / f64::from(MAX_COGNITIVE)
                        + f64::from(c.max_nesting) / f64::from(MAX_NESTING),
                });
            } else {
                cx_pass += 1;
            }
            let len = func.line_range.1.saturating_sub(func.line_range.0) + 1;
            if len > MAX_FN_LINES {
                add_cost(&f.id, "size", 15, 1.0, nfns as f64 + nfiles);
                size_off.push(Offender {
                    node_id: func.id.clone(),
                    proof,
                    measured: format!("{}: {len} lines", func.name),
                    fix: "Pull each step into its own function so it reads as a list of calls."
                        .into(),
                    badness: f64::from(len) / f64::from(MAX_FN_LINES),
                });
            } else {
                size_pass += 1;
            }
        }
        if f.lines > MAX_FILE_LINES {
            add_cost(&f.id, "size", 15, 1.0, nfns as f64 + nfiles);
            size_off.push(Offender {
                node_id: f.id.clone(),
                proof: format!("{}:1", f.path),
                measured: format!("{} lines in one file", f.lines),
                fix: "Split the file by feature; Code map shows which functions call each other."
                    .into(),
                badness: f64::from(f.lines) / f64::from(MAX_FILE_LINES),
            });
        } else {
            size_pass += 1;
        }
    }
    let complexity = Dimension {
        id: "complexity".into(),
        label: "Complexity".into(),
        weight: 25,
        score: pct(cx_pass as f64, nfns as f64),
        rule: format!(
            "Cyclomatic <= {MAX_CYCLOMATIC}, cognitive <= {MAX_COGNITIVE}, nesting <= {MAX_NESTING}."
        ),
        passed: cx_pass as u32,
        total: nfns as u32,
        offenders: finish(cx_off),
    };
    let size = Dimension {
        id: "size".into(),
        label: "Size".into(),
        weight: 15,
        score: pct(size_pass as f64, (nfns + files.len()) as f64),
        rule: format!("Functions <= {MAX_FN_LINES} lines, files <= {MAX_FILE_LINES} lines."),
        passed: size_pass as u32,
        total: (nfns + files.len()) as u32,
        offenders: finish(size_off),
    };

    // Modularity: import cycles and fan-out.
    let adj: BTreeMap<&str, Vec<&str>> = files
        .iter()
        .map(|f| {
            let mut t: Vec<&str> = f
                .imports
                .iter()
                .filter_map(|e| id_of(&e.target))
                .filter(|t| *t != f.id)
                .collect();
            t.sort_unstable();
            t.dedup();
            (f.id.as_str(), t)
        })
        .collect();
    let cycles = cyclic_nodes(&adj);
    let mut mod_pass = 0usize;
    let mut mod_off = Vec::new();
    for f in &files {
        let out = adj.get(f.id.as_str()).map_or(0, Vec::len);
        let cyc = cycles.get(f.id.as_str());
        if cyc.is_none() && out <= MAX_FAN_OUT {
            mod_pass += 1;
            continue;
        }
        add_cost(&f.id, "modularity", 15, 1.0, nfiles);
        let mut parts = Vec::new();
        if let Some(size) = cyc {
            parts.push(format!("in an import cycle of {size} files"));
        }
        if out > MAX_FAN_OUT {
            parts.push(format!("imports {out} files"));
        }
        mod_off.push(Offender {
            node_id: f.id.clone(),
            proof: format!("{}:1", f.path),
            measured: parts.join(", "),
            fix: if cyc.is_some() {
                "Move what both files share into a third file so the imports point one way.".into()
            } else {
                "Group the imports behind one module, or split the file so each part needs fewer."
                    .into()
            },
            badness: cyc.map_or(0.0, |s| 1.0 + *s as f64 / 10.0) + out as f64 / MAX_FAN_OUT as f64,
        });
    }
    let modularity = Dimension {
        id: "modularity".into(),
        label: "Modularity".into(),
        weight: 15,
        score: pct(mod_pass as f64, nfiles),
        rule: format!("In no import cycle and imports <= {MAX_FAN_OUT} files."),
        passed: mod_pass as u32,
        total: nfiles as u32,
        offenders: finish(mod_off),
    };

    // Tests: a test file imports the source file.
    let tested: BTreeSet<&str> = g
        .non_code_nodes
        .iter()
        .filter(|n| n.kind == NonCodeKind::Test)
        .flat_map(|n| n.relates_to.iter().map(String::as_str))
        .collect();
    let mut test_pass = 0usize;
    let mut test_off = Vec::new();
    for f in &files {
        if tested.contains(f.id.as_str()) || inline_tested(&f.path) {
            test_pass += 1;
            continue;
        }
        add_cost(&f.id, "tests", 15, 1.0, nfiles);
        let n = f.functions.len();
        if n == 0 {
            continue;
        }
        test_off.push(Offender {
            node_id: f.id.clone(),
            proof: format!("{}:1", f.path),
            measured: format!("{n} functions, no test imports this file"),
            fix: "Add a test that imports this file and calls its busiest function.".into(),
            badness: f
                .functions
                .iter()
                .map(|x| f64::from(x.called_by.len() as u32 + 1))
                .sum(),
        });
    }
    let tests = Dimension {
        id: "tests".into(),
        label: "Tests".into(),
        weight: 15,
        score: pct(test_pass as f64, nfiles),
        rule: "A test file imports the source file, or the file holds its own tests (Rust).".into(),
        passed: test_pass as u32,
        total: nfiles as u32,
        offenders: finish(test_off),
    };

    let dimensions = vec![correctness, complexity, size, modularity, tests];
    let score = overall(&dimensions);

    let path_of: BTreeMap<&str, &str> = files
        .iter()
        .map(|f| (f.id.as_str(), f.path.as_str()))
        .collect();
    let mut hotspots: Vec<Hotspot> = cost
        .into_iter()
        .map(|(fid, dims)| Hotspot {
            file_id: fid.clone(),
            path: path_of
                .get(fid.as_str())
                .copied()
                .unwrap_or_default()
                .to_owned(),
            cost: (dims.values().sum::<f64>() * 100.0).round() / 100.0,
            fails: dims.keys().map(|d| (*d).to_owned()).collect(),
        })
        .filter(|h| h.fails.iter().any(|d| d != "tests"))
        .collect();
    hotspots.sort_by(|a, b| b.cost.total_cmp(&a.cost).then_with(|| a.path.cmp(&b.path)));
    hotspots.truncate(TOP);

    IntegrityRating {
        score,
        grade: grade(score).to_owned(),
        dimensions,
        hotspots,
        files: files.len() as u32,
        functions: nfns as u32,
    }
}

/// Nodes that sit in a strongly connected component of two or more, with its size.
/// Iterative Tarjan, so deep import chains cannot overflow the stack.
fn cyclic_nodes<'a>(adj: &BTreeMap<&'a str, Vec<&'a str>>) -> BTreeMap<&'a str, usize> {
    let nodes: Vec<&str> = adj.keys().copied().collect();
    let idx: BTreeMap<&str, usize> = nodes.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let succ: Vec<Vec<usize>> = nodes
        .iter()
        .map(|n| adj[n].iter().filter_map(|t| idx.get(t).copied()).collect())
        .collect();
    let n = nodes.len();
    let mut index = vec![usize::MAX; n];
    let mut low = vec![0; n];
    let mut on = vec![false; n];
    let mut stack = Vec::new();
    let mut next = 0;
    let mut out = BTreeMap::new();
    for root in 0..n {
        if index[root] != usize::MAX {
            continue;
        }
        let mut call: Vec<(usize, usize)> = vec![(root, 0)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on[root] = true;
        while let Some(&mut (v, ref mut i)) = call.last_mut() {
            if *i < succ[v].len() {
                let w = succ[v][*i];
                *i += 1;
                if index[w] == usize::MAX {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on[w] = true;
                    call.push((w, 0));
                } else if on[w] {
                    low[v] = low[v].min(index[w]);
                }
            } else {
                call.pop();
                if let Some(&(p, _)) = call.last() {
                    low[p] = low[p].min(low[v]);
                }
                if low[v] == index[v] {
                    let mut comp = Vec::new();
                    while let Some(w) = stack.pop() {
                        on[w] = false;
                        comp.push(w);
                        if w == v {
                            break;
                        }
                    }
                    if comp.len() > 1 {
                        for w in &comp {
                            out.insert(nodes[*w], comp.len());
                        }
                    }
                }
            }
        }
    }
    out
}

/// Plain-text report, one line per dimension and offender.
pub fn text(r: &IntegrityRating) -> String {
    use std::fmt::Write;
    let mut s = format!(
        "Integrity {} ({}/100) over {} files, {} functions\n",
        r.grade, r.score, r.files, r.functions
    );
    for d in &r.dimensions {
        let _ = writeln!(
            s,
            "\n{:<12} {:>3}/100  x{:<3} {}/{} pass  {}",
            d.label, d.score, d.weight, d.passed, d.total, d.rule
        );
        for o in &d.offenders {
            let _ = writeln!(s, "  {}  {}", o.proof, o.measured);
        }
    }
    if !r.hotspots.is_empty() {
        s.push_str("\nStart here (points lost per file):\n");
        for h in &r.hotspots {
            let _ = writeln!(s, "  {:>6.2}  {}  [{}]", h.cost, h.path, h.fails.join(", "));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_detection() {
        let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        adj.insert("a", vec!["b"]);
        adj.insert("b", vec!["c"]);
        adj.insert("c", vec!["a"]);
        adj.insert("d", vec!["a"]);
        let c = cyclic_nodes(&adj);
        assert_eq!(c.len(), 3);
        assert_eq!(c.get("a"), Some(&3));
        assert!(!c.contains_key("d"));
    }

    #[test]
    fn grades() {
        assert_eq!(grade(100), "A");
        assert_eq!(grade(85), "B");
        assert_eq!(grade(70), "C");
        assert_eq!(grade(55), "D");
        assert_eq!(grade(10), "E");
    }

    #[test]
    fn rust_inline_tests() {
        assert!(has_inline_tests("fn a() {}\n#[cfg(test)]\nmod tests {}"));
        assert!(has_inline_tests("mod tests;"));
        assert!(!has_inline_tests("fn tests() {}"));
    }

    #[test]
    fn expectations_add_a_dimension_only_when_present() {
        let r = IntegrityRating {
            score: 80,
            grade: "B".into(),
            dimensions: vec![Dimension {
                id: "x".into(),
                label: "X".into(),
                weight: 85,
                score: 80,
                rule: String::new(),
                passed: 8,
                total: 10,
                offenders: vec![],
            }],
            hotspots: vec![],
            files: 1,
            functions: 1,
        };
        assert_eq!(with_expectations(r.clone(), &[]), r);
        let o = |passed| crate::expect::Outcome {
            text: "t".into(),
            passed,
            reason: "r".into(),
            path: vec!["fn:a#b".into()],
        };
        let r2 = with_expectations(r, &[o(true), o(false)]);
        assert_eq!(r2.dimensions.len(), 2);
        assert_eq!(r2.dimensions[1].score, 50);
        assert_eq!(r2.dimensions[1].offenders[0].node_id, "fn:a#b");
        // (85 * 80 + 15 * 50) / 100
        assert_eq!(r2.score, 76);
        assert_eq!(r2.grade, "C");
    }
}
