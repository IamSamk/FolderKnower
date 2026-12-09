import { describe, expect, it } from "vitest";
import { expectMarks } from "./expectations";

describe("expectMarks", () => {
  it("marks every node on the path with the outcome", () => {
    const m = expectMarks({ text: "t", passed: false, reason: "r", path: ["fn:a#x", "fn:b#y"] });
    expect([...m.entries()]).toEqual([
      ["fn:a#x", "fail"],
      ["fn:b#y", "fail"],
    ]);
    expect(expectMarks(null).size).toBe(0);
  });
});
