import { describe, expect, it } from "vitest";
import { commitUrl, statusOf, tally, validRemote } from "./gitmode";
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
