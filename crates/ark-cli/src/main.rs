//! `fknow` command-line indexer.

use std::{collections::BTreeMap, path::PathBuf, process::ExitCode};

use ark_core::{Options, analyze, ark_schema};
use clap::{Parser, Subcommand};

mod mcp;

#[derive(Parser)]
#[command(
    name = "fknow",
    version,
    about = "Offline, deterministic codebase architecture indexer"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Index a repository and write architecture.json.
    Index {
        /// Repository root.
        path: PathBuf,
        /// Output file ("-" for stdout).
        #[arg(short, long, default_value = "architecture.json")]
        out: String,
        /// Skip the incremental cache.
        #[arg(long)]
        no_cache: bool,
        /// Cache file location (default: per-user cache dir).
        #[arg(long)]
        cache: Option<PathBuf>,
        /// Force a tier for a path prefix, e.g. `--set scripts/=Workers`.
        #[arg(long = "set", value_name = "PREFIX=TIER")]
        overrides: Vec<String>,
        /// Do not print progress.
        #[arg(short, long)]
        quiet: bool,
        /// Indent the JSON even for large repositories (default: compact above 1,500 files).
        #[arg(long)]
        pretty: bool,
    },
    /// Grounded example run: what happens, hop by hop, when a user uses a UI element.
    ///
    /// Built for AI narrators as a tool call: every hop carries the `path:line` or the
    /// compose link that proves it, and nothing outside the graph is ever returned.
    Run {
        /// Repository root, or an architecture.json written by `index`.
        path: PathBuf,
        /// UI element id (or part of it, or its label) to start from; default: deepest run.
        #[arg(long)]
        from: Option<String>,
        /// List the available runs (id, title, hop count) instead of printing one.
        #[arg(long)]
        list: bool,
        /// Print a numbered plain-text story instead of JSON.
        #[arg(long)]
        text: bool,
    },
    /// Find what is broken without running anything: syntax errors, imports of missing
    /// files, packages missing from the manifest, calls to undeclared routes, start
    /// commands that name a missing file. Exits 1 when any error is found.
    Check {
        /// Repository root.
        path: PathBuf,
        /// Print JSON instead of one line per issue.
        #[arg(long)]
        json: bool,
    },
    /// Storage view of any folder: size by kind (video, images, PDFs, archives, datasets,
    /// models, code), top file types, folders and the largest files. Nothing is parsed.
    Storage {
        /// Folder to look at.
        path: PathBuf,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
        /// Rows to show in each list.
        #[arg(long, default_value_t = 15)]
        top: usize,
    },
    /// Copy-ready Markdown digest: size, tiers, Mermaid diagrams of the tiers,
    /// containers and AI pipeline, routes, data models and health.
    Export {
        /// Repository root, or an architecture.json written by `index`.
        path: PathBuf,
        /// Output file ("-" for stdout).
        #[arg(short, long, default_value = "-")]
        out: String,
    },
    /// Integrity rating: a 0-100 score and A-E grade over correctness, complexity, size,
    /// modularity and tests, with the worst offenders and the files to fix first.
    Integrity {
        /// Repository root, or an architecture.json written by `index`.
        path: PathBuf,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
        /// Exit 1 when the score is below this (for CI).
        #[arg(long)]
        min: Option<u32>,
    },
    /// Check the expectations in `.fknow/expectations.json`; exit 1 if any fails.
    Expect {
        /// Repository root.
        path: PathBuf,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Where would this go? Rank the files where a feature most likely belongs.
    Where {
        /// Repository root.
        path: PathBuf,
        /// The feature in plain words.
        feature: String,
        /// How many places to list.
        #[arg(long, default_value_t = 5)]
        limit: usize,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Git history: list commits, or with --at show what changed from that commit to now
    /// (files and functions added, removed and changed; integrity before and after).
    History {
        /// Repository root (a Git checkout).
        path: PathBuf,
        /// Commit id to compare with the working tree.
        #[arg(long)]
        at: Option<String>,
        /// Commits to list.
        #[arg(long, default_value_t = 30)]
        limit: usize,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// MCP server over stdio for IDEs and AI agents: read the architecture, rate it, and
    /// propose changes that FolderKnower shows as green/red boxes. Never writes source files.
    Mcp {
        /// Repository root.
        path: PathBuf,
    },
    /// Connect `fknow mcp` to an AI tool: writes the right config entry for Claude Desktop,
    /// Claude Code, Cursor, VS Code or Windsurf (Zed: prints it). Other servers in the file
    /// are kept and a `.bak` copy is made. Run without a tool to list them.
    Connect {
        /// claude-desktop, claude-code, cursor, vscode, windsurf or zed.
        tool: Option<String>,
        /// The repository to serve (default: the current folder).
        #[arg(long, default_value = ".")]
        path: PathBuf,
        /// Write the tool's per-user config instead of a file in the repository.
        #[arg(long)]
        global: bool,
        /// Start the server with `npx -y fknow` instead of a local binary.
        #[arg(long)]
        npx: bool,
        /// Show what would be written and the install link; change nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Live UI: find the viewable frontend, or, with `--url`, open its pages in a headless
    /// Chrome/Edge, crop each button, field and link, and link each crop to its source line.
    /// Start the dev server yourself first; only localhost pages are opened.
    /// Git mode: branches and tags, the remote address, or what changed between two
    /// commits (default: a commit against its parent).
    Git {
        /// Repository root (a Git checkout).
        path: PathBuf,
        /// Compare this commit, branch or tag (default HEAD) against its parent or --base.
        #[arg(long)]
        head: Option<String>,
        /// Compare against this commit, branch or tag instead of the parent.
        #[arg(long)]
        base: Option<String>,
        /// List branches, tags and the remote address instead of comparing.
        #[arg(long)]
        refs: bool,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    Preview {
        /// Repository root.
        path: PathBuf,
        /// Running dev server, e.g. http://localhost:5173. Without it, only detect.
        #[arg(long)]
        url: Option<String>,
        /// Pages to open (default: `/` plus static client routes found in the code).
        #[arg(long = "page")]
        pages: Vec<String>,
        /// Output file ("-" for stdout).
        #[arg(short, long, default_value = "-")]
        out: String,
    },
    /// Print the JSON Schema of architecture.json.
    Schema,
    /// Print the Systems Ontology catalogue (concepts + teaching text) as JSON.
    Ontology,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Ontology => {
            let rules: Vec<serde_json::Value> = ark_ontology::Ontology::load()
                .rules
                .into_iter()
                .map(|r| serde_json::json!({"id": r.id, "layer": r.layer, "concept": r.concept, "explain": r.explain}))
                .collect();
            println!("{}", serde_json::to_string_pretty(&rules).expect("json"));
            ExitCode::SUCCESS
        }
        Cmd::Run {
            path,
            from,
            list,
            text,
        } => run_cmd(&path, from.as_deref(), list, text),
        Cmd::Check { path, json } => check_cmd(&path, json),
        Cmd::Storage { path, json, top } => {
            match ark_scan::survey::survey(&path, &ark_scan::ScanOptions::default()) {
                Ok(s) if json => {
                    println!("{}", serde_json::to_string_pretty(&s).expect("json"));
                    ExitCode::SUCCESS
                }
                Ok(s) => {
                    print!("{}", ark_scan::survey::text(&s, top));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            }
        }
        Cmd::Mcp { path } => mcp::serve(&path),
        Cmd::Connect {
            tool,
            path,
            global,
            npx,
            dry_run,
        } => connect_cmd(tool.as_deref(), &path, global, npx, dry_run),
        Cmd::Integrity { path, json, min } => {
            let graph = match load_graph(&path) {
                Ok(g) => g,
                Err(code) => return code,
            };
            let r = if path.is_dir() {
                ark_core::integrity::rate_at(&graph, &path)
            } else {
                ark_core::integrity::rate(&graph)
            };
            if json {
                println!("{}", serde_json::to_string_pretty(&r).expect("json"));
            } else {
                print!("{}", ark_core::integrity::text(&r));
            }
            if min.is_some_and(|m| r.score < m) {
                eprintln!(
                    "integrity {} is below --min {}",
                    r.score,
                    min.unwrap_or_default()
                );
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Cmd::Where {
            path,
            feature,
            limit,
            json,
        } => {
            let graph = match load_graph(&path) {
                Ok(g) => g,
                Err(code) => return code,
            };
            let out = ark_core::place::suggest(&graph, &feature, limit);
            if json {
                println!("{}", serde_json::to_string_pretty(&out).expect("json"));
            } else if out.is_empty() {
                println!("no file matches those words; try names you would use in code");
            } else {
                for s in &out {
                    let near = s
                        .near_name
                        .as_deref()
                        .map_or(String::new(), |n| format!(" near {n}"));
                    println!("{}{near}\n      matched: {}", s.path, s.matched.join(", "));
                }
            }
            ExitCode::SUCCESS
        }
        Cmd::Expect { path, json } => {
            let list = match ark_core::expect::load(&path) {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            };
            let graph = match load_graph(&path) {
                Ok(g) => g,
                Err(code) => return code,
            };
            let out = ark_core::expect::check_all(&graph, &list);
            if json {
                println!("{}", serde_json::to_string_pretty(&out).expect("json"));
            } else if out.is_empty() {
                println!("no expectations in {}", ark_core::expect::EXPECTATIONS_FILE);
            } else {
                for o in &out {
                    let mark = if o.passed { "pass" } else { "FAIL" };
                    println!("{mark}  {}\n      {}", o.text, o.reason);
                }
            }
            if out.iter().all(|o| o.passed) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Cmd::History {
            path,
            at,
            limit,
            json,
        } => history_cmd(&path, at.as_deref(), limit, json),
        Cmd::Git {
            path,
            head,
            base,
            refs,
            json,
        } => git_cmd(&path, head.as_deref(), base.as_deref(), refs, json),
        Cmd::Preview {
            path,
            url,
            pages,
            out,
        } => preview_cmd(&path, url.as_deref(), pages, &out),
        Cmd::Export { path, out } => {
            let graph = match load_graph(&path) {
                Ok(g) => g,
                Err(code) => return code,
            };
            let md = ark_core::export::markdown(&graph);
            if out == "-" {
                print!("{md}");
            } else if let Err(e) = std::fs::write(&out, md) {
                eprintln!("cannot write {out}: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Cmd::Schema => {
            print!("{}", ark_schema::json_schema_string());
            ExitCode::SUCCESS
        }
        Cmd::Index {
            path,
            out,
            no_cache,
            cache,
            overrides,
            quiet,
            pretty,
        } => {
            let mut map = BTreeMap::new();
            for o in overrides {
                let Some((p, t)) = o.split_once('=') else {
                    eprintln!("--set expects PREFIX=TIER, got {o}");
                    return ExitCode::from(2);
                };
                let tier: ark_schema::TierLabel = match serde_json::from_value(
                    serde_json::Value::String(t.to_owned()),
                ) {
                    Ok(t) => t,
                    Err(_) => {
                        eprintln!(
                            "unknown tier {t}; use Frontend|Gateway|Backend|Storage|Workers|Shared"
                        );
                        return ExitCode::from(2);
                    }
                };
                map.insert(p.to_owned(), tier);
            }
            let opts = Options {
                cache_path: cache,
                no_cache,
                overrides: map,
                ..Options::default()
            };
            let progress = |p: ark_core::Progress| {
                if !quiet {
                    eprintln!("[{:?}] {}", p.stage, p.message);
                }
            };
            match analyze(&path, &opts, &progress) {
                Ok((graph, stats)) => {
                    let files: usize = graph
                        .tiers
                        .iter()
                        .flat_map(|t| t.clusters.iter())
                        .map(|c| c.files.len())
                        .sum();
                    let json = if pretty || files <= 1500 {
                        ark_schema::to_canonical_json(&graph)
                    } else {
                        ark_schema::to_compact_json(&graph)
                    }
                    .expect("serializable");
                    if out == "-" {
                        print!("{json}");
                    } else if let Err(e) = std::fs::write(&out, json) {
                        eprintln!("cannot write {out}: {e}");
                        return ExitCode::FAILURE;
                    }
                    if !quiet {
                        eprintln!(
                            "{} | {} files, {} parsed, {} cached, {} ms -> {}",
                            graph.summary.headline,
                            stats.files,
                            stats.parsed,
                            stats.cached,
                            stats.millis,
                            out
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

fn check_cmd(path: &std::path::Path, json: bool) -> ExitCode {
    let opts = Options {
        no_cache: true,
        ..Options::default()
    };
    let g = match analyze(path, &opts, &|_| {}) {
        Ok((g, _)) => g,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(h) = g.health else {
        if json {
            println!("{{\"issues\": []}}");
        } else {
            println!("No problems found.");
        }
        return ExitCode::SUCCESS;
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&h).expect("json"));
    } else {
        for i in &h.issues {
            let sev = match i.severity {
                ark_schema::Severity::Error => "error",
                ark_schema::Severity::Warning => "warning",
            };
            println!(
                "{}:{}: {sev}: {}\n    fix: {}",
                i.file_id.trim_start_matches("file:"),
                i.line,
                i.message,
                i.fix
            );
        }
        println!(
            "{} issue(s); {} of {} files have syntax errors.",
            h.issues.len(),
            h.files_with_errors,
            h.files_checked
        );
    }
    if h.issues
        .iter()
        .any(|i| i.severity == ark_schema::Severity::Error)
    {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn run_cmd(path: &std::path::Path, from: Option<&str>, list: bool, text: bool) -> ExitCode {
    let graph = match load_graph(path) {
        Ok(g) => g,
        Err(code) => return code,
    };
    let runs = &graph.example_runs;
    if list {
        let rows: Vec<serde_json::Value> = runs
            .iter()
            .map(|r| serde_json::json!({"id": r.id, "title": r.title, "start": r.start, "hops": r.hops.len()}))
            .collect();
        println!("{}", serde_json::to_string_pretty(&rows).expect("json"));
        return ExitCode::SUCCESS;
    }
    let pick = match from {
        None => runs.first(),
        Some(q) => runs.iter().find(|r| {
            r.start == q
                || r.id == q
                || r.start.contains(q)
                || r.title.to_lowercase().contains(&q.to_lowercase())
        }),
    };
    let Some(run) = pick else {
        eprintln!(
            "no example run{}; a run needs a UI element whose handler reaches a backend route",
            from.map(|q| format!(" matches {q:?}")).unwrap_or_default()
        );
        return ExitCode::from(3);
    };
    if text {
        println!("{}", run.title);
        for (i, h) in run.hops.iter().enumerate() {
            println!(
                "{:>2}. [{}] {} - {} (proof: {})",
                i + 1,
                h.service
                    .as_deref()
                    .unwrap_or("-")
                    .trim_start_matches("svc:"),
                h.label,
                h.explain,
                h.proof.join(", ")
            );
        }
    } else {
        println!("{}", serde_json::to_string_pretty(run).expect("json"));
    }
    ExitCode::SUCCESS
}

fn preview_cmd(
    path: &std::path::Path,
    url: Option<&str>,
    pages: Vec<String>,
    out: &str,
) -> ExitCode {
    let targets = ark_preview::detect(path);
    let json = match url {
        None => serde_json::to_string_pretty(&targets).expect("json"),
        Some(url) => {
            let graph = match load_graph(path) {
                Ok(g) => g,
                Err(code) => return code,
            };
            let ui = ark_preview::ui_refs_from_graph(&serde_json::to_value(&graph).expect("json"));
            let pages = if pages.is_empty() {
                targets
                    .first()
                    .map(|t| ark_preview::client_routes(path, t, 12))
                    .unwrap_or_else(|| vec!["/".into()])
            } else {
                pages
            };
            match ark_preview::capture(url, &pages, &ui, |i, n| {
                eprintln!("page {}/{n}: {}", i + 1, pages[i]);
            }) {
                Ok(set) => {
                    let linked = set.crops.iter().filter(|c| c.ui_id.is_some()).count();
                    eprintln!("{} crops, {linked} linked to source", set.crops.len());
                    serde_json::to_string_pretty(&set).expect("json")
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
    };
    if out == "-" {
        println!("{json}");
    } else if let Err(e) = std::fs::write(out, json) {
        eprintln!("cannot write {out}: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// A repository root is analyzed; any other path is read as an architecture.json.
fn history_cmd(path: &std::path::Path, at: Option<&str>, limit: usize, json: bool) -> ExitCode {
    use ark_core::history;
    let Some(sha) = at else {
        return match history::log(path, limit) {
            Ok(list) if json => {
                println!("{}", serde_json::to_string_pretty(&list).expect("json"));
                ExitCode::SUCCESS
            }
            Ok(list) => {
                let known = history::known_scores(path, &list);
                for c in list {
                    let grade = known.iter().find(|k| k.sha == c.sha).map_or_else(
                        || "    ".to_owned(),
                        |k| format!("{} {:>2}", k.grade, k.score),
                    );
                    println!(
                        "{}  {}  {grade}  {}",
                        &c.sha[..10],
                        &c.date[..10.min(c.date.len())],
                        c.subject
                    );
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    };
    let then = match history::graph_at(path, sha) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let now = match load_graph(path) {
        Ok(g) => g,
        Err(code) => return code,
    };
    let d = history::diff(&then, &now);
    if json {
        println!("{}", serde_json::to_string_pretty(&d).expect("json"));
        return ExitCode::SUCCESS;
    }
    println!(
        "integrity {} {} -> {} {}",
        d.grade_before, d.integrity_before, d.grade_after, d.integrity_after
    );
    let sign = |c: history::Change| match c {
        history::Change::Added => '+',
        history::Change::Removed => '-',
        history::Change::Changed => '~',
    };
    println!(
        "{} files changed, {} functions changed",
        d.files.len(),
        d.functions.len()
    );
    for f in &d.files {
        println!("  {} {}", sign(f.status), f.name);
    }
    for f in d.functions.iter().take(200) {
        println!("  {} {}", sign(f.status), f.id.trim_start_matches("fn:"));
    }
    ExitCode::SUCCESS
}

fn git_cmd(
    path: &std::path::Path,
    head: Option<&str>,
    base: Option<&str>,
    list: bool,
    json: bool,
) -> ExitCode {
    use ark_core::{gitmode, history};
    let fail = |e: String| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    };
    if list {
        let refs = match gitmode::refs(path) {
            Ok(r) => r,
            Err(e) => return fail(e),
        };
        let remote = gitmode::remote(path);
        if json {
            let v = serde_json::json!({ "refs": refs, "remote": remote });
            println!("{}", serde_json::to_string_pretty(&v).expect("json"));
            return ExitCode::SUCCESS;
        }
        println!("remote: {}", remote.as_deref().unwrap_or("none"));
        for b in &refs.branches {
            let mark = if refs.current.as_deref() == Some(&b.name) {
                "*"
            } else {
                " "
            };
            println!("{mark} branch {}  {}", b.name, &b.sha[..10]);
        }
        for t in &refs.tags {
            println!("  tag    {}  {}", t.name, &t.sha[..10]);
        }
        return ExitCode::SUCCESS;
    }
    let c = match gitmode::compare(path, base, head.unwrap_or("HEAD")) {
        Ok((_, _, c)) => c,
        Err(e) => return fail(e),
    };
    let d = c.diff;
    if json {
        println!("{}", serde_json::to_string_pretty(&d).expect("json"));
        return ExitCode::SUCCESS;
    }
    println!(
        "integrity {} {} -> {} {}",
        d.grade_before, d.integrity_before, d.grade_after, d.integrity_after
    );
    let sign = |c: history::Change| match c {
        history::Change::Added => '+',
        history::Change::Removed => '-',
        history::Change::Changed => '~',
    };
    for f in &d.files {
        println!("  {} {}", sign(f.status), f.name);
    }
    for f in d.functions.iter().take(200) {
        println!("  {} {}", sign(f.status), f.id.trim_start_matches("fn:"));
    }
    ExitCode::SUCCESS
}

fn load_graph(path: &std::path::Path) -> Result<ark_schema::SystemArchitectureGraph, ExitCode> {
    if path.is_dir() {
        return analyze(path, &Options::default(), &|_| {})
            .map(|(g, _)| g)
            .map_err(|e| {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            });
    }
    match std::fs::read_to_string(path).map(|s| serde_json::from_str(&s)) {
        Ok(Ok(g)) => Ok(g),
        Ok(Err(e)) => {
            eprintln!("{} is not an architecture.json: {e}", path.display());
            Err(ExitCode::from(2))
        }
        Err(e) => {
            eprintln!("cannot read {}: {e}", path.display());
            Err(ExitCode::FAILURE)
        }
    }
}

fn connect_cmd(
    tool: Option<&str>,
    path: &std::path::Path,
    global: bool,
    npx: bool,
    dry: bool,
) -> ExitCode {
    use ark_core::connect::{Launcher, Scope, TOOLS, Tool, apply, plan};
    let Some(name) = tool else {
        println!(
            "Connect FolderKnower to your AI tool:  fknow connect <tool> [--path <repo>] [--global]\n"
        );
        for t in TOOLS {
            println!("  {:<15} {}", t.id(), t.label());
        }
        println!("\nExample: fknow connect claude-desktop --path D:\\Projects\\my-app");
        return ExitCode::SUCCESS;
    };
    let Some(tool) = Tool::parse(name) else {
        eprintln!("fknow: unknown tool `{name}`; run `fknow connect` to list them");
        return ExitCode::from(2);
    };
    let scope = if global { Scope::User } else { Scope::Project };
    let launcher = npx.then_some(Launcher::Npx);
    let p = match plan(tool, path, scope, launcher) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("fknow: {e}");
            return ExitCode::FAILURE;
        }
    };
    match (&p.file, dry) {
        (Some(f), true) => {
            println!(
                "Would write {}:\n{}",
                f.display(),
                p.contents.as_deref().unwrap_or_default()
            );
            for x in &p.extra {
                println!("Would also write {}", x.file.display());
            }
        }
        (Some(_), false) => match apply(&p) {
            Ok(files) => {
                for f in &files {
                    println!("Added fknow to {}", f.display());
                }
                if p.existing || p.extra.iter().any(|x| x.existing) {
                    println!("(an existing file was kept next to it as .bak)");
                }
            }
            Err(e) => {
                eprintln!("fknow: {e}");
                return ExitCode::FAILURE;
            }
        },
        (None, _) => println!("Add this to {}'s config:\n{}", p.label, p.snippet),
    }
    if let Some(l) = &p.deep_link {
        println!("\nOne-click install link:\n  {l}");
    }
    if let Some(s) = &p.shell {
        println!("\nOr from a terminal:\n  {s}");
    }
    println!("\nNext: {}", p.next);
    ExitCode::SUCCESS
}
