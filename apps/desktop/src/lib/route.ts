// Per-node route: who calls a function, what it runs through, and where its output goes.

import type { TierLabel } from "../gen";
import { type Indexed, trace } from "./graph";

export type RouteRole = "caller" | "self" | "callee" | "output";
export interface RouteStep {
  id: string;
  role: RouteRole;
  label: string;
  tier?: TierLabel;
  /** Why this step follows the previous one. */
  note?: string;
}

const MAX_CALLERS = 3;

/** The function a node stands for when you ask "route of this": handlers for routes and buttons. */
export function routeStart(ix: Indexed, id: string): string | undefined {
  if (ix.fns.has(id)) return id;
  const r = ix.routes.get(id);
  if (r?.handler && ix.fns.has(r.handler)) return r.handler;
  const u = ix.ui.get(id);
  if (u?.handler && ix.fns.has(u.handler)) return u.handler;
  return undefined;
}

/** Callers in (oldest first), the node, the path it runs through, then where output lands. */
export function buildRoute(ix: Indexed, id: string): RouteStep[] {
  const start = routeStart(ix, id);
  if (!start) return [];
  const steps: RouteStep[] = [];
  // Callers: follow the most likely caller upward, a few hops.
  const seen = new Set([start]);
  const up: RouteStep[] = [];
  let cur = start;
  for (let i = 0; i < MAX_CALLERS; i++) {
    const next = (ix.fns.get(cur)?.fn.calledBy ?? []).find((c) => ix.fns.has(c) && !seen.has(c));
    if (!next) break;
    seen.add(next);
    const fe = ix.fns.get(next);
    up.unshift({
      id: next,
      role: "caller",
      label: `${fe?.fn.name ?? next}()`,
      tier: fe?.tier,
      note: `calls ${ix.fns.get(cur)?.fn.name ?? "it"}`,
    });
    cur = next;
  }
  steps.push(...up);
  const fe = ix.fns.get(start);
  steps.push({ id: start, role: "self", label: `${fe?.fn.name ?? start}()`, tier: fe?.tier });
  // Downstream: reuse the request trace (calls, HTTP, SQL) and label the last hop as the output.
  const hops = trace(ix, start).filter((h) => h.id !== start);
  hops.forEach((h, i) => {
    const last = i === hops.length - 1;
    steps.push({
      id: h.id,
      role:
        last && (h.kind === "model" || h.via === "sql" || h.via === "http") ? "output" : "callee",
      label: h.label,
      tier: h.tier,
      note:
        h.via === "sql"
          ? "reads or writes"
          : h.via === "http"
            ? "sends a request to"
            : h.via === "call"
              ? "calls"
              : undefined,
    });
  });
  return steps;
}
