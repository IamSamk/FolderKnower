// Guided walkthrough: an example run played like a video inside the Code map. The camera moves
// from step to step along the arrows, a packet travels with it, and the panel on the right
// captions every step with the code behind it. Simple, Standard and Deep change how much is shown.

import {
  ChevronLeft,
  ChevronRight,
  Gauge,
  Maximize,
  Minus,
  Pause,
  Play,
  Plus,
  RotateCcw,
  X,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ExampleRun, RunHop, UiElement } from "../../gen";
import { type Indexed, shortPath } from "../../lib/graph";
import { healthOf, issuesOf, SURFACE_TEXT, surfaceOf, uiElementsOf } from "../../lib/surface";
import { proofTarget } from "../../lib/system";
import { BIGO_COLOR, TIER_COLOR } from "../../lib/theme";
import { useStore } from "../../store";
import { CodeGlimpse } from "../CodeGlimpse";
import { ScreenPeek } from "./ScreenPeek";

export type WalkDepth = "simple" | "standard" | "deep";
const DEPTHS: WalkDepth[] = ["simple", "standard", "deep"];
const DEPTH_HINT: Record<WalkDepth, string> = {
  simple: "Only the big moves: screen, server, data, answer. Plain words.",
  standard: "Every step, with the file and a few lines of code.",
  deep: "Every step, with signatures, cost and the full code around it.",
};

const LANES = [
  { name: "On screen", color: TIER_COLOR.Frontend },
  { name: "API", color: TIER_COLOR.Gateway },
  { name: "Logic", color: TIER_COLOR.Backend },
  { name: "Data and services", color: TIER_COLOR.Storage },
] as const;

const VIA_TEXT: Record<RunHop["via"], string> = {
  start: "starts here",
  handler: "event handler",
  call: "function call",
  http: "HTTP request",
  proxy: "forwarded by the proxy",
  import: "imported module",
  pipeline: "AI pipeline step",
  sql: "database query",
  network: "network call",
  return: "response",
};

function laneOf(h: RunHop, isUi: boolean): number {
  switch (h.kind) {
    case "ui":
      return 0;
    case "route":
    case "proxy":
      return 1;
    case "data":
    case "service":
      return 3;
    case "response":
      return isUi ? 0 : 2;
    default:
      return 2;
  }
}

interface Step {
  hop: RunHop;
  /** Index in the full run. */
  at: number;
  lane: number;
}

/** Simple keeps only the steps where the story changes lane, plus the first and last. */
function stepsFor(run: ExampleRun, depth: WalkDepth, isUi: (id: string) => boolean): Step[] {
  const all = run.hops.map((hop, at) => ({ hop, at, lane: laneOf(hop, isUi(hop.node)) }));
  if (depth !== "simple" || all.length <= 4) return all;
  const out: Step[] = [];
  all.forEach((s, i) => {
    const prev = out[out.length - 1];
    if (i === 0 || i === all.length - 1 || !prev || prev.lane !== s.lane) out.push(s);
  });
  return out;
}

const CARD_W: Record<WalkDepth, number> = { simple: 230, standard: 260, deep: 290 };
const CARD_H: Record<WalkDepth, number> = { simple: 96, standard: 132, deep: 168 };
const GAP_X = 96;
const LANE_GAP = 70;
const PEEK_H = 70;
const PAD = 60;
const STEP_MS: Record<WalkDepth, number> = { simple: 3400, standard: 4200, deep: 5400 };
const PULL_MS = 900;
const SPEEDS = [0.75, 1, 1.5, 2] as const;

type Cam = { x: number; y: number; k: number };
const clampK = (k: number) => Math.min(2.6, Math.max(0.15, k));

function useSize(el: HTMLDivElement | null) {
  const [s, setS] = useState({ w: 900, h: 600 });
  useLayoutEffect(() => {
    if (!el) return;
    const ro = new ResizeObserver(() => setS({ w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    setS({ w: el.clientWidth, h: el.clientHeight });
    return () => ro.disconnect();
  }, [el]);
  return s;
}

function readDepth(): WalkDepth {
  try {
    const v = localStorage.getItem("ak.walk.depth") as WalkDepth | null;
    return v && DEPTHS.includes(v) ? v : "standard";
  } catch {
    return "standard";
  }
}

const locOf = (h: RunHop) => h.proof.find((p) => /:\d+$/.test(p));

/** Only what this step draws: the element itself, or a component's first couple of elements. */
function peekElements(ix: Indexed, h: RunHop): UiElement[] {
  const ui = ix.ui.get(h.node);
  if (ui) return [ui];
  return surfaceOf(ix, h.node) === "screen" ? uiElementsOf(ix, h.node).slice(0, 2) : [];
}

export function Walkthrough({
  runs,
  initial,
  onExit,
}: {
  runs: ExampleRun[];
  initial: string;
  onExit: (revealId?: string) => void;
}) {
  const ix = useStore((s) => s.ix);
  const [runId, setRunId] = useState(initial);
  const run = runs.find((r) => r.id === runId) ?? runs[0];
  const [depth, setDepthRaw] = useState<WalkDepth>(readDepth);
  const setDepth = (d: WalkDepth) => {
    setDepthRaw(d);
    try {
      localStorage.setItem("ak.walk.depth", d);
    } catch {
      // storage blocked: the choice is not remembered
    }
  };
  const [speed, setSpeed] = useState<(typeof SPEEDS)[number]>(1);
  const [step, setStep] = useState(0);
  const [playing, setPlaying] = useState(true);
  const [pullback, setPullback] = useState(false);
  const [ended, setEnded] = useState(false);
  const isUi = useCallback((id: string) => !!ix?.ui.has(id), [ix]);
  const steps = useMemo(() => (run ? stepsFor(run, depth, isUi) : []), [run, depth, isUi]);
  const usedLanes = useMemo(() => [...new Set(steps.map((s) => s.lane))].sort(), [steps]);
  const row = (lane: number) => usedLanes.indexOf(lane);
  const W = CARD_W[depth];
  const H = CARD_H[depth];
  // each lane is as tall as its tallest card (cards that draw on screen carry a peek)
  const laneTop = useMemo(() => {
    const tops: number[] = [];
    let y = PAD;
    for (const l of usedLanes) {
      tops.push(y);
      const peek = !!ix && steps.some((s) => s.lane === l && peekElements(ix, s.hop).length > 0);
      y += H + (peek ? PEEK_H : 0) + LANE_GAP;
    }
    tops.push(y);
    return tops;
  }, [usedLanes, steps, ix, H]);
  const pos = (i: number) => ({
    x: PAD + 120 + i * (W + GAP_X),
    y: laneTop[row(steps[i].lane)],
  });
  const width = PAD * 2 + 120 + steps.length * (W + GAP_X);
  const height = laneTop[laneTop.length - 1] + PAD - LANE_GAP;

  // keep the same moment of the run when the detail level changes
  const atRef = useRef(0);
  useEffect(() => {
    const target = atRef.current;
    let best = 0;
    steps.forEach((s, i) => {
      if (s.at <= target) best = i;
    });
    setStep(best);
  }, [steps]);
  useEffect(() => {
    atRef.current = steps[step]?.at ?? 0;
  }, [step, steps]);
  useEffect(() => {
    atRef.current = 0;
    setStep(0);
    setEnded(false);
    setPlaying(true);
  }, [runId]);

  // the clock: dwell on a step, pull back while the packet travels, land on the next
  const dwell = STEP_MS[depth] / speed;
  useEffect(() => {
    if (!playing || !steps.length) return;
    if (step >= steps.length - 1) {
      const t = setTimeout(() => {
        setEnded(true);
        setPlaying(false);
      }, dwell);
      return () => clearTimeout(t);
    }
    const t1 = setTimeout(() => setPullback(true), dwell - PULL_MS / speed);
    const t2 = setTimeout(() => {
      setStep((s) => s + 1);
      setPullback(false);
    }, dwell);
    return () => {
      clearTimeout(t1);
      clearTimeout(t2);
    };
  }, [playing, step, steps.length, dwell, speed]);
  useEffect(() => setEnded(false), [step]);

  const play = useCallback(() => {
    if (step >= steps.length - 1) setStep(0);
    setEnded(false);
    setPlaying(true);
  }, [step, steps.length]);
  const go = useCallback(
    (i: number) => {
      setPlaying(false);
      setPullback(false);
      setStep(Math.max(0, Math.min(steps.length - 1, i)));
    },
    [steps.length],
  );

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if (t?.tagName === "INPUT" || t?.tagName === "SELECT" || t?.isContentEditable) return;
      if (e.key === " ") {
        e.preventDefault();
        playing ? setPlaying(false) : play();
      } else if (e.key === "ArrowRight") go(step + 1);
      else if (e.key === "ArrowLeft") go(step - 1);
      else if (e.key === "Escape") onExit();
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [play, playing, go, step, onExit]);

  // camera
  const [vp, setVp] = useState<HTMLDivElement | null>(null);
  const size = useSize(vp);
  const [cam, setCam] = useState<Cam | null>(null);
  const autoCam = useRef<Cam>({ x: 0, y: 0, k: 1 });
  const camRef = useRef<Cam | null>(null);
  camRef.current = cam;
  useEffect(() => setCam(null), [step, depth, runId, playing]);
  useEffect(() => {
    if (!vp) return;
    const base = (): Cam => camRef.current ?? autoCam.current;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const c = base();
      const r = vp.getBoundingClientRect();
      const px = e.clientX - r.left;
      const py = e.clientY - r.top;
      const unit = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? r.height : 1;
      if (e.ctrlKey || e.metaKey) {
        const k = clampK(c.k * Math.exp((-e.deltaY * unit) / 240));
        const f = k / c.k;
        setCam({ k, x: px - (px - c.x) * f, y: py - (py - c.y) * f });
      } else setCam({ k: c.k, x: c.x - e.deltaX * unit, y: c.y - e.deltaY * unit });
    };
    let drag: { id: number; sx: number; sy: number; c: Cam } | null = null;
    const onDown = (e: PointerEvent) => {
      if (e.button !== 0 || (e.target as HTMLElement).closest("button,select,a,.ak-walk-bar"))
        return;
      drag = { id: e.pointerId, sx: e.clientX, sy: e.clientY, c: base() };
      vp.setPointerCapture(e.pointerId);
      vp.classList.add("grabbing");
    };
    const onMove = (e: PointerEvent) => {
      if (!drag || e.pointerId !== drag.id) return;
      setCam({ k: drag.c.k, x: drag.c.x + e.clientX - drag.sx, y: drag.c.y + e.clientY - drag.sy });
    };
    const onUp = (e: PointerEvent) => {
      if (drag && e.pointerId === drag.id) {
        drag = null;
        vp.classList.remove("grabbing");
      }
    };
    vp.addEventListener("wheel", onWheel, { passive: false });
    vp.addEventListener("pointerdown", onDown);
    vp.addEventListener("pointermove", onMove);
    vp.addEventListener("pointerup", onUp);
    vp.addEventListener("pointercancel", onUp);
    return () => {
      vp.removeEventListener("wheel", onWheel);
      vp.removeEventListener("pointerdown", onDown);
      vp.removeEventListener("pointermove", onMove);
      vp.removeEventListener("pointerup", onUp);
      vp.removeEventListener("pointercancel", onUp);
    };
  }, [vp]);

  if (!ix || !run || !steps.length) return null;
  const cur = steps[Math.min(step, steps.length - 1)];
  const next = steps[step + 1];
  const a = pos(step);
  const b = next ? pos(step + 1) : a;
  const fit = Math.max(0.15, Math.min(1, (size.w - 60) / width, (size.h - 140) / height));
  const close = { simple: 1.05, standard: 1.2, deep: 1.35 }[depth];
  const wide = ended || (playing && pullback);
  const k = ended ? fit : wide ? Math.max(fit, close * 0.72) : Math.max(fit, close);
  const cx = ended ? width / 2 : wide ? (a.x + b.x + W) / 2 : a.x + W / 2;
  const cy = ended ? height / 2 : wide ? (a.y + b.y + H) / 2 : a.y + H / 2;
  autoCam.current = { x: size.w / 2 - cx * k, y: (size.h - 70) / 2 - cy * k, k };
  const view = cam ?? autoCam.current;
  const zoomBy = (f: number) => {
    const c = cam ?? autoCam.current;
    const nk = clampK(c.k * f);
    const px = size.w / 2;
    const py = size.h / 2;
    setCam({ k: nk, x: px - (px - c.x) * (nk / c.k), y: py - (py - c.y) * (nk / c.k) });
  };
  const packet = wide && next && !ended ? { x: b.x - 9, y: b.y + H / 2 - 9 } : null;
  const hop = cur.hop;

  return (
    <div className="ak-walk">
      <div className="ak-walk-vp" ref={setVp}>
        <motion.div
          className="ak-walk-canvas"
          style={{ width, height, originX: 0, originY: 0 }}
          animate={{ x: view.x, y: view.y, scale: view.k }}
          transition={
            cam ? { duration: 0 } : { type: "spring", stiffness: 52, damping: 18, mass: 0.9 }
          }
        >
          {usedLanes.map((l, r) => (
            <div
              key={l}
              className="ak-walk-lane"
              style={
                {
                  top: laneTop[r] - 30,
                  height: laneTop[r + 1] - laneTop[r] - 8,
                  width,
                  "--c": LANES[l].color,
                } as React.CSSProperties
              }
            >
              <span>{LANES[l].name}</span>
            </div>
          ))}
          <svg className="ak-walk-links" width={width} height={height} aria-hidden="true">
            <defs>
              <marker
                id="walkarrow"
                viewBox="0 0 10 10"
                refX="9"
                refY="5"
                markerWidth="7"
                markerHeight="7"
                orient="auto-start-reverse"
              >
                <path d="M0,0 L10,5 L0,10 z" fill="currentColor" />
              </marker>
            </defs>
            {steps.slice(1).map((s, j) => {
              const p = pos(j);
              const q = pos(j + 1);
              const x1 = p.x + W;
              const y1 = p.y + H / 2;
              const x2 = q.x - 4;
              const y2 = q.y + H / 2;
              const mx = (x1 + x2) / 2;
              const d = `M${x1},${y1} C${mx},${y1} ${mx},${y2} ${x2},${y2}`;
              const state = j + 1 === step ? "on" : j + 1 < step ? "done" : "";
              return (
                <g key={`${s.at}`} className={state}>
                  <path id={`wl-${j}`} d={d} markerEnd="url(#walkarrow)" />
                  {depth !== "simple" && (
                    <text dy={-6}>
                      <textPath href={`#wl-${j}`} startOffset="50%" textAnchor="middle">
                        {VIA_TEXT[s.hop.via]}
                      </textPath>
                    </text>
                  )}
                </g>
              );
            })}
          </svg>
          {steps.map((s, i) => (
            <StepCard
              key={`${s.at}`}
              s={s}
              n={i}
              depth={depth}
              state={i === step ? "on" : i < step ? "done" : "next"}
              style={{ left: pos(i).x, top: pos(i).y, width: W, minHeight: H }}
              onClick={() => go(i)}
            />
          ))}
          {packet && (
            <motion.div
              className={`ak-sys-packet ${next?.hop.kind === "response" ? "back" : ""}`}
              initial={{ x: a.x + W - 9, y: a.y + H / 2 - 9 }}
              animate={{ x: packet.x, y: packet.y }}
              transition={{ duration: PULL_MS / speed / 1000, ease: [0.65, 0, 0.35, 1] }}
            />
          )}
        </motion.div>

        <div className="ak-zoombar ak-walk-zoom" role="group" aria-label="Zoom">
          <button type="button" onClick={() => zoomBy(1 / 1.25)} aria-label="Zoom out">
            <Minus size={15} />
          </button>
          <span className="ak-zoomval">{Math.round(view.k * 100)}%</span>
          <button type="button" onClick={() => zoomBy(1.25)} aria-label="Zoom in">
            <Plus size={15} />
          </button>
          <button
            type="button"
            onClick={() =>
              setCam({
                k: fit,
                x: size.w / 2 - (width / 2) * fit,
                y: size.h / 2 - (height / 2) * fit,
              })
            }
            aria-label="See the whole run"
            title="See the whole run"
          >
            <Maximize size={15} />
          </button>
        </div>

        <div className="ak-walk-bar ak-card">
          <button
            type="button"
            className="ak-btn ak-walk-play"
            onClick={() => (playing ? setPlaying(false) : play())}
          >
            {playing ? <Pause size={14} /> : <Play size={14} />}
            {playing ? "Pause" : ended || step >= steps.length - 1 ? "Replay" : "Play"}
          </button>
          <button
            type="button"
            className="ak-iconbtn"
            onClick={() => go(step - 1)}
            aria-label="Previous step"
          >
            <ChevronLeft size={15} />
          </button>
          <button
            type="button"
            className="ak-iconbtn"
            onClick={() => go(step + 1)}
            aria-label="Next step"
          >
            <ChevronRight size={15} />
          </button>
          <button
            type="button"
            className="ak-iconbtn"
            onClick={() => go(0)}
            aria-label="Back to the start"
          >
            <RotateCcw size={15} />
          </button>
          <div className="ak-walk-track" role="group" aria-label="Steps">
            {steps.map((s, i) => (
              <button
                key={`${s.at}`}
                type="button"
                className={i < step ? "done" : i === step ? "on" : ""}
                onClick={() => go(i)}
                title={`${i + 1}. ${s.hop.label}`}
                aria-label={`Step ${i + 1}: ${s.hop.label}`}
              >
                {i === step && (
                  <motion.i
                    key={`${step}-${playing}-${speed}-${depth}`}
                    initial={{ width: playing ? "0%" : "100%" }}
                    animate={{ width: "100%" }}
                    transition={{ duration: playing ? dwell / 1000 : 0, ease: "linear" }}
                  />
                )}
              </button>
            ))}
          </div>
          <button
            type="button"
            className="ak-iconbtn ak-walk-speed"
            onClick={() => setSpeed(SPEEDS[(SPEEDS.indexOf(speed) + 1) % SPEEDS.length])}
            title="Playback speed"
          >
            <Gauge size={14} />
            {speed}×
          </button>
        </div>
        <div className="ak-walk-hint ak-muted">
          Space play/pause · ← → step · Esc leave · Ctrl + scroll to zoom
        </div>
      </div>

      <aside className="ak-walk-side" aria-label="Walkthrough captions">
        <div className="ak-walk-head">
          <div className="min-w-0">
            <div className="ak-walk-kicker">Walkthrough</div>
            {runs.length > 1 ? (
              <select
                className="ak-input ak-walk-runpick"
                value={run.id}
                onChange={(e) => setRunId(e.target.value)}
                aria-label="Example run"
              >
                {runs.map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.title}
                  </option>
                ))}
              </select>
            ) : (
              <div className="ak-walk-title">{run.title}</div>
            )}
          </div>
          <button
            type="button"
            className="ak-iconbtn"
            onClick={() => onExit()}
            aria-label="Leave walkthrough"
          >
            <X size={16} />
          </button>
        </div>
        <div className="ak-seg ak-walk-depth" role="radiogroup" aria-label="Detail">
          {DEPTHS.map((d) => (
            <button
              key={d}
              type="button"
              role="radio"
              aria-checked={depth === d}
              className={depth === d ? "on" : ""}
              onClick={() => setDepth(d)}
              title={DEPTH_HINT[d]}
            >
              {d[0].toUpperCase() + d.slice(1)}
            </button>
          ))}
        </div>
        {run.sampleInput && (
          <div className="ak-walk-input ak-muted">
            Example input: <span className="ak-mono">“{run.sampleInput}”</span>
          </div>
        )}
        <AnimatePresence mode="wait">
          <motion.div
            key={`${cur.at}-${depth}`}
            className="ak-walk-now ak-card"
            initial={{ opacity: 0, y: 10 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -6 }}
            transition={{ duration: 0.22 }}
          >
            <Caption s={cur} n={step} total={steps.length} depth={depth} onReveal={onExit} />
          </motion.div>
        </AnimatePresence>
        <ol className="ak-walk-list">
          {steps.map((s, i) => (
            <CaptionRow
              key={`${s.at}`}
              s={s}
              i={i}
              on={i === step}
              done={i < step}
              onPick={() => go(i)}
            />
          ))}
        </ol>
        {hop && (
          <button
            type="button"
            className="ak-link-btn ak-walk-open"
            onClick={() => onExit(hop.node)}
          >
            Open this step in the Code map
          </button>
        )}
      </aside>
    </div>
  );
}

function CaptionRow({
  s,
  i,
  on,
  done,
  onPick,
}: {
  s: Step;
  i: number;
  on: boolean;
  done: boolean;
  onPick: () => void;
}) {
  const ref = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (on) ref.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [on]);
  return (
    <li ref={ref} className={on ? "on" : done ? "done" : ""}>
      <button type="button" onClick={onPick}>
        <span className="ak-walk-no" style={{ "--c": LANES[s.lane].color } as React.CSSProperties}>
          {i + 1}
        </span>
        <span className="min-w-0">
          <b className="block truncate">{s.hop.label}</b>
          <span className="ak-muted block truncate text-[12px]">{s.hop.explain}</span>
        </span>
      </button>
    </li>
  );
}

function Caption({
  s,
  n,
  total,
  depth,
  onReveal,
}: {
  s: Step;
  n: number;
  total: number;
  depth: WalkDepth;
  onReveal: (id?: string) => void;
}) {
  const ix = useStore((st) => st.ix);
  if (!ix) return null;
  const h = s.hop;
  const fe = ix.fns.get(h.node);
  const issues = issuesOf(ix, h.node);
  const loc = locOf(h);
  return (
    <>
      <div className="flex items-baseline gap-2">
        <span className="ak-sys-stepno">
          {n + 1}/{total}
        </span>
        <b className="min-w-0 truncate text-[15px]">{h.label}</b>
      </div>
      <div className="mt-1 flex flex-wrap gap-1">
        <span className="ak-chip" style={{ borderColor: LANES[s.lane].color }}>
          {LANES[s.lane].name}
        </span>
        <span className="ak-chip">{VIA_TEXT[h.via]}</span>
        {depth === "deep" && (
          <span
            className="ak-sys-conf"
            title={`${Math.round(h.confidence * 100)}% sure of this step`}
          >
            <i style={{ width: `${h.confidence * 100}%` }} />
          </span>
        )}
      </div>
      <p className="ak-walk-explain">{h.explain}</p>
      {depth === "deep" && fe && (
        <div className="ak-walk-sig ak-mono">
          {fe.fn.name}({fe.fn.signature.parameters.map((p) => p.name).join(", ")})
          {fe.fn.signature.returnType ? ` → ${fe.fn.signature.returnType}` : ""}
          <span
            className="ak-bigo ml-2"
            style={{ "--b": BIGO_COLOR[fe.fn.complexity.timeBigO] } as React.CSSProperties}
          >
            {fe.fn.complexity.timeBigO}
          </span>
        </div>
      )}
      {depth === "deep" && fe && fe.fn.ontologyTags.length > 0 && (
        <div className="mt-1.5 flex flex-wrap gap-1">
          {fe.fn.ontologyTags.slice(0, 6).map((t) => (
            <span key={t.ruleId} className="ak-chip">
              {t.concept}
            </span>
          ))}
        </div>
      )}
      {depth !== "simple" && <CodeGlimpse proof={h.proof} lines={depth === "deep" ? 14 : 7} />}
      {issues.length > 0 && (
        <div className="ak-walk-issues">
          {issues.slice(0, 3).map((i) => (
            <div key={i.id} className={i.severity === "error" ? "err" : "warn"}>
              <b>line {i.line}</b> {i.message}
              {depth !== "simple" && <div className="ak-muted">{i.fix}</div>}
            </div>
          ))}
        </div>
      )}
      {depth !== "simple" && (
        <div className="mt-2 flex flex-wrap items-center gap-1">
          {(depth === "deep" ? h.proof : loc ? [loc] : []).map((p) => {
            const t = proofTarget(ix, p);
            return t ? (
              <button
                key={p}
                type="button"
                className="ak-ev ak-mono ak-ev-link"
                onClick={() => onReveal(t)}
              >
                {p}
              </button>
            ) : (
              <span key={p} className="ak-ev ak-mono">
                {p}
              </span>
            );
          })}
        </div>
      )}
    </>
  );
}

function StepCard({
  s,
  n,
  depth,
  state,
  style,
  onClick,
}: {
  s: Step;
  n: number;
  depth: WalkDepth;
  state: "on" | "done" | "next";
  style: React.CSSProperties;
  onClick: () => void;
}) {
  const ix = useStore((st) => st.ix);
  if (!ix) return null;
  const h = s.hop;
  const fe = ix.fns.get(h.node);
  const ui = ix.ui.get(h.node);
  const surfaceId = ui ? ui.fileId : h.node;
  const surface = surfaceOf(ix, surfaceId);
  const health = healthOf(ix, h.node);
  const loc = locOf(h);
  const els = peekElements(ix, h);
  return (
    <motion.button
      type="button"
      className={`ak-walk-card ak-node ${state} ${surface ? `ak-surf-${surface}` : ""} ${health ? `ak-health-${health}` : ""}`}
      style={{ ...style, "--c": LANES[s.lane].color } as React.CSSProperties}
      animate={{ opacity: state === "next" ? 0.55 : 1, scale: state === "on" ? 1 : 0.97 }}
      transition={{ type: "spring", stiffness: 240, damping: 24 }}
      onClick={onClick}
    >
      {(surface || health) && (
        <div className="ak-marks">
          {surface && <span className={`ak-mark ak-mark-${surface}`}>{SURFACE_TEXT[surface]}</span>}
          {health && <span className={`ak-mark ak-mark-${health}`}>{health}</span>}
        </div>
      )}
      <div className="flex items-center gap-2">
        <span className="ak-walk-no" style={{ "--c": LANES[s.lane].color } as React.CSSProperties}>
          {n + 1}
        </span>
        <span className="ak-title min-w-0 truncate">{h.label}</span>
      </div>
      {depth === "simple" ? (
        <div className="ak-walk-card-plain">{h.explain}</div>
      ) : (
        <>
          {loc && (
            <div className="ak-mono ak-muted mt-1 truncate text-[11px]">{shortPath(loc, 3)}</div>
          )}
          {fe && (
            <div className="ak-mono mt-1 truncate text-[12px]">
              {fe.fn.name}
              <span className="ak-muted">
                ({fe.fn.signature.parameters.map((p) => p.name).join(", ")})
              </span>
            </div>
          )}
          {depth === "deep" && fe && (
            <div className="mt-1.5 flex items-center gap-1.5">
              <span
                className="ak-bigo"
                style={{ "--b": BIGO_COLOR[fe.fn.complexity.timeBigO] } as React.CSSProperties}
              >
                {fe.fn.complexity.timeBigO}
              </span>
              <span className="ak-chip">cc {fe.fn.complexity.cyclomatic}</span>
              <span className="ak-muted text-[11px]">
                {fe.fn.lineRange[1] - fe.fn.lineRange[0] + 1} lines
              </span>
            </div>
          )}
        </>
      )}
      {els.length > 0 && (
        <div className="ak-walk-peek">
          <ScreenPeek
            id={h.node}
            fileId={ui?.fileId ?? h.node}
            elements={els}
            activeId={ui?.id}
            max={2}
          />
        </div>
      )}
    </motion.button>
  );
}
