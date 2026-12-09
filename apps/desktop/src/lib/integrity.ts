// Integrity rating helpers for the UI. The rating itself is computed in Rust
// (`ark_core::integrity`) and shipped on the graph; nothing here scores anything.

import type { IntegrityRating, SystemArchitectureGraph } from "../gen";

/** Short word shown on a Code map box for each failed dimension. */
export const DIM_WORD: Record<string, string> = {
  correctness: "broken",
  complexity: "complex",
  size: "long",
  modularity: "tangled",
  tests: "untested",
  expectations: "breaks a rule",
};

/** Grade colour, red (E) to green (A), all OKLCH at one lightness. */
export const GRADE_COLOR: Record<string, string> = {
  A: "oklch(72% 0.17 150)",
  B: "oklch(76% 0.15 125)",
  C: "oklch(80% 0.14 90)",
  D: "oklch(74% 0.15 55)",
  E: "oklch(66% 0.19 25)",
};

export const ratingOf = (g: SystemArchitectureGraph | undefined): IntegrityRating | undefined =>
  g?.integrity;

/**
 * Node id -> failed dimension ids, from the listed offenders. Tests are left out: an
 * untested file is too common to rim every box with it.
 */
export function offenderIndex(r: IntegrityRating | undefined): Map<string, string[]> {
  const m = new Map<string, string[]>();
  if (!r) return m;
  for (const d of r.dimensions) {
    if (d.id === "tests") continue;
    for (const o of d.offenders) {
      const list = m.get(o.nodeId) ?? [];
      if (!list.includes(d.id)) list.push(d.id);
      m.set(o.nodeId, list);
    }
  }
  return m;
}
