import { describe, expect, it } from "vitest";
import { type Spot, spotAnchor, spotWhy } from "./place";

const s: Spot = {
  file: "file:src/auth.ts",
  path: "src/auth.ts",
  score: 2,
  matched: ["login", "rate"],
};

describe("spots", () => {
  it("asks on the nearest function, else the file", () => {
    expect(spotAnchor(s)).toBe("file:src/auth.ts");
    expect(spotAnchor({ ...s, near: "fn:src/auth.ts#login" })).toBe("fn:src/auth.ts#login");
  });
  it("says why", () => {
    expect(spotWhy(s)).toBe("matches login, rate");
    expect(spotWhy({ ...s, nearName: "login" })).toBe("near login · matches login, rate");
  });
});
