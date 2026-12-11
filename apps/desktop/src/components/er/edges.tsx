import {
  BaseEdge,
  EdgeLabelRenderer,
  type EdgeProps,
  getSmoothStepPath,
  Position,
} from "@xyflow/react";
import { createContext, useContext, useMemo } from "react";
import type { End, LinkKind } from "./model";
import { type Rect, roundedPath, routeEdge } from "./route";

/** Committed table boxes (absolute), so edges can route around them. */
export const BoxesCtx = createContext<Rect[]>([]);

export interface ErEdgeData {
  kind: LinkKind;
  fromEnd: End;
  toEnd: End;
  label?: string;
  /** Number of links this line stands for (collapsed groups). */
  count?: number;
  hot?: boolean;
  dim?: boolean;
  showLabel?: boolean;
  [k: string]: unknown;
}

/** Crow's-foot ends. `d` is +1 when the line leaves the node to the right, -1 to the left. */
function Mark({
  x,
  y,
  d,
  end,
  color,
}: {
  x: number;
  y: number;
  d: 1 | -1;
  end: End;
  color: string;
}) {
  const bar = (u: number) => <line x1={x + d * u} y1={y - 6} x2={x + d * u} y2={y + 6} />;
  const foot = (
    <>
      <line x1={x + d * 14} y1={y} x2={x} y2={y - 7} />
      <line x1={x + d * 14} y1={y} x2={x} y2={y + 7} />
    </>
  );
  const ring = (u: number) => <circle cx={x + d * u} cy={y} r={4} className="er-ring" />;
  return (
    <g stroke={color} strokeWidth={1.7} fill="none" strokeLinecap="round">
      {end === "one" && (
        <>
          {bar(8)}
          {bar(13)}
        </>
      )}
      {end === "zeroOne" && (
        <>
          {bar(8)}
          {ring(16)}
        </>
      )}
      {end === "many" && (
        <>
          {foot}
          {bar(18)}
        </>
      )}
      {end === "zeroMany" && (
        <>
          {foot}
          {ring(22)}
        </>
      )}
    </g>
  );
}

const dir = (p: Position): 1 | -1 => (p === Position.Right ? 1 : -1);

export function ErEdge(props: EdgeProps) {
  const { id, sourceX, sourceY, targetX, targetY, sourcePosition, targetPosition, selected } =
    props;
  const data = props.data as ErEdgeData;
  const boxes = useContext(BoxesCtx);
  const routed = useMemo(() => {
    if (!boxes.length) return null;
    const pts = routeEdge(
      { x: sourceX, y: sourceY },
      dir(sourcePosition),
      { x: targetX, y: targetY },
      dir(targetPosition),
      boxes,
    );
    return pts ? roundedPath(pts) : null;
  }, [boxes, sourceX, sourceY, targetX, targetY, sourcePosition, targetPosition]);
  const [smooth, sx, sy] = getSmoothStepPath({
    sourceX,
    sourceY,
    targetX,
    targetY,
    sourcePosition,
    targetPosition,
    borderRadius: 12,
    offset: 26,
  });
  const path = routed?.d ?? smooth;
  const lx = routed?.mid.x ?? sx;
  const ly = routed?.mid.y ?? sy;
  const hot = data.hot || selected;
  const kind = data.kind;
  const color = hot ? "var(--accent)" : "var(--er-line)";
  const dash =
    kind === "reads"
      ? "6 5"
      : kind === "fires" || kind === "runs"
        ? "2 5"
        : kind === "mirror"
          ? "1 6"
          : undefined;
  const width = kind === "fk" ? 1.7 : 1.5;
  return (
    <>
      <BaseEdge
        id={id}
        path={path}
        interactionWidth={16}
        style={{
          stroke: color,
          strokeWidth: hot ? width + 0.8 : width,
          strokeDasharray: dash,
          opacity: data.dim ? 0.1 : 1,
          transition: "opacity .25s var(--ease), stroke .2s",
        }}
      />
      {kind === "writes" && !data.dim && (
        <polygon
          points="0,-5 9,0 0,5"
          fill={color}
          transform={`translate(${targetX - dir(targetPosition) * 9},${targetY}) rotate(${targetPosition === Position.Left ? 0 : 180})`}
        />
      )}
      {!data.dim && data.fromEnd !== "none" && (
        <Mark x={sourceX} y={sourceY} d={dir(sourcePosition)} end={data.fromEnd} color={color} />
      )}
      {!data.dim && data.toEnd !== "none" && (
        <Mark x={targetX} y={targetY} d={dir(targetPosition)} end={data.toEnd} color={color} />
      )}
      {(data.count || (data.label && (selected || data.showLabel))) && !data.dim && (
        <EdgeLabelRenderer>
          <div
            className="er-edge-label nodrag nopan"
            style={{ transform: `translate(-50%,-50%) translate(${lx}px,${ly}px)` }}
          >
            {data.count ? `${data.count} link${data.count > 1 ? "s" : ""}` : data.label}
          </div>
        </EdgeLabelRenderer>
      )}
    </>
  );
}

export const erEdgeTypes = { er: ErEdge };
