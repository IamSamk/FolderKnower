import { create } from "zustand";
import type { PortalOrigin } from "./components/Portal";
import type { TierLabel } from "./gen";
import {
  type AiStatus,
  type AnalyzeResult,
  aiStatus,
  analyze,
  type Progress,
  type SlmStatus,
  slmStatus,
} from "./lib/backend";
import { type Hop, type Indexed, index, trace } from "./lib/graph";
import { proofTarget } from "./lib/system";

export type View =
  | "system"
  | "architecture"
  | "packages"
  | "er"
  | "ui"
  | "insights"
  | "live"
  | "about";
export type Focus =
  | { level: "system" }
  | { level: "tier"; tier: TierLabel }
  | { level: "cluster"; clusterId: string }
  | { level: "file"; fileId: string }
  | { level: "function"; fnId: string };

export interface LogLine {
  id: number;
  stage: Progress["stage"];
  text: string;
}

interface State {
  phase: "welcome" | "analyzing" | "ready" | "error";
  root: string | null;
  result: AnalyzeResult | null;
  ix: Indexed | null;
  log: LogLine[];
  error: string | null;
  overrides: Record<string, TierLabel>;
  view: View;
  stack: Focus[];
  selected: string | null;
  hovered: string | null;
  inspect: boolean;
  hops: Hop[];
  travelling: string | null;
  slm: SlmStatus | null;
  ai: AiStatus | null;
  model: string | null;
  paletteOpen: boolean;
  portal: PortalOrigin | null;
  lens: { id: number; x: number; y: number; label?: string; color?: string } | null;
  setupOpen: boolean;
  /** The clean-path (workflow) drawer; `workflowFn` picks the function shown. */
  workflowOpen: boolean;
  workflowFn: string | null;
  openWorkflow: (fnId?: string | null) => void;
  closeWorkflow: () => void;
  healthOpen: boolean;
  toggleHealth: () => void;
  closeHealth: () => void;
  /** Example run the Code map walkthrough should play next; the walkthrough clears it. */
  walkthroughRun: string | null;
  /** Play an example run: always in Code map (see docs/design/information-architecture.md). */
  playRun: (runId: string) => void;
  /** Run a scene change with a portal transition from `origin`. */
  go: (origin: Omit<PortalOrigin, "dir">, dir: PortalOrigin["dir"], change: () => void) => void;

  start: (path: string) => Promise<void>;
  answer: (subject: string, tier: TierLabel) => Promise<void>;
  reset: () => void;
  setView: (v: View) => void;
  drill: (f: Focus) => void;
  back: (toIndex: number) => void;
  select: (id: string | null) => void;
  hover: (id: string | null) => void;
  setInspect: (b: boolean) => void;
  reveal: (id: string) => void;
  travel: (edgeId: string, then: () => void) => void;
  refreshSlm: () => Promise<void>;
  setModel: (m: string) => void;
  setPalette: (b: boolean) => void;
}

let logId = 0;

export const useStore = create<State>((set, get) => ({
  phase: "welcome",
  root: null,
  result: null,
  ix: null,
  log: [],
  error: null,
  overrides: {},
  view: "architecture",
  stack: [{ level: "system" }],
  selected: null,
  hovered: null,
  inspect: false,
  hops: [],
  travelling: null,
  slm: null,
  ai: null,
  model: null,
  paletteOpen: false,
  portal: null,
  lens: null,
  setupOpen: false,
  workflowOpen: false,
  workflowFn: null,
  openWorkflow(fnId) {
    // Workflow lives in Code map only; asked from elsewhere, go there first.
    if (fnId && get().view !== "architecture") get().reveal(fnId);
    if (get().view !== "architecture") set({ view: "architecture" });
    set((s) => ({ workflowOpen: true, workflowFn: fnId === undefined ? s.workflowFn : fnId }));
  },
  closeWorkflow: () => set({ workflowOpen: false }),
  healthOpen: false,
  toggleHealth: () => set((s) => ({ healthOpen: !s.healthOpen })),
  closeHealth: () => set({ healthOpen: false }),
  walkthroughRun: null,
  playRun(runId) {
    set({ walkthroughRun: runId });
    // Stopgap until the Code map walkthrough consumes walkthroughRun: open its first step.
    const ix = get().ix;
    const first = ix?.g.exampleRuns?.find((r) => r.id === runId)?.hops[0];
    const target = ix && first?.proof.map((p) => proofTarget(ix, p)).find(Boolean);
    if (target) get().reveal(target);
    set({ view: "architecture" });
  },
  go(origin, dir, change) {
    set({
      portal: { ...origin, dir },
      lens:
        dir === "in"
          ? { id: Date.now(), x: origin.x, y: origin.y, label: origin.label, color: origin.color }
          : null,
    });
    change();
  },

  async start(path) {
    set({ phase: "analyzing", root: path, log: [], error: null });
    try {
      const result = await analyze(path, get().overrides, (p) =>
        set((s) => ({
          log: [...s.log, { id: logId++, stage: p.stage, text: p.message }].slice(-60),
        })),
      );
      set({
        result,
        ix: index(result.graph),
        phase: "ready",
        stack: [{ level: "system" }],
        selected: null,
        hops: [],
        view:
          result.graph.insights?.deployment?.services.length || result.graph.exampleRuns?.length
            ? "system"
            : "architecture",
        workflowOpen: false,
        workflowFn: null,
      });
      void get().refreshSlm();
    } catch (e) {
      set({ phase: "error", error: String(e) });
    }
  },

  async answer(subject, tier) {
    const overrides = { ...get().overrides, [subject]: tier };
    set({ overrides });
    const root = get().root;
    if (root) {
      const keepView = get().view;
      await get().start(root);
      set({ view: keepView });
    }
  },

  reset: () =>
    set({ phase: "welcome", result: null, ix: null, root: null, overrides: {}, log: [] }),
  setView: (view) =>
    set((s) => ({ view, workflowOpen: view === "architecture" ? s.workflowOpen : false })),
  drill: (f) => set((s) => ({ stack: [...s.stack, f] })),
  back: (toIndex) => set((s) => ({ stack: s.stack.slice(0, toIndex + 1) })),
  select(id) {
    const ix = get().ix;
    set({ selected: id, hops: id && ix ? trace(ix, id) : [] });
  },
  hover: (id) => set({ hovered: id }),
  setInspect: (inspect) => set({ inspect }),

  reveal(id) {
    const ix = get().ix;
    if (!ix) return;
    const main = document.querySelector(".ak-main")?.getBoundingClientRect();
    set({ portal: { x: (main?.width ?? 800) / 2, y: (main?.height ?? 600) / 2, dir: "tab" } });
    if (ix.models.has(id)) {
      set({ view: "er" });
      get().select(id);
      return;
    }
    if (ix.ui.has(id)) {
      set({ view: "ui" });
      get().select(id);
      return;
    }
    const fileId = ix.fileOf(id);
    const fe = fileId ? ix.files.get(fileId) : undefined;
    if (!fe) return;
    const stack: Focus[] = [
      { level: "system" },
      { level: "tier", tier: fe.tier },
      { level: "cluster", clusterId: fe.cluster.id },
    ];
    if (ix.fns.has(id) || ix.routes.has(id)) stack.push({ level: "file", fileId: fe.file.id });
    set({ view: "architecture", stack });
    get().select(id);
  },

  travel(edgeId, then) {
    set({ travelling: edgeId });
    setTimeout(() => {
      set({ travelling: null });
      then();
    }, 720);
  },

  async refreshSlm() {
    const ai = await aiStatus().catch(() => null);
    if (ai?.narratorReady) {
      set({
        ai,
        slm: {
          available: true,
          server: "built-in",
          baseUrl: "builtin",
          models: ["qwen2.5-0.5b-instruct"],
          hint: "Built-in narrator (Qwen2.5 0.5B) running on this computer.",
        },
        model: "qwen2.5-0.5b-instruct",
      });
      return;
    }
    const s = await slmStatus();
    set({ ai, slm: s, model: get().model ?? s.models[0] ?? null });
  },
  setModel: (model) => set({ model }),
  setPalette: (paletteOpen) => set({ paletteOpen }),
}));
