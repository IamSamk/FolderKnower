//! Live UI: find the project's viewable frontend, open its pages in a headless
//! Chromium-family browser, crop every interactive element tightly (just the button, just the
//! search field) and link each crop to the parsed UI element and source line it came from.
//!
//! Only `localhost` pages are opened. Nothing is started here: the caller runs the dev server
//! after the user confirms the command.

pub mod cdp;
pub mod detect;

use std::{path::Path, time::Duration};

use serde::{Deserialize, Serialize};
use serde_json::json;

pub use detect::{FrontendTarget, client_routes, detect};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("browser: {0}")]
    Browser(String),
    #[error("devtools: {0}")]
    Cdp(String),
    #[error("{0}")]
    Other(String),
}

const PROBE: &str = concat!(include_str!("source.js"), include_str!("probe.js"));
/// Inspect overlay for a live page: inject as a webview initialization script.
pub const INSPECT_JS: &str = concat!(include_str!("source.js"), include_str!("inspect.js"));
const MAX_W: f64 = 640.0;
const MAX_H: f64 = 240.0;
const PAD: f64 = 4.0;

/// A UI element the parser found, as the matcher needs it.
#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UiRef {
    pub id: String,
    pub tag: String,
    pub label: Option<String>,
    /// Project-relative path with `/`.
    pub path: String,
    pub line: u32,
}

#[derive(Deserialize, Clone, Debug)]
struct Src {
    file: String,
    line: Option<u32>,
    #[allow(dead_code)]
    via: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
struct Hit {
    tag: String,
    #[serde(rename = "type")]
    kind: Option<String>,
    role: Option<String>,
    label: Option<String>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    src: Option<Src>,
}

#[derive(Deserialize, Debug)]
struct ProbeOut {
    title: String,
    hits: Vec<Hit>,
}

/// One rendered element, cropped.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Crop {
    /// The parsed UI element this is, when it could be linked.
    pub ui_id: Option<String>,
    /// How the link was made: `source` (dev build told us file and line), `file+label`,
    /// `label`, or `none`.
    pub linked_by: String,
    pub tag: String,
    pub label: Option<String>,
    /// Page path, e.g. `/settings`.
    pub page: String,
    /// Source file and line reported by the dev build, project-relative when it could be.
    pub file: Option<String>,
    pub line: Option<u32>,
    /// Size on screen in CSS pixels.
    pub w: u32,
    pub h: u32,
    /// Where it sits on the page, CSS pixels.
    pub x: u32,
    pub y: u32,
    /// PNG as a data URL, captured at 2x.
    pub png: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PageShot {
    pub path: String,
    pub title: String,
    /// Elements found on the page.
    pub found: usize,
    /// Of those, how many the dev build told us a source file for.
    #[serde(default)]
    pub with_source: usize,
    /// Of those, how many were linked to a parsed UI element.
    #[serde(default)]
    pub linked: usize,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSet {
    pub url: String,
    pub browser: String,
    /// Seconds since the Unix epoch.
    pub captured_at: u64,
    pub pages: Vec<PageShot>,
    pub crops: Vec<Crop>,
    /// What the address answered before capturing, e.g. `HTTP 200`.
    #[serde(default)]
    pub reached: Option<String>,
}

/// True for `http(s)://localhost`, `127.x`, `[::1]` and `0.0.0.0` only.
pub fn is_local(url: &str) -> bool {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"));
    let Some(rest) = rest else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = if host.starts_with('[') {
        host.split(']').next().map(|h| &h[1..]).unwrap_or("")
    } else {
        host.split(':').next().unwrap_or("")
    };
    host == "localhost" || host.starts_with("127.") || host == "::1" || host == "0.0.0.0"
}

/// Check that something answers at `url` before a browser is started. Returns `HTTP 200`-style
/// text, or why it cannot be reached. Plain `http` only gets a real request; `https` is a
/// connect check.
pub fn reach(url: &str) -> Result<String, Error> {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};
    let tls = url.starts_with("https://");
    let rest = url.split_once("://").map(|x| x.1).unwrap_or(url);
    let (hostport, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host_only = if hostport.starts_with('[') {
        hostport
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
    } else {
        hostport.split(':').next().unwrap_or("")
    };
    let port = hostport
        .rsplit_once(':')
        .filter(|(h, _)| !h.ends_with(']') || h.contains(']'))
        .and_then(|(_, p)| p.parse::<u16>().ok())
        .unwrap_or(if tls { 443 } else { 80 });
    let addr = (host_only, port)
        .to_socket_addrs()
        .map_err(|e| Error::Other(format!("cannot resolve {host_only}: {e}")))?
        .next()
        .ok_or_else(|| Error::Other(format!("cannot resolve {host_only}")))?;
    let mut c = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).map_err(|e| {
        Error::Other(format!(
            "nothing is listening at {host_only}:{port} ({e}). Start the app first."
        ))
    })?;
    if tls {
        return Ok(format!("port {port} open"));
    }
    let _ = c.set_read_timeout(Some(Duration::from_secs(4)));
    let req = format!(
        "GET /{path} HTTP/1.1\r\nHost: {hostport}\r\nAccept: text/html\r\nConnection: close\r\n\r\n"
    );
    c.write_all(req.as_bytes())
        .map_err(|e| Error::Other(format!("write: {e}")))?;
    let mut buf = [0u8; 64];
    let n = c.read(&mut buf).unwrap_or(0);
    let head = String::from_utf8_lossy(&buf[..n]);
    match head.split_whitespace().nth(1) {
        Some(code) if code.len() == 3 => Ok(format!("HTTP {code}")),
        _ => Ok(format!("port {port} open (no HTTP answer)")),
    }
}

/// Strip the dev server's origin, query and leading `/@fs` so a reported file can be compared
/// with project paths.
fn clean_file(f: &str) -> String {
    let mut s = f.replace('\\', "/");
    for p in ["webpack-internal:///", "webpack://"] {
        if let Some(r) = s.strip_prefix(p) {
            s = r
                .split_once(')')
                .map(|x| x.1.trim_start_matches('/'))
                .unwrap_or(r)
                .to_string();
            if let Some(r) = s.strip_prefix("_N_E/") {
                s = r.to_string();
            }
            return s.split(['?', '#']).next().unwrap_or("").to_string();
        }
    }
    if let Some(i) = s.find("://") {
        s = s[i + 3..]
            .split_once('/')
            .map(|x| x.1)
            .unwrap_or("")
            .to_string();
        s.insert(0, '/');
    }
    s = s.split(['?', '#']).next().unwrap_or("").to_string();
    if let Some(r) = s.strip_prefix("/@fs") {
        s = r.to_string();
    }
    s
}

/// How many trailing path components two paths share.
fn suffix_score(a: &str, b: &str) -> usize {
    a.rsplit('/')
        .zip(b.rsplit('/'))
        .take_while(|(x, y)| !x.is_empty() && x == y)
        .count()
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// DOM tag a parsed JSX tag most likely renders as.
fn dom_tag(t: &str) -> &str {
    match t {
        "Link" | "NavLink" | "a" => "a",
        "Input" | "input" => "input",
        "Textarea" | "TextArea" | "textarea" => "textarea",
        "Select" | "select" => "select",
        _ => "button",
    }
}

/// Pick the parsed UI element a rendered hit is. Returns (id, linked_by, project path).
fn link<'a>(hit: &Hit, ui: &'a [UiRef]) -> (Option<&'a UiRef>, &'static str, Option<String>) {
    let tag_ok = |u: &UiRef| {
        let d = dom_tag(&u.tag);
        d == hit.tag
            || (d == "button" && hit.role.as_deref() == Some("button"))
            || (d == "button"
                && hit.tag == "input"
                && matches!(hit.kind.as_deref(), Some("submit" | "button")))
    };
    let hl = hit.label.as_deref().map(norm).unwrap_or_default();
    let label_ok = |u: &UiRef| {
        let ul = u.label.as_deref().map(norm).unwrap_or_default();
        !ul.is_empty() && !hl.is_empty() && (ul == hl || hl.contains(&ul) || ul.contains(&hl))
    };
    if let Some(src) = &hit.src {
        let f = clean_file(&src.file);
        let best = ui
            .iter()
            .map(|u| suffix_score(&f, &u.path))
            .max()
            .unwrap_or(0);
        if best > 0 {
            let in_file: Vec<&UiRef> = ui
                .iter()
                .filter(|u| suffix_score(&f, &u.path) == best)
                .collect();
            let path = in_file.first().map(|u| u.path.clone());
            if let Some(l) = src.line
                && let Some(u) = in_file
                    .iter()
                    .filter(|u| u.line.abs_diff(l) <= 2)
                    .min_by_key(|u| u.line.abs_diff(l))
            {
                return (Some(u), "source", path);
            }
            if let Some(u) = in_file.iter().find(|u| tag_ok(u) && label_ok(u)) {
                return (Some(u), "file+label", path);
            }
            return (None, "none", path);
        }
    }
    // Without a file, only an exact label is trusted.
    let cands: Vec<&UiRef> = ui
        .iter()
        .filter(|u| {
            tag_ok(u) && !hl.is_empty() && u.label.as_deref().map(norm).as_deref() == Some(&hl)
        })
        .collect();
    if cands.len() == 1 {
        let p = cands[0].path.clone();
        return (Some(cands[0]), "label", Some(p));
    }
    // Looser: the rendered text contains (or is contained in) exactly one parsed label.
    if hl.len() >= 3 {
        let loose: Vec<&UiRef> = ui
            .iter()
            .filter(|u| {
                let ul = u.label.as_deref().map(norm).unwrap_or_default();
                tag_ok(u) && ul.len() >= 3 && (hl.contains(&ul) || ul.contains(&hl))
            })
            .collect();
        if loose.len() == 1 {
            let p = loose[0].path.clone();
            return (Some(loose[0]), "label", Some(p));
        }
    }
    (None, "none", None)
}

fn wait_settled(b: &mut cdp::Browser) {
    b.wait_event("Page.loadEventFired", Duration::from_secs(20));
    // SPAs render after load: wait until the number of elements stops changing.
    let mut last = -1i64;
    for _ in 0..12 {
        std::thread::sleep(Duration::from_millis(400));
        let n = b
            .eval("document.querySelectorAll('*').length")
            .ok()
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        if n == last && n > 0 {
            break;
        }
        last = n;
    }
}

fn shot(b: &mut cdp::Browser, h: &Hit) -> Result<String, Error> {
    let x = (h.x - PAD).max(0.0);
    let y = (h.y - PAD).max(0.0);
    let w = (h.w + PAD * 2.0).min(MAX_W);
    let hh = (h.h + PAD * 2.0).min(MAX_H);
    let r = b.call(
        "Page.captureScreenshot",
        json!({
            "format": "png",
            "captureBeyondViewport": true,
            "clip": { "x": x, "y": y, "width": w, "height": hh, "scale": 1 }
        }),
    )?;
    // CDP already returns base64.
    let data = r["data"].as_str().unwrap_or_default();
    Ok(format!("data:image/png;base64,{data}"))
}

/// Open each page of `base_url`, find its interactive elements, link them to `ui`, crop them.
/// `on_page` reports progress (page index, total).
pub fn capture(
    base_url: &str,
    pages: &[String],
    ui: &[UiRef],
    mut on_page: impl FnMut(usize, usize),
) -> Result<PreviewSet, Error> {
    if !is_local(base_url) {
        return Err(Error::Other(
            "only pages on this computer (localhost) can be opened".into(),
        ));
    }
    let reached = reach(base_url)?;
    let exe = cdp::find_browser().ok_or_else(|| {
        Error::Browser(
            "no Chrome, Edge, Chromium or Brave found; set FOLDERKNOWER_BROWSER to one".into(),
        )
    })?;
    let mut b = cdp::Browser::launch(&exe, 1280, 900)?;
    let base = base_url.trim_end_matches('/');
    let mut out = PreviewSet {
        url: base.to_string(),
        browser: exe.display().to_string(),
        captured_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        pages: Vec::new(),
        crops: Vec::new(),
        reached: Some(reached),
    };
    let mut seen = std::collections::HashSet::new();
    for (i, page) in pages.iter().enumerate() {
        on_page(i, pages.len());
        let url = format!("{base}{page}");
        let mut ps = PageShot {
            path: page.clone(),
            title: String::new(),
            found: 0,
            with_source: 0,
            linked: 0,
            error: None,
        };
        let res = (|| -> Result<(), Error> {
            b.call("Page.navigate", json!({ "url": url }))?;
            wait_settled(&mut b);
            let v = b.eval(PROBE)?;
            let p: ProbeOut =
                serde_json::from_value(v).map_err(|e| Error::Cdp(format!("probe: {e}")))?;
            ps.title = p.title;
            ps.found = p.hits.len();
            ps.with_source = p.hits.iter().filter(|h| h.src.is_some()).count();
            for h in &p.hits {
                let (u, by, path) = link(h, ui);
                if u.is_some() {
                    ps.linked += 1;
                }
                // The same element on several pages (a nav bar) is shown once.
                let key = match u {
                    Some(u) => u.id.clone(),
                    None => format!("{}|{:?}|{}", h.tag, h.label, h.w as u32),
                };
                if !seen.insert(key) {
                    continue;
                }
                let png = shot(&mut b, h)?;
                out.crops.push(Crop {
                    ui_id: u.map(|u| u.id.clone()),
                    linked_by: by.into(),
                    tag: h.tag.clone(),
                    label: h.label.clone(),
                    page: page.clone(),
                    file: path.or_else(|| h.src.as_ref().map(|s| clean_file(&s.file))),
                    line: h.src.as_ref().and_then(|s| s.line).or(u.map(|u| u.line)),
                    w: h.w.round() as u32,
                    h: h.h.round() as u32,
                    x: h.x.round() as u32,
                    y: h.y.round() as u32,
                    png,
                });
            }
            Ok(())
        })();
        if let Err(e) = res {
            ps.error = Some(e.to_string());
        }
        out.pages.push(ps);
    }
    Ok(out)
}

/// Build matcher input from an analysed graph's JSON (`uiElements`), so callers that only
/// hold JSON need not depend on the schema crate. File ids are `file:<path>`.
pub fn ui_refs_from_graph(g: &serde_json::Value) -> Vec<UiRef> {
    g["uiElements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|u| {
            let fid = u["fileId"].as_str()?;
            Some(UiRef {
                id: u["id"].as_str()?.into(),
                tag: u["tag"].as_str()?.into(),
                label: u["label"].as_str().map(str::to_string),
                path: fid.strip_prefix("file:").unwrap_or(fid).to_string(),
                line: u["line"].as_u64()? as u32,
            })
        })
        .collect()
}

/// Where a project's previews are cached: one JSON file per project root.
pub fn cache_file(cache_dir: &Path, root: &Path) -> std::path::PathBuf {
    let key = root.to_string_lossy().replace('\\', "/");
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    cache_dir.join("previews").join(format!("{h:016x}.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui(id: &str, tag: &str, label: Option<&str>, path: &str, line: u32) -> UiRef {
        UiRef {
            id: id.into(),
            tag: tag.into(),
            label: label.map(str::to_string),
            path: path.into(),
            line,
        }
    }

    fn hit(tag: &str, label: Option<&str>, src: Option<(&str, Option<u32>)>) -> Hit {
        Hit {
            tag: tag.into(),
            kind: None,
            role: None,
            label: label.map(str::to_string),
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
            src: src.map(|(f, l)| Src {
                file: f.into(),
                line: l,
                via: None,
            }),
        }
    }

    #[test]
    fn local_only() {
        assert!(is_local("http://localhost:5173/"));
        assert!(is_local("http://127.0.0.1:8000"));
        assert!(is_local("http://[::1]:3000/x"));
        assert!(!is_local("https://example.com"));
        assert!(!is_local("http://localhost.evil.com"));
        assert!(!is_local("file:///etc/passwd"));
    }

    #[test]
    fn links_by_source_line_then_label() {
        let u = vec![
            ui("a", "button", Some("Search"), "apps/web/src/App.tsx", 20),
            ui(
                "b",
                "input",
                Some("Ask anything"),
                "apps/web/src/App.tsx",
                18,
            ),
            ui("c", "button", Some("Save"), "apps/web/src/Settings.tsx", 9),
        ];
        let (m, by, _) = link(
            &hit(
                "button",
                Some("Go"),
                Some(("http://localhost:5173/src/App.tsx?t=1", Some(21))),
            ),
            &u,
        );
        assert_eq!((m.map(|x| x.id.as_str()), by), (Some("a"), "source"));
        let (m, by, _) = link(
            &hit("input", Some("Ask anything…"), Some(("/src/App.tsx", None))),
            &u,
        );
        assert_eq!((m.map(|x| x.id.as_str()), by), (Some("b"), "file+label"));
        let (m, by, _) = link(&hit("button", Some("save"), None), &u);
        assert_eq!((m.map(|x| x.id.as_str()), by), (Some("c"), "label"));
        let (m, ..) = link(&hit("button", Some("Unknown"), None), &u);
        assert!(m.is_none());
    }

    #[test]
    fn cleans_dev_server_paths() {
        assert_eq!(
            clean_file("http://localhost:5173/@fs/home/u/p/src/A.tsx?v=1"),
            "/home/u/p/src/A.tsx"
        );
        assert_eq!(clean_file("webpack-internal:///./src/a.tsx"), "./src/a.tsx");
        assert_eq!(suffix_score("/home/u/p/src/A.tsx", "src/A.tsx"), 2);
    }
}

#[cfg(test)]
mod reach_tests {
    use super::*;

    #[test]
    fn reach_reports_closed_port_and_http_status() {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut b = [0u8; 256];
            let _ = c.read(&mut b);
            let _ = c.write_all(b"HTTP/1.1 200 OK\r\n\r\nhi");
        });
        assert_eq!(
            reach(&format!("http://127.0.0.1:{port}/")).unwrap(),
            "HTTP 200"
        );
        t.join().unwrap();
        let e = reach(&format!("http://127.0.0.1:{port}/"))
            .unwrap_err()
            .to_string();
        assert!(e.contains("nothing is listening"), "{e}");
    }
}
