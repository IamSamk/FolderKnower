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
  const { root, targets, browser, set, busy, busySince, error } = useLive();
  const [details, setDetails] = useState(false);
  const [, tick] = useState(0);
  useEffect(() => {
    if (!busy) return;
    const i = setInterval(() => tick((n) => n + 1), 1000);
    return () => clearInterval(i);
  }, [busy]);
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
        <span>
          {busy}
          {busySince ? ` · ${Math.round((Date.now() - busySince) / 1000)} s` : ""}
        </span>
      ) : set ? (
        <span>
          <b>Live</b> · {set.crops.length} parts from {set.pages.length} page
          {set.pages.length === 1 ? "" : "s"}, {linked} linked to code · {ago(set.capturedAt)}
          <span className="ak-muted"> · Ctrl-click a part to inspect it</span>
          <button type="button" className="ak-link-btn" onClick={() => setDetails((d) => !d)}>
            {details ? "hide details" : "details"}
          </button>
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
      {set && details && !busy && (
        <div className="ak-livebar-row ak-livebar-details">
          <div>
            Reached <code className="ak-mono">{set.url}</code>
            {set.reached ? ` (${set.reached})` : ""} with {set.browser.split(/[\\/]/).pop()}.
          </div>
          {set.pages.map((p) => (
            <div key={p.path}>
              <code className="ak-mono">{p.path}</code>
              {p.title ? ` “${p.title}”` : ""}: {p.found} parts
              {p.withSource != null ? `, ${p.withSource} with source info` : ""}
              {p.linked != null ? `, ${p.linked} linked` : ""}
              {p.error ? ` · failed: ${p.error}` : ""}
            </div>
          ))}
          {linked === 0 && (
            <div className="ak-livebar-warn">
              {set.crops.length === 0
                ? "The page rendered no buttons or fields. If it needs a sign-in or loads slowly, open it once in a browser, then capture again."
                : set.pages.every((p) => !p.withSource)
                  ? "None of the parts say which file they came from (a production build, or a framework that does not expose it), and their text matched no parsed element. Run the dev server instead of a build to link them."
                  : "Parts reported files, but none matched this project's parsed files. Check that the captured app is this project's frontend."}
            </div>
          )}
        </div>
      )}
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
