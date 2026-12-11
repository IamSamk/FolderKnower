import {
  Background,
  BackgroundVariant,
  type Edge,
  MiniMap,
  type Node,
  Panel,
  ReactFlow,
  ReactFlowProvider,
  useNodesState,
  useReactFlow,
} from "@xyflow/react";
import { ChevronsDownUp, ChevronsUpDown, Focus, Info, LayoutGrid, Search, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ZoomBar } from "../../canvas/Canvas";
import { useTheme } from "../../lib/themeMode";
import { useStore } from "../../store";
import { Detail } from "./Detail";
import { BoxesCtx, type ErEdgeData, erEdgeTypes } from "./edges";
import { type LItem, layoutEr } from "./layout";
import {
  buildErModel,
  type ErEntity,
  type ErField,
  type ErModel,
  type ErOptions,
  neighbourhood,
} from "./model";
import {
  CARD,
  type ErNodeData,
  entityHeight,
  erNodeTypes,
  type GroupData,
  KIND_COLOR,
  W,
} from "./nodes";
import type { Rect } from "./route";

type ColumnMode = "keys" | "columns";

type Saved = Record<string, { x: number; y: number }>;
const posKey = (root: string | null) => `fk.er.pos:${root ?? "-"}`;
function loadPos(root: string | null): Saved {
  try {
    return JSON.parse(localStorage.getItem(posKey(root)) ?? "{}") as Saved;
  } catch {
    return {};
  }
}

/** Absolute boxes of everything that is not a group container. */
function boxesOf(ns: Node[]): Rect[] {
  const byId = new Map(ns.map((n) => [n.id, n]));
  return ns
    .filter((n) => n.type !== "group")
    .map((n) => {
      const p = n.parentId ? byId.get(n.parentId) : undefined;
      return {
        x: n.position.x + (p?.position.x ?? 0),
        y: n.position.y + (p?.position.y ?? 0),
        w: Number(n.style?.width ?? W),
        h: Number(n.style?.height ?? 80),
      };
    });
}

function rowsOf(e: ErEntity, detail: ColumnMode): { rows: ErField[]; more: number } {
  const keys = e.fields.filter((f) => f.pk || f.fk);
  const rest = e.fields.filter((f) => !f.pk && !f.fk);
  const cap = detail === "keys" ? 14 : 18;
  const ordered =
    e.kind === "view"
      ? e.fields
      : detail === "keys"
        ? keys
        : [...keys.filter((f) => f.pk), ...keys.filter((f) => !f.pk), ...rest];
  const rows = ordered.slice(0, cap);
  return { rows, more: e.fields.length - rows.length };
}

function Inner() {
  const ix = useStore((s) => s.ix);
  const rf = useReactFlow();
  const dark = useTheme((s) => s.resolved === "dark");
  const storeSel = useStore((s) => s.selected);

  const hasObj = (ix?.g.dbObjects ?? []).length > 0;
  const schemasN = ix?.g.dataModels.filter((m) => m.kind === "schema").length ?? 0;
  const tablesN = ix?.g.dataModels.filter((m) => m.kind !== "schema").length ?? 0;
  const [opts, setOpts] = useState<ErOptions>({
    triggers: true,
    views: true,
    schemas: tablesN === 0 || schemasN <= 12,
  });
  const [detail, setDetail] = useState<ColumnMode>(tablesN > 30 ? "keys" : "columns");
  const [grouped, setGrouped] = useState(true);
  const [collapsed, setCollapsed] = useState<Set<string> | null>(null);
  const [focus, setFocus] = useState<{ id: string; hops: number } | null>(null);
  const [sel, setSel] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [legend, setLegend] = useState(false);
  const [nodes, setNodes, onNodesChange] = useNodesState<Node>([]);
  const [edges, setEdges] = useState<Edge[]>([]);
  const [boxes, setBoxes] = useState<Rect[]>([]);
  const [reflow, setReflow] = useState(0);
  const root = useStore((s) => s.root);
  const fit = useRef<string[] | null>(null);
  const seq = useRef(0);
  const search = useRef<HTMLInputElement>(null);

  const model: ErModel | null = useMemo(() => (ix ? buildErModel(ix, opts) : null), [ix, opts]);

  // Open on the entity another view pointed at.
  useEffect(() => {
    if (storeSel && model?.entities.has(storeSel)) setSel(storeSel);
  }, [storeSel, model]);

  // Big schemas open as a map of groups; small ones open fully expanded.
  const groupIds = model?.groups.map((g) => g.id) ?? [];
  const effCollapsed = useMemo(() => {
    if (collapsed) return collapsed;
    return new Set(model && model.counts.tables > 30 ? groupIds : []);
    // biome-ignore lint/correctness/useExhaustiveDependencies: groupIds derives from model
  }, [collapsed, model]);

  const toggle = useCallback(
    (id: string) => {
      setCollapsed((prev) => {
        const next = new Set(prev ?? effCollapsed);
        if (next.has(id)) {
          next.delete(id);
          fit.current = model?.groups.find((g) => g.id === id)?.members ?? null;
        } else {
          next.add(id);
          fit.current = null;
        }
        return next;
      });
    },
    [effCollapsed, model],
  );

  const matches = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q || !model) return null;
    const out = new Set<string>();
    for (const e of model.entities.values())
      if (
        e.name.toLowerCase().includes(q) ||
        e.fields.some((f) => f.name.toLowerCase().includes(q))
      )
        out.add(e.id);
    return out;
  }, [query, model]);

  // ---- structure + layout
  useEffect(() => {
    if (!model) return;
    const my = ++seq.current;
    const visible = focus ? neighbourhood(model, focus.id, focus.hops) : null;
    const useGroups = !focus && grouped && model.groups.length > 1;
    const items: LItem[] = [];
    const rep = new Map<string, string>(); // entity id -> node id that stands for it
    const dataOf = new Map<string, Node["data"]>();
    const typeOf = new Map<string, string>();
    const shown = new Map<string, Set<string>>();
    const groupsOpen: string[] = [];
    const chipsOf = (id: string) => {
      let triggers = 0;
      let views = 0;
      let routines = 0;
      for (const l of model.links) {
        if (l.kind === "fires" && l.from === id) triggers++;
        else if (l.kind === "reads" && l.from === id && model.entities.get(l.to)?.kind === "view")
          views++;
        else if (l.kind === "writes" && l.to === id) routines++;
      }
      return { triggers, views, routines };
    };
    const onToggle = toggle;
    for (const g of useGroups ? model.groups : []) {
      const members = g.members.map((m) => model.entities.get(m)).filter((e): e is ErEntity => !!e);
      if (effCollapsed.has(g.id)) {
        const tables = members.filter(
          (e) => e.kind === "table" || e.kind === "document" || e.kind === "schema",
        );
        const gd: GroupData = {
          g,
          tables: tables.length,
          views: members.filter((e) => e.kind === "view").length,
          extras: members.filter(
            (e) => e.kind === "trigger" || e.kind === "function" || e.kind === "procedure",
          ).length,
          names: [...tables].sort((a, b) => b.fields.length - a.fields.length).map((e) => e.name),
          links: g.links,
          collapsed: true,
          onToggle,
        };
        items.push({ id: g.id, w: CARD.w, h: CARD.h });
        dataOf.set(g.id, gd);
        typeOf.set(g.id, "card");
        for (const m of members) rep.set(m.id, g.id);
      } else {
        groupsOpen.push(g.id);
        const gd: GroupData = {
          g,
          tables: members.filter(
            (e) => e.kind === "table" || e.kind === "document" || e.kind === "schema",
          ).length,
          views: 0,
          extras: 0,
          names: [],
          links: g.links,
          collapsed: false,
          onToggle,
        };
        dataOf.set(g.id, gd);
        typeOf.set(g.id, "group");
      }
    }
    for (const e of model.entities.values()) {
      if (visible && !visible.has(e.id)) continue;
      if (rep.has(e.id)) continue;
      const { rows, more } = rowsOf(e, detail);
      const chips =
        e.kind === "table" || e.kind === "document" || e.kind === "schema"
          ? chipsOf(e.id)
          : { triggers: 0, views: 0, routines: 0 };
      const hasChips = chips.triggers + chips.views + chips.routines > 0;
      const routine = e.kind === "trigger" || e.kind === "function" || e.kind === "procedure";
      items.push({
        id: e.id,
        w: W,
        h: entityHeight(e, rows.length, more, hasChips),
        group: useGroups && groupsOpen.includes(e.group) ? e.group : undefined,
      });
      dataOf.set(e.id, { e, rows, more, chips } satisfies ErNodeData);
      typeOf.set(e.id, routine ? "routine" : "entity");
      shown.set(e.id, new Set(rows.map((r) => r.name)));
      rep.set(e.id, e.id);
    }
    // Links, with ends in collapsed groups folded into the group card.
    interface RawEdge {
      id: string;
      source: string;
      target: string;
      data: ErEdgeData;
      sh: string;
      th: string;
    }
    const raw: RawEdge[] = [];
    const fold = new Map<string, RawEdge>();
    for (const l of model.links) {
      const a = rep.get(l.from);
      const b = rep.get(l.to);
      if (!a || !b || a === b) continue;
      if (visible && (!visible.has(l.from) || !visible.has(l.to))) continue;
      const aCard = typeOf.get(a) === "card";
      const bCard = typeOf.get(b) === "card";
      if (aCard || bCard) {
        const key = `${a}>${b}`;
        const ex = fold.get(key);
        if (ex) ex.data.count = (ex.data.count ?? 0) + 1;
        else {
          const r: RawEdge = {
            id: `fold:${key}`,
            source: a,
            target: b,
            sh: "h",
            th: "h",
            data: { kind: "fk", fromEnd: "none", toEnd: "none", count: 1 },
          };
          fold.set(key, r);
          raw.push(r);
        }
        continue;
      }
      const sCol = l.fromCol && shown.get(a)?.has(l.fromCol) ? l.fromCol : "h";
      const tCol = l.toCol && shown.get(b)?.has(l.toCol) ? l.toCol : "h";
      raw.push({
        id: l.id,
        source: a,
        target: b,
        sh: sCol,
        th: tCol,
        data: { kind: l.kind, fromEnd: l.fromEnd, toEnd: l.toEnd, label: l.label ?? undefined },
      });
    }

    void layoutEr(
      items,
      groupsOpen,
      raw.map((r) => ({ id: r.id, source: r.source, target: r.target })),
    ).then(({ pos, size }) => {
      if (my !== seq.current) return;
      const abs = (id: string) => {
        const n = rfNodes.find((q) => q.id === id);
        const g = n?.parentId ? rfNodes.find((q) => q.id === n.parentId) : undefined;
        return {
          x: (n?.position.x ?? 0) + (g?.position.x ?? 0),
          y: (n?.position.y ?? 0) + (g?.position.y ?? 0),
        };
      };
      const saved = focus ? {} : loadPos(root);
      const rfNodes: Node[] = [];
      for (const g of groupsOpen) {
        const p = pos.get(g) ?? { x: 0, y: 0 };
        const s = size.get(g) ?? { w: 300, h: 200 };
        rfNodes.push({
          id: g,
          type: "group",
          position: saved[g] ?? p,
          data: dataOf.get(g) ?? {},
          style: { width: s.w, height: s.h },
          selectable: false,
          zIndex: 0,
        });
      }
      for (const it of items) {
        const isCard = typeOf.get(it.id) === "card";
        rfNodes.push({
          id: it.id,
          type: typeOf.get(it.id),
          position: saved[it.id] ?? pos.get(it.id) ?? { x: 0, y: 0 },
          data: dataOf.get(it.id) ?? {},
          ...(it.group ? { parentId: it.group } : {}),
          style: { width: it.w, height: it.h },
          zIndex: isCard ? 1 : 2,
        });
      }
      const rfEdges: Edge[] = raw.map((r) => {
        const sa = abs(r.source);
        const ta = abs(r.target);
        const sc = sa.x + W / 2;
        const tc = ta.x + W / 2;
        const apart = Math.abs(sc - tc) > W * 0.7;
        const [ss, ts] = !apart ? ["r", "r"] : sc <= tc ? ["r", "l"] : ["l", "r"];
        return {
          id: r.id,
          source: r.source,
          target: r.target,
          sourceHandle: `${r.sh}:${ss}`,
          targetHandle: `${r.th}:${ts}`,
          type: "er",
          data: r.data,
          zIndex: 1,
        };
      });
      setNodes(rfNodes);
      setBoxes(boxesOf(rfNodes));
      setEdges(rfEdges);
      const ids = fit.current;
      fit.current = null;
      requestAnimationFrame(() => {
        void rf.fitView({
          nodes: ids?.length
            ? ids.filter((i) => rfNodes.some((n) => n.id === i)).map((id) => ({ id }))
            : undefined,
          padding: 0.2,
          duration: 450,
          maxZoom: 1,
          minZoom: 0.05,
        });
      });
    });
  }, [model, focus, grouped, effCollapsed, detail, toggle, rf, root, reflow]);

  const onDragStop = useCallback(() => {
    if (focus) return;
    setNodes((ns) => {
      const out: Saved = {};
      for (const n of ns) out[n.id] = { x: Math.round(n.position.x), y: Math.round(n.position.y) };
      try {
        localStorage.setItem(posKey(root), JSON.stringify({ ...loadPos(root), ...out }));
      } catch {
        /* storage full or blocked: positions just won't persist */
      }
      setBoxes(boxesOf(ns));
      return ns;
    });
  }, [focus, root]);
  const resetLayout = useCallback(() => {
    try {
      localStorage.removeItem(posKey(root));
    } catch {
      /* ignore */
    }
    setReflow((n) => n + 1);
  }, [root]);

  // ---- selection and search styling (no relayout)
  const view = useMemo(() => {
    const live = sel && edges.some((e) => e.source === sel || e.target === sel) ? sel : sel;
    const near = new Set<string>();
    if (live) {
      near.add(live);
      for (const e of edges) {
        if (e.source === live) near.add(e.target);
        if (e.target === live) near.add(e.source);
      }
    }
    return {
      nodes: nodes.map((n) => {
        if (n.type === "group") return n;
        const dim =
          (live ? !near.has(n.id) : false) ||
          (matches ? !matches.has(n.id) && n.type !== "card" : false);
        const hot = n.id === live || (matches?.has(n.id) ?? false);
        return { ...n, selected: n.id === live, data: { ...n.data, dim, hot } };
      }),
      edges: edges.map((e) => {
        const d = e.data as ErEdgeData;
        const touches = live ? e.source === live || e.target === live : false;
        const dim = live
          ? !touches
          : matches
            ? !(matches.has(e.source) && matches.has(e.target))
            : false;
        return { ...e, data: { ...d, hot: touches, dim, showLabel: false } };
      }),
    };
  }, [nodes, edges, sel, matches]);

  // ---- keys
  useEffect(() => {
    const k = (ev: KeyboardEvent) => {
      const tag = (ev.target as HTMLElement).tagName;
      if (ev.key === "/" && tag !== "INPUT") {
        ev.preventDefault();
        search.current?.focus();
      } else if (ev.key === "Escape") {
        if (query) setQuery("");
        else if (focus) setFocus(null);
        else setSel(null);
        (ev.target as HTMLElement).blur?.();
      } else if ((ev.key === "f" || ev.key === "F") && tag !== "INPUT" && sel) {
        setFocus({ id: sel, hops: 1 });
      }
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [query, focus, sel]);

  const jump = useCallback(
    (id: string) => {
      if (!model) return;
      const e = model.entities.get(id);
      if (!e) return;
      setSel(id);
      if (focus && !neighbourhood(model, focus.id, focus.hops).has(id)) setFocus(null);
      if (effCollapsed.has(e.group)) {
        fit.current = [id];
        setCollapsed((prev) => {
          const n = new Set(prev ?? effCollapsed);
          n.delete(e.group);
          return n;
        });
        return;
      }
      void rf.fitView({ nodes: [{ id }], duration: 500, maxZoom: 1.05, padding: 0.5 });
    },
    [model, focus, effCollapsed, rf],
  );

  if (!ix || !model) return null;
  const c = model.counts;
  const selEntity = sel ? model.entities.get(sel) : undefined;
  const grouping = !focus && grouped && model.groups.length > 1;
  const empty = model.entities.size === 0;

  return (
    <div className="er-wrap">
      <div className="er-canvas">
        <BoxesCtx.Provider value={boxes}>
          <ReactFlow
            nodes={view.nodes}
            edges={view.edges}
            nodeTypes={erNodeTypes}
            edgeTypes={erEdgeTypes}
            nodesConnectable={false}
            onNodesChange={onNodesChange}
            onNodeDragStop={onDragStop}
            nodeDragThreshold={3}
            minZoom={0.04}
            maxZoom={2.2}
            zoomOnDoubleClick={false}
            proOptions={{ hideAttribution: true }}
            onNodeClick={(_, n) => {
              if (n.type === "card") {
                toggle(n.id);
                return;
              }
              if (n.type === "group") return;
              setSel(n.id);
            }}
            onNodeDoubleClick={(_, n) => {
              if (n.type !== "card" && n.type !== "group") setFocus({ id: n.id, hops: 1 });
            }}
            onPaneClick={() => setSel(null)}
          >
            <Background
              variant={BackgroundVariant.Dots}
              gap={24}
              size={1.2}
              color={dark ? "oklch(36.0% 0.070 286)" : "oklch(83.0% 0.027 279)"}
            />
            <MiniMap
              pannable
              zoomable
              position="bottom-left"
              className="ak-minimap"
              bgColor={dark ? "oklch(28.4% 0.068 284)" : "oklch(100.0% 0.000 0)"}
              maskColor={dark ? "rgba(20,19,38,0.7)" : "rgba(238,240,247,0.7)"}
              nodeColor={(n) =>
                n.type === "group"
                  ? "transparent"
                  : n.type === "card"
                    ? "oklch(79.8% 0.023 277)"
                    : KIND_COLOR[(n.data as { e?: ErEntity }).e?.kind ?? "table"]
              }
              nodeStrokeWidth={0}
            />
            <ZoomBar />
            <Panel position="top-left" className="er-bar">
              <div className="er-bar-row">
                <label className="er-search">
                  <Search size={14} strokeWidth={2.4} />
                  <input
                    ref={search}
                    value={query}
                    placeholder="Find a table or column  ( / )"
                    onChange={(e) => setQuery(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" && matches?.size) jump([...matches][0]);
                    }}
                  />
                  {query && (
                    <button type="button" aria-label="Clear search" onClick={() => setQuery("")}>
                      <X size={13} strokeWidth={2.6} />
                    </button>
                  )}
                </label>
                <span className="er-count">
                  {c.tables} tables
                  {c.schemas ? ` · ${c.schemas} app schemas` : ""}
                  {c.views ? ` · ${c.views} views` : ""}
                  {c.triggers ? ` · ${c.triggers} triggers` : ""}
                  {c.routines ? ` · ${c.routines} routines` : ""}
                  {` · ${c.fks} keys`}
                </span>
              </div>
              <div className="er-bar-row">
                <div className="ak-seg" role="group" aria-label="Columns shown">
                  <button
                    type="button"
                    className={detail === "keys" ? "on" : ""}
                    onClick={() => setDetail("keys")}
                  >
                    Keys only
                  </button>
                  <button
                    type="button"
                    className={detail === "columns" ? "on" : ""}
                    onClick={() => setDetail("columns")}
                  >
                    All columns
                  </button>
                </div>
                {hasObj && (
                  <>
                    <Toggle
                      on={opts.triggers}
                      onClick={() => setOpts((o) => ({ ...o, triggers: !o.triggers }))}
                      label="Triggers and routines"
                    />
                    <Toggle
                      on={opts.views}
                      onClick={() => setOpts((o) => ({ ...o, views: !o.views }))}
                      label="Views"
                    />
                  </>
                )}
                {schemasN > 0 && tablesN > 0 && (
                  <Toggle
                    on={opts.schemas}
                    onClick={() => setOpts((o) => ({ ...o, schemas: !o.schemas }))}
                    label="App schemas"
                  />
                )}
                {model.groups.length > 1 && !focus && (
                  <>
                    <Toggle on={grouped} onClick={() => setGrouped((v) => !v)} label="Groups" />
                    {grouped && (
                      <button
                        type="button"
                        className="er-pill"
                        onClick={() => {
                          const all = effCollapsed.size < model.groups.length;
                          setCollapsed(new Set(all ? model.groups.map((g) => g.id) : []));
                          fit.current = null;
                        }}
                      >
                        {effCollapsed.size < model.groups.length ? (
                          <ChevronsDownUp size={13} strokeWidth={2.4} />
                        ) : (
                          <ChevronsUpDown size={13} strokeWidth={2.4} />
                        )}
                        {effCollapsed.size < model.groups.length ? "Collapse all" : "Expand all"}
                      </button>
                    )}
                  </>
                )}
                {!focus && (
                  <button
                    type="button"
                    className="er-pill"
                    title="Tidy: forget dragged positions and lay everything out again"
                    onClick={resetLayout}
                  >
                    <LayoutGrid size={13} strokeWidth={2.4} />
                    Tidy up
                  </button>
                )}
              </div>
              {focus && (
                <div className="er-bar-row er-focus">
                  <Focus size={14} strokeWidth={2.4} />
                  <span>
                    Focus on <b>{model.entities.get(focus.id)?.name}</b>
                  </span>
                  <div className="ak-seg" role="group" aria-label="Hops">
                    {[1, 2, 3].map((h) => (
                      <button
                        key={h}
                        type="button"
                        className={focus.hops === h ? "on" : ""}
                        onClick={() => setFocus({ ...focus, hops: h })}
                      >
                        {h} hop{h > 1 ? "s" : ""}
                      </button>
                    ))}
                  </div>
                  <button type="button" className="er-pill" onClick={() => setFocus(null)}>
                    <X size={13} strokeWidth={2.6} /> Show all (Esc)
                  </button>
                </div>
              )}
            </Panel>
            <Panel position="bottom-right" className="er-legend-wrap" style={{ marginBottom: 56 }}>
              <button type="button" className="er-pill" onClick={() => setLegend((v) => !v)}>
                <Info size={13} strokeWidth={2.4} /> Legend
              </button>
              {legend && <Legend />}
            </Panel>
            {empty && (
              <Panel position="top-center">
                <div className="er-empty">Nothing to draw with these filters.</div>
              </Panel>
            )}
          </ReactFlow>
        </BoxesCtx.Provider>
      </div>
      <aside className="er-detail">
        {selEntity ? (
          <Detail
            model={model}
            entity={selEntity}
            onPick={jump}
            onFocus={(id) => setFocus({ id, hops: 1 })}
          />
        ) : (
          <Hint model={model} grouping={grouping} />
        )}
      </aside>
    </div>
  );
}

function Toggle({ on, onClick, label }: { on: boolean; onClick: () => void; label: string }) {
  return (
    <button
      type="button"
      className={`er-pill er-toggle ${on ? "on" : ""}`}
      aria-pressed={on}
      onClick={onClick}
    >
      {label}
    </button>
  );
}

function Hint({ model, grouping }: { model: ErModel; grouping: boolean }) {
  return (
    <div className="er-hint">
      <h3>Data map</h3>
      <p>
        Each box is a table. A line joins a foreign key column to the key it points at. Click a box
        to read how it connects. Double-click to see only what touches it.
      </p>
      {grouping && <p>Tables are grouped by how they link. Click a group card to open it.</p>}
      {(model.counts.triggers > 0 || model.counts.routines > 0) && (
        <p>
          Yellow boxes are triggers and stored procedures. They show what fires them and which
          tables they change.
        </p>
      )}
    </div>
  );
}

function Legend() {
  const ends: { k: string; t: string }[] = [
    { k: "one", t: "exactly one" },
    { k: "zeroOne", t: "zero or one" },
    { k: "many", t: "one or more" },
    { k: "zeroMany", t: "zero or more" },
  ];
  return (
    <div className="er-legend">
      {ends.map((e) => (
        <div key={e.k} className="er-legend-row">
          <svg width="46" height="18" viewBox="0 0 46 18" aria-hidden="true">
            <line x1="0" y1="9" x2="46" y2="9" stroke="currentColor" strokeWidth="1.6" />
            <g
              transform="translate(46,9) scale(-1,1)"
              stroke="currentColor"
              strokeWidth="1.6"
              fill="none"
            >
              {e.k === "one" && <path d="M8 -6V6M13 -6V6" />}
              {e.k === "zeroOne" && (
                <>
                  <path d="M8 -6V6" />
                  <circle cx="16" r="4" fill="var(--surface)" />
                </>
              )}
              {e.k === "many" && <path d="M14 0L0 -7M14 0L0 7M18 -6V6" />}
              {e.k === "zeroMany" && (
                <>
                  <path d="M14 0L0 -7M14 0L0 7" />
                  <circle cx="22" r="4" fill="var(--surface)" />
                </>
              )}
            </g>
          </svg>
          <span>{e.t}</span>
        </div>
      ))}
      <div className="er-legend-row">
        <svg width="46" height="18" aria-hidden="true">
          <line
            x1="0"
            y1="9"
            x2="46"
            y2="9"
            stroke="currentColor"
            strokeWidth="1.6"
            strokeDasharray="2 5"
          />
        </svg>
        <span>trigger fires / runs</span>
      </div>
      <div className="er-legend-row">
        <svg width="46" height="18" aria-hidden="true">
          <line
            x1="0"
            y1="9"
            x2="46"
            y2="9"
            stroke="currentColor"
            strokeWidth="1.6"
            strokeDasharray="6 5"
          />
        </svg>
        <span>feeds a view or reads</span>
      </div>
    </div>
  );
}

export function DataErView() {
  return (
    <ReactFlowProvider>
      <Inner />
    </ReactFlowProvider>
  );
}
