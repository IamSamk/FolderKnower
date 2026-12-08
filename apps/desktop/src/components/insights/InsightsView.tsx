// Concepts view (was "How it works"): the recognized AI system, the data structures used
// (in the code and hidden inside its tools), the memory tricks configured, and the named
// libraries. Everything shown comes from the static analysis; each card opens the function
// that proved it in Code map.

import { ArrowRight, Brain, ChevronDown, Cpu, ExternalLink, Library, Network } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useMemo, useState } from "react";
import type { AiArchitecture, DsaFinding, Insights } from "../../gen";
import { openExternal } from "../../lib/backend";
import { DSA_EXPLAIN, DSA_LABEL } from "../../lib/insights";
import { libLinks } from "../../lib/libDocs";
import { appProfile } from "../../lib/profile";
import { useStore } from "../../store";
import { AiPipeline } from "./AiPipeline";
import { DsaAnim } from "./DsaAnim";
import { HiddenStructures, RealLifeProblems, SlowSpots } from "./DsaTools";
import { FootprintView } from "./Footprint";

type Tab = "ai" | "dsa" | "memory" | "libs";

function GoCode({ id, line }: { id: string; line?: number }) {
  const reveal = useStore((s) => s.reveal);
  return (
    <button
      type="button"
      className="ak-link-btn"
      onClick={() => reveal(id)}
      title="Open in Code map"
    >
      {line ? `line ${line}` : "open"} <ArrowRight size={12} />
    </button>
  );
}

function DsaCard({ f }: { f: DsaFinding }) {
  const ix = useStore((s) => s.ix);
  const reveal = useStore((s) => s.reveal);
  return (
    <motion.div layout className="ak-card ak-dsa-card">
      <div className="flex items-baseline gap-2">
        <div className="text-[15px] font-bold">{DSA_LABEL[f.kind]}</div>
        {f.subject && <span className="ak-chip ak-mono">{f.subject}</span>}
        <span className="ak-muted ml-auto text-[11px]">{Math.round(f.confidence * 100)}% sure</span>
      </div>
      <div className="ak-muted ak-mono mt-0.5 truncate text-[11.5px]">
        {ix?.label(f.functionId)}() in {ix?.label(f.fileId)}{" "}
        <GoCode id={f.functionId} line={f.line} />
      </div>
      <DsaAnim finding={f} />
      <p className="mt-2 text-[13px] leading-relaxed">{DSA_EXPLAIN[f.kind]}</p>
      <div className="mt-1.5 flex flex-wrap gap-1">
        {f.evidence.slice(0, 4).map((e) => (
          <span key={e} className="ak-ev ak-mono">
            {e}
          </span>
        ))}
      </div>
      <button type="button" className="ak-btn ak-dsa-open" onClick={() => reveal(f.functionId)}>
        Open {ix?.label(f.functionId)}() in Code map <ArrowRight size={13} />
      </button>
    </motion.div>
  );
}

function DsaGallery({ items }: { items: DsaFinding[] }) {
  const kinds = useMemo(() => [...new Set(items.map((f) => f.kind))], [items]);
  const [kind, setKind] = useState<string>("all");
  const shown = kind === "all" ? items : items.filter((f) => f.kind === kind);
  return (
    <div>
      <div className="mb-3 flex flex-wrap gap-1.5">
        {["all", ...kinds].map((k) => (
          <button
            key={k}
            type="button"
            className={`ak-filter ${kind === k ? "on" : ""}`}
            onClick={() => setKind(k)}
          >
            {k === "all" ? `All (${items.length})` : DSA_LABEL[k as DsaFinding["kind"]]}
          </button>
        ))}
      </div>
      <div className="ak-grid">
        <AnimatePresence>
          {shown.slice(0, 60).map((f) => (
            <DsaCard key={f.id} f={f} />
          ))}
        </AnimatePresence>
      </div>
    </div>
  );
}

const DSA_SECTIONS = [
  { k: "code", label: "In your code" },
  { k: "hidden", label: "Hidden inside tools" },
  { k: "life", label: "Real-life problems" },
  { k: "slow", label: "Slow spots" },
] as const;

/** Data structures: written in the code, hidden in the tools, real-life problems, slow spots. */
function DsaSections({ items }: { items: DsaFinding[] }) {
  const [sec, setSec] = useState<(typeof DSA_SECTIONS)[number]["k"]>("code");
  return (
    <div className="space-y-3">
      <div className="ak-seg" role="radiogroup" aria-label="Data structures">
        {DSA_SECTIONS.map((d) => (
          <button
            key={d.k}
            type="button"
            role="radio"
            aria-checked={sec === d.k}
            className={sec === d.k ? "on" : ""}
            onClick={() => setSec(d.k)}
          >
            {d.label}
          </button>
        ))}
      </div>
      {sec === "code" &&
        (items.length ? (
          <DsaGallery items={items} />
        ) : (
          <p className="ak-muted">
            No data structures were recognized. The scan looks for stacks, queues, heaps, hash maps
            and sets, trees, graphs, linked lists, sorting, recursion and memoization, from how
            variables are used. Plain lists and objects passed around a regular web app do not
            count, so a project that only moves records between screens and a database can honestly
            have none.
          </p>
        ))}
      {sec === "hidden" && <HiddenStructures />}
      {sec === "life" && <RealLifeProblems />}
      {sec === "slow" && <SlowSpots />}
    </div>
  );
}

const BLOCK = [
  { k: "tok", t: "Tokens", d: "Text is cut into token ids.", match: ["tokenizer", "Tokenizer"] },
  {
    k: "emb",
    t: "Embedding",
    d: "Each id becomes a vector of d_model numbers.",
    match: ["Embedding"],
  },
  {
    k: "ln1",
    t: "LayerNorm",
    d: "Rescales each vector so training stays stable.",
    match: ["LayerNorm", "RMSNorm"],
  },
  {
    k: "att",
    t: "Self-attention",
    d: "Each token makes a query Q and compares it with every earlier token's key K, then mixes their values V. K and V of past tokens are kept in the KV cache so they are not recomputed.",
    match: ["Attention", "attention"],
  },
  {
    k: "ln2",
    t: "LayerNorm",
    d: "Normalize again before the MLP.",
    match: ["LayerNorm", "RMSNorm"],
  },
  {
    k: "mlp",
    t: "MLP",
    d: "A small feed-forward network applied to each token on its own.",
    match: ["MLP", "FeedForward", "Linear"],
  },
  {
    k: "out",
    t: "Logits → next token",
    d: "A last Linear layer scores every word in the vocabulary.",
    match: ["lm_head", "Linear"],
  },
];

function TransformerBlock({ ai }: { ai?: AiArchitecture }) {
  const names = (ai?.stages ?? [])
    .filter((s) => s.role === "neuralLayer" || s.role === "tokenizer")
    .map((s) => s.name);
  const [at, setAt] = useState(0);
  useEffect(() => {
    const t = setTimeout(() => setAt((i) => (i + 1) % BLOCK.length), 1400);
    return () => clearTimeout(t);
  }, [at]);
  return (
    <div className="ak-card">
      <div className="ak-section-title">Inside a transformer, one token at a time</div>
      <div className="ak-tf">
        {BLOCK.map((b, i) => {
          const found = names.some((n) => b.match.some((m) => n.includes(m)));
          return (
            <div key={b.k} className="flex items-stretch gap-2">
              <motion.div
                className={`ak-tf-box ${i === at ? "on" : ""} ${found ? "found" : ""} ${b.k === "ln1" ? "first" : ""}`}
                animate={{ scale: i === at ? 1.03 : 1 }}
              >
                <b>{b.t}</b>
                {(b.k === "att" || b.k === "mlp") && (
                  <span className="ak-muted text-[11px]"> (its input is added back: residual)</span>
                )}
                {found && <span className="ak-chip ml-2">in this code</span>}
                {i === at && <div className="ak-muted mt-0.5 text-[12px]">{b.d}</div>}
              </motion.div>
            </div>
          );
        })}
        <div className="ak-muted mt-1 text-[11.5px]">
          The LayerNorm → attention → LayerNorm → MLP part repeats once per layer (12 in GPT-2
          small, 36 in Qwen3-4B).
        </div>
      </div>
    </div>
  );
}

function MemoryTab({ insights }: { insights: Insights }) {
  const ix = useStore((s) => s.ix);
  const fp = useStore((s) => s.ix?.g.footprint);
  if (fp) return <FootprintView fp={fp} />;
  return (
    <div className="space-y-4">
      {insights.memoryTechniques.length > 0 ? (
        <div className="ak-grid">
          {insights.memoryTechniques.map((m) => (
            <div key={m.id} className="ak-card">
              <div className="flex items-baseline gap-2">
                <div className="text-[15px] font-bold">{m.name}</div>
                <span className="ak-chip ml-auto">{m.engine}</span>
              </div>
              <div className="ak-mono mt-1 text-[12px]">
                {m.setting} <span className="ak-muted">in {ix?.label(m.fileId)}</span>{" "}
                <GoCode id={m.fileId} line={m.line} />
              </div>
              <p className="mt-2 text-[13px] leading-relaxed">{m.explain}</p>
            </div>
          ))}
        </div>
      ) : (
        <p className="ak-muted">
          Nothing about memory was found. Analyze the project again to get its footprint.
        </p>
      )}
    </div>
  );
}

function LibCard({ l }: { l: Insights["libraries"][number] }) {
  const [open, setOpen] = useState(false);
  const links = libLinks(l);
  const id = `lib-${l.name.replace(/\W+/g, "-")}`;
  return (
    <div className={`ak-lib${open ? " open" : ""}`}>
      <button
        type="button"
        className="ak-lib-head"
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setOpen(!open)}
      >
        <span className="ak-lib-name">{l.name}</span>
        <span className="ak-lib-cat">{l.category}</span>
        <ChevronDown size={16} strokeWidth={2.4} className="ak-lib-chev" />
        <span className="ak-lib-line">{l.explain}</span>
      </button>
      {open && (
        <div id={id} className="ak-lib-body">
          <div className="ak-lib-sec">What it does here</div>
          <p>{l.explain}</p>
          <div className="ak-lib-sec">Proof it is used ({l.evidence.length})</div>
          <div className="flex flex-wrap gap-1">
            {l.evidence.map((e) => (
              <span key={e} className="ak-ev ak-mono">
                {e}
              </span>
            ))}
          </div>
          {links.length > 0 && (
            <>
              <div className="ak-lib-sec">Learn more</div>
              <div className="ak-lib-links">
                {links.map((k) => (
                  <button
                    key={k.url}
                    type="button"
                    className="ak-link-btn"
                    title={k.url}
                    onClick={() => void openExternal(k.url)}
                  >
                    <ExternalLink size={12} strokeWidth={2.4} /> {k.label}
                  </button>
                ))}
              </div>
            </>
          )}
        </div>
      )}
    </div>
  );
}

function LibsTab({ insights }: { insights: Insights }) {
  const [cat, setCat] = useState<string>("all");
  const cats = useMemo(
    () =>
      [...new Set(insights.libraries.map((l) => l.category))].sort((a, b) => a.localeCompare(b)),
    [insights.libraries],
  );
  const shown = insights.libraries.filter((l) => cat === "all" || l.category === cat);
  return (
    <div className="ak-libs">
      <p className="ak-muted ak-libs-intro">
        {insights.libraries.length} libraries were found by their imports. Open one to see what it
        does, the files that prove it, and its official documentation.
      </p>
      <div className="ak-libs-filter" role="radiogroup" aria-label="Library category">
        {["all", ...cats].map((c) => (
          <button
            key={c}
            type="button"
            role="radio"
            aria-checked={cat === c}
            className={cat === c ? "on" : ""}
            onClick={() => setCat(c)}
          >
            {c}
          </button>
        ))}
      </div>
      <div className="ak-libs-grid">
        {shown.map((l) => (
          <LibCard key={l.name} l={l} />
        ))}
      </div>
    </div>
  );
}

export function InsightsView() {
  const insights = useStore((s) => s.ix?.g.insights);
  const ix = useStore((s) => s.ix);
  const profile = ix ? appProfile(ix) : undefined;
  const tabs = useMemo(() => {
    const t: { k: Tab; label: string; n?: number; icon: React.ReactNode }[] = [];
    if (!insights) return t;
    if (insights.ai) t.push({ k: "ai", label: "AI pipeline", icon: <Brain size={15} /> });
    t.push({
      k: "dsa",
      label: "Data structures",
      n: insights.dataStructures.length,
      icon: <Network size={15} />,
    });
    t.push({
      k: "memory",
      label: "Memory and storage",
      icon: <Cpu size={15} />,
    });
    t.push({
      k: "libs",
      label: "Libraries",
      n: insights.libraries.length,
      icon: <Library size={15} />,
    });
    return t;
  }, [insights]);
  const [picked, setTab] = useState<Tab>(insights?.ai ? "ai" : "dsa");
  // a tab picked for another project may not exist here
  const tab: Tab = tabs.some((t) => t.k === picked) ? picked : (tabs[0]?.k ?? "dsa");
  if (!insights)
    return (
      <div className="ak-empty">
        <h2>Nothing recognized yet</h2>
        <p>No data structures, AI pipeline or known libraries were found in this project.</p>
      </div>
    );
  return (
    <div className="ak-insights">
      {profile && (
        <div className="ak-kindbar">
          <span className="ak-chip">{profile.label}</span>
          <span className="ak-muted">
            {profile.blurb}
            {insights.ai
              ? " The AI pipeline tab only exists because an AI system was found."
              : " No AI system was found, so there is no AI pipeline tab; the tabs below cover any project."}
          </span>
        </div>
      )}
      <nav className="ak-subtabs">
        {tabs.map((t) => (
          <button
            key={t.k}
            type="button"
            className={tab === t.k ? "on" : ""}
            onClick={() => setTab(t.k)}
          >
            {tab === t.k && <motion.span layoutId="subtab" className="ak-tabpill" />}
            <span className="relative flex items-center gap-1.5">
              {t.icon}
              {t.label}
              {t.n !== undefined && <span className="ak-count">{t.n}</span>}
            </span>
          </button>
        ))}
      </nav>
      <div className="ak-insights-body">
        {tab === "ai" && insights.ai && (
          <div className="space-y-4">
            <AiPipeline ai={insights.ai} />
            {insights.ai.stages.some((x) => x.role === "llm" || x.role === "neuralLayer") && (
              <TransformerBlock ai={insights.ai} />
            )}
          </div>
        )}
        {tab === "dsa" && <DsaSections items={insights.dataStructures} />}
        {tab === "memory" && <MemoryTab insights={insights} />}
        {tab === "libs" && <LibsTab insights={insights} />}
      </div>
    </div>
  );
}
