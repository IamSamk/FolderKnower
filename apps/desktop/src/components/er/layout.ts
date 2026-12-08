// ELK layered layout with optional group containers (compound nodes).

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

export async function layoutEr(
  items: LItem[],
  groups: string[],
  edges: { id: string; source: string; target: string }[],
): Promise<LOut> {
  const ids = new Set(items.map((i) => i.id));
  const leaf = (i: LItem) => ({ id: i.id, width: i.w, height: i.h });
  const graph = {
    id: "root",
    layoutOptions: {
      "elk.algorithm": "layered",
      "elk.direction": "RIGHT",
      "elk.hierarchyHandling": "INCLUDE_CHILDREN",
      "elk.spacing.nodeNode": "36",
      "elk.layered.spacing.nodeNodeBetweenLayers": "96",
      "elk.layered.spacing.edgeNodeBetweenLayers": "24",
      "elk.layered.nodePlacement.strategy": "NETWORK_SIMPLEX",
      "elk.layered.crossingMinimization.strategy": "LAYER_SWEEP",
      "elk.layered.considerModelOrder.strategy": "NODES_AND_EDGES",
      "elk.separateConnectedComponents": "true",
      "elk.spacing.componentComponent": "64",
      "elk.randomSeed": "1",
    },
    children: [
      ...groups.map((g) => ({
        id: g,
        layoutOptions: { "elk.padding": "[top=52,left=20,bottom=20,right=20]" },
        children: items.filter((i) => i.group === g).map(leaf),
      })),
      ...items.filter((i) => !i.group || !groups.includes(i.group)).map(leaf),
    ],
    edges: edges
      .filter((e) => ids.has(e.source) && ids.has(e.target) && e.source !== e.target)
      .map((e) => ({ id: e.id, sources: [e.source], targets: [e.target] })),
  };
  const res = await elk.layout(graph);
  const pos = new Map<string, { x: number; y: number }>();
  const size = new Map<string, { w: number; h: number }>();
  const walk = (n: {
    id: string;
    x?: number;
    y?: number;
    width?: number;
    height?: number;
    children?: unknown[];
  }) => {
    if (n.id !== "root") {
      pos.set(n.id, { x: n.x ?? 0, y: n.y ?? 0 });
      size.set(n.id, { w: n.width ?? 0, h: n.height ?? 0 });
    }
    for (const c of (n.children ?? []) as (typeof n)[]) walk(c);
  };
  walk(res as never);
  return { pos, size };
}
