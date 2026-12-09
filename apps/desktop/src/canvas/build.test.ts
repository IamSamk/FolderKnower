import { describe, expect, it } from "vitest";
import type { Proposal } from "../lib/proposals";
import { type Built, withProposal } from "./build";

const base: Built = { nodes: [], edges: [], direction: "RIGHT" };
const p: Proposal = {
  id: "abc",
  title: "Add search",
  intent: "",
  base: "",
  files: [],
  functions: [
    { id: "fn:src/a.py#search", name: "search", status: "added", proof: "src/a.py:9" },
    { id: "fn:src/b.py#other", name: "other", status: "added", proof: "src/b.py:1" },
    { id: "fn:src/a.py#old", name: "old", status: "removed", proof: "src/a.py:2" },
  ],
  atRisk: [],
  integrityBefore: 80,
  integrityAfter: 80,
  gradeBefore: "B",
  gradeAfter: "B",
};

describe("withProposal", () => {
  it("adds only this file's new functions, as proposed nodes", () => {
    const b = withProposal(base, { level: "file", fileId: "file:src/a.py" }, p);
    expect(b.nodes.map((n) => [n.id, n.type])).toEqual([["fn:src/a.py#search", "proposed"]]);
  });
  it("draws new calls between boxes on screen as green arrows", () => {
    const withOld: Built = {
      ...base,
      nodes: [{ id: "fn:src/a.py#old", position: { x: 0, y: 0 }, data: {} }],
    };
    const q = {
      ...p,
      newCalls: [
        { from: "fn:src/a.py#search", to: "fn:src/a.py#old", line: 10 },
        { from: "fn:src/a.py#search", to: "fn:elsewhere#x", line: 11 },
      ],
    };
    const b = withProposal(withOld, { level: "file", fileId: "file:src/a.py" }, q);
    expect(b.edges.map((e) => [e.source, e.target, e.data?.kind])).toEqual([
      ["fn:src/a.py#search", "fn:src/a.py#old", "proposed"],
    ]);
  });
  it("leaves other levels and no proposal alone", () => {
    expect(withProposal(base, { level: "system" }, p)).toBe(base);
    expect(withProposal(base, { level: "file", fileId: "file:src/a.py" }, null)).toBe(base);
  });
});
