// What a file or function is for the person using the app: something drawn on screen, an API
// endpoint, or plain logic. Plus whether the integrity checks flagged it. Computed once per
// analysis and cached, so every Code map node can ask cheaply.

import type { HealthIssue, UiElement } from "../gen";
import type { Indexed } from "./graph";

export type Surface = "screen" | "api" | null;
export type Health = "error" | "warning" | null;

interface Facts {
  /** File id -> UI elements declared in it. */
  uiByFile: Map<string, UiElement[]>;
  /** Function ids that are a UI component (they enclose UI elements). */
  components: Set<string>;
  /** Function ids that handle a route. */
  handlers: Set<string>;
  /** File ids that hold at least one route handler. */
  apiFiles: Set<string>;
  issuesByFile: Map<string, HealthIssue[]>;
}

const cache = new WeakMap<Indexed, Facts>();

function facts(ix: Indexed): Facts {
  const hit = cache.get(ix);
  if (hit) return hit;
  const uiByFile = new Map<string, UiElement[]>();
  const components = new Set<string>();
  for (const u of ix.g.uiElements) {
    const a = uiByFile.get(u.fileId);
    if (a) a.push(u);
    else uiByFile.set(u.fileId, [u]);
    if (u.component) components.add(u.component);
  }
  const handlers = new Set<string>();
  const apiFiles = new Set<string>();
  for (const r of ix.g.routes) {
    if (!r.handler) continue;
    handlers.add(r.handler);
    const f = ix.fileOf(r.handler);
    if (f) apiFiles.add(f);
  }
  const issuesByFile = new Map<string, HealthIssue[]>();
  for (const i of ix.g.health?.issues ?? []) {
    const a = issuesByFile.get(i.fileId);
    if (a) a.push(i);
    else issuesByFile.set(i.fileId, [i]);
  }
  const f = { uiByFile, components, handlers, apiFiles, issuesByFile };
  cache.set(ix, f);
  return f;
}

/** Files and functions that draw something on screen win over API handlers in the same file. */
export function surfaceOf(ix: Indexed, id: string): Surface {
  const f = facts(ix);
  if (ix.fns.has(id)) {
    if (f.components.has(id)) return "screen";
    if (f.handlers.has(id)) return "api";
    return null;
  }
  if (f.uiByFile.has(id)) return "screen";
  if (f.apiFiles.has(id)) return "api";
  return null;
}

export function uiElementsOf(ix: Indexed, id: string): UiElement[] {
  const f = facts(ix);
  if (ix.fns.has(id)) return ix.uiByComponent.get(id) ?? [];
  return f.uiByFile.get(id) ?? [];
}

/** Integrity issues that land inside this file, or inside this function's lines. */
export function issuesOf(ix: Indexed, id: string): HealthIssue[] {
  const f = facts(ix);
  const fe = ix.fns.get(id);
  if (fe) {
    const [a, b] = fe.fn.lineRange;
    return (f.issuesByFile.get(fe.file.id) ?? []).filter((i) => i.line >= a && i.line <= b);
  }
  return f.issuesByFile.get(id) ?? [];
}

export function healthOf(ix: Indexed, id: string): Health {
  const is = issuesOf(ix, id);
  if (is.some((i) => i.severity === "error")) return "error";
  return is.length ? "warning" : null;
}

export const SURFACE_TEXT: Record<"screen" | "api", string> = {
  screen: "Draws on screen",
  api: "API endpoint",
};
