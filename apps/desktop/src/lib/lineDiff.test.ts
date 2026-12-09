import { describe, expect, it } from "vitest";
import { lineDiff } from "./lineDiff";

describe("lineDiff", () => {
  it("keeps common lines and marks edits", () => {
    const d = lineDiff("def f():\n    return 1", "def f():\n    x = 2\n    return x");
    expect(d.map((l) => l.t + l.s)).toEqual([
      " def f():",
      "-    return 1",
      "+    x = 2",
      "+    return x",
    ]);
  });
  it("handles a new or removed function", () => {
    expect(lineDiff("", "a\nb").map((l) => l.t)).toEqual(["+", "+"]);
    expect(lineDiff("a", "").map((l) => l.t)).toEqual(["-"]);
  });
});
