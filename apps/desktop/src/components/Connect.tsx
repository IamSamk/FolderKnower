// "Connect to your AI tool": pick Claude Desktop, Cursor, VS Code, ... and FolderKnower
// writes the MCP entry into that tool's config (other servers are kept, a .bak copy is
// made), or opens the tool's one-click install link. Nothing is written before you press
// the button, and the entry is shown first.

import { Check, Copy, ExternalLink, Plug, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { checkIsTauri } from "../lib/backend";
import {
  ago,
  type ClientSeen,
  CONNECT_TOOLS,
  type ConnectPlan,
  connectApply,
  connectOpenLink,
  connectPlan,
  connectStatus,
} from "../lib/connect";
import { useStore } from "../store";

export function Connect() {
  const open = useStore((s) => s.connectOpen);
  const root = useStore((s) => s.root);
  const [tool, setTool] = useState(CONNECT_TOOLS[0].id);
  const [global, setGlobal] = useState(false);
  const [plan, setPlan] = useState<ConnectPlan | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [seen, setSeen] = useState<ClientSeen[]>([]);
  const [tick, setTick] = useState(0);
  const desktop = checkIsTauri();
  const info = CONNECT_TOOLS.find((t) => t.id === tool) ?? CONNECT_TOOLS[0];
  const user = global && info.canGlobal;

  const close = () => useStore.setState({ connectOpen: false });
  useEffect(() => {
    if (!open) return;
    const esc = (e: KeyboardEvent) => e.key === "Escape" && close();
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
  }, [open]);

  useEffect(() => {
    setDone(null);
    setErr(null);
    setPlan(null);
    if (!open || !root || !desktop) return;
    let live = true;
    connectPlan(tool, root, user)
      .then((p) => live && setPlan(p))
      .catch((e) => live && setErr(String(e)));
    return () => {
      live = false;
    };
  }, [open, root, tool, user, desktop]);

  // Which AI tools have actually used this project's server: poll while the dialog is open.
  useEffect(() => {
    if (!open || !root || !desktop) return;
    let live = true;
    const load = () =>
      connectStatus(root)
        .then((c) => live && (setSeen(c), setTick((t) => t + 1)))
        .catch(() => {});
    void load();
    const id = setInterval(load, 3000);
    return () => {
      live = false;
      clearInterval(id);
    };
  }, [open, root, desktop]);

  const write = async () => {
    if (!root) return;
    setErr(null);
    try {
      const f = await connectApply(tool, root, user);
      setDone(f.join(", "));
    } catch (e) {
      setErr(String(e));
    }
  };
  const copy = async () => {
    if (!plan) return;
    await navigator.clipboard.writeText(plan.snippet);
    setCopied(true);
    setTimeout(() => setCopied(false), 1400);
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          className="ak-modal-wrap"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.2 }}
          onPointerDown={(e) => e.target === e.currentTarget && close()}
        >
          <motion.div
            className="ak-modal ak-connect"
            role="dialog"
            aria-modal="true"
            aria-labelledby="connect-title"
            initial={{ y: 24, opacity: 0 }}
            animate={{ y: 0, opacity: 1 }}
            exit={{ y: 16, opacity: 0 }}
            transition={{ type: "spring", stiffness: 320, damping: 30 }}
          >
            <div className="ak-modal-head">
              <h2 id="connect-title">Connect to your AI tool</h2>
              <button type="button" className="ak-iconbtn" aria-label="Close" onClick={close}>
                <X size={16} strokeWidth={2.6} />
              </button>
            </div>
            <p className="ak-muted ak-connect-lede">
              Your AI tool can then read this project's architecture, rate it, and send you changes
              to review as green and red boxes. It never edits your files.
            </p>
            <div className="ak-connect-tools" role="tablist">
              {CONNECT_TOOLS.map((t) => (
                <button
                  key={t.id}
                  type="button"
                  role="tab"
                  aria-selected={t.id === tool}
                  className={t.id === tool ? "on" : ""}
                  onClick={() => setTool(t.id)}
                >
                  <b>{t.label}</b>
                  <span className="ak-muted">{t.blurb}</span>
                </button>
              ))}
            </div>
            {desktop && <ConnectStatus label={info.label} seen={seen} tick={tick} />}
            {!desktop && (
              <p className="ak-connect-note">
                Open the desktop app, or run <code>fknow connect {tool}</code> in a terminal.
              </p>
            )}
            {info.canGlobal && desktop && (
              <label className="ak-connect-global">
                <input
                  type="checkbox"
                  checked={global}
                  onChange={(e) => setGlobal(e.target.checked)}
                />
                Set it up for every project, not just this one
              </label>
            )}
            {err && <p className="ak-connect-err">{err}</p>}
            {plan && (
              <>
                <div className="ak-connect-file">
                  {plan.file ? (
                    <>
                      <span className="ak-muted">Will write</span> <code>{plan.file}</code>
                      {plan.existing && <span className="ak-muted"> (old copy kept as .bak)</span>}
                      {plan.extra.map((x) => (
                        <div key={x.file}>
                          <span className="ak-muted">and</span> <code>{x.file}</code>
                        </div>
                      ))}
                    </>
                  ) : (
                    <span className="ak-muted">Paste this into {plan.label}'s settings</span>
                  )}
                </div>
                <pre className="ak-connect-code">{plan.snippet}</pre>
                <div className="ak-modal-foot ak-connect-foot">
                  <button type="button" className="ak-btn ghost" onClick={() => void copy()}>
                    {copied ? <Check size={14} /> : <Copy size={14} />} {copied ? "Copied" : "Copy"}
                  </button>
                  {plan.deepLink && (
                    <button
                      type="button"
                      className="ak-btn ghost"
                      onClick={() => void connectOpenLink(plan.deepLink as string)}
                    >
                      <ExternalLink size={14} /> Open in {plan.label}
                    </button>
                  )}
                  {plan.file && (
                    <button type="button" className="ak-btn-primary" onClick={() => void write()}>
                      <Plug size={14} /> {done !== null ? "Written" : `Add to ${plan.label}`}
                    </button>
                  )}
                </div>
                {done !== null && (
                  <p className="ak-connect-note">
                    <Check size={13} strokeWidth={3} /> Done. {plan.next}
                  </p>
                )}
                {done === null && <p className="ak-connect-note ak-muted">{plan.next}</p>}
              </>
            )}
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

/** "Connected: Cursor, last seen 2m ago", from the heartbeat `fknow mcp` leaves in the project. */
function ConnectStatus({ label, seen, tick }: { label: string; seen: ClientSeen[]; tick: number }) {
  void tick;
  const mine = seen.find((c) => c.label === label);
  const live = mine ? Date.now() / 1000 - mine.lastSeen < 600 : false;
  const others = seen.filter((c) => c.label !== label);
  return (
    <div className={`ak-connect-status ${live ? "on" : ""}`} aria-live="polite">
      <i aria-hidden="true" />
      <span>
        {mine ? (
          <>
            <b>{live ? "Connected" : "Seen before"}:</b> {mine.label}, last seen{" "}
            {ago(mine.lastSeen)}
          </>
        ) : (
          <>
            <b>Not connected yet.</b> {label} has not talked to FolderKnower for this project. It
            starts the server itself, so this turns green after you restart {label} and ask it
            something about the project.
          </>
        )}
        {others.length > 0 && (
          <span className="ak-muted">
            {" "}
            Also: {others.map((c) => `${c.label} (${ago(c.lastSeen)})`).join(", ")}.
          </span>
        )}
      </span>
    </div>
  );
}
