import { describe, expect, it } from "vitest";
import { buildRoute } from "./route";

const fn = (name: string, calledBy: string[], calls: string[]) => ({
  fn: {
    id: name,
    name,
    calledBy,
    calls: calls.map((t) => ({ target: t, confidence: 1, provenance: "x" })),
    lineRange: [1, 2],
  },
  file: { id: "file:a.ts", path: "a.ts" },
  tier: "Backend",
  clusterId: "c",
});

describe("buildRoute", () => {
  it("orders callers, self, callees", () => {
    const fns = new Map(
      Object.entries({ a: fn("a", [], ["b"]), b: fn("b", ["a"], ["c"]), c: fn("c", ["b"], []) }),
    );
    const ix = {
      fns,
      routes: new Map(),
      ui: new Map(),
      models: new Map(),
      crossOut: new Map(),
      tierOf: () => "Backend",
      routesByHandler: new Map(),
    } as never;
    const r = buildRoute(ix, "b");
    expect(r.map((s) => `${s.role}:${s.id}`)).toEqual(["caller:a", "self:b", "callee:c"]);
  });
  it("is empty for a non-function", () => {
    const ix = { fns: new Map(), routes: new Map(), ui: new Map() } as never;
    expect(buildRoute(ix, "x")).toEqual([]);
  });
});
