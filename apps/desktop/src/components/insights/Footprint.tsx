// Memory footprint: how much RAM the whole project takes when it runs, process by
// process, where it gets heavy, and every place it keeps things on disk or in the
// browser. Static estimates come from the analysis (each with the reason for its range);
// in the desktop app the project's own folders are measured on this computer, and a
// project started from Live has its real memory shown next to the estimate.

import { AlertTriangle, ArrowRight, ChevronDown, Copy, Gauge, HardDrive } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useMemo, useState } from "react";
import type { FootKind, FootPart, FootProcess, Footprint, FootStore, StoreKind } from "../../gen";
import { checkIsTauri } from "../../lib/backend";
import { fmtBytes } from "../../lib/insights";
import { parseDockerBytes, runContainers, runStatus } from "../../lib/run";
import { processDetail } from "../../lib/telemetry";
import { useStore } from "../../store";

type Os = "windows" | "macos" | "linux";

const KIND: Record<FootKind, { label: string; c: string }> = {
  model: { label: "Model weights", c: "oklch(62% 0.15 285)" },
  modelWork: { label: "Model working memory", c: "oklch(74% 0.11 285)" },
  library: { label: "Libraries", c: "oklch(70% 0.13 200)" },
  runtime: { label: "Runtime", c: "oklch(72% 0.04 270)" },
  service: { label: "Service", c: "oklch(72% 0.12 150)" },
  data: { label: "Data read in", c: "oklch(76% 0.14 75)" },
  cache: { label: "Caches", c: "oklch(68% 0.16 25)" },
};

const STORE: Record<StoreKind, { label: string; blurb: string }> = {
  temp: { label: "Temp files", blurb: "Scratch files in the system temp folder." },
  appData: { label: "App data", blurb: "Kept for this user between runs." },
  cache: { label: "Caches", blurb: "Safe to delete; rebuilt when needed." },
  models: { label: "Model files", blurb: "Downloaded once, reused on every start." },
  browser: { label: "Browser storage", blurb: "Kept by the browser or web view for this app." },
  database: { label: "Databases and indexes", blurb: "Grow with the data written." },
  logs: { label: "Logs", blurb: "Every line the program logs." },
  dev: { label: "While developing", blurb: "Dependencies and build output on your disk." },
};

const LIFE: Record<string, string> = {
  request: "per request",
  session: "per session",
  process: "until restart",
  persistent: "survives restarts",
};

function thisOs(): Os {
  const p = `${navigator.platform} ${navigator.userAgent}`.toLowerCase();
  if (p.includes("win")) return "windows";
  if (p.includes("mac")) return "macos";
  return "linux";
}

const range = (lo: number, hi: number) =>
  hi <= 0 ? "size not fixed" : lo === hi ? fmtBytes(hi) : `${fmtBytes(lo)} – ${fmtBytes(hi)}`;

function pathFor(s: FootStore, os: Os): string | undefined {
  return (s.paths.find((p) => p.os === os) ?? s.paths.find((p) => p.os === "any"))?.path;
}

function Proof({ proof }: { proof: string[] }) {
  const reveal = useStore((s) => s.reveal);
  if (!proof.length) return null;
  return (
    <div className="mt-1.5 flex flex-wrap gap-1">
      {proof.slice(0, 4).map((p) => {
        const i = p.lastIndexOf(":");
        const path = i > 0 && /^\d+$/.test(p.slice(i + 1)) ? p.slice(0, i) : p;
        return (
          <button
            key={p}
            type="button"
            className="ak-ev ak-mono ak-fp-proof"
            onClick={() => reveal(`file:${path}`)}
            title="Open in the code"
          >
            {p} <ArrowRight size={10} />
          </button>
        );
      })}
    </div>
  );
}

/** The whole project as one bar: a segment per process, split by kind of memory. */
function Overview({
  fp,
  measured,
  pick,
}: {
  fp: Footprint;
  measured: Record<string, number>;
  pick: (id: string) => void;
}) {
  const total = Math.max(
    fp.processes.reduce((a, p) => a + p.high, 0),
    1,
  );
  const kinds = useMemo(() => {
    const k = new Set<FootKind>();
    for (const p of fp.processes) for (const x of p.parts) if (!x.gpu && x.high > 0) k.add(x.kind);
    return [...k];
  }, [fp]);
  return (
    <div>
      <div className="ak-fp-bar" role="img" aria-label="RAM by process">
        {fp.processes
          .filter((p) => p.high > 0)
          .map((p) => (
            <motion.button
              type="button"
              key={p.id}
              className="ak-fp-seg"
              style={{ flexGrow: p.high / total }}
              onClick={() => pick(p.id)}
              whileHover={{ y: -2 }}
              title={`${p.name}: ${range(p.low, p.high)}`}
            >
              <span className="ak-fp-seg-fill">
                {p.parts
                  .filter((x) => !x.gpu && x.high > 0)
                  .map((x) => (
                    <span
                      key={x.id}
                      style={{ flexGrow: x.high, background: KIND[x.kind].c }}
                      title={`${x.what}: ${range(x.low, x.high)}`}
                    />
                  ))}
              </span>
              <span className="ak-fp-seg-label">
                <b>{p.name}</b>
                <span className="ak-muted">
                  {range(p.low, p.high)}
                  {measured[p.id] ? ` · now ${fmtBytes(measured[p.id])}` : ""}
                </span>
              </span>
            </motion.button>
          ))}
      </div>
      <div className="ak-fp-legend">
        {kinds.map((k) => (
          <span key={k}>
            <i style={{ background: KIND[k].c }} />
            {KIND[k].label}
          </span>
        ))}
      </div>
    </div>
  );
}

function Heavy({ fp }: { fp: Footprint }) {
  const rows = useMemo(() => {
    const all: { p: FootProcess; x: FootPart }[] = [];
    for (const p of fp.processes) for (const x of p.parts) if (x.high > 0) all.push({ p, x });
    return all.sort((a, b) => b.x.high - a.x.high).slice(0, 6);
  }, [fp]);
  const max = Math.max(rows[0]?.x.high ?? 1, 1);
  const growing = fp.processes.flatMap((p) =>
    p.parts.filter((x) => x.unbounded).map((x) => ({ p, x })),
  );
  const growStores = fp.stores.filter((s) => s.unbounded);
  const over = fp.processes.filter((p) => p.limit && p.high > p.limit);
  return (
    <div className="ak-fp-heavy">
      <div className="ak-card">
        <div className="ak-section-title">Where it gets heavy</div>
        {rows.map(({ p, x }) => (
          <div key={x.id} className="ak-fp-rank">
            <div className="flex items-baseline gap-2">
              <span className="truncate font-semibold">{x.what}</span>
              <span className="ak-muted truncate text-[11.5px]">in {p.name}</span>
              <span className="ak-mono ml-auto shrink-0 text-[12px]">{range(x.low, x.high)}</span>
            </div>
            <div className="ak-fp-track">
              <span
                className="ak-fp-hi"
                style={{ width: `${(x.high / max) * 100}%`, background: KIND[x.kind].c }}
              />
              <span
                className="ak-fp-lo"
                style={{ width: `${(x.low / max) * 100}%`, background: KIND[x.kind].c }}
              />
            </div>
          </div>
        ))}
        <p className="ak-muted mt-2 text-[11.5px]">
          Solid is the low end of the range, faded the high end.
          {fp.vramHigh > 0 &&
            ` Model parts on a GPU take ${range(fp.vramLow, fp.vramHigh)} of graphics memory instead of RAM.`}
        </p>
      </div>
      {(growing.length > 0 || growStores.length > 0 || over.length > 0) && (
        <div className="ak-card ak-fp-warn">
          <div className="ak-section-title flex items-center gap-1.5">
            <AlertTriangle size={14} /> Can keep growing
          </div>
          <ul className="space-y-1.5 text-[13px]">
            {over.map((p) => (
              <li key={p.id}>
                <b>{p.name}</b> is estimated at up to {fmtBytes(p.high)}, but its container limit is{" "}
                {fmtBytes(p.limit ?? 0)}. It may be killed for running out of memory.
              </li>
            ))}
            {growing.map(({ p, x }) => (
              <li key={x.id}>
                <b>{x.what}</b> in {p.name}: no size limit in the code, so it grows with use.
              </li>
            ))}
            {growStores.map((s) => (
              <li key={s.id}>
                <b>{s.what}</b>: {s.cleanup}
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}

function PartRow({ x, max }: { x: FootPart; max: number }) {
  const [open, setOpen] = useState(false);
  return (
    <li className="ak-fp-part">
      <button type="button" className="ak-fp-part-head" onClick={() => setOpen((o) => !o)}>
        <i style={{ background: KIND[x.kind].c }} />
        <span className="truncate">{x.what}</span>
        {x.gpu && <span className="ak-chip ak-chip-dim">GPU</span>}
        {x.unbounded && <span className="ak-chip ak-fp-grow">grows</span>}
        <span className="ak-mono ak-muted ml-auto shrink-0 text-[11.5px]">
          {range(x.low, x.high)}
        </span>
        <ChevronDown size={13} className={open ? "rotate-180 transition" : "transition"} />
      </button>
      {x.high > 0 && (
        <div className="ak-fp-mini">
          <span style={{ width: `${(x.high / max) * 100}%`, background: KIND[x.kind].c }} />
        </div>
      )}
      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: "auto", opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            className="overflow-hidden"
          >
            <p className="mt-1 text-[12.5px] leading-relaxed">
              <span className="ak-muted">How this was worked out: </span>
              {x.basis || "Counted from the code."}
            </p>
            <Proof proof={x.proof} />
          </motion.div>
        )}
      </AnimatePresence>
    </li>
  );
}

function ProcCard({ p, measured, hot }: { p: FootProcess; measured?: number; hot: boolean }) {
  const max = Math.max(p.parts[0]?.high ?? 1, 1);
  const sized = p.parts.filter((x) => x.high > 0);
  const loose = p.parts.filter((x) => x.high === 0);
  return (
    <motion.div
      layout
      id={`fp-${p.id}`}
      className={`ak-card ak-fp-proc${hot ? " hot" : ""}`}
      animate={hot ? { scale: [1, 1.015, 1] } : {}}
    >
      <div className="flex items-baseline gap-2">
        <div className="truncate text-[15px] font-bold">{p.name}</div>
        <span className="ak-chip ml-auto shrink-0">{p.runtime}</span>
      </div>
      <div className="mt-1 flex flex-wrap items-baseline gap-x-3 text-[13px]">
        <span className="ak-mono font-semibold">{range(p.low, p.high)}</span>
        {p.limit != null && <span className="ak-muted">limit {fmtBytes(p.limit)}</span>}
        {measured != null && (
          <span className="ak-fp-now">
            <Gauge size={12} /> now {fmtBytes(measured)}
          </span>
        )}
      </div>
      <ul className="mt-2">
        {sized.map((x) => (
          <PartRow key={x.id} x={x} max={max} />
        ))}
      </ul>
      {loose.length > 0 && (
        <>
          <div className="ak-muted mt-2 text-[11.5px] font-semibold">
            Also held in memory, size set by use
          </div>
          <ul>
            {loose.map((x) => (
              <PartRow key={x.id} x={x} max={max} />
            ))}
          </ul>
        </>
      )}
    </motion.div>
  );
}

interface Measure {
  bytes?: number | null;
  partial: boolean;
  resolved?: string | null;
}

function StoreCard({ s, os, m }: { s: FootStore; os: Os; m?: Measure }) {
  const path = pathFor(s, os);
  const [copied, setCopied] = useState(false);
  return (
    <div className="ak-card ak-fp-store">
      <div className="flex items-baseline gap-2">
        <div className="text-[14px] font-bold">{s.what}</div>
        <span className="ak-chip ak-chip-dim ml-auto shrink-0">{LIFE[s.lifetime]}</span>
      </div>
      {path && (
        <button
          type="button"
          className="ak-fp-path ak-mono"
          title="Copy path"
          onClick={() => {
            void navigator.clipboard?.writeText(m?.resolved || path);
            setCopied(true);
            setTimeout(() => setCopied(false), 1200);
          }}
        >
          <HardDrive size={12} className="shrink-0" />
          <span className="truncate">{m?.resolved || path}</span>
          <Copy size={11} className="ml-auto shrink-0 opacity-60" />
          {copied && <span className="ak-fp-copied">copied</span>}
        </button>
      )}
      <div className="mt-1.5 flex flex-wrap gap-x-3 text-[12px]">
        {m?.bytes != null ? (
          <span className="ak-fp-now">
            <Gauge size={12} /> {m.partial ? "at least " : ""}
            {fmtBytes(m.bytes)} on this computer
          </span>
        ) : m && !m.resolved ? (
          <span className="ak-muted">not on this computer yet</span>
        ) : null}
        {s.size && <span className="ak-muted">{s.size}</span>}
        {s.env && (
          <span className="ak-muted">
            moved by <span className="ak-mono">{s.env}</span>
          </span>
        )}
      </div>
      <p className="mt-1.5 text-[12.5px] leading-relaxed">{s.explain}</p>
      <p
        className={`mt-1 text-[12.5px] leading-relaxed${s.unbounded ? " ak-fp-growtext" : " ak-muted"}`}
      >
        {s.cleanup}
      </p>
      <Proof proof={s.proof} />
    </div>
  );
}

function Stores({ fp, measures }: { fp: Footprint; measures: Record<string, Measure> }) {
  const [os, setOs] = useState<Os>(thisOs);
  const groups = useMemo(() => {
    const m = new Map<StoreKind, FootStore[]>();
    for (const s of fp.stores) m.set(s.kind, [...(m.get(s.kind) ?? []), s]);
    return [...m.entries()];
  }, [fp]);
  if (!fp.stores.length) return null;
  return (
    <div>
      <div className="flex flex-wrap items-baseline gap-3">
        <div className="ak-section-title mb-0">What it keeps, and where</div>
        <div className="ak-fp-os ml-auto">
          {(["windows", "macos", "linux"] as Os[]).map((o) => (
            <button key={o} type="button" className={os === o ? "on" : ""} onClick={() => setOs(o)}>
              {o === "macos" ? "macOS" : o[0].toUpperCase() + o.slice(1)}
            </button>
          ))}
        </div>
      </div>
      <div className="mt-3 space-y-5">
        {groups.map(([k, list]) => (
          <div key={k}>
            <div className="ak-fp-lane">
              <b>{STORE[k].label}</b>
              <span className="ak-muted">{STORE[k].blurb}</span>
            </div>
            <div className="ak-grid mt-2">
              {list.map((s) => (
                <StoreCard key={s.id} s={s} os={os} m={measures[s.id]} />
              ))}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

/** Real memory of the project started from Live, matched to the estimate's processes. */
function useMeasuredRam(fp: Footprint): Record<string, number> {
  const [out, setOut] = useState<Record<string, number>>({});
  useEffect(() => {
    if (!checkIsTauri()) return;
    let alive = true;
    const tick = async () => {
      const next: Record<string, number> = {};
      const st = await runStatus().catch(() => null);
      if (st?.running && st.pid) {
        const d = await processDetail(st.pid).catch(() => null);
        if (d) {
          const rows = [d.row, ...d.children];
          for (const p of fp.processes) {
            const names = p.matchNames.map((n) => n.toLowerCase());
            const sum = rows
              .filter((r) => names.some((n) => r.name.toLowerCase().includes(n)))
              .reduce((a, r) => a + r.memory, 0);
            if (sum > 0) next[p.id] = sum;
          }
        }
      }
      const cs = await runContainers().catch(() => []);
      for (const p of fp.processes) {
        if (!p.id.startsWith("svc:")) continue;
        const name = p.id.slice(4).toLowerCase();
        const c = cs.find((x) => x.name.toLowerCase().includes(name));
        if (c) next[p.id] = parseDockerBytes(c.memUsage);
      }
      if (alive) setOut(next);
    };
    void tick();
    const t = setInterval(tick, 4000);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [fp]);
  return out;
}

/** Sizes of the project's own folders on this computer (never shared ones like %TEMP%). */
function useMeasuredStores(fp: Footprint): [Record<string, Measure>, boolean] {
  const root = useStore((s) => s.root);
  const [out, setOut] = useState<Record<string, Measure>>({});
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!checkIsTauri() || !root || root.startsWith("demo:")) return;
    const os = thisOs();
    const own = fp.stores
      .filter((s) => s.own)
      .map((s) => ({ id: s.id, path: pathFor(s, os) }))
      .filter((x): x is { id: string; path: string } => !!x.path);
    if (!own.length) return;
    let alive = true;
    setBusy(true);
    void (async () => {
      const { invoke } = await import("@tauri-apps/api/core");
      const res = await invoke<
        { path: string; resolved?: string | null; bytes?: number | null; partial: boolean }[]
      >("footprint_measure", { root, paths: own.map((x) => x.path) }).catch(() => []);
      if (!alive) return;
      const m: Record<string, Measure> = {};
      res.forEach((r, i) => {
        m[own[i].id] = r;
      });
      setOut(m);
      setBusy(false);
    })();
    return () => {
      alive = false;
    };
  }, [fp, root]);
  return [out, busy];
}

export function FootprintView({ fp }: { fp: Footprint }) {
  const measured = useMeasuredRam(fp);
  const [measures, busy] = useMeasuredStores(fp);
  const [hot, setHot] = useState<string | null>(null);
  const now = Object.values(measured).reduce((a, b) => a + b, 0);
  const disk = Object.values(measures).reduce((a, m) => a + (m.bytes ?? 0), 0);
  const pick = (id: string) => {
    setHot(id);
    document.getElementById(`fp-${id}`)?.scrollIntoView({ behavior: "smooth", block: "center" });
    setTimeout(() => setHot(null), 900);
  };
  return (
    <div className="ak-fp space-y-5">
      <div className="ak-fp-head">
        <div className="ak-fp-big">
          <span className="ak-muted text-[13px] font-semibold">When everything runs</span>
          <span className="ak-mono">{range(fp.ramLow, fp.ramHigh)}</span>
          <span className="ak-muted text-[13px]">of RAM</span>
        </div>
        <div className="ak-fp-facts">
          <span>
            <b>{fp.processes.length}</b> {fp.processes.length === 1 ? "program" : "programs"}
          </span>
          {fp.vramHigh > 0 && (
            <span>
              <b>{range(fp.vramLow, fp.vramHigh)}</b> GPU memory
            </span>
          )}
          <span>
            <b>{fp.stores.length}</b> places on disk or in the browser
          </span>
          {now > 0 && (
            <span className="ak-fp-now">
              <Gauge size={12} /> running now: {fmtBytes(now)}
            </span>
          )}
          {disk > 0 && (
            <span className="ak-fp-now">
              <HardDrive size={12} /> its folders here: {fmtBytes(disk)}
            </span>
          )}
          {busy && <span className="ak-muted">measuring folders…</span>}
        </div>
        <p className="ak-muted text-[12.5px] leading-relaxed">
          Ranges are typical sizes worked out from the code: the runtime, the libraries it imports,
          models from their parameter count, and files it reads whole. Open any slice to see how its
          number was reached. Start the project from Live to put real numbers next to them.
        </p>
      </div>
      <Overview fp={fp} measured={measured} pick={pick} />
      <Heavy fp={fp} />
      <div>
        <div className="ak-section-title">Each program, slice by slice</div>
        <div className="ak-grid">
          {fp.processes.map((p) => (
            <ProcCard key={p.id} p={p} measured={measured[p.id]} hot={hot === p.id} />
          ))}
        </div>
      </div>
      <Stores fp={fp} measures={measures} />
    </div>
  );
}
