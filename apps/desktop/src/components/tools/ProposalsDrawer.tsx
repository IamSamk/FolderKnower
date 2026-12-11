// Proposals inbox: changes an AI agent sent through `fknow mcp`. Each shows the boxes it
// adds (green), removes (red) and changes (amber), the callers it may break and the
// score change. Accept writes the files; reject deletes the proposal. Nothing is written
// before you press Accept.

import { Check, Copy, Eye, GitPullRequestArrow, PencilLine, RefreshCw, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useState } from "react";
import { useAgentSync } from "../../lib/agentSync";
import { lineDiff } from "../../lib/lineDiff";
import {
  acceptProposal,
  canPropose,
  closeRequest,
  listProposals,
  listRequests,
  type Proposal,
  type RequestOut,
  refineAnchor,
  rejectProposal,
} from "../../lib/proposals";
import { useStore } from "../../store";
import { PlansSection, usePlans } from "./PlansSection";

const SIGN = { added: "+", removed: "-", changed: "~" } as const;

function Card({ p, onDone }: { p: Proposal; onDone: (msg: string) => void }) {
  const root = useStore((s) => s.root);
  const reveal = useStore((s) => s.reveal);
  const preview = useStore((s) => s.previewProposal);
  const setPreview = useStore((s) => s.setPreviewProposal);
  const ix = useStore((s) => s.ix);
  const setAskOn = useStore((s) => s.setAskOn);
  const toggle = useStore((s) => s.toggleProposals);
  const anchor = ix ? refineAnchor(p, (id) => ix.fns.has(id) || ix.files.has(id)) : null;
  const refine = () => {
    if (!anchor) return;
    toggle();
    reveal(anchor);
    setAskOn(anchor, { id: p.id, title: p.title });
  };
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [codeOf, setCodeOf] = useState<string | null>(null);
  const delta = p.integrityAfter - p.integrityBefore;
  const opened = p.functions.find((f) => f.id === codeOf);
  const showing = preview?.id === p.id;
  const act = async (accept: boolean) => {
    if (!root) return;
    setBusy(true);
    setErr(null);
    try {
      if (accept) {
        const files = await acceptProposal(root, p.id);
        onDone(
          `Wrote ${files.length} file${files.length === 1 ? "" : "s"}. Reading the folder again.`,
        );
        if (showing) setPreview(null);
        void useStore.getState().start(root);
        return;
      } else {
        await rejectProposal(root, p.id);
        onDone("Proposal deleted.");
      }
      if (showing) setPreview(null);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className={`ak-tool-card ak-proposal ${showing ? "on" : ""}`}>
      <div className="flex items-center gap-1.5">
        <b>{p.title}</b>
        <span
          className={`ak-chip ml-auto ${delta < 0 ? "ak-delta-down" : delta > 0 ? "ak-delta-up" : ""}`}
          title="Integrity before and after"
        >
          {p.gradeBefore} {p.integrityBefore} → {p.gradeAfter} {p.integrityAfter}
        </span>
      </div>
      {p.intent && <p className="ak-muted">{p.intent}</p>}
      <div className="ak-prop-fns">
        {p.functions.map((f) => (
          <button
            key={f.id}
            type="button"
            className={`ak-prop-fn ${f.status} ${codeOf === f.id ? "open" : ""}`}
            onClick={() => {
              setCodeOf((c) => (c === f.id ? null : f.id));
              // A new function is not in the map yet: open its file with the proposal shown.
              setPreview(p);
              if (f.status !== "added") return reveal(f.id);
              const fileId = `file:${f.proof.replace(/:\d+$/, "")}`;
              reveal(fileId);
              useStore.setState((s) =>
                s.stack.at(-1)?.level === "cluster"
                  ? { stack: [...s.stack, { level: "file", fileId }] }
                  : {},
              );
            }}
            title={`${f.proof}${f.signatureChanged ? " (parameters changed)" : ""}`}
          >
            {SIGN[f.status]} {f.name}
            {f.cyclomaticBefore !== undefined &&
              f.cyclomaticAfter !== undefined &&
              f.cyclomaticBefore !== f.cyclomaticAfter && (
                <span className="ak-muted">
                  {" "}
                  cx {f.cyclomaticBefore}→{f.cyclomaticAfter}
                </span>
              )}
          </button>
        ))}
      </div>
      {opened && (opened.codeBefore || opened.codeAfter) && (
        <pre className="ak-prop-code" title={`${opened.name} before and after`}>
          {lineDiff(opened.codeBefore ?? "", opened.codeAfter ?? "").map((l, i) => (
            <div key={i} className={l.t === "+" ? "add" : l.t === "-" ? "del" : ""}>
              {l.t} {l.s}
            </div>
          ))}
        </pre>
      )}
      <div className="ak-muted mt-1 text-[11.5px]">
        {p.files.map((f) => `${f.path} (+${f.linesAdded} -${f.linesRemoved})`).join(", ")}
      </div>
      {p.files.some((f) => f.syntaxErrors?.length) && (
        <p className="ak-prop-warn">
          Does not parse: {p.files.flatMap((f) => f.syntaxErrors ?? []).join("; ")}
        </p>
      )}
      {(p.expectations ?? []).length > 0 && (
        <div className="mt-1">
          <div className="text-[12px] font-bold">Expectations</div>
          {(p.expectations ?? []).map((e) => (
            <div key={e.text} className="ak-tool-row ak-expect-row" title={e.reason}>
              <span className={`ak-expect-dot ${e.after ? "pass" : "fail"}`} />
              <span>
                {e.text}
                {e.before !== e.after && (
                  <span className={`ak-chip ml-2 ${e.after ? "ak-delta-up" : "ak-delta-down"}`}>
                    {e.after ? "now holds" : "breaks"}
                  </span>
                )}
              </span>
            </div>
          ))}
        </div>
      )}
      {p.atRisk.length > 0 && (
        <div className="mt-1">
          <div className="text-[12px] font-bold">
            May break {p.atRisk.length} caller{p.atRisk.length === 1 ? "" : "s"}
          </div>
          {p.atRisk.map((a) => (
            <button
              key={`${a.caller}>${a.callee}`}
              type="button"
              className="ak-tool-row"
              onClick={() => reveal(a.caller)}
            >
              <span className="ak-mono">{a.caller.replace(/^fn:/, "")}</span>
              <span className="ak-muted">{a.reason}</span>
            </button>
          ))}
        </div>
      )}
      {err && <p className="ak-prop-warn">{err}</p>}
      <div className="mt-2 flex gap-2">
        <button type="button" className="ak-btn" disabled={busy} onClick={() => void act(true)}>
          <Check size={14} /> Accept
        </button>
        <button
          type="button"
          className="ak-btn ghost"
          disabled={busy}
          onClick={() => void act(false)}
        >
          <X size={14} /> Reject
        </button>
        <button
          type="button"
          className="ak-btn ghost"
          disabled={busy || !anchor}
          title="Ask your agent to change this proposal; its answer replaces it"
          onClick={refine}
        >
          <PencilLine size={14} /> Refine
        </button>
        <button
          type="button"
          className={`ak-iconbtn ml-auto ${showing ? "on" : ""}`}
          aria-pressed={showing}
          title="Mark the changed boxes on the Code map"
          onClick={() => setPreview(showing ? null : p)}
        >
          <Eye size={15} />
        </button>
      </div>
    </div>
  );
}

/** Proposals in the open folder, re-read when the drawer opens or the window regains focus. */
/** One open change request: the ask, waiting for an agent to answer it. */
function Waiting({ r, onDone }: { r: RequestOut; onDone: () => void }) {
  const root = useStore((s) => s.root);
  const reveal = useStore((s) => s.reveal);
  const toggle = useStore((s) => s.toggleProposals);
  const [copied, setCopied] = useState(false);
  return (
    <div className="ak-tool-card ak-waiting">
      <button
        type="button"
        className="ak-prop-anchor"
        onClick={() => {
          toggle();
          reveal(r.request.anchor);
        }}
      >
        <span className="ak-mono">{r.request.context.name}</span>
        <span className="ak-muted text-[11px]">{r.request.context.proof}</span>
      </button>
      <p>{r.request.prompt}</p>
      <div className="flex items-center gap-2">
        <span className="ak-muted text-[11px]">
          {r.request.refines
            ? `Refines "${r.request.refines.title}" · waiting for your agent`
            : "Waiting for your agent"}
        </span>
        <button
          type="button"
          className="ak-iconbtn ml-auto"
          aria-label="Copy brief"
          title="Copy the brief for any AI"
          onClick={() => navigator.clipboard.writeText(r.brief).then(() => setCopied(true), onDone)}
        >
          {copied ? <Check size={14} /> : <Copy size={14} />}
        </button>
        <button
          type="button"
          className="ak-iconbtn"
          aria-label="Cancel request"
          title="Cancel this request"
          onClick={() => root && closeRequest(root, r.request.id).finally(onDone)}
        >
          <X size={14} />
        </button>
      </div>
    </div>
  );
}

export function useRequests() {
  const root = useStore((s) => s.root);
  const askOn = useStore((s) => s.askOn);
  const [list, setList] = useState<RequestOut[]>([]);
  const refresh = useCallback(() => {
    listRequests(root).then(setList, () => setList([]));
  }, [root]);
  useEffect(() => {
    refresh();
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [refresh, askOn]);
  return { list, refresh };
}

export function useProposals() {
  const root = useStore((s) => s.root);
  const [list, setList] = useState<Proposal[]>([]);
  const refresh = useCallback(() => {
    listProposals(root).then(setList, () => setList([]));
  }, [root]);
  useEffect(() => {
    refresh();
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [refresh]);
  return { list, refresh };
}

export function ProposalsDrawer() {
  const open = useStore((s) => s.proposalsOpen);
  const toggle = useStore((s) => s.toggleProposals);
  const root = useStore((s) => s.root);
  const { list, refresh } = useProposals();
  const { list: asks, refresh: refreshAsks } = useRequests();
  const { list: plans, refresh: refreshPlans } = usePlans();
  // Everything that listens for the window's focus re-reads when the agent saves something.
  useAgentSync(() => window.dispatchEvent(new Event("focus")));
  const [note, setNote] = useState<string | null>(null);
  useEffect(() => {
    if (open) {
      refresh();
      refreshAsks();
      refreshPlans();
    }
  }, [open, refresh, refreshAsks, refreshPlans]);
  return (
    <AnimatePresence>
      {open && (
        <motion.aside
          className="ak-tools"
          initial={{ opacity: 0, x: 40 }}
          animate={{ opacity: 1, x: 0 }}
          exit={{ opacity: 0, x: 40 }}
          transition={{ type: "spring", stiffness: 360, damping: 34 }}
        >
          <div className="ak-tools-top">
            <GitPullRequestArrow size={18} />
            <div>
              <div className="text-[15px] font-bold">Plans and proposals</div>
              <div className="ak-muted text-[12px]">
                Changes your AI agent proposed through <code className="ak-tick">fknow mcp</code>.
                Nothing is written until you accept.
              </div>
            </div>
            <button
              type="button"
              className="ak-iconbtn ml-auto"
              onClick={() => {
                refresh();
                refreshAsks();
              }}
              aria-label="Refresh"
            >
              <RefreshCw size={15} />
            </button>
            <button type="button" className="ak-iconbtn" onClick={toggle} aria-label="Close">
              <X size={15} />
            </button>
          </div>
          <div className="ak-tools-body">
            {note && <div className="ak-tool-card">{note}</div>}
            {!canPropose(root) && (
              <div className="ak-tool-card">
                <b>Open your own folder in the desktop app</b>
                <p className="ak-muted">Examples cannot receive proposals.</p>
              </div>
            )}
            <PlansSection list={plans} refresh={refreshPlans} />
            {asks.map((r) => (
              <Waiting key={r.request.id} r={r} onDone={refreshAsks} />
            ))}
            {canPropose(root) && list.length === 0 && asks.length === 0 && plans.length === 0 && (
              <div className="ak-tool-card">
                <b>No proposals yet</b>
                <p className="ak-muted">
                  Connect your editor's agent: run <code className="ak-tick">fknow mcp {root}</code>{" "}
                  as an MCP server, then ask it to propose a change instead of editing files. Or
                  turn on Edit, select a box and press Ctrl K.
                </p>
              </div>
            )}
            {list.map((p) => (
              <Card
                key={p.id}
                p={p}
                onDone={(msg) => {
                  setNote(msg);
                  refresh();
                }}
              />
            ))}
          </div>
        </motion.aside>
      )}
    </AnimatePresence>
  );
}
