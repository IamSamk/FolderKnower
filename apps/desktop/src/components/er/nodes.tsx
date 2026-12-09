import { Handle, type NodeProps, Position } from "@xyflow/react";
import {
  ChevronsDownUp,
  ChevronsUpDown,
  Cog,
  Eye,
  FileJson,
  KeyRound,
  Link2,
  SquareFunction,
  Table2,
  Zap,
} from "lucide-react";
import type { EntityKind, ErEntity, ErField, ErGroup } from "./model";

export const HEAD = 40;
export const ROW = 24;
export const MORE = 22;
export const FOOT = 30;
export const W = 256;
export const ROUTINE_H = 74;
export const CARD = { w: 272, h: 132 };

export const KIND_COLOR: Record<EntityKind, string> = {
  table: "oklch(80.0% 0.110 162)",
  document: "oklch(80.0% 0.110 162)",
  schema: "oklch(82.0% 0.090 294)",
  view: "oklch(82.0% 0.090 232)",
  trigger: "oklch(88.0% 0.140 90)",
  function: "oklch(88.0% 0.140 90)",
  procedure: "oklch(88.0% 0.140 90)",
};

export const KIND_LABEL: Record<EntityKind, string> = {
  table: "table",
  document: "collection",
  schema: "app schema",
  view: "view",
  trigger: "trigger",
  function: "function",
  procedure: "procedure",
};

export function KindIcon({ kind, size = 14 }: { kind: EntityKind; size?: number }) {
  const p = { size, strokeWidth: 2.3 };
  switch (kind) {
    case "view":
      return <Eye {...p} />;
    case "trigger":
      return <Zap {...p} />;
    case "function":
      return <SquareFunction {...p} />;
    case "procedure":
      return <Cog {...p} />;
    case "schema":
      return <FileJson {...p} />;
    default:
      return <Table2 {...p} />;
  }
}

export interface ErNodeData {
  e: ErEntity;
  rows: ErField[];
  more: number;
  chips: { triggers: number; views: number; routines: number };
  dim?: boolean;
  hot?: boolean;
  focus?: boolean;
  [k: string]: unknown;
}

export function entityHeight(e: ErEntity, rows: number, more: number, chips: boolean): number {
  if (e.kind === "trigger" || e.kind === "function" || e.kind === "procedure") return ROUTINE_H;
  return HEAD + 2 + rows * ROW + (more ? MORE : 0) + (chips ? FOOT : 0);
}

function Pair({ id, top }: { id: string; top?: string }) {
  const style = { top: top ?? "50%" };
  return (
    <>
      {([Position.Left, Position.Right] as const).map((pos) => {
        const hid = `${id}:${pos === Position.Left ? "l" : "r"}`;
        return (
          <span key={hid}>
            <Handle
              id={hid}
              type="source"
              position={pos}
              className="er-handle"
              style={style}
              isConnectable={false}
            />
            <Handle
              id={hid}
              type="target"
              position={pos}
              className="er-handle"
              style={style}
              isConnectable={false}
            />
          </span>
        );
      })}
    </>
  );
}

function Shell({
  d,
  selected,
  kind,
  children,
}: {
  d: ErNodeData;
  selected?: boolean;
  kind: EntityKind;
  children: React.ReactNode;
}) {
  return (
    <div
      className={`er-node er-${kind} ${selected ? "er-selected" : ""} ${d.hot ? "er-hot" : ""} ${d.dim ? "er-dim" : ""}`}
      style={{ ["--c" as string]: KIND_COLOR[kind], width: W }}
    >
      {children}
    </div>
  );
}

export function EntityNode({ data, selected }: NodeProps) {
  const d = data as ErNodeData;
  const e = d.e;
  const chips = d.chips;
  const hasChips = chips.triggers + chips.views + chips.routines > 0;
  return (
    <Shell d={d} selected={selected} kind={e.kind}>
      <div className="er-head" style={{ height: HEAD }}>
        <Pair id="h" />
        <KindIcon kind={e.kind} />
        <span className="er-name">{e.name}</span>
        <span className="er-tag">{e.kind === "view" ? "view" : e.framework}</span>
      </div>
      <ul>
        {d.rows.map((f) => (
          <li
            key={f.name}
            className={`er-row ${f.pk ? "pk" : ""} ${f.fk ? "fk" : ""}`}
            style={{ height: ROW }}
          >
            <Pair id={f.name} />
            <span className="er-ico">
              {f.pk ? (
                <KeyRound size={12} strokeWidth={2.5} />
              ) : f.fk ? (
                <Link2 size={12} strokeWidth={2.5} />
              ) : null}
            </span>
            <span className="er-col">{f.name}</span>
            <span className="er-ty">
              {f.type?.toLowerCase() ?? ""}
              {f.nullable ? "?" : ""}
            </span>
            {f.unique && !f.pk && <span className="er-uq">UQ</span>}
          </li>
        ))}
        {d.more > 0 && (
          <li className="er-more" style={{ height: MORE }}>
            +{d.more} more column{d.more > 1 ? "s" : ""}
          </li>
        )}
      </ul>
      {hasChips && (
        <div className="er-foot" style={{ height: FOOT }}>
          {chips.triggers > 0 && (
            <span>
              <Zap size={11} strokeWidth={2.5} /> {chips.triggers} trigger
              {chips.triggers > 1 ? "s" : ""}
            </span>
          )}
          {chips.routines > 0 && (
            <span>
              <Cog size={11} strokeWidth={2.5} /> {chips.routines} routine
              {chips.routines > 1 ? "s" : ""}
            </span>
          )}
          {chips.views > 0 && (
            <span>
              <Eye size={11} strokeWidth={2.5} /> {chips.views} view{chips.views > 1 ? "s" : ""}
            </span>
          )}
        </div>
      )}
    </Shell>
  );
}

export function RoutineNode({ data, selected }: NodeProps) {
  const d = data as ErNodeData;
  const e = d.e;
  const o = e.obj;
  const sub =
    e.kind === "trigger"
      ? [
          o?.source
            ? o.source === "sqlalchemy"
              ? "sqlalchemy event"
              : `${o.source} signal`
            : null,
          o?.timing,
          (o?.events ?? []).join(" / "),
          o?.level === "STATEMENT" ? "per statement" : "per row",
        ]
          .filter(Boolean)
          .join(" · ")
          .toLowerCase()
      : e.kind === "function"
        ? "stored function"
        : "stored procedure";
  return (
    <Shell d={d} selected={selected} kind={e.kind}>
      <div className="er-head er-head-sm" style={{ height: 34 }}>
        <Pair id="h" />
        <KindIcon kind={e.kind} />
        <span className="er-name">{e.name}</span>
      </div>
      <div className="er-routine-body">
        <div className="er-sub">{sub}</div>
        <div className="er-sub2">
          {o && (o.writes ?? []).length > 0 ? `writes ${(o.writes ?? []).length}` : ""}
          {o && (o.writes ?? []).length > 0 && (o.reads ?? []).length > 0 ? " · " : ""}
          {o && (o.reads ?? []).length > 0 ? `reads ${(o.reads ?? []).length}` : ""}
          {o?.canReject ? " · can reject" : ""}
        </div>
      </div>
    </Shell>
  );
}

export interface GroupData {
  g: ErGroup;
  tables: number;
  views: number;
  extras: number;
  names: string[];
  links: number;
  collapsed: boolean;
  dim?: boolean;
  onToggle: (id: string) => void;
  [k: string]: unknown;
}

export function GroupBox({ data }: NodeProps) {
  const d = data as GroupData;
  return (
    <div className="er-group">
      <div className="er-group-head">
        <span className="er-group-name">{d.g.name}</span>
        <span className="er-group-n">{d.tables} tables</span>
        <button
          type="button"
          className="er-collapse nodrag"
          aria-label={`Collapse ${d.g.name}`}
          onClick={() => d.onToggle(d.g.id)}
        >
          <ChevronsDownUp size={14} strokeWidth={2.4} />
        </button>
      </div>
    </div>
  );
}

export function GroupCard({ data }: NodeProps) {
  const d = data as GroupData;
  return (
    <button
      type="button"
      className={`er-card nodrag ${d.dim ? "er-dim" : ""}`}
      style={{ width: CARD.w, height: CARD.h }}
      onClick={() => d.onToggle(d.g.id)}
      aria-label={`Expand ${d.g.name}`}
    >
      <Pair id="h" />
      <div className="er-card-head">
        <span className="er-group-name">{d.g.name}</span>
        <ChevronsUpDown size={15} strokeWidth={2.4} />
      </div>
      <div className="er-card-stats">
        {d.tables} tables
        {d.views > 0 ? ` · ${d.views} views` : ""}
        {d.extras > 0 ? ` · ${d.extras} triggers and routines` : ""}
      </div>
      <div className="er-card-names">
        {d.names.slice(0, 5).join(" · ")}
        {d.names.length > 5 ? ` · +${d.names.length - 5}` : ""}
      </div>
    </button>
  );
}

export const erNodeTypes = {
  entity: EntityNode,
  routine: RoutineNode,
  group: GroupBox,
  card: GroupCard,
};
