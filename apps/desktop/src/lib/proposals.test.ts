import { describe, expect, it } from "vitest";
import { type Proposal, refineAnchor } from "./proposals";

const p = (over: Partial<Proposal>): Proposal =>
  ({
    id: "p1",
    title: "t",
    files: [
      {
        fileId: "file:src/a.ts",
        path: "src/a.ts",
        status: "changed",
        linesAdded: 1,
        linesRemoved: 0,
      },
    ],
    functions: [
      { id: "fn:src/a.ts#fresh", name: "fresh", status: "added" },
      { id: "fn:src/a.ts#old", name: "old", status: "changed" },
    ],
    ...over,
  }) as unknown as Proposal;

describe("refineAnchor", () => {
  const has = (ids: string[]) => (id: string) => ids.includes(id);
  it("prefers the proposal's own anchor", () => {
    expect(refineAnchor(p({ anchor: "fn:x#y" }), has(["fn:x#y", "fn:src/a.ts#old"]))).toBe(
      "fn:x#y",
    );
  });
  it("falls back to a changed function on the map, never an added one", () => {
    expect(refineAnchor(p({}), has(["fn:src/a.ts#fresh", "fn:src/a.ts#old"]))).toBe(
      "fn:src/a.ts#old",
    );
  });
  it("then the file, then nothing", () => {
    expect(refineAnchor(p({}), has(["file:src/a.ts"]))).toBe("file:src/a.ts");
    expect(refineAnchor(p({}), has([]))).toBeNull();
  });
});
