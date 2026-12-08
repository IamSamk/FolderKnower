// A running tally of how the local model has done on this computer, so the reader can
// judge it over time and not only per answer. Kept in localStorage; nothing leaves the app.

import type { Explanation } from "./backend";

export interface Ledger {
  answers: number;
  /** Sentences the model wrote. */
  generated: number;
  /** Sentences that passed the citation gate. */
  kept: number;
  /** Kept sentences whose code names and calls all matched the graph. */
  verified: number;
}

const KEY = "fk.xai.ledger";
/** Older answers fade out so a model change shows quickly. */
const WINDOW = 50;
const EMPTY: Ledger = { answers: 0, generated: 0, kept: 0, verified: 0 };

export function readLedger(): Ledger {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "null");
    return v && typeof v.answers === "number" ? v : EMPTY;
  } catch {
    return EMPTY;
  }
}

export function addToLedger(
  l: Ledger,
  r: Pick<Explanation, "generated" | "sentences" | "verified">,
): Ledger {
  // Past the window, shrink the old totals so the newest answers weigh in at 1/WINDOW.
  const k = l.answers >= WINDOW ? (WINDOW - 1) / WINDOW : 1;
  return {
    answers: Math.min(l.answers + 1, WINDOW),
    generated: l.generated * k + r.generated,
    kept: l.kept * k + r.sentences.length,
    verified: l.verified * k + r.verified,
  };
}

export function recordAnswer(r: Explanation): Ledger {
  const next = addToLedger(readLedger(), r);
  try {
    localStorage.setItem(KEY, JSON.stringify(next));
  } catch {
    // Storage full or blocked: the tally is a nicety.
  }
  return next;
}
