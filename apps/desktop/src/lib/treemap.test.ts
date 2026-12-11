import { describe, expect, it } from "vitest";
import { squarify } from "./treemap";

describe("squarify", () => {
  const box = { x: 0, y: 0, w: 200, h: 100 };
  it("fills the box and keeps area in proportion", () => {
    const out = squarify(
      [{ value: 6 }, { value: 6 }, { value: 4 }, { value: 3 }, { value: 2 }, { value: 2 }],
      box,
    );
    expect(out).toHaveLength(6);
    const area = out.reduce((a, t) => a + t.w * t.h, 0);
    expect(Math.round(area)).toBe(20000);
    const six = out.find((t) => t.value === 6);
    expect(Math.round((six?.w ?? 0) * (six?.h ?? 0))).toBe(Math.round((6 / 23) * 20000));
  });
  it("stays inside the box", () => {
    for (const t of squarify([{ value: 9 }, { value: 1 }, { value: 1 }, { value: 5 }], box)) {
      expect(t.x).toBeGreaterThanOrEqual(-0.001);
      expect(t.y).toBeGreaterThanOrEqual(-0.001);
      expect(t.x + t.w).toBeLessThanOrEqual(200.001);
      expect(t.y + t.h).toBeLessThanOrEqual(100.001);
    }
  });
  it("drops empty values and handles nothing", () => {
    expect(squarify([{ value: 0 }], box)).toEqual([]);
    expect(squarify([], box)).toEqual([]);
  });
});
