import { describe, expect, it } from "vitest";
import { addToLedger, type Ledger } from "./xai";

const answer = (generated: number, kept: number, verified: number) => ({
  generated,
  verified,
  sentences: Array.from({ length: kept }, () => ({}) as never),
});

describe("answer ledger", () => {
  it("adds up answers", () => {
    let l: Ledger = { answers: 0, generated: 0, kept: 0, verified: 0 };
    l = addToLedger(l, answer(5, 4, 3));
    l = addToLedger(l, answer(3, 3, 3));
    expect(l).toEqual({ answers: 2, generated: 8, kept: 7, verified: 6 });
  });

  it("lets old answers fade past the window", () => {
    let l: Ledger = { answers: 50, generated: 500, kept: 500, verified: 0 };
    l = addToLedger(l, answer(10, 10, 10));
    expect(l.answers).toBe(50);
    expect(l.verified).toBe(10);
    expect(l.kept).toBeCloseTo(500 * (49 / 50) + 10);
  });
});
