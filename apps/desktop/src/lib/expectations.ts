// Expectations: checkable sentences about the graph in `.fknow/expectations.json`.
// Mirrors `ark_core::expect::Outcome`.

import { canPropose } from "./proposals";

export interface Outcome {
  text: string;
  passed: boolean;
  reason: string;
  /** Node ids on the proving path (passed) or the breaking nodes (failed). */
  path: string[];
}

export async function checkExpectations(root: string | null, graph: unknown): Promise<Outcome[]> {
  if (!canPropose(root)) return [];
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<Outcome[]>("expectations_check", { root, graph });
}

/** Per node id, whether it sits on a passing or a failing expectation's path. */
export function expectMarks(o: Outcome | null): Map<string, "pass" | "fail"> {
  const m = new Map<string, "pass" | "fail">();
  for (const id of o?.path ?? []) m.set(id, o?.passed ? "pass" : "fail");
  return m;
}
