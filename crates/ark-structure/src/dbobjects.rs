//! Views, triggers, stored procedures and functions read from SQL files and migrations.
//! Each one records what fires it and which tables it reads and writes, so the ER view
//! can draw them next to the tables and explain them in plain words.

use std::collections::{BTreeMap, BTreeSet};

use ark_link::file_id;
use ark_schema::{DataModel, DataModelKind, DbObject, DbObjectKind};
use regex::Regex;

use crate::sqltext::{
    balanced, bare_name, normalize_delimiters, split_top, statements, strip_comments,
};

struct Re {
    view: Regex,
    trigger: Regex,
    routine: Regex,
    ins: Regex,
    upd: Regex,
    del: Regex,
    from: Regex,
    trunc: Regex,
    reject: Regex,
    execute: Regex,
    lang: Regex,
}

fn re() -> &'static Re {
    static R: std::sync::LazyLock<Re> = std::sync::LazyLock::new(|| {
        let n = r#"([\w."`\[\]$]+)"#;
        Re {
            view: Regex::new(&format!(
                r#"(?is)^create\s+(?:or\s+replace\s+)?(?:(?:temp|temporary|materialized|recursive|algorithm\s*=\s*\w+|definer\s*=\s*\S+|sql\s+security\s+\w+)\s+)*view\s+(?:if\s+not\s+exists\s+)?{n}\s*(\([^)]*\))?\s*(?:with\s*\([^)]*\)\s*)?as\s+(.*)$"#
            ))
            .expect("regex"),
            trigger: Regex::new(&format!(
                r#"(?is)^create\s+(?:or\s+replace\s+)?(?:constraint\s+)?(?:definer\s*=\s*\S+\s+)?trigger\s+(?:if\s+not\s+exists\s+)?{n}\s+(before|after|instead\s+of)\s+(.+?)\s+on\s+{n}(.*)$"#
            ))
            .expect("regex"),
            routine: Regex::new(&format!(
                r#"(?is)^create\s+(?:or\s+replace\s+)?(?:definer\s*=\s*\S+\s+)?(function|procedure)\s+(?:if\s+not\s+exists\s+)?{n}\s*\("#
            ))
            .expect("regex"),
            ins: Regex::new(&format!(r#"(?i)\b(?:insert\s+(?:or\s+\w+\s+)?(?:ignore\s+)?into|replace\s+into|merge\s+into)\s+{n}"#))
                .expect("regex"),
            upd: Regex::new(&format!(r#"(?i)\bupdate\s+(?:only\s+|or\s+\w+\s+)?{n}\s+(?:as\s+\w+\s+)?set\b"#))
                .expect("regex"),
            del: Regex::new(&format!(r#"(?i)\bdelete\s+from\s+(?:only\s+)?{n}"#)).expect("regex"),
            from: Regex::new(&format!(r#"(?i)\b(?:from|join)\s+(?:only\s+)?{n}"#)).expect("regex"),
            trunc: Regex::new(&format!(r#"(?i)\btruncate\s+(?:table\s+)?{n}"#)).expect("regex"),
            reject: Regex::new(
                r#"(?i)\braise\s+exception\b|\bsignal\s+sqlstate\b|\braise\s*\(\s*(?:abort|fail|rollback)\b|\braise_application_error\b|\braise\s+(?:abort|fail)\b"#,
            )
            .expect("regex"),
            lang: Regex::new(r"(?i)\blanguage\s+(\w+)").expect("regex"),
            execute: Regex::new(&format!(r#"(?is)\bexecute\s+(?:function|procedure)\s+{n}"#)).expect("regex"),
        }
    });
    &R
}

struct Draft {
    obj: DbObject,
    on: Option<String>,
    runs: Option<String>,
    reads: BTreeSet<String>,
    writes: BTreeSet<String>,
    materialized: bool,
    lang: Option<String>,
}

fn names(re: &Regex, s: &str) -> BTreeSet<String> {
    re.captures_iter(s)
        .map(|c| bare_name(&c[1]).to_ascii_lowercase())
        .collect()
}

fn excerpt(s: &str) -> String {
    let mut out = String::new();
    for l in s.lines().take(40) {
        out.push_str(l.trim_end());
        out.push('\n');
        if out.len() > 1800 {
            break;
        }
    }
    out.trim_end().to_owned()
}

/// Top-level `SELECT a, b AS c FROM` list -> column names.
fn view_columns(body: &str) -> Vec<String> {
    let lower = body.to_ascii_lowercase();
    let Some(s) = lower.find("select") else {
        return Vec::new();
    };
    // find the first `from` outside parentheses
    let mut depth = 0i32;
    let bytes = lower.as_bytes();
    let mut end = lower.len();
    let mut i = s + 6;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b'f' if depth == 0
                && lower[i..].starts_with("from")
                && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) =>
            {
                end = i;
                break;
            }
            _ => {}
        }
        i += 1;
    }
    let list = body[s + 6..end].trim();
    let list = list
        .strip_prefix("DISTINCT")
        .or_else(|| list.strip_prefix("distinct"))
        .unwrap_or(list);
    split_top(list)
        .into_iter()
        .filter_map(|c| {
            let c = c.trim();
            let l = c.to_ascii_lowercase();
            if let Some(i) = l.rfind(" as ") {
                return Some(c[i + 4..].trim().trim_matches(['`', '"']).to_owned());
            }
            if c == "*" || c.ends_with(".*") {
                return Some(c.to_owned());
            }
            let last = c.rsplit(['.', ' ']).next().unwrap_or(c);
            let last = last.trim_matches(['`', '"', ')']);
            (!last.is_empty()).then(|| last.to_owned())
        })
        .take(60)
        .collect()
}

fn events_of(s: &str) -> Vec<String> {
    let l = s.to_ascii_lowercase();
    let mut out = Vec::new();
    for e in ["insert", "update", "delete", "truncate"] {
        if l.split(|c: char| !c.is_alphanumeric()).any(|w| w == e) {
            out.push(e.to_ascii_uppercase());
        }
    }
    out
}

fn join_names(v: &[String]) -> String {
    let q: Vec<String> = v.iter().map(|n| format!("`{n}`")).collect();
    match q.len() {
        0 => String::new(),
        1 => q[0].clone(),
        _ => format!("{} and {}", q[..q.len() - 1].join(", "), q[q.len() - 1]),
    }
}

/// Read views, triggers, procedures and functions from SQL files. `models` resolves table
/// names to model ids.
pub fn extract(sources: &[(String, String)], models: &[DataModel]) -> Vec<DbObject> {
    let r = re();
    let mut drafts: Vec<Draft> = Vec::new();
    for (path, src) in sources {
        let clean = strip_comments(&normalize_delimiters(src));
        for (line, st) in statements(&clean) {
            let head: String = st.chars().take(24).collect::<String>().to_ascii_lowercase();
            if !head.starts_with("create") {
                continue;
            }
            let kind_of = |k: &str, name: &str| format!("dbobj:{path}#{k}:{name}");
            if let Some(c) = r.view.captures(&st) {
                let name = bare_name(&c[1]);
                let body = c.get(3).map_or("", |m| m.as_str());
                let mut cols = c
                    .get(2)
                    .map(|m| {
                        split_top(&m.as_str()[1..m.as_str().len() - 1])
                            .iter()
                            .map(|s| s.trim().trim_matches(['`', '"']).to_owned())
                            .collect()
                    })
                    .unwrap_or_else(Vec::new);
                if cols.is_empty() {
                    cols = view_columns(body);
                }
                let reads = names(&r.from, body);
                drafts.push(Draft {
                    obj: DbObject {
                        id: kind_of("view", &name),
                        name: name.clone(),
                        kind: DbObjectKind::View,
                        file_id: file_id(path),
                        line,
                        on: None,
                        timing: None,
                        events: Vec::new(),
                        level: None,
                        when: None,
                        runs: None,
                        reads: Vec::new(),
                        writes: Vec::new(),
                        columns: cols,
                        summary: String::new(),
                        sql: excerpt(&st),
                        source: None,
                        can_reject: false,
                    },
                    on: None,
                    runs: None,
                    reads,
                    writes: BTreeSet::new(),
                    materialized: head.contains("materialized")
                        || st.to_ascii_lowercase().starts_with("create materialized")
                        || st[..st.len().min(60)]
                            .to_ascii_lowercase()
                            .contains("materialized"),
                    lang: None,
                });
                continue;
            }
            if let Some(c) = r.trigger.captures(&st) {
                let name = bare_name(&c[1]);
                let timing = c[2]
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_ascii_uppercase();
                let events = events_of(&c[3]);
                let table = bare_name(&c[4]).to_ascii_lowercase();
                let rest = c.get(5).map_or("", |m| m.as_str());
                let rl = rest.to_ascii_lowercase();
                let level = if rl.contains("for each statement") {
                    "STATEMENT"
                } else {
                    "ROW"
                };
                let when = rl
                    .find("when")
                    .and_then(|i| balanced(rest, i).map(|(b, _)| b.trim().to_owned()));
                let runs = r
                    .execute
                    .captures(rest)
                    .map(|e| bare_name(&e[1]).to_ascii_lowercase());
                // The inline body of a SQLite or MySQL trigger.
                let body = rl.find("begin").map_or(rest, |i| &rest[i..]);
                let (reads, writes) = if runs.is_some() {
                    (BTreeSet::new(), BTreeSet::new())
                } else {
                    analyse(body)
                };
                drafts.push(Draft {
                    obj: DbObject {
                        id: kind_of("trigger", &name),
                        name,
                        kind: DbObjectKind::Trigger,
                        file_id: file_id(path),
                        line,
                        on: None,
                        timing: Some(timing),
                        events,
                        level: Some(level.to_owned()),
                        when,
                        runs: None,
                        reads: Vec::new(),
                        writes: Vec::new(),
                        columns: Vec::new(),
                        summary: String::new(),
                        sql: excerpt(&st),
                        source: None,
                        can_reject: r.reject.is_match(body),
                    },
                    on: Some(table),
                    runs,
                    reads,
                    writes,
                    materialized: false,
                    lang: None,
                });
                continue;
            }
            if let Some(c) = r.routine.captures(&st) {
                let kind = if c[1].eq_ignore_ascii_case("procedure") {
                    DbObjectKind::Procedure
                } else {
                    DbObjectKind::Function
                };
                let name = bare_name(&c[2]);
                let after = c.get(0).map_or(0, |m| m.end());
                let sig_end = balanced(&st, after - 1).map_or(after, |(_, e)| e);
                let body = &st[sig_end..];
                let lang = r.lang.captures(body).map(|l| l[1].to_ascii_lowercase());
                let (reads, writes) = analyse(body);
                drafts.push(Draft {
                    obj: DbObject {
                        id: kind_of(
                            if kind == DbObjectKind::Procedure {
                                "procedure"
                            } else {
                                "function"
                            },
                            &name,
                        ),
                        name,
                        kind,
                        file_id: file_id(path),
                        line,
                        on: None,
                        timing: None,
                        events: Vec::new(),
                        level: None,
                        when: None,
                        runs: None,
                        reads: Vec::new(),
                        writes: Vec::new(),
                        columns: Vec::new(),
                        summary: String::new(),
                        sql: excerpt(&st),
                        source: None,
                        can_reject: r.reject.is_match(body),
                    },
                    on: None,
                    runs: None,
                    reads,
                    writes,
                    materialized: false,
                    lang,
                });
            }
        }
    }
    resolve(drafts, models)
}

fn analyse(body: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let r = re();
    let mut writes = names(&r.ins, body);
    writes.extend(names(&r.upd, body));
    writes.extend(names(&r.del, body));
    writes.extend(names(&r.trunc, body));
    // `delete from x` is a write, not a read.
    let masked = r.del.replace_all(body, "delete_ ");
    let reads = names(&r.from, &masked);
    (reads, writes)
}

fn resolve(mut drafts: Vec<Draft>, models: &[DataModel]) -> Vec<DbObject> {
    // Later definitions of the same name win (migrations are applied in path order).
    let mut seen = BTreeSet::new();
    let mut keep = Vec::new();
    for d in drafts.drain(..).rev() {
        if seen.insert((d.obj.kind, d.obj.name.to_ascii_lowercase())) {
            keep.push(d);
        }
    }
    keep.reverse();
    drafts = keep;

    let mut table_ids: BTreeMap<String, String> = BTreeMap::new();
    for m in models.iter().filter(|m| m.kind != DataModelKind::Schema) {
        table_ids.insert(m.name.to_ascii_lowercase(), m.id.clone());
        if let Some(t) = &m.table {
            table_ids.insert(t.to_ascii_lowercase(), m.id.clone());
        }
    }
    for d in &drafts {
        if d.obj.kind == DbObjectKind::View {
            table_ids
                .entry(d.obj.name.to_ascii_lowercase())
                .or_insert_with(|| d.obj.id.clone());
        }
    }
    let routine_ids: BTreeMap<String, String> = drafts
        .iter()
        .filter(|d| matches!(d.obj.kind, DbObjectKind::Function | DbObjectKind::Procedure))
        .map(|d| (d.obj.name.to_ascii_lowercase(), d.obj.id.clone()))
        .collect();

    let ids = |s: &BTreeSet<String>| -> Vec<String> {
        s.iter()
            .filter_map(|n| table_ids.get(n).cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    };
    for d in &mut drafts {
        d.obj.reads = ids(&d.reads);
        d.obj.writes = ids(&d.writes);
        d.obj.on = d.on.as_ref().and_then(|t| table_ids.get(t).cloned());
        d.obj.runs = d.runs.as_ref().and_then(|f| routine_ids.get(f).cloned());
    }
    // A trigger touches whatever the function it runs touches.
    let by_id: BTreeMap<String, (Vec<String>, Vec<String>, bool)> = drafts
        .iter()
        .map(|d| {
            (
                d.obj.id.clone(),
                (d.obj.reads.clone(), d.obj.writes.clone(), d.obj.can_reject),
            )
        })
        .collect();
    for d in &mut drafts {
        if let Some(f) = d.obj.runs.as_ref().and_then(|id| by_id.get(id)) {
            d.obj.reads = f.0.clone();
            d.obj.writes = f.1.clone();
            d.obj.can_reject |= f.2;
        }
    }
    // Summaries.
    let label: BTreeMap<String, String> = models
        .iter()
        .map(|m| (m.id.clone(), m.name.clone()))
        .chain(
            drafts
                .iter()
                .map(|d| (d.obj.id.clone(), d.obj.name.clone())),
        )
        .collect();
    let lab = |v: &[String]| {
        join_names(
            &v.iter()
                .map(|i| label.get(i).cloned().unwrap_or_default())
                .collect::<Vec<_>>(),
        )
    };
    let fired_by: BTreeMap<String, Vec<String>> =
        drafts.iter().fold(BTreeMap::new(), |mut m, d| {
            if let (DbObjectKind::Trigger, Some(f)) = (d.obj.kind, &d.obj.runs) {
                m.entry(f.clone()).or_default().push(d.obj.name.clone());
            }
            m
        });
    for d in &mut drafts {
        let o = &mut d.obj;
        let writes = lab(&o.writes);
        let reads = lab(&o.reads);
        let touches = match (writes.is_empty(), reads.is_empty()) {
            (true, true) => String::new(),
            (false, true) => format!(" It writes {writes}."),
            (true, false) => format!(" It reads {reads}."),
            (false, false) => format!(" It writes {writes} and reads {reads}."),
        };
        let reject = if o.can_reject {
            " It can reject the change with an error."
        } else {
            ""
        };
        o.summary = match o.kind {
            DbObjectKind::Trigger => {
                let table = d.on.clone().unwrap_or_default();
                let table =
                    o.on.as_ref()
                        .and_then(|i| label.get(i).cloned())
                        .unwrap_or(table);
                let evs: Vec<String> = o.events.iter().map(|e| e.to_ascii_lowercase()).collect();
                let ev = match evs.len() {
                    0 | 1 => evs.join(""),
                    n => format!("{} or {}", evs[..n - 1].join(", "), evs[n - 1]),
                };
                let when = o
                    .when
                    .as_ref()
                    .map(|w| format!(" when `{w}`"))
                    .unwrap_or_default();
                let unit = if o.level.as_deref() == Some("STATEMENT") {
                    "once per statement"
                } else {
                    "for every row"
                };
                let call = match (&d.runs, &o.runs) {
                    (Some(f), Some(_)) => format!(" It calls `{f}()`."),
                    (Some(f), None) => format!(" It calls `{f}()`, which is not in this project."),
                    _ => String::new(),
                };
                format!(
                    "Fires {} {} on `{}`, {}{}.{}{}{}",
                    o.timing.clone().unwrap_or_default().to_ascii_lowercase(),
                    if ev.is_empty() {
                        "event".to_owned()
                    } else {
                        ev
                    },
                    table,
                    unit,
                    when,
                    call,
                    touches,
                    reject
                )
            }
            DbObjectKind::View => {
                let mat = if d.materialized {
                    "Materialized view: the result is stored and must be refreshed."
                } else {
                    "View: a saved query that reads like a table."
                };
                let src = if reads.is_empty() {
                    String::new()
                } else {
                    format!(" It is built from {reads}.")
                };
                let cols = if o.columns.is_empty() {
                    String::new()
                } else {
                    format!(" It shows {} columns.", o.columns.len())
                };
                format!("{mat}{src}{cols}")
            }
            DbObjectKind::Function | DbObjectKind::Procedure => {
                let what = if o.kind == DbObjectKind::Function {
                    "Stored function"
                } else {
                    "Stored procedure (run with CALL)"
                };
                let lang = d
                    .lang
                    .as_ref()
                    .map(|l| format!(" Written in {l}."))
                    .unwrap_or_default();
                let trig = fired_by
                    .get(&o.id)
                    .map(|t| format!(" Fired by trigger {}.", join_names(t)))
                    .unwrap_or_default();
                format!("{what}.{lang}{trig}{touches}{reject}")
            }
        };
    }
    let mut out: Vec<DbObject> = drafts.into_iter().map(|d| d.obj).collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}
