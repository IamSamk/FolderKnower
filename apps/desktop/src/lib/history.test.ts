import { describe, expect, it } from "vitest";
import { diffSummary } from "./history";

describe("diffSummary", () => {
  it("counts by status", () => {
    const d = {
      files: [{ id: "file:a", name: "a", status: "added" as const }],
      functions: [
        { id: "fn:a#x", name: "x", status: "changed" as const },
        { id: "fn:a#y", name: "y", status: "removed" as const },
      ],
      integrityBefore: 80,
      integrityAfter: 81,
      gradeBefore: "B",
      gradeAfter: "B",
    };
    expect(diffSummary(d)).toBe("+1 files, -1 ~1 functions");
    expect(diffSummary({ ...d, files: [], functions: [] })).toBe("no code changes");
  });
});
