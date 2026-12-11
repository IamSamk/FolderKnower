import { describe, expect, it } from "vitest";
import { layoutEr } from "./layout";
import { routeEdge } from "./route";

describe("er layout", () => {
  it("spreads 27 unconnected schemas into rows, not one column", async () => {
    const items = Array.from({ length: 27 }, (_, i) => ({ id: `s${i}`, w: 260, h: 90 }));
    const { pos } = await layoutEr(items, [], []);
    const xs = new Set([...pos.values()].map((p) => Math.round(p.x)));
    const ys = new Set([...pos.values()].map((p) => Math.round(p.y)));
    expect(xs.size).toBeGreaterThan(3);
    expect(ys.size).toBeGreaterThan(2);
    const maxX = Math.max(...[...pos.values()].map((p) => p.x));
    const maxY = Math.max(...[...pos.values()].map((p) => p.y));
    expect(maxX / maxY).toBeGreaterThan(0.8);
  });

  it("keeps boxes from overlapping", async () => {
    const items = [
      ...Array.from({ length: 12 }, (_, i) => ({ id: `t${i}`, w: 260, h: 140 + (i % 3) * 30 })),
    ];
    const edges = items.slice(1).map((it, i) => ({ id: `e${i}`, source: "t0", target: it.id }));
    const { pos } = await layoutEr(items, [], edges);
    const r = items.map((i) => ({
      ...(pos.get(i.id) as { x: number; y: number }),
      w: i.w,
      h: i.h,
    }));
    for (let i = 0; i < r.length; i++)
      for (let j = i + 1; j < r.length; j++) {
        const a = r[i];
        const b = r[j];
        const hit = a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
        expect(hit).toBe(false);
      }
  });
});

describe("er routing", () => {
  it("goes around a box in the way", () => {
    const box = { x: 100, y: 0, w: 100, h: 100 };
    const path = routeEdge({ x: 0, y: 50 }, 1, { x: 300, y: 50 }, -1, [box]);
    expect(path).not.toBeNull();
    for (let i = 1; i < (path?.length ?? 0); i++) {
      const p = (path ?? [])[i - 1];
      const q = (path ?? [])[i];
      const mx = (p.x + q.x) / 2;
      const my = (p.y + q.y) / 2;
      expect(mx > box.x && mx < box.x + box.w && my > box.y && my < box.y + box.h).toBe(false);
    }
  });
  it("is straight when nothing blocks", () => {
    const path = routeEdge({ x: 0, y: 50 }, 1, { x: 300, y: 50 }, -1, []);
    expect(path).toEqual([
      { x: 0, y: 50 },
      { x: 300, y: 50 },
    ]);
  });
});
