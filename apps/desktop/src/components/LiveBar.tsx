import "./live.css";
import { useEffect, useState } from "react";
import {
  canLive,
  type FrontendTarget,
  inspectPage,
  liveCapture,
  liveClear,
  liveRefresh,
  useLive,
} from "../lib/livePreview";
import { runStart } from "../lib/run";

function ago(secs: number) {
  const m = Math.round((Date.now() / 1000 - secs) / 60);
  if (m < 1) return "just now";
  if (m < 60) return `${m} min ago`;
  const h = Math.round(m / 60);
  return h < 24 ? `${h} h ago` : `${Math.round(h / 24)} d ago`;
}

/** Top of the UI map: is the frontend running, crop it, inspect it. */
export function LiveBar() {
  const { root, targets, browser, set, busy, error } = useLive();
  const [confirm, setConfirm] = useState<FrontendTarget | null>(null);
  const [url, setUrl] = useState("");
  const [waiting, setWaiting] = useState(false);

  // While a dev server we started is booting, poll until its port answers.
  useEffect(() => {
    if (!waiting || !root) return;
    const t = setInterval(() => liveRefresh(root), 1500);
    return () => clearInterval(t);
  }, [waiting, root]);
  const t = targets[0];
  useEffect(() => {
    if (waiting && t?.listening) setWaiting(false);
  }, [waiting, t?.listening]);

  if (!canLive()) return null;
  if (!t)
    return (
      <div className="ak-livebar">
        <span className="ak-livebar-dot off" />
        <span>
          No page that runs in a browser was found, so these are sketches drawn from the code.
        </span>
      </div>
    );
  const linked = set?.crops.filter((c) => c.uiId).length ?? 0;
  const where = t.dir ? ` in ${t.dir}` : "";
  return (
    <div className="ak-livebar">
      <span className={`ak-livebar-dot ${t.listening ? "on" : "off"}`} />
      {busy ? (
        <span>{busy}</span>
      ) : set ? (
        <span>
          <b>Live</b> · {set.crops.length} parts from {set.pages.length} page
          {set.pages.length === 1 ? "" : "s"}, {linked} linked to code · {ago(set.capturedAt)}
          <span className="ak-muted"> · Ctrl-click a part to inspect it</span>
        </span>
      ) : t.listening ? (
        <span>
          <b>{t.label}</b>
          {where} is running at {t.url}. Capture it to see the real buttons and fields here.
        </span>
      ) : (
        <span>
          <b>{t.label}</b>
          {where} is not running. Start it to see the real buttons and fields here.
        </span>
      )}
      <span className="ak-livebar-actions">
        {!busy && t.listening && (
          <button type="button" className="ak-btn-primary" onClick={() => liveCapture(t)}>
            {set ? "Capture again" : "Capture"}
          </button>
        )}
        {!busy && t.listening && (
          <button type="button" className="ak-btn" onClick={() => inspectPage("/")}>
            Inspect page
          </button>
        )}
        {!busy && !t.listening && t.command && !confirm && !waiting && (
          <button type="button" className="ak-btn-primary" onClick={() => setConfirm(t)}>
            Start {t.label}
          </button>
        )}
        {waiting && <span className="ak-muted">Waiting for port {t.port}…</span>}
        {!busy && set && (
          <button type="button" className="ak-link-btn" onClick={() => liveClear()}>
            show sketches
          </button>
        )}
      </span>
      {confirm && (
        <div className="ak-livebar-row">
          <span>
            Run <code className="ak-mono">{confirm.command}</code> in{" "}
            <code className="ak-mono">{confirm.dir || "the project folder"}</code>?
          </span>
          <button
            type="button"
            className="ak-btn-primary"
            onClick={() => {
              const c = confirm;
              setConfirm(null);
              if (!c.command) return;
              runStart(c.command, c.cwd)
                .then(() => setWaiting(true))
                .catch((e) => useLive.setState({ error: String(e) }));
            }}
          >
            Yes, run it
          </button>
          <button type="button" className="ak-btn" onClick={() => setConfirm(null)}>
            Cancel
          </button>
        </div>
      )}
      {!t.listening && !busy && (
        <form
          className="ak-livebar-row"
          onSubmit={(e) => {
            e.preventDefault();
            if (url.trim()) liveCapture(t, url.trim());
          }}
        >
          <span className="ak-muted">Already running elsewhere?</span>
          <input
            className="ak-input"
            placeholder={`http://localhost:${t.port}`}
            value={url}
            onChange={(e) => setUrl(e.target.value)}
          />
          <button type="submit" className="ak-btn">
            Capture
          </button>
        </form>
      )}
      {!browser && (
        <div className="ak-livebar-row ak-livebar-warn">
          Capturing needs Chrome, Edge, Chromium or Brave on this computer.
        </div>
      )}
      {error && <div className="ak-livebar-row ak-livebar-warn">{error}</div>}
    </div>
  );
}
