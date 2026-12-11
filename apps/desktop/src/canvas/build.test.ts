import { describe, expect, it } from "vitest";
import type { Proposal } from "../lib/proposals";
import { type Built, withProposal, withRemoved } from "./build";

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

describe("withRemoved", () => {
  const diff = {
    files: [{ id: "file:src/old.py", name: "src/old.py", status: "removed" as const }],
    functions: [
      { id: "fn:src/a.py#gone", name: "gone", status: "removed" as const },
      { id: "fn:src/b.py#gone", name: "other", status: "removed" as const },
      { id: "fn:src/a.py#new", name: "new", status: "added" as const },
    ],
    integrityBefore: 1,
    integrityAfter: 1,
    gradeBefore: "C",
    gradeAfter: "C",
  };
  const before = {
    clusters: new Map([["cluster:x", { cluster: { files: [{ id: "file:src/old.py" }] } }]]),
  };
  const compare = { diff, before } as unknown as Parameters<typeof withRemoved>[2];
  it("draws a removed function in its own file only", () => {
    const b = withRemoved(base, { level: "file", fileId: "file:src/a.py" }, compare);
    expect(b.nodes.filter((n) => n.type === "gone").map((n) => n.data.name)).toEqual(["gone()"]);
  });
  it("draws a removed file in the subsystem it was in", () => {
    const b = withRemoved(base, { level: "cluster", clusterId: "cluster:x" }, compare);
    expect(b.nodes.filter((n) => n.type === "gone").map((n) => n.data.name)).toEqual(["old.py"]);
    expect(withRemoved(base, { level: "cluster", clusterId: "cluster:y" }, compare)).toBe(base);
  });
  it("leaves other levels and no compare alone", () => {
    expect(withRemoved(base, { level: "system" }, compare)).toBe(base);
    expect(withRemoved(base, { level: "file", fileId: "file:src/a.py" }, null)).toBe(base);
  });
});
