import { describe, expect, it } from "vitest";
import type { IntegrityRating } from "../gen";
import { offenderIndex } from "./integrity";

const o = (nodeId: string) => ({ nodeId, proof: "a:1", measured: "", fix: "" });
const dim = (id: string, ids: string[]) => ({
  id,
  label: id,
  weight: 10,
  score: 50,
  rule: "",
  passed: 1,
  total: 2,
  offenders: ids.map(o),
});

describe("offenderIndex", () => {
  it("collects dimensions per node and skips tests", () => {
    const r: IntegrityRating = {
      score: 70,
      grade: "C",
      files: 2,
      functions: 3,
      hotspots: [],
      dimensions: [
        dim("complexity", ["fn:a"]),
        dim("size", ["fn:a", "file:b"]),
        dim("tests", ["file:c"]),
      ],
    };
    const m = offenderIndex(r);
    expect(m.get("fn:a")).toEqual(["complexity", "size"]);
    expect(m.get("file:b")).toEqual(["size"]);
    expect(m.has("file:c")).toBe(false);
  });
});
