import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import {
  aiDecide,
  aiStartNarrator,
  type CheckedSentence,
  type Explanation,
  slmChoose,
  slmExplain,
} from "../lib/backend";
import { moves, run as runMove, selection, start } from "../lib/explore";
import type { Indexed } from "../lib/graph";
import { type Ledger, readLedger, recordAnswer } from "../lib/xai";
import { useStore } from "../store";

const defaultQuestion = (name: string) =>
  `Explain what ${name} does and why it matters in this part of the codebase.`;
const MAX_LOOKS = 3;
const ENOUGH = "enough, explain now";

/** One line of "how this answer was made". */
interface Step {
  what: string;
  /** Who chose this step: the app, the decision model or the narrator. */
  by: "app" | "Laya" | "narrator";
  /** How sure the chooser was, 0..1. */
  p?: number | null;
  added: string[];
  target?: string;
}

const pct = (p: number) => `${Math.round(p * 100)}%`;

function sureness(p: number | null): { word: string; tone: string } {
  if (p == null) return { word: "certainty not reported", tone: "var(--ink-3)" };
  if (p >= 0.8) return { word: `sure · ${pct(p)}`, tone: "oklch(62% 0.15 150)" };
  if (p >= 0.5) return { word: `fairly sure · ${pct(p)}`, tone: "oklch(70% 0.15 80)" };
  return { word: `guessing · ${pct(p)}`, tone: "var(--danger)" };
}

function Meter({ p }: { p: number | null }) {
  const s = sureness(p);
  return (
    <span className="ak-xai-meter" title="Average probability of the words the model chose">
      <span className="ak-xai-bar">
        <span style={{ width: p == null ? 0 : pct(p), background: s.tone }} />
      </span>
      <span style={{ color: s.tone }}>{s.word}</span>
    </span>
  );
}

function SentenceRow({
  s,
  i,
  ix,
  reveal,
}: {
  s: CheckedSentence;
  i: number;
  ix: Indexed;
  reveal: (id: string) => void;
}) {
  const ok = s.check.status === "verified";
  return (
    <motion.div
      initial={{ opacity: 0, y: 6 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ delay: i * 0.12 }}
      className={`ak-xai-sentence ${ok ? "ok" : "warn"}`}
    >
      <p className="text-[13px] leading-relaxed">
        {s.text}{" "}
        {s.cites.map((c) => (
          <button key={c} type="button" className="ak-cite" onClick={() => reveal(c)}>
            {ix.label(c)}
          </button>
        ))}
      </p>
      <div className="ak-xai-sub">
        <Meter p={s.confidence} />
        <span>
          {ok
            ? s.check.checked
              ? `✓ ${s.check.checked} code name${s.check.checked > 1 ? "s" : ""} found in the graph`
              : "✓ cites real parts, names no code"
            : [
                s.check.unknown.length
                  ? `Not in the facts: ${s.check.unknown.map((u) => `\`${u}\``).join(", ")}`
                  : "",
                s.check.unprovenCall ? "says a call happens that no edge shows" : "",
              ]
                .filter(Boolean)
                .join(" · ")}
        </span>
      </div>
    </motion.div>
  );
}

function Scorecard({ out, ledger }: { out: Explanation; ledger: Ledger }) {
  const kept = out.sentences.length;
  const rate = ledger.kept ? ledger.verified / ledger.kept : null;
  const tokS =
    out.completionTokens && out.ms ? Math.round((out.completionTokens * 1000) / out.ms) : null;
  return (
    <div className="ak-xai-score">
      <div className="ak-xai-big">
        <b>
          {out.verified}/{kept}
        </b>
        <span>sentences checked against the graph</span>
      </div>
      <ul className="ak-muted text-[11.5px] leading-relaxed">
        <li>
          The model wrote {out.generated} sentence{out.generated === 1 ? "" : "s"}
          {out.dropped > 0
            ? `; ${out.dropped} removed (${[
                out.removed.badCite && `${out.removed.badCite} cited something it was not shown`,
                out.removed.duplicate && `${out.removed.duplicate} repeated`,
                out.removed.empty && `${out.removed.empty} empty`,
              ]
                .filter(Boolean)
                .join(", ")})`
            : ", none removed"}
          .
        </li>
        <li>
          Average certainty:{" "}
          {out.confidence == null ? "not reported by this server" : pct(out.confidence)}.
        </li>
        <li>
          Read {out.facts} facts · {(out.ms / 1000).toFixed(1)} s
          {out.promptTokens ? ` · ${out.promptTokens} tokens in` : ""}
          {out.completionTokens ? `, ${out.completionTokens} out` : ""}
          {tokS ? ` · ${tokS} tokens/s` : ""}
        </li>
        {rate != null && ledger.answers > 1 && (
          <li>
            Over your last {ledger.answers} answers, {pct(rate)} of kept sentences checked out and{" "}
            {ledger.generated ? pct(1 - ledger.kept / ledger.generated) : "0%"} were removed.
          </li>
        )}
      </ul>
    </div>
  );
}

export function Explain({ id, ix }: { id: string; ix: Indexed }) {
  const slm = useStore((s) => s.slm);
  const ai = useStore((s) => s.ai);
  const model = useStore((s) => s.model);
  const reveal = useStore((s) => s.reveal);
  const name = selection(ix, id)?.label ?? "this";
  // What the reader typed; until then the question follows the selection.
  const [typed, setQ] = useState<string | null>(null);
  const q = typed ?? defaultQuestion(name);
  const [look, setLook] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [steps, setSteps] = useState<Step[]>([]);
  const [out, setOut] = useState<Explanation | null>(null);
  const [ledger, setLedger] = useState<Ledger>(readLedger);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    setOut(null);
    setErr(null);
    setSteps([]);
    setQ(null);
  }, [id]);
  const sel = selection(ix, id);

  const about = sel ? (
    <div className="ak-explain-about">
      <span className="ak-muted">Explaining the selected {sel.kind}</span>
      <b className="ak-mono break-all">{sel.label}</b>
      <span className="ak-muted ak-mono break-all text-[11px]">{sel.where}</span>
    </div>
  ) : (
    <div className="ak-callout">Select a function, file, route or table to explain it.</div>
  );
  if (!sel) return about;

  if (!slm?.available || !slm.baseUrl || !model) {
    return (
      <div>
        {about}
        <div className="ak-callout">
          <div className="font-semibold">Local model (optional)</div>
          <p className="ak-muted mt-1 text-[12.5px] leading-relaxed">
            {slm?.hint ?? "Checking for a local model…"}
          </p>
          <p className="ak-muted mt-2 text-[12.5px] leading-relaxed">
            Everything you see is computed statically. A small local model only narrates the
            selected subgraph, must cite node ids for every sentence, and nothing is sent off this
            machine. Each answer shows how sure the model was and which claims the graph backs.
          </p>
          <div className="mt-3 flex flex-wrap gap-2">
            <button
              type="button"
              className="ak-btn"
              onClick={() => useStore.setState({ setupOpen: true })}
            >
              Local AI settings
            </button>
            <button
              type="button"
              className="ak-btn ghost"
              onClick={() => void useStore.getState().refreshSlm()}
            >
              Check again
            </button>
          </div>
        </div>
      </div>
    );
  }

  /** The decision model when installed (calibrated odds), else the narrator itself. */
  const choose = async (
    base: string,
    question: string,
    seen: string[],
    keys: string[],
  ): Promise<{ pick: string | null; p: number | null; by: Step["by"] }> => {
    if (ai?.deciderReady) {
      const criteria = Object.fromEntries([
        ...keys.map((k) => [k, `Look: ${k.replace(/ \[\d+\]$/, "")}`]),
        [ENOUGH, "The facts already seen are enough to answer."],
      ]);
      const d = await aiDecide(
        `${question}\nAlready seen: ${seen.join(", ")}`,
        "Which look teaches the most about what the selected part does and why it matters?",
        criteria,
      );
      return {
        pick: d.choice === ENOUGH ? null : d.choice,
        p: d.probabilities[d.choice] ?? null,
        by: "Laya",
      };
    }
    const c = await slmChoose({ baseUrl: base, model, question, seen, moves: keys });
    return { pick: c.pick, p: c.confidence, by: "narrator" };
  };

  const run = async () => {
    setErr(null);
    setOut(null);
    setSteps([]);
    const log = (s: Step) => setSteps((t) => [...t, s]);
    try {
      setBusy("Starting the local model…");
      const base = slm.baseUrl === "builtin" ? await aiStartNarrator() : (slm.baseUrl as string);
      const ctx = start(ix, id);
      log({
        what: `Collected the ${sel.kind} and its direct neighbours from the graph`,
        by: "app",
        added: [...ctx.nodes.keys()],
      });
      // The selected code itself is always read: it is what the question is about.
      const own = moves(ix, ctx).find((m) => m.tool === "source" && m.id === id);
      if (own)
        log({
          what: `Read the code of ${sel.label}`,
          by: "app",
          added: await runMove(ix, ctx, own),
          target: id,
        });
      for (let i = 0; look && i < MAX_LOOKS; i++) {
        const open = moves(ix, ctx, q);
        if (!open.length) break;
        setBusy(`Looking around (${i + 1}/${MAX_LOOKS})…`);
        const picked = await choose(
          base,
          `${q}\nSelected: ${sel.kind} ${sel.label} in ${sel.where}`,
          [...ctx.nodes.values()].map((n) => `${n.kind} ${n.label}`),
          open.map((m) => m.key),
          // A model that cannot answer in the asked shape just explains what it has.
        ).catch(() => null);
        const move = open.find((m) => m.key === picked?.pick);
        if (!move) {
          if (picked)
            log({ what: "Decided it had seen enough", by: picked.by, p: picked.p, added: [] });
          break;
        }
        const added = await runMove(ix, ctx, move);
        log({
          what: move.key.replace(/ \[\d+\]$/, ""),
          by: picked?.by ?? "narrator",
          p: picked?.p,
          added,
          target: move.tool === "search" ? undefined : move.id,
        });
      }
      setBusy("Thinking locally…");
      const r = await slmExplain({
        baseUrl: base,
        model,
        question: q,
        nodes: [...ctx.nodes.values()],
        edges: ctx.edges,
      });
      setOut(r);
      setLedger(recordAnswer(r));
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div>
      {about}
      <div className="ak-muted mb-2 text-[11.5px]">
        {slm.server} · <span className="ak-mono">{model}</span>
        {ai?.deciderReady ? " · looks chosen by Laya" : ""}
      </div>
      <textarea className="ak-input h-20 w-full" value={q} onChange={(e) => setQ(e.target.value)} />
      <label className="mt-2 flex items-center gap-2 text-[12px]">
        <input type="checkbox" checked={look} onChange={(e) => setLook(e.target.checked)} />
        Let the model look around first (up to {MAX_LOOKS} steps, slower)
      </label>
      <button
        type="button"
        className="ak-btn-primary mt-2 w-full"
        disabled={!!busy}
        onClick={() => void run()}
      >
        {busy ?? "Explain with citations"}
      </button>
      {err && <div className="mt-2 text-[12px] text-rose-400">{err}</div>}
      <AnimatePresence>
        {out && (
          <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} className="mt-3 space-y-2">
            <Scorecard out={out} ledger={ledger} />
            {out.sentences.map((s, i) => (
              <SentenceRow key={s.text} s={s} i={i} ix={ix} reveal={reveal} />
            ))}
          </motion.div>
        )}
      </AnimatePresence>
      {steps.length > 0 && (
        <details className="ak-xai-trace" open={!out}>
          <summary>How this answer was made · {steps.length} steps</summary>
          <ol>
            {steps.map((s, i) => (
              <li key={i}>
                <span className="ak-xai-by">{s.by}</span>
                {s.target ? (
                  <button
                    type="button"
                    className="underline"
                    onClick={() => reveal(s.target as string)}
                  >
                    {s.what}
                  </button>
                ) : (
                  <span>{s.what}</span>
                )}
                {s.p != null && <span className="ak-muted"> · {pct(s.p)} sure</span>}
                <span className="ak-muted">
                  {" "}
                  ·{" "}
                  {s.added.length
                    ? `+${s.added.length} fact${s.added.length > 1 ? "s" : ""}`
                    : "nothing new"}
                </span>
              </li>
            ))}
            {out && (
              <li>
                <span className="ak-xai-by">narrator</span>
                Wrote {out.generated} sentences under a schema that only allows citing the{" "}
                {out.facts} facts above
              </li>
            )}
            {out && (
              <li>
                <span className="ak-xai-by">app</span>
                Checked every code name and every stated call against the static graph
              </li>
            )}
          </ol>
        </details>
      )}
    </div>
  );
}
