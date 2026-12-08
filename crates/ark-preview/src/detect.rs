//! Which parts of a project draw something you can look at in a browser, how to start them
//! and on which port they usually listen. Read from manifests and imports only.

use std::path::Path;

use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FrontendTarget {
    /// vite, next, cra, remix, astro, sveltekit, nuxt, angular, gradio, streamlit, html
    pub kind: String,
    /// Human name, e.g. "Vite + React".
    pub label: String,
    /// Folder relative to the project root ("" for the root).
    pub dir: String,
    /// The command that starts it, when one is known. Never run without the user's OK.
    pub command: Option<String>,
    /// Port the tool listens on by default.
    pub port: u16,
    /// What proved it.
    pub why: String,
}

/// Package manager from the nearest lock file, walking up to the project root (workspaces
/// keep one lock file at the top).
fn pm(root: &Path, dir: &Path) -> &'static str {
    let mut d = Some(dir);
    while let Some(x) = d {
        let p = pm_in(x);
        if p != "npm" || x.join("package-lock.json").is_file() || x == root {
            return p;
        }
        d = x.parent();
    }
    "npm"
}

fn pm_in(dir: &Path) -> &'static str {
    if dir.join("pnpm-lock.yaml").is_file() {
        "pnpm"
    } else if dir.join("yarn.lock").is_file() {
        "yarn"
    } else if dir.join("bun.lockb").is_file() || dir.join("bun.lock").is_file() {
        "bun"
    } else {
        "npm"
    }
}

fn script_cmd(root: &Path, dir: &Path, script: &str) -> String {
    match pm(root, dir) {
        "npm" => format!("npm run {script}"),
        p => format!("{p} {script}"),
    }
}

/// (dependency, kind, label, port) in priority order: meta-frameworks before bundlers.
const JS: &[(&str, &str, &str, u16)] = &[
    ("next", "next", "Next.js", 3000),
    ("@remix-run/dev", "remix", "Remix", 5173),
    ("@react-router/dev", "remix", "React Router", 5173),
    ("@sveltejs/kit", "sveltekit", "SvelteKit", 5173),
    ("nuxt", "nuxt", "Nuxt", 3000),
    ("astro", "astro", "Astro", 4321),
    ("@angular/core", "angular", "Angular", 4200),
    ("react-scripts", "cra", "Create React App", 3000),
    ("vite", "vite", "Vite", 5173),
    ("@rsbuild/core", "vite", "Rsbuild", 3000),
    ("webpack-dev-server", "vite", "webpack dev server", 8080),
    ("parcel", "vite", "Parcel", 1234),
];

const UI_LIBS: &[(&str, &str)] = &[
    ("react", "React"),
    ("vue", "Vue"),
    ("svelte", "Svelte"),
    ("solid-js", "Solid"),
    ("preact", "Preact"),
];

fn js_target(root: &Path, dir: &Path) -> Option<FrontendTarget> {
    let text = std::fs::read_to_string(dir.join("package.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let has = |d: &str| {
        ["dependencies", "devDependencies"]
            .iter()
            .any(|k| v[k].get(d).is_some())
    };
    let &(dep, kind, label, port) = JS.iter().find(|(d, ..)| has(d))?;
    let lib = UI_LIBS.iter().find(|(d, _)| has(d)).map(|(_, l)| *l);
    let label = match lib {
        Some(l) if kind == "vite" => format!("{label} + {l}"),
        _ => label.to_string(),
    };
    let script = ["dev", "start", "serve"]
        .into_iter()
        .find(|s| v["scripts"][s].is_string());
    let port = script
        .and_then(|s| v["scripts"][s].as_str())
        .and_then(port_flag)
        .unwrap_or(port);
    Some(FrontendTarget {
        kind: kind.into(),
        label,
        dir: rel(root, dir),
        command: script.map(|s| script_cmd(root, dir, s)),
        port,
        why: format!("package.json depends on {dep}"),
    })
}

/// `--port 4000`, `-p 4000`, `--port=4000` in a script line.
fn port_flag(s: &str) -> Option<u16> {
    let re = regex::Regex::new(r"(?:--port[= ]|-p )(\d{2,5})").ok()?;
    re.captures(s)?.get(1)?.as_str().parse().ok()
}

fn rel(root: &Path, dir: &Path) -> String {
    dir.strip_prefix(root)
        .unwrap_or(dir)
        .to_string_lossy()
        .replace('\\', "/")
}

fn py_target(root: &Path, file: &Path) -> Option<FrontendTarget> {
    let text = std::fs::read_to_string(file).ok()?;
    let name = file.file_name()?.to_string_lossy().into_owned();
    let dir = file.parent()?;
    let imports = |m: &str| {
        text.lines().any(|l| {
            let l = l.trim_start();
            l.starts_with(&format!("import {m}")) || l.starts_with(&format!("from {m} "))
        })
    };
    if imports("gradio") {
        let port = regex::Regex::new(r"server_port\s*=\s*(\d{2,5})")
            .ok()
            .and_then(|re| re.captures(&text)?.get(1)?.as_str().parse().ok())
            .unwrap_or(7860);
        return Some(FrontendTarget {
            kind: "gradio".into(),
            label: "Gradio".into(),
            dir: rel(root, dir),
            command: Some(format!("python {name}")),
            port,
            why: format!("{name} imports gradio"),
        });
    }
    if imports("streamlit") && text.contains("st.") {
        return Some(FrontendTarget {
            kind: "streamlit".into(),
            label: "Streamlit".into(),
            dir: rel(root, dir),
            command: Some(format!("streamlit run {name}")),
            port: 8501,
            why: format!("{name} imports streamlit"),
        });
    }
    None
}

/// Every viewable frontend in the project, nearest the root first. Looks two levels deep
/// (root, `apps/*`, `packages/*`, `frontend`, `web`, `client`, `ui`), skipping vendored code.
pub fn detect(root: &Path) -> Vec<FrontendTarget> {
    let mut out: Vec<FrontendTarget> = Vec::new();
    let walker = ignore::WalkBuilder::new(root)
        .max_depth(Some(3))
        .hidden(true)
        .filter_entry(|e| {
            let n = e.file_name().to_string_lossy();
            !matches!(
                n.as_ref(),
                "node_modules" | "dist" | "build" | "target" | ".venv" | "venv" | "vendor"
            )
        })
        .build();
    let mut pkg_dirs = Vec::new();
    let mut py = Vec::new();
    for e in walker.flatten() {
        let p = e.path();
        match p.file_name().and_then(|n| n.to_str()) {
            Some("package.json") => pkg_dirs.push(p.parent().unwrap_or(root).to_path_buf()),
            Some(n) if n.ends_with(".py") && e.depth() <= 2 => py.push(p.to_path_buf()),
            _ => {}
        }
    }
    pkg_dirs.sort_by_key(|d| d.components().count());
    for d in pkg_dirs {
        if let Some(t) = js_target(root, &d) {
            out.push(t);
        }
    }
    py.sort();
    for f in py {
        if let Some(t) = py_target(root, &f)
            && !out.iter().any(|o| o.kind == t.kind && o.dir == t.dir)
        {
            out.push(t);
        }
    }
    if out.is_empty() && root.join("index.html").is_file() {
        out.push(FrontendTarget {
            kind: "html".into(),
            label: "Static HTML".into(),
            dir: String::new(),
            command: Some("python -m http.server 8000".into()),
            port: 8000,
            why: "index.html at the root".into(),
        });
    }
    out
}

/// Static client-side routes written in the code: react-router `path="/x"`, Next.js
/// `app/**/page.*` and `pages/**`, SvelteKit `routes/**/+page.svelte`. Dynamic segments
/// (`:id`, `[id]`) are skipped because there is no value to fill in.
pub fn client_routes(root: &Path, t: &FrontendTarget, limit: usize) -> Vec<String> {
    let base = root.join(&t.dir);
    let mut out = vec!["/".to_string()];
    let jsx_path = regex::Regex::new(r#"\bpath\s*[=:]\s*["'](/[A-Za-z0-9_\-/]*)["']"#).unwrap();
    for e in ignore::WalkBuilder::new(&base)
        .filter_entry(|e| e.file_name() != "node_modules")
        .build()
        .flatten()
    {
        let p = e.path();
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("");
        if !matches!(ext, "tsx" | "jsx" | "ts" | "js" | "svelte" | "vue") {
            continue;
        }
        let relp = rel(&base, p);
        let route = match t.kind.as_str() {
            "next" | "sveltekit" => file_route(&relp),
            _ => None,
        };
        if let Some(r) = route {
            out.push(r);
        } else if matches!(ext, "tsx" | "jsx")
            && let Ok(t) = std::fs::read_to_string(p)
            && (t.contains("<Route") || t.contains("createBrowserRouter"))
        {
            for c in jsx_path.captures_iter(&t) {
                out.push(c[1].to_string());
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|r| !r.starts_with("/api") && seen.insert(r.clone()));
    out.truncate(limit);
    out
}

fn file_route(relp: &str) -> Option<String> {
    let parts: Vec<&str> = relp.split('/').collect();
    let file = *parts.last()?;
    let stem = file.split('.').next().unwrap_or(file);
    let i_app = parts.iter().position(|p| *p == "app");
    let i_pages = parts.iter().position(|p| *p == "pages");
    let i_routes = parts.iter().position(|p| *p == "routes");
    let segs: Vec<&str> = if let Some(i) = i_app.filter(|_| stem == "page") {
        parts[i + 1..parts.len() - 1].to_vec()
    } else if let Some(i) = i_routes.filter(|_| file == "+page.svelte") {
        parts[i + 1..parts.len() - 1].to_vec()
    } else if let Some(i) = i_pages.filter(|_| !stem.starts_with('_')) {
        let mut s = parts[i + 1..parts.len() - 1].to_vec();
        if stem != "index" {
            s.push(stem);
        }
        s
    } else {
        return None;
    };
    // Route groups `(auth)` vanish from the URL; dynamic segments cannot be visited.
    let segs: Vec<&str> = segs
        .into_iter()
        .filter(|s| !(s.starts_with('(') && s.ends_with(')')))
        .collect();
    if segs.iter().any(|s| s.contains('[') || s.starts_with(':')) {
        return None;
    }
    Some(format!("/{}", segs.join("/")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_vite_react_with_port_flag() {
        let d = tempfile::tempdir().unwrap();
        let w = d.path().join("web");
        std::fs::create_dir_all(&w).unwrap();
        std::fs::write(
            w.join("package.json"),
            r#"{"scripts":{"dev":"vite --port 4000"},"dependencies":{"react":"19"},"devDependencies":{"vite":"8"}}"#,
        )
        .unwrap();
        std::fs::write(w.join("pnpm-lock.yaml"), "").unwrap();
        let t = detect(d.path());
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].kind, "vite");
        assert_eq!(t[0].label, "Vite + React");
        assert_eq!(t[0].dir, "web");
        assert_eq!(t[0].port, 4000);
        assert_eq!(t[0].command.as_deref(), Some("pnpm dev"));
    }

    #[test]
    fn finds_gradio_and_streamlit() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("app.py"),
            "import gradio as gr\ndemo.launch(server_port=7000)\n",
        )
        .unwrap();
        std::fs::write(
            d.path().join("dash.py"),
            "import streamlit as st\nst.title('x')\n",
        )
        .unwrap();
        let t = detect(d.path());
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].kind, "gradio");
        assert_eq!(t[0].port, 7000);
        assert_eq!(t[1].command.as_deref(), Some("streamlit run dash.py"));
    }

    #[test]
    fn file_routes() {
        assert_eq!(file_route("src/app/page.tsx").as_deref(), Some("/"));
        assert_eq!(
            file_route("src/app/(auth)/login/page.tsx").as_deref(),
            Some("/login")
        );
        assert_eq!(file_route("app/blog/[slug]/page.tsx"), None);
        assert_eq!(file_route("pages/about.tsx").as_deref(), Some("/about"));
        assert_eq!(file_route("pages/_app.tsx"), None);
        assert_eq!(
            file_route("src/routes/settings/+page.svelte").as_deref(),
            Some("/settings")
        );
        assert_eq!(file_route("src/components/Button.tsx"), None);
    }
}
