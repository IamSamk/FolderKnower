import { describe, expect, it } from "vitest";
import { DEFAULT_VIEWPORT, fitScale, MIN_FIT, nextSize } from "./camera";

describe("camera", () => {
  it("keeps the last good size when the viewport is read as 0x0 mid-switch", () => {
    const good = { w: 1500, h: 697 };
    expect(nextSize(good, { w: 0, h: 0 })).toBe(good);
    expect(nextSize(good, { w: 1500, h: 12 })).toBe(good);
    expect(nextSize(good, { w: Number.NaN, h: 600 })).toBe(good);
  });

  it("accepts a real resize", () => {
    expect(nextSize(DEFAULT_VIEWPORT, { w: 1200, h: 500 })).toEqual({ w: 1200, h: 500 });
  });

  it("never fits to a negative or collapsed scale", () => {
    expect(fitScale({ w: 0, h: 0 }, 1180, 468)).toBe(MIN_FIT);
    expect(fitScale({ w: 20, h: 20 }, 1180, 468)).toBe(MIN_FIT);
  });

  it("fits a large diagram and never upscales a small one", () => {
    expect(fitScale({ w: 1500, h: 697 }, 1180, 968)).toBeCloseTo((697 - 40) / 968);
    expect(fitScale({ w: 1500, h: 697 }, 400, 200)).toBe(1);
  });

  it("falls back to 1 for an empty model", () => {
    expect(fitScale({ w: 1500, h: 697 }, 0, 0)).toBe(1);
  });
});
