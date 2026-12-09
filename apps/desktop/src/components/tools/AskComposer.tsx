// Visual IDE mode: Ctrl+K on a Code map box asks for a change there. The request is
// saved with grounded context (the box's code, callers, callees, problems) under
// `.fknow/requests/`, where the user's own agent picks it up through `fknow mcp` and
// answers with a proposal, which then shows as boxes (green added, red removed).

import { Check, Copy, MapPin, PencilLine } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { type Spot, spotAnchor, spotWhy, WHERE, whereWouldThisGo } from "../../lib/place";
import { createRequest, type RequestOut } from "../../lib/proposals";
import { useStore } from "../../store";

export function AskComposer() {
  const askOn = useStore((s) => s.askOn);
  const setAskOn = useStore((s) => s.setAskOn);
  const refines = useStore((s) => s.askRefines);
  const ix = useStore((s) => s.ix);
  const root = useStore((s) => s.root);
  const [prompt, setPrompt] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [done, setDone] = useState<RequestOut | null>(null);
  const [copied, setCopied] = useState(false);
  const [spots, setSpots] = useState<Spot[] | null>(null);
  const reveal = useStore((s) => s.reveal);
  const prev = useRef<string | null>(null);
  const finding = askOn === WHERE;

  // A new anchor starts a fresh request, except right after "where would this go?",
  // whose words carry over to the box picked.
  useEffect(() => {
    const from = prev.current;
    prev.current = askOn;
    if (askOn === null) return;
    if (from !== WHERE) setPrompt("");
    setErr(null);
    setDone(null);
    setCopied(false);
    setSpots(null);
  }, [askOn]);

  const fn = askOn ? ix?.fns.get(askOn) : undefined;
  const file = askOn ? ix?.files.get(askOn) : undefined;
  const name = finding ? "Where would this go?" : (fn?.fn.name ?? file?.file.path ?? askOn ?? "");
  const proof = fn ? `${fn.file.path}:${fn.fn.lineRange[0]}` : (file?.file.path ?? "");
  const facts = fn
    ? [
        `${fn.fn.calledBy.length} caller${fn.fn.calledBy.length === 1 ? "" : "s"}`,
        `calls ${fn.fn.calls.length}`,
        `cyclomatic ${fn.fn.complexity.cyclomatic}`,
      ]
    : file
      ? [`${file.file.functions.length} functions`]
      : [];

  const close = () => setAskOn(null);

  const find = async () => {
    if (!ix || !prompt.trim() || busy) return;
    setBusy(true);
    setErr(null);
    try {
      setSpots(await whereWouldThisGo(ix.g, prompt));
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  const pick = (s: Spot) => {
    const id = spotAnchor(s);
    reveal(id);
    setAskOn(id);
  };

  const send = async () => {
    if (finding) return void find();
    if (!askOn || !root || !ix || !prompt.trim() || busy) return;
    setBusy(true);
    setErr(null);
    try {
      setDone(await createRequest(root, ix.g, askOn, prompt, refines?.id ?? null));
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  const copy = async () => {
    if (!done) return;
    await navigator.clipboard.writeText(done.brief);
    setCopied(true);
  };

  return (
    <AnimatePresence>
      {askOn && (
        <motion.div
          className="ak-palette-wrap"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          onClick={close}
        >
          <motion.div
            className="ak-palette ak-ask"
            role="dialog"
            aria-label={`Ask for a change on ${name}`}
            initial={{ y: -16, scale: 0.98, opacity: 0 }}
            animate={{ y: 0, scale: 1, opacity: 1 }}
            exit={{ y: -10, opacity: 0 }}
            transition={{ type: "spring", stiffness: 380, damping: 32 }}
            onClick={(e) => e.stopPropagation()}
            onKeyDown={(e) => {
              if (e.key === "Escape") close();
            }}
          >
            <div className="ak-ask-head">
              {finding ? (
                <MapPin size={15} strokeWidth={2.4} />
              ) : (
                <PencilLine size={15} strokeWidth={2.4} />
              )}
              <span className="ak-mono">{name}</span>
              <span className="ak-muted truncate text-[11px]">{proof}</span>
            </div>
            {refines && (
              <div className="ak-ask-refine">
                Refining <b>{refines.title}</b>. The answer replaces it.
              </div>
            )}
            <div className="ak-ask-facts">
              {facts.map((f) => (
                <span key={f} className="ak-ask-fact">
                  {f}
                </span>
              ))}
            </div>
            {done ? (
              <div className="ak-ask-done">
                <p>
                  Saved. Ask your agent to answer it: it reads the request with{" "}
                  <code>list_requests</code> in <code>fknow mcp</code>, and the change comes back
                  here as boxes to accept or reject.
                </p>
                <div className="ak-ask-row">
                  <button type="button" className="ak-btn" onClick={copy}>
                    {copied ? (
                      <Check size={14} strokeWidth={2.4} />
                    ) : (
                      <Copy size={14} strokeWidth={2.4} />
                    )}
                    {copied ? "Copied" : "Copy brief for any AI"}
                  </button>
                  <button type="button" className="ak-btn ghost" onClick={close}>
                    Done
                  </button>
                </div>
              </div>
            ) : (
              <>
                <textarea
                  // biome-ignore lint/a11y/noAutofocus: opened by Ctrl+K to type into
                  autoFocus
                  className="ak-palette-input ak-ask-input"
                  rows={3}
                  placeholder={
                    finding
                      ? "Describe the feature, e.g. rate limit failed logins. I'll point at where it fits."
                      : refines
                        ? "What should be different? e.g. keep the old name, also cover the error path"
                        : "What should change here? e.g. add rate limiting, split this up, handle the empty case"
                  }
                  value={prompt}
                  onChange={(e) => setPrompt(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && !e.shiftKey) {
                      e.preventDefault();
                      void send();
                    }
                  }}
                />
                <div className="ak-ask-row">
                  {err && <span className="ak-ask-err">{err}</span>}
                  <span className="ak-muted ml-auto text-[11px]">
                    Enter to send · Shift+Enter new line · Esc close
                  </span>
                  <button
                    type="button"
                    className="ak-btn"
                    disabled={!prompt.trim() || busy}
                    onClick={() => void send()}
                  >
                    {busy ? (finding ? "Looking…" : "Saving…") : finding ? "Find" : "Ask"}
                  </button>
                </div>
                {finding && spots && (
                  <div className="ak-where">
                    {spots.length === 0 && (
                      <p className="ak-muted text-[12px]">
                        No file shares those words. Try the names you would use in code.
                      </p>
                    )}
                    {spots.map((s, i) => (
                      <button
                        key={s.file}
                        type="button"
                        className={`ak-where-spot ${i === 0 ? "best" : ""}`}
                        onClick={() => pick(s)}
                      >
                        <span className="ak-mono">{s.path}</span>
                        <span className="ak-muted text-[11px]">{spotWhy(s)}</span>
                      </button>
                    ))}
                  </div>
                )}
              </>
            )}
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
