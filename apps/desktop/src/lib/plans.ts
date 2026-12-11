// Plans: the steps an AI agent laid out with `save_plan` (`/fkplan`), saved under
// `.fknow/plans/`. Mirrors `ark_core::plan`. Each step names the places it touches; the
// Code map marks them, down to single functions.

import { canPropose } from "./proposals";

export type StepKind = "add" | "change" | "remove" | "check";

export interface PlanStep {
  title: string;
  note: string;
  kind: StepKind;
  targets: string[];
  proposal?: string;
  done: boolean;
}

export interface Plan {
  id: string;
  title: string;
  intent: string;
  steps: PlanStep[];
}

/** The agent's latest "show this" ask (`.fknow/focus.json`). */
export interface Focus {
  kind: "plan" | "proposal" | "history";
  id: string;
  from: string;
  to: string;
  at: number;
}

async function invoke<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export async function listPlans(root: string | null): Promise<Plan[]> {
  if (!canPropose(root)) return [];
  return invoke<Plan[]>("plans_list", { root });
}

export const setStepDone = (root: string, id: string, step: number, done: boolean) =>
  invoke<Plan>("plan_done", { root, id, step, done });

export const removePlan = (root: string, id: string) =>
  invoke<boolean>("plan_remove", { root, id });

export const agentState = (root: string) =>
  invoke<{ stamp: string; focus: Focus | null }>("agent_state", { root });

/** A step's target as a Code map node id, or null when it is something new. */
export function nodeOf(target: string, has: (id: string) => boolean): string | null {
  if (has(target)) return target;
  const file = `file:${target.replace(/^file:/, "")}`;
  return has(file) ? file : null;
}

/** For each map node a plan touches: the numbered steps and their kind. */
export function planMarks(
  plan: Plan | null,
  has: (id: string) => boolean,
): Map<string, { n: number; kind: StepKind }[]> {
  const m = new Map<string, { n: number; kind: StepKind }[]>();
  plan?.steps.forEach((s, i) => {
    for (const t of s.targets) {
      const id = nodeOf(t, has);
      if (id) m.set(id, [...(m.get(id) ?? []), { n: i + 1, kind: s.kind }]);
    }
  });
  return m;
}
