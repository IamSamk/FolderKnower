// Live UI bridge: find the project's viewable frontend, crop its rendered elements in a
// headless browser (desktop app only) and hand the crops to the UI map and the Code map peek.
// Ctrl-click opens a page in an inspect window; a pick there jumps to the code.

import { create } from "zustand";
import type { UiElement } from "../gen";
import { useStore } from "../store";
import { checkIsTauri } from "./backend";
import { registerPreviewProvider } from "./preview";

export interface FrontendTarget {
  kind: string;
  label: string;
  dir: string;
  command: string | null;
  port: number;
  why: string;
  cwd: string;
  listening: boolean;
  url: string;
}
export interface Crop {
  uiId: string | null;
  linkedBy: "source" | "file+label" | "label" | "none";
  tag: string;
  label: string | null;
  page: string;
  file: string | null;
  line: number | null;
  w: number;
  h: number;
  x: number;
  y: number;
  png: string;
}
export interface PageShot {
  path: string;
  title: string;
  found: number;
  withSource?: number;
  linked?: number;
  error: string | null;
}
export interface PreviewSet {
  url: string;
  browser: string;
  capturedAt: number;
  pages: PageShot[];
  crops: Crop[];
  reached?: string | null;
}

interface LiveState {
  root: string | null;
  targets: FrontendTarget[];
  browser: string | null;
  set: PreviewSet | null;
  byUi: Map<string, Crop>;
  busy: string | null;
  busySince: number | null;
  error: string | null;
}

export const useLive = create<LiveState>(() => ({
  root: null,
  targets: [],
  browser: null,
  set: null,
  byUi: new Map(),
  busy: null,
  busySince: null,
  error: null,
}));

export const canLive = () =>
  checkIsTauri() || (import.meta.env.DEV && "__fkLiveDemo" in globalThis);

// Dev only: lets a browser test feed captured crops without the desktop shell.
if (import.meta.env.DEV) (globalThis as Record<string, unknown>).__fkLive = useLive;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

function index(set: PreviewSet | null) {
  const byUi = new Map<string, Crop>();
  for (const c of set?.crops ?? []) if (c.uiId && !byUi.has(c.uiId)) byUi.set(c.uiId, c);
  return byUi;
}

/** Detect frontends and load cached crops for `root`. Safe to call often. */
export async function liveRefresh(root: string) {
  if (!checkIsTauri()) return;
  const fresh = useLive.getState().root !== root;
  if (fresh) useLive.setState({ root, set: null, byUi: new Map(), error: null });
  const d = await call<{ targets: FrontendTarget[]; browser: string | null }>("preview_detect", {
    root,
  }).catch(() => ({ targets: [], browser: null }));
  useLive.setState({ targets: d.targets, browser: d.browser });
  if (fresh) {
    const set = await call<PreviewSet | null>("preview_load", { root }).catch(() => null);
    if (useLive.getState().root === root) useLive.setState({ set, byUi: index(set) });
  }
}

function uiRefs(): { id: string; tag: string; label: string | null; path: string; line: number }[] {
  const ix = useStore.getState().ix;
  if (!ix) return [];
  return [...ix.ui.values()].map((u) => ({
    id: u.id,
    tag: u.tag,
    label: u.label ?? null,
    path: ix.files.get(u.fileId)?.file.path ?? u.fileId.replace(/^file:/, ""),
    line: u.line,
  }));
}

/** Open the frontend's pages and crop every element. The dev server must be running. */
export async function liveCapture(t: FrontendTarget, url = t.url) {
  const root = useLive.getState().root;
  if (!root) return;
  useLive.setState({
    busy: `Checking that ${url} answers…`,
    busySince: Date.now(),
    error: null,
  });
  const { listen } = await import("@tauri-apps/api/event");
  const off = await listen<{ page: string; index: number; total: number }>(
    "preview-progress",
    (e) =>
      useLive.setState({
        busy:
          e.payload.index < 0
            ? e.payload.page
            : `Page ${e.payload.index + 1} of ${e.payload.total}: ${e.payload.page}`,
      }),
  );
  try {
    const set = await call<PreviewSet>("preview_capture", {
      root,
      dir: t.dir,
      url,
      pages: [],
      ui: uiRefs(),
    });
    useLive.setState({ set, byUi: index(set), busy: null, busySince: null });
  } catch (e) {
    useLive.setState({ busy: null, busySince: null, error: String(e) });
  } finally {
    off();
  }
}

export async function liveClear() {
  const root = useLive.getState().root;
  if (!root) return;
  await call("preview_clear", { root }).catch(() => {});
  useLive.setState({ set: null, byUi: new Map() });
}

/** Open a page of the running frontend in the inspect window. */
export function inspectPage(page = "/") {
  const s = useLive.getState();
  const base = s.set?.url ?? s.targets.find((t) => t.listening)?.url;
  if (!base || !canLive()) return false;
  call("inspect_open", { url: `${base.replace(/\/$/, "")}${page}` }).catch((e) =>
    useLive.setState({ error: String(e) }),
  );
  return true;
}

function suffixScore(a: string, b: string) {
  const x = a.split("/").reverse();
  const y = b.split("/").reverse();
  let n = 0;
  while (n < x.length && n < y.length && x[n] && x[n] === y[n]) n++;
  return n;
}

/** A pick in the inspect window: find the UI element (or file) and show it in the code. */
function onPick(p: Record<string, string>) {
  const st = useStore.getState();
  const ix = st.ix;
  if (!ix) return;
  const file = (p.file ?? "").replace(/\\/g, "/").split("?")[0];
  const line = Number(p.line) || 0;
  let best: UiElement | undefined;
  let bestScore = 0;
  for (const u of ix.ui.values()) {
    const path = ix.files.get(u.fileId)?.file.path ?? "";
    const s = file ? suffixScore(file, path) : 0;
    if (s === 0) continue;
    const near = line ? Math.abs(u.line - line) <= 2 : (u.label ?? "") === p.label;
    if (near && s >= bestScore) {
      best = u;
      bestScore = s;
    }
  }
  if (!best && p.label) {
    const hits = [...ix.ui.values()].filter(
      (u) => (u.label ?? "").toLowerCase() === p.label.toLowerCase(),
    );
    if (hits.length === 1) best = hits[0];
  }
  if (best) {
    // Into the Code map at the handler when there is one, else the element itself.
    st.reveal(best.handler ?? best.component ?? best.id);
    return;
  }
  if (file) {
    const f = [...ix.files.values()]
      .map((fe) => ({ fe, s: suffixScore(file, fe.file.path) }))
      .sort((a, b) => b.s - a.s)[0];
    if (f && f.s > 0) st.reveal(f.fe.file.id);
  }
}

let wired = false;
/** Register the Code map preview provider and the inspect-pick listener once. */
export function wireLive() {
  if (wired) return;
  wired = true;
  registerPreviewProvider((t) => {
    const { byUi, set } = useLive.getState();
    for (const el of t.elements) {
      const c = byUi.get(el.id);
      if (c) return { kind: "image", src: c.png, alt: c.label ?? c.tag };
    }
    const ix = useStore.getState().ix;
    const path = ix?.files.get(t.fileId)?.file.path;
    const c = path && set?.crops.find((x) => x.file && suffixScore(x.file, path) > 0);
    return c ? { kind: "image", src: c.png, alt: c.label ?? c.tag } : null;
  });
  if (!checkIsTauri()) return;
  const now = useStore.getState().root;
  if (now) liveRefresh(now);
  useStore.subscribe((s, p) => {
    if (s.root && s.root !== p.root) liveRefresh(s.root);
  });
  import("@tauri-apps/api/event").then(({ listen }) =>
    listen<Record<string, string>>("inspect-pick", (e) => onPick(e.payload)),
  );
}
