// ELK layered layout per connected component, then shelf-packed into a wide, roughly
// screen-shaped sheet so unrelated schemas spread out instead of stacking in one column.

import ELK from "elkjs/lib/elk.bundled.js";

const elk = new ELK();

export interface LItem {
  id: string;
  w: number;
  h: number;
  /** Expanded group that contains this item, if any. */
  group?: string;
}
export interface LOut {
  /** Item positions are relative to their group; groups are absolute. */
  pos: Map<string, { x: number; y: number }>;
  size: Map<string, { w: number; h: number }>;
}

const GAP = 88;
const ASPECT = 1.8;

const OPTIONS = {
  "elk.algorithm": "layered",
  "elk.direction": "RIGHT",
  "elk.hierarchyHandling": "INCLUDE_CHILDREN",
  "elk.spacing.nodeNode": "56",
  "elk.layered.spacing.nodeNodeBetweenLayers": "150",
  "elk.layered.spacing.edgeNodeBetweenLayers": "40",
  "elk.layered.spacing.edgeEdgeBetweenLayers": "20",
  "elk.layered.nodePlacement.strategy": "NETWORK_SIMPLEX",
  "elk.layered.crossingMinimization.strategy": "LAYER_SWEEP",
  "elk.layered.considerModelOrder.strategy": "NODES_AND_EDGES",
  "elk.randomSeed": "1",
};

interface Bag {
  id: string;
  w?: number;
  h?: number;
  group?: boolean;
}

export async function layoutEr(
  items: LItem[],
  groups: string[],
  edges: { id: string; source: string; target: string }[],
): Promise<LOut> {
  const ids = new Set(items.map((i) => i.id));
  const groupSet = new Set(groups);
  const top = (i: LItem) => (i.group && groupSet.has(i.group) ? i.group : i.id);
  const unitOf = new Map<string, string>();
  for (const i of items) unitOf.set(i.id, top(i));

  // Top-level units: open groups and loose items.
  const units: Bag[] = [
    ...groups.map((g) => ({ id: g, group: true })),
    ...items.filter((i) => top(i) === i.id).map((i) => ({ id: i.id, w: i.w, h: i.h })),
  ];
  const parent = new Map(units.map((u) => [u.id, u.id]));
  const find = (x: string): string => {
    let r = x;
    while (parent.get(r) !== r) r = parent.get(r) as string;
    parent.set(x, r);
    return r;
  };
  const live = edges.filter(
    (e) => ids.has(e.source) && ids.has(e.target) && unitOf.get(e.source) !== unitOf.get(e.target),
  );
  // Edges that stay inside one group still matter for that group's inner layout.
  const inner = edges.filter(
    (e) =>
      ids.has(e.source) &&
      ids.has(e.target) &&
      e.source !== e.target &&
      unitOf.get(e.source) === unitOf.get(e.target),
  );
  for (const e of live) {
    const a = find(unitOf.get(e.source) as string);
    const b = find(unitOf.get(e.target) as string);
    if (a !== b) parent.set(a, b);
  }
  const comps = new Map<string, Bag[]>();
  for (const u of units) {
    const r = find(u.id);
    comps.set(r, [...(comps.get(r) ?? []), u]);
  }

  const pos = new Map<string, { x: number; y: number }>();
  const size = new Map<string, { w: number; h: number }>();
  const leaf = (i: LItem) => ({ id: i.id, width: i.w, height: i.h });

  interface Placed {
    w: number;
    h: number;
    // top-level offsets inside this component, plus every nested position.
    tops: Map<string, { x: number; y: number }>;
    nested: Map<string, { x: number; y: number }>;
    sizes: Map<string, { w: number; h: number }>;
  }
  const placed: Placed[] = [];

  for (const members of comps.values()) {
    const memberIds = new Set(members.map((m) => m.id));
    const single = members.length === 1 ? members[0] : null;
    if (single && !single.group) {
      placed.push({
        w: single.w ?? 0,
        h: single.h ?? 0,
        tops: new Map([[single.id, { x: 0, y: 0 }]]),
        nested: new Map(),
        sizes: new Map([[single.id, { w: single.w ?? 0, h: single.h ?? 0 }]]),
      });
      continue;
    }
    const mine = (i: LItem) => memberIds.has(top(i));
    const graph = {
      id: "root",
      layoutOptions: OPTIONS,
      children: [
        ...members
          .filter((m) => m.group)
          .map((m) => ({
            id: m.id,
            layoutOptions: { "elk.padding": "[top=60,left=28,bottom=28,right=28]" },
            children: items.filter((i) => i.group === m.id).map(leaf),
          })),
        ...items.filter((i) => top(i) === i.id && mine(i)).map(leaf),
      ],
      edges: [...live, ...inner]
        .filter((e) => memberIds.has(unitOf.get(e.source) as string))
        .map((e) => ({ id: e.id, sources: [e.source], targets: [e.target] })),
    };
    const res = (await elk.layout(graph)) as {
      width?: number;
      height?: number;
      children?: {
        id: string;
        x?: number;
        y?: number;
        width?: number;
        height?: number;
        children?: unknown[];
      }[];
    };
    const p: Placed = {
      w: res.width ?? 0,
      h: res.height ?? 0,
      tops: new Map(),
      nested: new Map(),
      sizes: new Map(),
    };
    for (const c of res.children ?? []) {
      p.tops.set(c.id, { x: c.x ?? 0, y: c.y ?? 0 });
      p.sizes.set(c.id, { w: c.width ?? 0, h: c.height ?? 0 });
      for (const k of (c.children ?? []) as (typeof c)[]) {
        p.nested.set(k.id, { x: k.x ?? 0, y: k.y ?? 0 });
        p.sizes.set(k.id, { w: k.width ?? 0, h: k.height ?? 0 });
      }
    }
    placed.push(p);
  }

  // Shelf-pack: biggest first, rows wrapped near a screen-like aspect ratio.
  placed.sort((a, b) => b.w * b.h - a.w * a.h);
  const area = placed.reduce((s, p) => s + (p.w + GAP) * (p.h + GAP), 0);
  const maxW = placed.reduce((m, p) => Math.max(m, p.w), 0);
  const rowW = Math.max(maxW, Math.sqrt(area * ASPECT));
  let x = 0;
  let y = 0;
  let rowH = 0;
  for (const p of placed) {
    if (x > 0 && x + p.w > rowW) {
      x = 0;
      y += rowH + GAP;
      rowH = 0;
    }
    for (const [id, o] of p.tops) pos.set(id, { x: x + o.x, y: y + o.y });
    for (const [id, o] of p.nested) pos.set(id, o);
    for (const [id, s] of p.sizes) size.set(id, s);
    x += p.w + GAP;
    rowH = Math.max(rowH, p.h);
  }
  return { pos, size };
}
