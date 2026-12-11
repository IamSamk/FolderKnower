import { describe, expect, it } from "vitest";
import { changeList, commitUrl, statusOf, step, tally, validRemote, wasCancelled } from "./gitmode";
import type { GraphDiff } from "./history";

const diff: GraphDiff = {
  files: [{ id: "file:a.py", name: "a.py", status: "changed" }],
  functions: [
    { id: "fn:a.py#x", name: "x", status: "added" },
    { id: "fn:a.py#y", name: "y", status: "removed" },
  ],
  integrityBefore: 70,
  integrityAfter: 71,
  gradeBefore: "C",
  gradeAfter: "C",
};

describe("validRemote", () => {
  it("accepts the usual shapes", () => {
    for (const u of ["https://github.com/o/r", "git@github.com:o/r.git", "ssh://git@host.io/o/r"]) {
      expect(validRemote(u)).toBe(true);
    }
  });
  it("rejects words, options and spaces", () => {
    for (const u of ["", "foo", "--upload-pack=x", "https://", "a b", "C:\\repo"]) {
      expect(validRemote(u)).toBe(false);
    }
  });
});

describe("compare helpers", () => {
  it("finds a node's status in files and functions", () => {
    expect(statusOf(diff, "fn:a.py#x")).toBe("added");
    expect(statusOf(diff, "file:a.py")).toBe("changed");
    expect(statusOf(diff, "fn:a.py#none")).toBeUndefined();
    expect(statusOf(undefined, "fn:a.py#x")).toBeUndefined();
  });
  it("tallies statuses", () => {
    expect(tally(diff.functions)).toEqual({ added: 1, removed: 1, changed: 0 });
  });
  it("links a commit only when the host is known", () => {
    expect(commitUrl("https://github.com/o/r", "abc")).toBe("https://github.com/o/r/commit/abc");
    expect(commitUrl(null, "abc")).toBeNull();
  });
});

describe("change tour", () => {
  it("lists files first, then functions, grouped by file", () => {
    const list = changeList(diff);
    expect(list.map((c) => `${c.kind}:${c.name}:${c.status}`)).toEqual([
      "file:a.py:changed",
      "fn:x():added",
      "fn:y():removed",
    ]);
    expect(list[1]?.path).toBe("a.py");
  });
  it("steps with wrap-around", () => {
    expect(step(null, 1, 3)).toBe(0);
    expect(step(null, -1, 3)).toBe(2);
    expect(step(2, 1, 3)).toBe(0);
    expect(step(0, -1, 3)).toBe(2);
    expect(step(0, 1, 0)).toBe(0);
  });
  it("knows a cancel from a failure", () => {
    expect(wasCancelled("Cancelled")).toBe(true);
    expect(wasCancelled(new Error("git not found"))).toBe(false);
  });
});
