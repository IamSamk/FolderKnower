//! A small, blocking Chrome DevTools Protocol client: launch a Chromium-family browser
//! headless with a throwaway profile, open one tab, send commands, read answers.

use std::{
    io::{BufRead, BufReader},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

use crate::Error;

/// Browsers we can drive, most likely present first for each OS.
pub fn find_browser() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("FOLDERKNOWER_BROWSER") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    let mut cands: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
            if let Some(base) = std::env::var_os(var) {
                let b = PathBuf::from(base);
                cands.push(b.join(r"Microsoft\Edge\Application\msedge.exe"));
                cands.push(b.join(r"Google\Chrome\Application\chrome.exe"));
                cands.push(b.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
                cands.push(b.join(r"Chromium\Application\chrome.exe"));
            }
        }
    } else if cfg!(target_os = "macos") {
        for app in [
            "Google Chrome.app/Contents/MacOS/Google Chrome",
            "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "Chromium.app/Contents/MacOS/Chromium",
            "Brave Browser.app/Contents/MacOS/Brave Browser",
            "Arc.app/Contents/MacOS/Arc",
        ] {
            cands.push(Path::new("/Applications").join(app));
            if let Some(h) = std::env::var_os("HOME") {
                cands.push(PathBuf::from(h).join("Applications").join(app));
            }
        }
    } else if let Some(path) = std::env::var_os("PATH") {
        for name in [
            "google-chrome",
            "google-chrome-stable",
            "chromium",
            "chromium-browser",
            "microsoft-edge",
            "microsoft-edge-stable",
            "brave-browser",
        ] {
            for d in std::env::split_paths(&path) {
                cands.push(d.join(name));
            }
        }
    }
    cands.into_iter().find(|p| p.is_file())
}

pub struct Browser {
    child: Child,
    ws: WebSocket<TcpStream>,
    next_id: u64,
    session: Option<String>,
    profile: PathBuf,
    pub path: PathBuf,
}

impl Browser {
    pub fn launch(exe: &Path, width: u32, height: u32) -> Result<Self, Error> {
        let profile = std::env::temp_dir().join(format!(
            "folderknower-preview-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let mut cmd = Command::new(exe);
        cmd.args([
            "--headless=new",
            "--remote-debugging-port=0",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-extensions",
            "--disable-background-networking",
            "--disable-sync",
            "--hide-scrollbars",
            "--mute-audio",
            &format!("--window-size={width},{height}"),
            &format!("--user-data-dir={}", profile.display()),
            "about:blank",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
        if std::env::var_os("FOLDERKNOWER_BROWSER_NO_SANDBOX").is_some() {
            cmd.arg("--no-sandbox");
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| Error::Browser(format!("{}: {e}", exe.display())))?;
        let stderr = child
            .stderr
            .take()
            .ok_or(Error::Browser("no stderr".into()))?;
        // The browser prints its WebSocket endpoint on stderr once it is ready.
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut sent = false;
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if !sent && let Some(i) = line.find("ws://") {
                    let _ = tx.send(line[i..].trim().to_string());
                    sent = true;
                }
            }
        });
        let url = match rx.recv_timeout(Duration::from_secs(20)) {
            Ok(u) => u,
            Err(_) => {
                let _ = child.kill();
                return Err(Error::Browser(
                    "browser did not open a debugging port".into(),
                ));
            }
        };
        let hostport = url
            .trim_start_matches("ws://")
            .split('/')
            .next()
            .unwrap_or_default()
            .to_string();
        let stream = TcpStream::connect(&hostport).map_err(|e| Error::Browser(e.to_string()))?;
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .map_err(|e| Error::Browser(e.to_string()))?;
        let (ws, _) =
            tungstenite::client(url.as_str(), stream).map_err(|e| Error::Browser(e.to_string()))?;
        let mut b = Browser {
            child,
            ws,
            next_id: 0,
            session: None,
            profile,
            path: exe.to_path_buf(),
        };
        let t = b.call("Target.createTarget", json!({ "url": "about:blank" }))?;
        let target = t["targetId"].as_str().unwrap_or_default().to_string();
        let s = b.call(
            "Target.attachToTarget",
            json!({ "targetId": target, "flatten": true }),
        )?;
        b.session = s["sessionId"].as_str().map(str::to_string);
        b.call("Page.enable", json!({}))?;
        b.call("Runtime.enable", json!({}))?;
        b.call(
            "Emulation.setDeviceMetricsOverride",
            json!({ "width": width, "height": height, "deviceScaleFactor": 2, "mobile": false }),
        )?;
        Ok(b)
    }

    /// Send one command and wait for its answer. Events that arrive meanwhile are dropped,
    /// except those collected by [`Browser::wait_event`].
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        self.next_id += 1;
        let id = self.next_id;
        let mut msg = json!({ "id": id, "method": method, "params": params });
        if let Some(s) = &self.session
            && method != "Target.createTarget"
            && method != "Target.attachToTarget"
        {
            msg["sessionId"] = json!(s);
        }
        self.ws
            .send(Message::text(msg.to_string()))
            .map_err(|e| Error::Browser(e.to_string()))?;
        loop {
            let v = self.read()?;
            if v["id"].as_u64() == Some(id) {
                if let Some(err) = v.get("error") {
                    return Err(Error::Cdp(format!("{method}: {err}")));
                }
                return Ok(v["result"].clone());
            }
        }
    }

    fn read(&mut self) -> Result<Value, Error> {
        loop {
            match self.ws.read().map_err(|e| Error::Browser(e.to_string()))? {
                Message::Text(t) => {
                    return serde_json::from_str(t.as_str()).map_err(|e| Error::Cdp(e.to_string()));
                }
                Message::Close(_) => return Err(Error::Browser("browser closed".into())),
                _ => {}
            }
        }
    }

    /// Wait until `event` arrives or `timeout` passes. Returns whether it arrived.
    pub fn wait_event(&mut self, event: &str, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        let _ = self
            .ws
            .get_ref()
            .set_read_timeout(Some(Duration::from_millis(250)));
        let mut got = false;
        while Instant::now() < end {
            match self.ws.read() {
                Ok(Message::Text(t)) => {
                    if serde_json::from_str::<Value>(t.as_str())
                        .map(|v| v["method"] == event)
                        .unwrap_or(false)
                    {
                        got = true;
                        break;
                    }
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => break,
            }
        }
        let _ = self
            .ws
            .get_ref()
            .set_read_timeout(Some(Duration::from_secs(60)));
        got
    }

    /// Evaluate an expression in the page, awaiting a promise, returning its JSON value.
    pub fn eval(&mut self, expr: &str) -> Result<Value, Error> {
        let r = self.call(
            "Runtime.evaluate",
            json!({ "expression": expr, "awaitPromise": true, "returnByValue": true }),
        )?;
        if let Some(ex) = r.get("exceptionDetails") {
            return Err(Error::Cdp(format!(
                "page script failed: {}",
                ex["exception"]["description"]
                    .as_str()
                    .or(ex["text"].as_str())
                    .unwrap_or("?")
            )));
        }
        Ok(r["result"]["value"].clone())
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.ws.close(None);
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.profile);
    }
}
