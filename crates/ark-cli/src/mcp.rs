//! `fknow mcp`: a Model Context Protocol server over stdio.
//!
//! Speaks MCP 2026-07-28 (stateless, `server/discover`) and still answers 2025-11-25
//! clients (`initialize`, `ping`). JSON-RPC messages are one per line on stdin and
//! stdout; logs go to stderr only.
//!
//! The server never writes a source file, never runs project code and never opens a
//! socket. The only thing it writes is `.fknow/proposals/<id>.json` (and it deletes the
//! `.fknow/requests/<id>.json` a proposal answers).

use std::{
    collections::BTreeSet,
    io::{BufRead, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use ark_core::{
    Options, analyze, ark_schema::SystemArchitectureGraph, expect, focus, history, integrity, plan,
    proposal, request,
};
use serde_json::{Value, json};

const VERSIONS: [&str; 2] = ["2026-07-28", "2025-11-25"];
const INSTRUCTIONS: &str = "FolderKnower reads this repository's architecture without running it. \
Call `overview` first, `find` to locate code, `impact` before changing a function, and \
`propose_change` instead of editing files directly when the user wants to review the change \
visually. When the user asked for a change from the Code map, `list_requests` holds it; answer \
with `propose_change` passing `request`. Every answer cites path:line; nothing is guessed.";

struct Server {
    root: PathBuf,
    opts: Options,
    /// Note which AI tool is talking in `.fknow/clients.json` (off in tests).
    heartbeat: bool,
    client: std::sync::Mutex<Option<(String, String)>>,
    last_beat: std::sync::Mutex<Option<std::time::Instant>>,
}

impl Server {
    /// Remember which AI tool is on the other end (from `initialize`'s `clientInfo`, or the
    /// `_meta` of a stateless request) and tell the app, at most every 15 seconds.
    fn note_client(&self, msg: &Value) {
        if !self.heartbeat {
            return;
        }
        let method = msg["method"].as_str().unwrap_or_default();
        let info = if method == "initialize" {
            &msg["params"]["clientInfo"]
        } else {
            &msg["params"]["_meta"]["io.modelcontextprotocol/clientInfo"]
        };
        let (Ok(mut client), Ok(mut last)) = (self.client.lock(), self.last_beat.lock()) else {
            return;
        };
        let mut fresh = false;
        if let Some(name) = info["name"].as_str() {
            let v = info["version"].as_str().unwrap_or_default().to_string();
            if client.as_ref().map(|c| c.0.as_str()) != Some(name) {
                fresh = true;
            }
            *client = Some((name.to_string(), v));
        }
        if client.is_none() && method != "initialize" {
            // No identity yet (some clients only announce it once): do not guess.
            return;
        }
        let due = fresh
            || method == "initialize"
            || last.is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(15));
        if due && let Some((n, v)) = client.as_ref() {
            let _ = ark_core::connect::record_client(&self.root, n, v);
            *last = Some(std::time::Instant::now());
        }
    }

    fn graph(&self) -> Result<SystemArchitectureGraph, String> {
        analyze(&self.root, &self.opts, &|_| {})
            .map(|(g, _)| g)
            .map_err(|e| e.to_string())
    }
}

fn server_info() -> Value {
    json!({"name": "fknow", "title": "FolderKnower", "version": env!("CARGO_PKG_VERSION")})
}

fn str_prop(desc: &str) -> Value {
    json!({"type": "string", "description": desc})
}

/// Tool definitions, in a fixed order (the spec asks for deterministic `tools/list`).
fn tools() -> Value {
    let ro = json!({"readOnlyHint": true, "openWorldHint": false});
    let none = json!({"type": "object", "properties": {}, "additionalProperties": false});
    json!([
        {
            "name": "overview",
            "title": "Architecture overview",
            "description": "What the project is: headline, tiers with file counts, features, routes, data models and the integrity grade. Call this first.",
            "inputSchema": none,
            "annotations": ro,
        },
        {
            "name": "find",
            "title": "Find code",
            "description": "Functions and files whose name or path contains the query (case-insensitive), with their Code map id and path:line.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": str_prop("Part of a function name, file path or route path."),
                    "limit": {"type": "integer", "minimum": 1, "maximum": 200, "default": 30},
                },
                "required": ["query"],
                "additionalProperties": false,
            },
            "annotations": ro,
        },
        {
            "name": "impact",
            "title": "Callers and callees",
            "description": "Who calls a function and what it calls, two hops each way. Use before changing a function to see what may break.",
            "inputSchema": {
                "type": "object",
                "properties": {"id": str_prop("A function id from `find` (fn:path#name), or a function name.")},
                "required": ["id"],
                "additionalProperties": false,
            },
            "annotations": ro,
        },
        {
            "name": "integrity",
            "title": "Integrity rating",
            "description": "Deterministic 0-100 score and A-E grade over correctness, complexity, size, modularity and tests, with the worst offenders (path:line) and the files to fix first.",
            "inputSchema": none,
            "annotations": ro,
        },
        {
            "name": "check",
            "title": "Find problems",
            "description": "Problems found without running anything: syntax errors, imports of missing files, packages missing from the manifest, calls to undeclared routes.",
            "inputSchema": none,
            "annotations": ro,
        },
        {
            "name": "propose_change",
            "title": "Propose a change",
            "description": "Submit an edit for the user to review as green (added), red (removed) and amber (changed) boxes in FolderKnower's Code map. Does NOT write source files. Returns the functions added, removed and changed, the callers at risk, syntax errors in the new text, and the integrity score before and after. Each edit gives exactly one of: content (whole new file), replacements (each old_text must match exactly once), or delete: true.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": str_prop("Short title, e.g. 'Add rate limiting to login'."),
                    "intent": str_prop("Why, in a sentence or two."),
                    "anchor": str_prop("Optional Code map node id the change is centred on."),
                    "request": str_prop("Optional id of the change request this answers (from list_requests); saving closes it, and replaces the proposal it refines, if any."),
                    "edits": {
                        "type": "array",
                        "minItems": 1,
                        "items": {
                            "type": "object",
                            "properties": {
                                "path": str_prop("Repository-relative path with / separators."),
                                "content": str_prop("The whole new file."),
                                "replacements": {
                                    "type": "array",
                                    "items": {
                                        "type": "object",
                                        "properties": {"oldText": {"type": "string"}, "newText": {"type": "string"}},
                                        "required": ["oldText", "newText"],
                                        "additionalProperties": false,
                                    },
                                },
                                "delete": {"type": "boolean"},
                            },
                            "required": ["path"],
                            "additionalProperties": false,
                        },
                    },
                },
                "required": ["title", "edits"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        },
        {
            "name": "list_proposals",
            "title": "List proposals",
            "description": "Saved proposals, newest first: id, title, files, function counts and score change.",
            "inputSchema": none,
            "annotations": ro,
        },
        {
            "name": "save_plan",
            "title": "Save a plan",
            "description": "Lay out the steps of a coming change before writing code. Each step names what it touches in `targets` (function ids from `find`, file paths, or new paths) so FolderKnower lights them up on the Code map, down to single functions. Does NOT write source files. Saves .fknow/plans/<id>.json; pass `replaces` to rework a plan. Link a step to its proposal with `proposal`.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": str_prop("Short title of the plan."),
                    "intent": str_prop("Why, in a sentence or two."),
                    "replaces": str_prop("Optional id of the plan this one replaces."),
                    "steps": {
                        "type": "array",
                        "minItems": 1,
                        "items": {
                            "type": "object",
                            "properties": {
                                "title": str_prop("What this step does."),
                                "note": str_prop("Optional detail."),
                                "kind": {"type": "string", "enum": ["add", "change", "remove", "check"]},
                                "targets": {"type": "array", "items": {"type": "string"}},
                                "proposal": str_prop("Optional proposal id that carries out this step."),
                                "done": {"type": "boolean"},
                            },
                            "required": ["title"],
                            "additionalProperties": false,
                        },
                    },
                },
                "required": ["title", "steps"],
                "additionalProperties": false,
            },
        },
        {
            "name": "list_plans",
            "title": "List plans",
            "description": "Saved plans, newest first, with how many steps are done.",
            "inputSchema": none,
            "annotations": ro,
        },
        {
            "name": "get_plan",
            "title": "Get a plan",
            "description": "One plan in full, each step's targets resolved to Code map nodes (or marked new).",
            "inputSchema": {
                "type": "object",
                "properties": {"id": str_prop("Plan id from save_plan or list_plans.")},
                "required": ["id"],
                "additionalProperties": false,
            },
            "annotations": ro,
        },
        {
            "name": "history",
            "title": "Past changes",
            "description": "Recent commits with their integrity score; with `from` (and optionally `to`, default HEAD) also the functions and files added, removed and changed between the two.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": {"type": "integer", "minimum": 1, "maximum": 100, "default": 20},
                    "from": str_prop("Older commit sha."),
                    "to": str_prop("Newer commit sha; default HEAD."),
                },
                "additionalProperties": false,
            },
            "annotations": ro,
        },
        {
            "name": "show",
            "title": "Show in FolderKnower",
            "description": "Ask the open FolderKnower window to show a plan, a proposal or a stretch of history on the Code map. Writes only .fknow/focus.json.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "kind": {"type": "string", "enum": ["plan", "proposal", "history"]},
                    "id": str_prop("Plan or proposal id."),
                    "from": str_prop("History: older commit sha."),
                    "to": str_prop("History: newer commit sha; default HEAD."),
                },
                "required": ["kind"],
                "additionalProperties": false,
            },
        },
        {
            "name": "get_proposal",
            "title": "Get a proposal",
            "description": "One saved proposal in full, by id.",
            "inputSchema": {
                "type": "object",
                "properties": {"id": str_prop("Proposal id from propose_change or list_proposals.")},
                "required": ["id"],
                "additionalProperties": false,
            },
            "annotations": ro,
        },
        {
            "name": "expectations",
            "title": "Check expectations",
            "description": "The project's expectations (.fknow/expectations.json), each checked against the code now: passed or failed, why, and the node ids on the proving or breaking path.",
            "inputSchema": none,
            "annotations": ro,
        },
        {
            "name": "check_expectation",
            "title": "Check one expectation",
            "description": "Test a sentence about the code without saving it. kind 'reaches' (from, to: function ids or names; to may be a file path), 'neverImports' (from, to: path prefixes) or 'maxComplexity' (target: path prefix or function, cyclomatic: limit). propose_change also reports every saved expectation before and after.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": str_prop("The sentence, e.g. 'Save reaches the store'."),
                    "kind": {"type": "string", "enum": ["reaches", "neverImports", "maxComplexity"]},
                    "from": {"type": "string"},
                    "to": {"type": "string"},
                    "target": {"type": "string"},
                    "cyclomatic": {"type": "integer", "minimum": 1},
                },
                "required": ["text", "kind"],
                "additionalProperties": false,
            },
            "annotations": ro,
        },
        {
            "name": "list_requests",
            "title": "List change requests",
            "description": "Changes the user asked for on a box in FolderKnower's Code map (Ctrl+K), newest first, each with the ask and the box's grounded context: code, callers, callees, integrity problems. Answer one with propose_change, passing its id as request.",
            "inputSchema": none,
            "annotations": ro,
        },
        {
            "name": "where_would_this_go",
            "title": "Where would this go?",
            "description": "Rank the files where a new feature most likely belongs, best first, each with the nearest function and the words that matched (rare words count more). Use it before writing a change to pick its place, then ground the change with impact on that function.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "feature": str_prop("The feature in plain words, e.g. 'rate limit failed login attempts'."),
                    "limit": {"type": "integer", "minimum": 1, "maximum": 20},
                },
                "required": ["feature"],
                "additionalProperties": false,
            },
            "annotations": ro,
        },
    ])
}

fn overview(g: &SystemArchitectureGraph, root: &Path) -> Value {
    let r = integrity::rate_at(g, root);
    json!({
        "repo": g.repo_name,
        "kind": g.summary.kind,
        "headline": g.summary.headline,
        "tiers": g.tiers.iter().map(|t| json!({
            "tier": t.label,
            "files": t.clusters.iter().map(|c| c.files.len()).sum::<usize>(),
            "clusters": t.clusters.iter().map(|c| c.name.clone()).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "features": g.features.iter().map(|f| json!({"id": f.id, "name": f.name, "explain": f.explain})).collect::<Vec<_>>(),
        "routes": g.routes.iter().take(60).map(|r| json!({
            "route": format!("{} {}", r.method, r.path),
            "proof": format!("{}:{}", r.file_id.trim_start_matches("file:"), r.line),
        })).collect::<Vec<_>>(),
        "routeCount": g.routes.len(),
        "dataModels": g.data_models.iter().take(60).map(|m| json!({
            "name": m.name,
            "proof": format!("{}:{}", m.file_id.trim_start_matches("file:"), m.line),
        })).collect::<Vec<_>>(),
        "integrity": {"score": r.score, "grade": r.grade},
    })
}

fn find(g: &SystemArchitectureGraph, q: &str, limit: usize) -> Value {
    let q = q.to_lowercase();
    let mut hits = Vec::new();
    for f in g
        .tiers
        .iter()
        .flat_map(|t| &t.clusters)
        .flat_map(|c| &c.files)
    {
        if f.path.to_lowercase().contains(&q) {
            hits.push(json!({"id": f.id, "kind": "file", "proof": format!("{}:1", f.path), "lines": f.lines}));
        }
        for x in &f.functions {
            if x.name.to_lowercase().contains(&q) {
                hits.push(json!({
                    "id": x.id, "kind": "function", "name": x.name,
                    "proof": format!("{}:{}", f.path, x.line_range.0),
                    "cyclomatic": x.complexity.cyclomatic, "timeBigO": x.complexity.time_big_o,
                    "callers": x.called_by.len(),
                }));
            }
        }
    }
    for r in &g.routes {
        if r.path.to_lowercase().contains(&q) {
            hits.push(json!({
                "id": r.id, "kind": "route", "name": format!("{} {}", r.method, r.path),
                "proof": format!("{}:{}", r.file_id.trim_start_matches("file:"), r.line),
                "handler": r.handler,
            }));
        }
    }
    let total = hits.len();
    hits.truncate(limit);
    json!({"total": total, "hits": hits})
}

fn impact(g: &SystemArchitectureGraph, id: &str) -> Result<Value, String> {
    let fns: Vec<(&str, &ark_core::ark_schema::FunctionNode)> = g
        .tiers
        .iter()
        .flat_map(|t| &t.clusters)
        .flat_map(|c| &c.files)
        .flat_map(|f| f.functions.iter().map(move |x| (f.path.as_str(), x)))
        .collect();
    let by_id = |i: &str| fns.iter().find(|(_, f)| f.id == i);
    let start = by_id(id)
        .or_else(|| fns.iter().find(|(_, f)| f.name == id))
        .ok_or_else(|| format!("no function {id:?}; use `find` to get an id"))?;
    let row = |i: &str, hop: u8| {
        by_id(i).map_or_else(
            || json!({"id": i, "hop": hop}),
            |(p, f)| json!({"id": f.id, "name": f.name, "proof": format!("{p}:{}", f.line_range.0), "hop": hop}),
        )
    };
    let walk = |up: bool| {
        let mut seen = BTreeSet::from([start.1.id.clone()]);
        let mut out = Vec::new();
        let mut frontier = vec![start.1.id.clone()];
        for hop in 1..=2u8 {
            let mut next = Vec::new();
            for i in &frontier {
                let Some((_, f)) = by_id(i) else { continue };
                let ids: Vec<String> = if up {
                    f.called_by.clone()
                } else {
                    f.calls.iter().map(|e| e.target.clone()).collect()
                };
                for n in ids {
                    if seen.insert(n.clone()) {
                        out.push(row(&n, hop));
                        next.push(n);
                    }
                }
            }
            frontier = next;
        }
        out
    };
    Ok(json!({
        "function": row(&start.1.id, 0),
        "callers": walk(true),
        "callees": walk(false),
    }))
}

fn proposal_summary(p: &proposal::Proposal) -> Value {
    let count = |s| p.functions.iter().filter(|f| f.status == s).count();
    json!({
        "id": p.id, "title": p.title,
        "files": p.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(),
        "added": count(proposal::ChangeStatus::Added),
        "removed": count(proposal::ChangeStatus::Removed),
        "changed": count(proposal::ChangeStatus::Changed),
        "atRisk": p.at_risk.len(),
        "integrity": format!("{} {} -> {} {}", p.grade_before, p.integrity_before, p.grade_after, p.integrity_after),
    })
}

fn plan_steps(g: &SystemArchitectureGraph, p: &plan::Plan) -> Value {
    json!(
        p.steps
            .iter()
            .enumerate()
            .map(|(i, st)| json!({
                "n": i + 1, "title": st.title, "note": st.note, "kind": st.kind,
                "done": st.done, "proposal": st.proposal, "targets": plan::resolve(g, st),
            }))
            .collect::<Vec<_>>()
    )
}

fn call_tool(s: &Server, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "overview" => Ok(overview(&s.graph()?, &s.root)),
        "find" => {
            let q = args["query"].as_str().ok_or("query is required")?;
            let limit = args["limit"].as_u64().unwrap_or(30).clamp(1, 200) as usize;
            Ok(find(&s.graph()?, q, limit))
        }
        "impact" => impact(&s.graph()?, args["id"].as_str().ok_or("id is required")?),
        "integrity" => serde_json::to_value(integrity::rate_at(&s.graph()?, &s.root))
            .map_err(|e| e.to_string()),
        "check" => Ok(s
            .graph()?
            .health
            .map_or_else(|| json!({"issues": []}), |h| json!(h))),
        "propose_change" => {
            let mut input: proposal::ProposalInput =
                serde_json::from_value(args.clone()).map_err(|e| format!("bad arguments: {e}"))?;
            let asked = input.request.as_deref().and_then(|id| request::load(&s.root, id));
            if input.request.is_some() && asked.is_none() {
                return Err("no open request with that id; see list_requests".into());
            }
            if input.anchor.is_none() {
                input.anchor = asked.as_ref().map(|r| r.anchor.clone());
            }
            let g = s.graph()?;
            let p = proposal::check(&s.root, &g, input).map_err(|e| e.to_string())?;
            let saved = proposal::save(&s.root, &p).map_err(|e| e.to_string())?;
            if let Some(r) = &asked {
                request::close(&s.root, &r.id);
                if let Some(old) = &r.refines {
                    proposal::reject(&s.root, &old.proposal);
                }
            }
            let mut out = serde_json::to_value(&p).map_err(|e| e.to_string())?;
            if let Some(o) = out.as_object_mut() {
                o.remove("result");
                o.remove("input");
                o.remove("before");
                // The agent wrote the code; do not send it back.
                if let Some(fs) = o.get_mut("functions").and_then(Value::as_array_mut) {
                    for f in fs.iter_mut().filter_map(Value::as_object_mut) {
                        f.remove("codeBefore");
                        f.remove("codeAfter");
                    }
                }
                o.insert(
                    "savedTo".into(),
                    json!(
                        saved
                            .strip_prefix(&s.root)
                            .unwrap_or(&saved)
                            .to_string_lossy()
                            .replace('\\', "/")
                    ),
                );
                o.insert("next".into(), json!("The user reviews it in FolderKnower (Code map, Proposals). Do not also edit the files unless the user asks."));
            }
            Ok(out)
        }
        "list_proposals" => Ok(json!(
            proposal::list(&s.root)
                .iter()
                .map(proposal_summary)
                .collect::<Vec<_>>()
        )),
        "expectations" => {
            let list = expect::load(&s.root)?;
            Ok(json!(expect::check_all(&s.graph()?, &list)))
        }
        "check_expectation" => {
            let e: expect::Expectation =
                serde_json::from_value(args.clone()).map_err(|e| format!("bad arguments: {e}"))?;
            Ok(json!(expect::check(&s.graph()?, &e)))
        }
        "where_would_this_go" => {
            let feature = args["feature"].as_str().ok_or("feature is required")?;
            let limit = args["limit"].as_u64().unwrap_or(5).clamp(1, 20) as usize;
            Ok(json!(ark_core::place::suggest(&s.graph()?, feature, limit)))
        }
        "list_requests" => Ok(json!(
            request::list(&s.root)
                .iter()
                .map(|r| json!({"id": r.id, "anchor": r.anchor, "prompt": r.prompt, "context": r.context, "brief": request::text(r)}))
                .collect::<Vec<_>>()
        )),
        "save_plan" => {
            let input: plan::PlanInput =
                serde_json::from_value(args.clone()).map_err(|e| format!("bad arguments: {e}"))?;
            let p = plan::make(&s.root, input)?;
            let path = plan::save(&s.root, &p).map_err(|e| e.to_string())?;
            let g = s.graph()?;
            Ok(json!({"id": p.id, "saved": path.display().to_string(), "steps": plan_steps(&g, &p)}))
        }
        "list_plans" => Ok(json!(
            plan::list(&s.root)
                .iter()
                .map(|p| json!({"id": p.id, "title": p.title, "steps": p.steps.len(), "done": p.steps.iter().filter(|x| x.done).count()}))
                .collect::<Vec<_>>()
        )),
        "get_plan" => {
            let id = args["id"].as_str().ok_or("id is required")?;
            let p = plan::load(&s.root, id).ok_or_else(|| format!("no plan {id:?}"))?;
            Ok(json!({"id": p.id, "title": p.title, "intent": p.intent, "steps": plan_steps(&s.graph()?, &p)}))
        }
        "history" => {
            let limit = args["limit"].as_u64().unwrap_or(20).clamp(1, 100) as usize;
            let log = history::log(&s.root, limit)?;
            let scores = history::known_scores(&s.root, &log);
            let mut out = json!({"commits": log, "scores": scores});
            if let Some(from) = args["from"].as_str() {
                let before = history::graph_at(&s.root, from)?;
                let after = match args["to"].as_str() {
                    Some(to) => history::graph_at(&s.root, to)?,
                    None => s.graph()?,
                };
                out["diff"] = json!(history::diff(&before, &after));
            }
            Ok(out)
        }
        "show" => {
            let kind = args["kind"].as_str().ok_or("kind is required")?;
            let g = |k: &str| args[k].as_str().unwrap_or_default();
            if kind == "plan" && plan::load(&s.root, g("id")).is_none() {
                return Err("no plan with that id; see list_plans".into());
            }
            if kind == "proposal" && proposal::load(&s.root, g("id")).is_none() {
                return Err("no proposal with that id; see list_proposals".into());
            }
            Ok(json!(focus::write(&s.root, kind, g("id"), g("from"), g("to"))?))
        }
        "get_proposal" => {
            let id = args["id"].as_str().ok_or("id is required")?;
            proposal::load(&s.root, id)
                .map(|p| json!(p))
                .ok_or_else(|| format!("no proposal {id:?}"))
        }
        _ => Err(format!("unknown tool {name:?}")),
    }
}

/// Slash commands: MCP prompts. Clients list them as `/fkplan`, `/mcp__fknow__fkplan`, etc.
fn prompts() -> Value {
    let arg = |n: &str, d: &str, req: bool| json!({"name": n, "description": d, "required": req});
    json!([
        {
            "name": "fkplan",
            "title": "Plan a change",
            "description": "Plan a change step by step and show it on FolderKnower's Code map before writing code.",
            "arguments": [arg("task", "What you want to build or change.", true)],
        },
        {
            "name": "fksee",
            "title": "Show it in FolderKnower",
            "description": "Show a plan, proposal or the latest change on the Code map.",
            "arguments": [arg("what", "Plan or proposal id, or words like 'latest plan'. Optional.", false)],
        },
        {
            "name": "fkhistory",
            "title": "Show past changes",
            "description": "Show what an earlier stretch of git history changed, as diffs on the Code map.",
            "arguments": [arg("range", "Commits, e.g. 'last 5 commits' or two shas. Optional.", false)],
        },
        {
            "name": "fkreview",
            "title": "Answer Code map requests",
            "description": "Answer the change requests waiting in FolderKnower as proposals.",
            "arguments": [],
        },
    ])
}

fn get_prompt(name: &str, args: &Value) -> Result<Value, String> {
    let a = |k: &str| args[k].as_str().unwrap_or("").trim().to_owned();
    let (desc, text) = match name {
        "fkplan" => {
            let task = a("task");
            if task.is_empty() {
                return Err("task is required".into());
            }
            ("Plan a change", format!(
                "Plan this change with FolderKnower, without editing files: {task}\n\n\
1. Call `overview`, then `find` and `impact` on what you would touch.\n\
2. Call `save_plan` with small steps. Each step: a title, a kind (add, change, remove, check) \
and `targets`: function ids from `find`, file paths, or new paths. Be as specific as one function.\n\
3. Call `show` with kind plan and the plan id so the Code map opens it.\n\
4. Reply with the plan in a few lines. Do not write the code until I say so; then use \
`propose_change` per step and link it with `save_plan` replaces."))
        }
        "fksee" => {
            let what = a("what");
            ("Show in FolderKnower", format!(
                "Show {} in FolderKnower. Use `list_plans` and `list_proposals` to find it, then \
call `show` (kind plan or proposal) and tell me in one line what is on screen.",
                if what.is_empty() { "the latest plan or proposal".to_owned() } else { what }))
        }
        "fkhistory" => {
            let range = a("range");
            ("Show past changes", format!(
                "Show what changed in git history ({}) in FolderKnower. Call `history` to pick the \
commits, then `show` with kind history, `from` and `to`. Summarise the added, removed and changed \
functions in a few lines.",
                if range.is_empty() { "the last few commits".to_owned() } else { range }))
        }
        "fkreview" => ("Answer Code map requests",
            "Call `list_requests`. For each, read the brief, `impact` the anchor, then answer with \
`propose_change` passing `request`. Do not edit files. Then call `show` for the proposal and say what \
you proposed.".to_owned()),
        _ => return Err(format!("unknown prompt {name:?}")),
    };
    Ok(
        json!({"description": desc, "messages": [{"role": "user", "content": {"type": "text", "text": text}}]}),
    )
}

fn handle(s: &Server, msg: &Value) -> Option<Value> {
    s.note_client(msg);
    let id = msg.get("id")?.clone(); // notifications get no reply
    let method = msg["method"].as_str().unwrap_or_default();
    let params = &msg["params"];
    let cache = |mut v: Value| {
        v["ttlMs"] = json!(60_000);
        v["cacheScope"] = json!("private");
        v
    };
    let result = match method {
        "server/discover" => Ok(cache(json!({
            "supportedVersions": VERSIONS,
            "capabilities": {"tools": {}, "prompts": {}},
            "instructions": INSTRUCTIONS,
        }))),
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or(VERSIONS[1]);
            let v = if VERSIONS.contains(&asked) {
                asked
            } else {
                VERSIONS[1]
            };
            Ok(json!({
                "protocolVersion": v,
                "capabilities": {"tools": {}, "prompts": {}},
                "serverInfo": server_info(),
                "instructions": INSTRUCTIONS,
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(cache(json!({"tools": tools()}))),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let empty = json!({});
            let args = params.get("arguments").unwrap_or(&empty);
            if !tools()
                .as_array()
                .is_some_and(|t| t.iter().any(|x| x["name"] == name))
            {
                Err((-32602, format!("unknown tool {name:?}")))
            } else {
                Ok(match call_tool(s, name, args) {
                    Ok(v) => json!({
                        "content": [{"type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default()}],
                        // MCP wants an object here; lists go under `items`.
                        "structuredContent": if v.is_object() { v } else { json!({"items": v}) },
                        "isError": false,
                    }),
                    Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
                })
            }
        }
        "resources/list" => Ok(cache(json!({"resources": []}))),
        "prompts/list" => Ok(cache(json!({"prompts": prompts()}))),
        "prompts/get" => get_prompt(
            params["name"].as_str().unwrap_or_default(),
            params.get("arguments").unwrap_or(&json!({})),
        )
        .map_err(|e| (-32602, e)),
        _ => Err((-32601, format!("method not found: {method}"))),
    };
    Some(match result {
        Ok(mut r) => {
            r["resultType"] = json!("complete");
            r["_meta"] = json!({"io.modelcontextprotocol/serverInfo": server_info()});
            json!({"jsonrpc": "2.0", "id": id, "result": r})
        }
        Err((code, message)) => {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
        }
    })
}

pub fn serve(root: &Path) -> ExitCode {
    let Ok(root) = root.canonicalize() else {
        eprintln!("cannot open {}", root.display());
        return ExitCode::FAILURE;
    };
    if !root.is_dir() {
        eprintln!("{} is not a directory", root.display());
        return ExitCode::from(2);
    }
    eprintln!("fknow mcp: serving {} over stdio", root.display());
    let s = Server {
        root,
        opts: Options::default(),
        heartbeat: true,
        client: std::sync::Mutex::new(None),
        last_beat: std::sync::Mutex::new(None),
    };
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(Value::Array(batch)) => {
                let v: Vec<Value> = batch.iter().filter_map(|m| handle(&s, m)).collect();
                (!v.is_empty()).then_some(Value::Array(v))
            }
            Ok(m) => handle(&s, &m),
            Err(e) => Some(
                json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("parse error: {e}")}}),
            ),
        };
        if let Some(r) = reply
            && writeln!(out, "{r}").and_then(|()| out.flush()).is_err()
        {
            break;
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server {
            root: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/repos/fullstack-todo"),
            opts: Options {
                no_cache: true,
                ..Options::default()
            },
            heartbeat: false,
            client: std::sync::Mutex::new(None),
            last_beat: std::sync::Mutex::new(None),
        }
    }

    #[test]
    fn discover_and_legacy_initialize() {
        let s = server();
        let d = handle(
            &s,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "server/discover"}),
        )
        .unwrap();
        assert_eq!(d["result"]["supportedVersions"][0], "2026-07-28");
        assert_eq!(d["result"]["resultType"], "complete");
        let i = handle(&s, &json!({"jsonrpc": "2.0", "id": 2, "method": "initialize", "params": {"protocolVersion": "2025-11-25"}})).unwrap();
        assert_eq!(i["result"]["protocolVersion"], "2025-11-25");
        assert!(
            handle(
                &s,
                &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
            )
            .is_none()
        );
        let bad = handle(&s, &json!({"jsonrpc": "2.0", "id": 3, "method": "nope"})).unwrap();
        assert_eq!(bad["error"]["code"], -32601);
    }

    #[test]
    fn tools_answer() {
        let s = server();
        let list = handle(
            &s,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
        )
        .unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 17);
        let call = |name: &str, args: Value| {
            handle(&s, &json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": {"name": name, "arguments": args}}))
                .unwrap()["result"]
                .clone()
        };
        let o = call("overview", json!({}));
        assert_eq!(o["isError"], false);
        assert!(o["structuredContent"]["integrity"]["grade"].is_string());
        let f = call("find", json!({"query": "todo"}));
        assert!(f["structuredContent"]["total"].as_u64().unwrap() > 0);
        let i = call("integrity", json!({}));
        assert_eq!(
            i["structuredContent"]["dimensions"]
                .as_array()
                .unwrap()
                .len(),
            5
        );
        let p = call(
            "propose_change",
            json!({"title": "x", "edits": [{"path": "../etc/passwd", "content": ""}]}),
        );
        assert_eq!(p["isError"], true);
        let e = call(
            "check_expectation",
            json!({"text": "t", "kind": "maxComplexity", "target": "", "cyclomatic": 1000}),
        );
        assert_eq!(e["structuredContent"]["passed"], true, "{e}");
        let ex = call("expectations", json!({}));
        assert!(ex["structuredContent"]["items"].is_array(), "{ex}");
        let bad = call("check_expectation", json!({"text": "t", "kind": "nope"}));
        assert_eq!(bad["isError"], true);
        let w = call(
            "where_would_this_go",
            json!({"feature": "todo list", "limit": 2}),
        );
        assert!(w["structuredContent"]["items"].is_array(), "{w}");
        assert_eq!(call("where_would_this_go", json!({}))["isError"], true);
        let pl = handle(
            &s,
            &json!({"jsonrpc": "2.0", "id": 9, "method": "prompts/list"}),
        )
        .unwrap();
        assert_eq!(pl["result"]["prompts"].as_array().unwrap().len(), 4);
        let pg = handle(&s, &json!({"jsonrpc": "2.0", "id": 10, "method": "prompts/get", "params": {"name": "fkplan", "arguments": {"task": "add login"}}})).unwrap();
        assert!(
            pg["result"]["messages"][0]["content"]["text"]
                .as_str()
                .unwrap()
                .contains("add login")
        );
        assert!(handle(&s, &json!({"jsonrpc": "2.0", "id": 11, "method": "prompts/get", "params": {"name": "nope"}})).unwrap()["error"].is_object());
    }
}
