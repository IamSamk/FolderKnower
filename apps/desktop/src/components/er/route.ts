// Orthogonal edge routing around table boxes: A* over the grid formed by the (inflated)
// box borders, with a bend penalty, so lines slide between boxes instead of across their text.

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}
export interface Pt {
  x: number;
  y: number;
}

const PAD = 10;
const STUB = 24;
const BEND = 36;

class Heap {
  private a: { k: number; v: number }[] = [];
  get size() {
    return this.a.length;
  }
  push(v: number, k: number) {
    const a = this.a;
    a.push({ k, v });
    let i = a.length - 1;
    while (i > 0) {
      const p = (i - 1) >> 1;
      if (a[p].k <= a[i].k) break;
      [a[p], a[i]] = [a[i], a[p]];
      i = p;
    }
  }
  pop(): number {
    const a = this.a;
    const top = a[0].v;
    const last = a.pop() as { k: number; v: number };
    if (a.length) {
      a[0] = last;
      let i = 0;
      for (;;) {
        const l = 2 * i + 1;
        const r = l + 1;
        let m = i;
        if (l < a.length && a[l].k < a[m].k) m = l;
        if (r < a.length && a[r].k < a[m].k) m = r;
        if (m === i) break;
        [a[m], a[i]] = [a[i], a[m]];
        i = m;
      }
    }
    return top;
  }
}

const inside = (r: Rect, x: number, y: number) =>
  x > r.x && x < r.x + r.w && y > r.y && y < r.y + r.h;

/** Route from `s` leaving horizontally (dirS = +1 right, -1 left) to `t`. Null when no clear path. */
export function routeEdge(s: Pt, dirS: 1 | -1, t: Pt, dirT: 1 | -1, boxes: Rect[]): Pt[] | null {
  const a: Pt = { x: s.x + dirS * STUB, y: s.y };
  const b: Pt = { x: t.x + dirT * STUB, y: t.y };
  const lo = { x: Math.min(a.x, b.x) - 160, y: Math.min(a.y, b.y) - 160 };
  const hi = { x: Math.max(a.x, b.x) + 160, y: Math.max(a.y, b.y) + 160 };
  const obs: Rect[] = [];
  for (const r of boxes) {
    if (r.x + r.w < lo.x || r.x > hi.x || r.y + r.h < lo.y || r.y > hi.y) continue;
    obs.push({ x: r.x - PAD, y: r.y - PAD, w: r.w + PAD * 2, h: r.h + PAD * 2 });
  }
  if (obs.length > 70) return null;
  const xset = new Set<number>([a.x, b.x]);
  const yset = new Set<number>([a.y, b.y]);
  for (const r of obs) {
    xset.add(r.x);
    xset.add(r.x + r.w);
    yset.add(r.y);
    yset.add(r.y + r.h);
  }
  const xs = [...xset].sort((p, q) => p - q);
  const ys = [...yset].sort((p, q) => p - q);
  const nx = xs.length;
  const ny = ys.length;
  const xi = new Map(xs.map((v, i) => [v, i]));
  const yi = new Map(ys.map((v, i) => [v, i]));
  const blocked = (x1: number, y1: number, x2: number, y2: number) => {
    const mx = (x1 + x2) / 2;
    const my = (y1 + y2) / 2;
    for (const r of obs) if (inside(r, mx, my)) return true;
    return false;
  };
  const start = (xi.get(a.x) as number) * ny + (yi.get(a.y) as number);
  const goal = (xi.get(b.x) as number) * ny + (yi.get(b.y) as number);
  // state = cell*3 + dir (0 horizontal, 1 vertical, 2 start)
  const dist = new Map<number, number>();
  const prev = new Map<number, number>();
  const heap = new Heap();
  const h = (c: number) => Math.abs(xs[Math.floor(c / ny)] - b.x) + Math.abs(ys[c % ny] - b.y);
  dist.set(start * 3 + 2, 0);
  heap.push(start * 3 + 2, h(start));
  let end = -1;
  let guard = 0;
  while (heap.size && guard++ < 60000) {
    const st = heap.pop();
    const c = Math.floor(st / 3);
    const d = st % 3;
    const g = dist.get(st) as number;
    if (c === goal) {
      end = st;
      break;
    }
    const cx = Math.floor(c / ny);
    const cy = c % ny;
    const moves: [number, number, number][] = [
      [1, 0, 0],
      [-1, 0, 0],
      [0, 1, 1],
      [0, -1, 1],
    ];
    for (const [dx, dy, nd] of moves) {
      const ox = cx + dx;
      const oy = cy + dy;
      if (ox < 0 || oy < 0 || ox >= nx || oy >= ny) continue;
      if (blocked(xs[cx], ys[cy], xs[ox], ys[oy])) continue;
      const len = Math.abs(xs[ox] - xs[cx]) + Math.abs(ys[oy] - ys[cy]);
      const ng = g + len + (d !== 2 && d !== nd ? BEND : 0);
      const ns = (ox * ny + oy) * 3 + nd;
      if (ng < (dist.get(ns) ?? Number.POSITIVE_INFINITY)) {
        dist.set(ns, ng);
        prev.set(ns, st);
        heap.push(ns, ng + h(ox * ny + oy));
      }
    }
  }
  if (end < 0) return null;
  const pts: Pt[] = [];
  for (let st: number | undefined = end; st !== undefined; st = prev.get(st)) {
    const c = Math.floor(st / 3);
    pts.push({ x: xs[Math.floor(c / ny)], y: ys[c % ny] });
  }
  pts.reverse();
  // drop collinear points
  const out: Pt[] = [s];
  const all = [...pts, t];
  for (let i = 0; i < all.length; i++) {
    const p = all[i];
    const q = out[out.length - 1];
    if (p.x === q.x && p.y === q.y) continue;
    const n = all[i + 1];
    if (n && ((q.x === p.x && p.x === n.x) || (q.y === p.y && p.y === n.y))) continue;
    out.push(p);
  }
  return out;
}

/** Polyline to an SVG path with rounded corners, plus the midpoint of its longest run. */
export function roundedPath(pts: Pt[], r = 9): { d: string; mid: Pt } {
  let d = `M ${pts[0].x} ${pts[0].y}`;
  let best = 0;
  let mid = pts[0];
  for (let i = 1; i < pts.length; i++) {
    const p = pts[i - 1];
    const q = pts[i];
    const len = Math.abs(q.x - p.x) + Math.abs(q.y - p.y);
    if (len > best) {
      best = len;
      mid = { x: (p.x + q.x) / 2, y: (p.y + q.y) / 2 };
    }
    const n = pts[i + 1];
    if (!n) {
      d += ` L ${q.x} ${q.y}`;
      continue;
    }
    const l1 = len;
    const l2 = Math.abs(n.x - q.x) + Math.abs(n.y - q.y);
    const rr = Math.min(r, l1 / 2, l2 / 2);
    const ux = Math.sign(q.x - p.x);
    const uy = Math.sign(q.y - p.y);
    const vx = Math.sign(n.x - q.x);
    const vy = Math.sign(n.y - q.y);
    d += ` L ${q.x - ux * rr} ${q.y - uy * rr} Q ${q.x} ${q.y} ${q.x + vx * rr} ${q.y + vy * rr}`;
  }
  return { d, mid };
}

export { STUB };
