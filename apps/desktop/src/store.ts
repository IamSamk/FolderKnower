import { create } from "zustand";
import type { PortalOrigin } from "./components/Portal";
import type { TierLabel } from "./gen";
import type { SystemArchitectureGraph } from "./gen/SystemArchitectureGraph";
import {
  type AiStatus,
  type AnalyzeResult,
  aiStatus,
  analyze,
  cancelAnalyze,
  type Progress,
  type SlmStatus,
  slmStatus,
} from "./lib/backend";
import type { Outcome } from "./lib/expectations";
import { type Hop, type Indexed, index, trace } from "./lib/graph";
import type { Commit, GraphDiff } from "./lib/history";
import type { Plan } from "./lib/plans";
import type { Proposal } from "./lib/proposals";
import { type Survey, storageSurvey } from "./lib/storage";

export type View =
  | "system"
  | "architecture"
  | "packages"
  | "er"
  | "ui"
  | "insights"
  | "storage"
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
  /** Timing for the Analyzing screen: run start, parse start, latest progress. */
  run: { startedAt: number; parseAt: number | null; done: number; total: number } | null;
  cancel: () => void;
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
  /** Storage survey of the open folder (filled in after the analysis, for the Storage tab and the Storage tier). */
  survey: Survey | null;
  loadSurvey: () => Promise<void>;
  ai: AiStatus | null;
  model: string | null;
  paletteOpen: boolean;
  portal: PortalOrigin | null;
  lens: { id: number; x: number; y: number; label?: string; color?: string } | null;
  setupOpen: boolean;
  /** The "Connect to your AI tool" dialog. */
  connectOpen: boolean;
  /** The clean-path (workflow) drawer; `workflowFn` picks the function shown. */
  workflowOpen: boolean;
  workflowFn: string | null;
  openWorkflow: (fnId?: string | null) => void;
  closeWorkflow: () => void;
  healthOpen: boolean;
  toggleHealth: () => void;
  closeHealth: () => void;
  /** Integrity rating drawer. */
  integrityOpen: boolean;
  toggleIntegrity: () => void;
  /** Proposals inbox drawer, and the proposal drawn on the Code map (if any). */
  proposalsOpen: boolean;
  toggleProposals: () => void;
  previewProposal: Proposal | null;
  setPreviewProposal: (p: Proposal | null) => void;
  /** The agent's plan whose steps are marked on the Code map. */
  previewPlan: Plan | null;
  setPreviewPlan: (p: Plan | null) => void;
  /** Visual IDE mode on the Code map: Ctrl+K on the selected box asks for a change. */
  editing: boolean;
  toggleEditing: () => void;
  /** An earlier Git version shown in place of the open map, with what changed since. */
  version: { commit: Commit; diff: GraphDiff; now: Indexed } | null;
  showVersion: (commit: Commit, graph: SystemArchitectureGraph, diff: GraphDiff) => void;
  backToNow: () => void;
  /** Git mode: the app is tinted green and shows compare on the maps. */
  gitMode: boolean;
  /** The branch or tag the Git panel lists; null until it has read the folder. */
  gitBranch: string | null;
  setGitBranch: (name: string | null) => void;
  setGitMode: (on: boolean) => void;
  /** Git work in progress, for the progress bar. `pct` null means unknown. */
  gitBusy: { label: string; pct: number | null; cancel?: () => void } | null;
  setGitBusy: (b: State["gitBusy"]) => void;
  /** The change the Code map should fly to; `n` makes the same id fly again. */
  changeFocus: { id: string; n: number } | null;
  /** Open a changed file or function on the Code map, zoom to it and highlight it. */
  goToChange: (id: string, kind: "file" | "fn", removed?: boolean) => void;
  /** Git mode: what changed from `base` to `head`, drawn on the boxes of the head version. */
  compare: { base: Commit | null; head: Commit; diff: GraphDiff; before: Indexed } | null;
  showCompare: (
    head: Commit,
    base: Commit | null,
    before: SystemArchitectureGraph,
    after: SystemArchitectureGraph,
    diff: GraphDiff,
  ) => void;
  /** The expectation whose path is drawn on the Code map (green proves, red breaks). */
  expectFocus: Outcome | null;
  setExpectFocus: (o: Outcome | null) => void;
  /** The box a change is being asked on (composer open), or null. */
  askOn: string | null;
  /** Set when the open ask refines a proposal. */
  askRefines: { id: string; title: string } | null;
  setAskOn: (id: string | null, refines?: { id: string; title: string } | null) => void;
  /** Example run the Code map walkthrough should play next; the walkthrough clears it. */
  walkthroughRun: string | null;
  /** True while the walkthrough player owns the Code map (side panels step aside). */
  walking: boolean;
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
  /** Route tab: the node ids being walked, and the one in view (Code map follows it). */
  route: { ids: string[]; at: string | null } | null;
  setRoute: (ids: string[] | null) => void;
  routeGo: (id: string) => void;
  travel: (edgeId: string, then: () => void) => void;
  refreshSlm: () => Promise<void>;
  setModel: (m: string) => void;
  setPalette: (b: boolean) => void;
}

let logId = 0;

export const useStore = create<State>((set, get) => ({
  phase: "welcome",
  run: null,
  cancel() {
    void cancelAnalyze();
  },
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
  survey: null,
  ai: null,
  model: null,
  paletteOpen: false,
  portal: null,
  lens: null,
  setupOpen: false,
  connectOpen: false,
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
  integrityOpen: false,
  toggleIntegrity: () =>
    set((s) => ({ integrityOpen: !s.integrityOpen, healthOpen: false, proposalsOpen: false })),
  proposalsOpen: false,
  toggleProposals: () =>
    set((s) => ({ proposalsOpen: !s.proposalsOpen, healthOpen: false, integrityOpen: false })),
  previewProposal: null,
  setPreviewProposal: (p) => set({ previewProposal: p }),
  previewPlan: null,
  setPreviewPlan: (p) => set({ previewPlan: p }),
  editing: false,
  toggleEditing: () => set((s) => ({ editing: !s.editing, askOn: null })),
  askOn: null,
  askRefines: null,
  setAskOn: (id, refines = null) => set({ askOn: id, askRefines: id ? refines : null }),
  expectFocus: null,
  setExpectFocus: (o) => set({ expectFocus: o }),
  version: null,
  showVersion: (commit, graph, diff) =>
    set((s) => {
      const now = s.version?.now ?? s.ix;
      if (!now) return {};
      return {
        version: { commit, diff, now },
        ix: index(graph),
        stack: [{ level: "system" }],
        selected: null,
        hops: [],
        previewProposal: null,
        expectFocus: null,
      };
    }),
  gitMode: false,
  gitBusy: null,
  setGitBusy: (gitBusy) => set({ gitBusy }),
  changeFocus: null,
  goToChange(id, kind, removed = false) {
    const s = get();
    if (!s.ix) return;
    // A removed item is not in the open version: find its place in the older one.
    const old = s.compare?.before;
    const fileId = kind === "file" ? id : `file:${id.replace(/^fn:/, "").split("#")[0]}`;
    const fe = s.ix.files.get(fileId) ?? old?.files.get(fileId);
    if (!fe) return;
    const stack: Focus[] = [
      { level: "system" },
      { level: "tier", tier: fe.tier },
      { level: "cluster", clusterId: fe.cluster.id },
    ];
    if (kind === "fn" && s.ix.files.has(fileId)) stack.push({ level: "file", fileId });
    const node = removed ? `gone:${id}` : id;
    set({
      view: "architecture",
      stack,
      selected: removed ? null : id,
      hops: [],
      changeFocus: { id: node, n: (s.changeFocus?.n ?? 0) + 1 },
    });
  },
  gitBranch: null,
  setGitBranch: (name) => set({ gitBranch: name }),
  setGitMode: (on) => {
    document.documentElement.dataset.mode = on ? "git" : "";
    if (!on) get().backToNow();
    set({ gitMode: on, proposalsOpen: false, healthOpen: false, integrityOpen: false });
  },
  compare: null,
  showCompare: (head, base, before, after, diff) =>
    set((s) => {
      const now = s.version?.now ?? s.ix;
      if (!now) return {};
      return {
        // The head's graph stands in for the open map; `diff` is base to head.
        version: { commit: head, diff, now },
        compare: { base, head, diff, before: index(before) },
        ix: index(after),
        stack: [{ level: "system" }],
        selected: null,
        hops: [],
        previewProposal: null,
        expectFocus: null,
      };
    }),
  backToNow: () =>
    set((s) =>
      s.version
        ? {
            ix: s.version.now,
            version: null,
            compare: null,
            stack: [{ level: "system" }],
            selected: null,
            hops: [],
          }
        : {},
    ),
  walkthroughRun: null,
  walking: false,
  playRun: (runId) => set({ view: "architecture", walkthroughRun: runId }),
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
    const startedAt = Date.now();
    set({
      phase: "analyzing",
      root: path,
      log: [],
      error: null,
      run: { startedAt, parseAt: null, done: 0, total: 0 },
    });
    try {
      const result = await analyze(path, get().overrides, (p) =>
        set((s) => ({
          log: [...s.log, { id: logId++, stage: p.stage, text: p.message }].slice(-60),
          run: s.run && {
            ...s.run,
            parseAt: p.stage === "parse" ? (s.run.parseAt ?? Date.now()) : s.run.parseAt,
            done: p.stage === "parse" ? p.done : s.run.done,
            total: p.stage === "parse" ? p.total : s.run.total,
          },
        })),
      );
      set({
        result,
        ix: index(result.graph),
        version: null,
        compare: null,
        phase: "ready",
        stack: [{ level: "system" }],
        selected: null,
        hops: [],
        view:
          result.stats.codeFiles === 0
            ? "storage"
            : result.graph.insights?.deployment?.services.length || result.graph.exampleRuns?.length
              ? "system"
              : "architecture",
        workflowOpen: false,
        workflowFn: null,
      });
      void get().refreshSlm();
      get()
        .loadSurvey()
        .catch(() => {}); // the Storage tab asks again and shows the reason
    } catch (e) {
      if (/cancelled/i.test(String(e))) {
        set({ phase: "welcome", run: null, root: null, log: [], error: null });
      } else {
        set({ phase: "error", error: String(e).replace(/^Error:\s*/, ""), run: null });
      }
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

  reset: () => {
    document.documentElement.dataset.mode = "";
    set({
      survey: null,
      phase: "welcome",
      result: null,
      ix: null,
      root: null,
      overrides: {},
      log: [],
      previewProposal: null,
      previewPlan: null,
      proposalsOpen: false,
      integrityOpen: false,
      editing: false,
      askOn: null,
      askRefines: null,
      expectFocus: null,
      version: null,
      compare: null,
      gitMode: false,
      gitBranch: null,
    });
  },
  setView: (view) =>
    set((s) => ({ view, workflowOpen: view === "architecture" ? s.workflowOpen : false })),
  drill: (f) => set((s) => ({ stack: [...s.stack, f] })),
  back: (toIndex) => set((s) => ({ stack: s.stack.slice(0, toIndex + 1) })),
  select(id) {
    const ix = get().ix;
    set({ selected: id, hops: id && ix ? trace(ix, id) : [], route: null });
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

  route: null,
  setRoute: (ids) => set({ route: ids ? { ids, at: null } : null }),
  routeGo(id) {
    const ix = get().ix;
    const r = get().route;
    if (!ix || !r) return;
    const main = document.querySelector(".ak-main")?.getBoundingClientRect();
    if (ix.models.has(id)) {
      set({ view: "er", route: { ...r, at: id } });
      return;
    }
    const fileId = ix.fileOf(id);
    const f = fileId ? ix.files.get(fileId) : undefined;
    if (!f) return;
    set({
      portal: { x: (main?.width ?? 800) / 2, y: (main?.height ?? 600) / 2, dir: "tab" },
      view: "architecture",
      stack: [
        { level: "system" },
        { level: "tier", tier: f.tier },
        { level: "cluster", clusterId: f.cluster.id },
        { level: "file", fileId: f.file.id },
      ],
      route: { ...r, at: id },
    });
  },

  travel(edgeId, then) {
    set({ travelling: edgeId });
    setTimeout(() => {
      set({ travelling: null });
      then();
    }, 720);
  },

  async loadSurvey() {
    const root = get().root;
    if (!root) return;
    set({ survey: null });
    const survey = await storageSurvey(root);
    if (get().root === root) set({ survey });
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
