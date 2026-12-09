import { describe, expect, it } from "vitest";
import { type Commit, diffSummary, type Score, scoreHeight, toScore } from "./history";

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

describe("scores on the timeline", () => {
  it("maps scores to bar heights and unknown to a dot", () => {
    expect(scoreHeight(undefined)).toBe(6);
    expect(scoreHeight(0)).toBe(6);
    expect(scoreHeight(100)).toBe(28);
    expect(scoreHeight(150)).toBe(28);
  });
  it("scores the newest unknown commits first", () => {
    const c = (sha: string): Commit => ({ sha, tree: sha, date: "", author: "", subject: "" });
    const oldestFirst = [c("a"), c("b"), c("c")];
    const known = new Map<string, Score>([["b", { sha: "b", score: 80, grade: "B" }]]);
    expect(toScore(oldestFirst, known).map((x) => x.sha)).toEqual(["c", "a"]);
  });
});
