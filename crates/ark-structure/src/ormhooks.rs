//! Hooks declared in application code: Django signals (`@receiver(post_save, sender=Order)`,
//! `post_save.connect(fn, sender=Order)`) and SQLAlchemy events
//! (`@event.listens_for(Order, "after_insert")`, `event.listen(Order, ...)`).
//! They are the ORM-side equivalent of triggers, so they become `Trigger` objects.

use std::collections::BTreeSet;

use ark_link::file_id;
use ark_schema::{DataModel, DataModelKind, DbObject, DbObjectKind};
use regex::Regex;

struct Re {
    receiver: Regex,
    connect: Regex,
    listens: Regex,
    listen: Regex,
    raise: Regex,
}

fn re() -> &'static Re {
    static R: std::sync::LazyLock<Re> = std::sync::LazyLock::new(|| {
        Re {
        receiver: Regex::new(
            r#"(?m)@receiver\(\s*(\[[^\]]*\]|[\w.]+)\s*(?:,[^)]*?sender\s*=\s*([\w."']+))?[^)]*\)\s*\n(?:\s*@[^\n]*\n)*\s*(?:async\s+)?def\s+(\w+)\s*\("#,
        )
        .expect("regex"),
        connect: Regex::new(
            r#"(\w+)\.connect\(\s*(\w+)\s*,[^)]*?sender\s*=\s*([\w."']+)"#,
        )
        .expect("regex"),
        listens: Regex::new(
            r#"(?m)@(?:\w+\.)?listens_for\(\s*([\w.]+)\s*,\s*["'](\w+)["'][^)]*\)\s*\n(?:\s*@[^\n]*\n)*\s*def\s+(\w+)\s*\("#,
        )
        .expect("regex"),
        listen: Regex::new(r#"(?:\w+\.)?listen\(\s*([\w.]+)\s*,\s*["'](\w+)["']\s*,\s*(\w+)"#)
            .expect("regex"),
        raise: Regex::new(r"(?m)^\s*raise\s+\w+").expect("regex"),
    }
    });
    &R
}

/// (timing, events) of a Django signal name.
fn django_signal(s: &str) -> Option<(&'static str, &'static [&'static str])> {
    Some(match s.rsplit('.').next()? {
        "pre_save" => ("BEFORE", &["INSERT", "UPDATE"]),
        "post_save" => ("AFTER", &["INSERT", "UPDATE"]),
        "pre_delete" => ("BEFORE", &["DELETE"]),
        "post_delete" => ("AFTER", &["DELETE"]),
        "m2m_changed" => ("AFTER", &["UPDATE"]),
        _ => return None,
    })
}

fn sqlalchemy_event(s: &str) -> Option<(&'static str, &'static str)> {
    Some(match s {
        "before_insert" => ("BEFORE", "INSERT"),
        "after_insert" => ("AFTER", "INSERT"),
        "before_update" => ("BEFORE", "UPDATE"),
        "after_update" => ("AFTER", "UPDATE"),
        "before_delete" => ("BEFORE", "DELETE"),
        "after_delete" => ("AFTER", "DELETE"),
        _ => return None,
    })
}

/// Body of `def name(...)`: the lines that follow, while they are blank or indented.
fn body_of<'a>(src: &'a str, name: &str) -> Option<(u32, &'a str)> {
    let pat = Regex::new(&format!(
        r"(?m)^[ \t]*(?:async\s+)?def\s+{}\s*\(",
        regex::escape(name)
    ))
    .ok()?;
    let m = pat.find(src)?;
    let line = src[..m.start()].matches('\n').count() as u32 + 1;
    let indent = m.as_str().len() - m.as_str().trim_start().len();
    let rest = &src[m.end()..];
    let mut end = rest.len();
    let mut off = 0;
    for (i, l) in rest.split_inclusive('\n').enumerate() {
        if i > 0 {
            let t = l.trim_end();
            let ind = l.len() - l.trim_start().len();
            if !t.is_empty() && ind <= indent && !t.trim_start().starts_with(')') {
                end = off;
                break;
            }
        }
        off += l.len();
    }
    Some((line, &rest[..end]))
}

fn model_lookup<'a>(models: &'a [DataModel], name: &str) -> Option<&'a DataModel> {
    let n = name
        .trim_matches(['"', '\''])
        .rsplit('.')
        .next()
        .unwrap_or(name)
        .to_ascii_lowercase();
    let pick = |f: &dyn Fn(&DataModel) -> bool| {
        models
            .iter()
            .find(|m| m.kind != DataModelKind::Schema && f(m))
    };
    pick(&|m| m.name.to_ascii_lowercase() == n)
        .or_else(|| {
            pick(&|m| {
                m.table
                    .as_deref()
                    .is_some_and(|t| t.eq_ignore_ascii_case(&n))
            })
        })
        .or_else(|| {
            pick(&|m| {
                format!("{}s", m.name.to_ascii_lowercase()) == n
                    || m.name.to_ascii_lowercase() == format!("{n}s")
            })
        })
}

fn touches(body: &str, models: &[DataModel]) -> (Vec<String>, Vec<String>) {
    let mut reads = BTreeSet::new();
    let mut writes = BTreeSet::new();
    for m in models.iter().filter(|m| m.kind != DataModelKind::Schema) {
        let n = regex::escape(&m.name);
        let w = Regex::new(&format!(
            r"\b{n}\s*\(|\b{n}\.objects\.(?:create|update|delete|bulk_\w+|get_or_create|update_or_create)\b|session\.(?:add|delete)\(\s*{n}\b|insert\(\s*{n}\b"
        ));
        let r = Regex::new(&format!(
            r"\b{n}\.objects\.(?:filter|get|all|exclude|values|values_list|aggregate|count|exists|first|last)\b|select\(\s*{n}\b|query\(\s*{n}\b"
        ));
        if w.is_ok_and(|w| w.is_match(body)) {
            writes.insert(m.id.clone());
        }
        if r.is_ok_and(|r| r.is_match(body)) {
            reads.insert(m.id.clone());
        }
    }
    (reads.into_iter().collect(), writes.into_iter().collect())
}

fn names(ids: &[String], models: &[DataModel]) -> String {
    let q: Vec<String> = ids
        .iter()
        .filter_map(|i| models.iter().find(|m| &m.id == i))
        .map(|m| {
            format!(
                "`{}`",
                m.table
                    .as_deref()
                    .filter(|t| *t != m.name)
                    .unwrap_or(&m.name)
            )
        })
        .collect();
    match q.len() {
        0 => String::new(),
        1 => q[0].clone(),
        n => format!("{} and {}", q[..n - 1].join(", "), q[n - 1]),
    }
}

#[allow(clippy::too_many_arguments)]
fn make(
    path: &str,
    src: &str,
    handler: &str,
    model: &DataModel,
    timing: &str,
    events: Vec<String>,
    source: &str,
    how: &str,
    models: &[DataModel],
) -> Option<DbObject> {
    let (line, body) = body_of(src, handler)?;
    let (mut reads, writes) = touches(body, models);
    reads.retain(|r| !writes.contains(r));
    let can_reject = timing == "BEFORE" && re().raise.is_match(body);
    let ev = events
        .iter()
        .map(|e| e.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join(" or ");
    let table = model
        .table
        .as_deref()
        .filter(|t| *t != model.name)
        .unwrap_or(&model.name);
    let when = if events.len() == 1 {
        let past = match events[0].as_str() {
            "INSERT" => "inserted",
            "UPDATE" => "updated",
            _ => "deleted",
        };
        format!("are {past}")
    } else {
        format!("are saved ({ev})")
    };
    let mut summary = format!(
        "{} fires {} `{}` rows {}. It runs `{}()` ({}).",
        if source == "django" {
            "Django signal"
        } else {
            "SQLAlchemy event"
        },
        timing.to_ascii_lowercase(),
        table,
        when,
        handler,
        how
    );
    let w = names(&writes, models);
    let r = names(&reads, models);
    if !w.is_empty() {
        summary.push_str(&format!(" It writes {w}."));
    }
    if !r.is_empty() {
        summary.push_str(&format!(" It reads {r}."));
    }
    if can_reject {
        summary.push_str(" It can reject the change by raising an error.");
    }
    let sql: String = src
        .lines()
        .skip(line.saturating_sub(3) as usize)
        .take(body.lines().count() + 3)
        .take(40)
        .collect::<Vec<_>>()
        .join("\n");
    Some(DbObject {
        id: format!("dbobj:{path}#trigger:{handler}"),
        name: handler.to_owned(),
        kind: DbObjectKind::Trigger,
        file_id: file_id(path),
        line,
        on: Some(model.id.clone()),
        timing: Some(timing.to_owned()),
        events,
        level: Some("ROW".to_owned()),
        when: None,
        runs: None,
        reads,
        writes,
        columns: Vec::new(),
        summary,
        sql,
        source: Some(source.to_owned()),
        can_reject,
    })
}

pub fn extract(path: &str, src: &str, models: &[DataModel]) -> Vec<DbObject> {
    let r = re();
    let mut out = Vec::new();
    if !path.ends_with(".py") {
        return out;
    }
    for c in r.receiver.captures_iter(src) {
        let Some(sender) = c.get(2) else { continue };
        let Some(model) = model_lookup(models, sender.as_str()) else {
            continue;
        };
        let sigs: Vec<&str> = c[1]
            .trim_matches(['[', ']'])
            .split(',')
            .map(str::trim)
            .collect();
        let parsed: Vec<_> = sigs.iter().filter_map(|s| django_signal(s)).collect();
        let Some(&(timing, _)) = parsed.first() else {
            continue;
        };
        let events: BTreeSet<String> = parsed
            .iter()
            .flat_map(|p| p.1.iter().map(|e| (*e).to_owned()))
            .collect();
        let how = sigs.join(", ");
        out.extend(make(
            path,
            src,
            &c[3],
            model,
            timing,
            events.into_iter().collect(),
            "django",
            &how,
            models,
        ));
    }
    for c in r.connect.captures_iter(src) {
        let Some((timing, evs)) = django_signal(&c[1]) else {
            continue;
        };
        let Some(model) = model_lookup(models, &c[3]) else {
            continue;
        };
        out.extend(make(
            path,
            src,
            &c[2],
            model,
            timing,
            evs.iter().map(|e| (*e).to_owned()).collect(),
            "django",
            &c[1],
            models,
        ));
    }
    for (re, h) in [(&r.listens, 3), (&r.listen, 3)] {
        for c in re.captures_iter(src) {
            let Some((timing, ev)) = sqlalchemy_event(&c[2]) else {
                continue;
            };
            let Some(model) = model_lookup(models, &c[1]) else {
                continue;
            };
            out.extend(make(
                path,
                src,
                &c[h],
                model,
                timing,
                vec![ev.to_owned()],
                "sqlalchemy",
                &c[2],
                models,
            ));
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out.dedup_by(|a, b| a.id == b.id);
    out
}
