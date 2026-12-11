import {
  BaseEdge,
  EdgeLabelRenderer,
  type EdgeProps,
  getBezierPath,
  useViewport,
} from "@xyflow/react";
import { useStore } from "../store";
import type { FlowEdgeData } from "./build";

export function FlowEdge(props: EdgeProps) {
  const { id, sourceX, sourceY, targetX, targetY, sourcePosition, targetPosition, selected } =
    props;
  const data = props.data as FlowEdgeData | undefined;
  // zoomed out, labels pile on top of each other: show them when zoomed in or selected
  const { zoom } = useViewport();
  const travelling = useStore((s) => s.travelling === id);
  const [path, lx, ly] = getBezierPath({
    sourceX,
    sourceY,
    targetX,
    targetY,
    sourcePosition,
    targetPosition,
    curvature: 0.32,
  });
  const kind = data?.kind ?? "call";
  const color = data?.color ?? "oklch(55.2% 0.014 286)";
  const dim = (data as { dim?: boolean } | undefined)?.dim;
  const routeHot = (data as { routeHot?: boolean } | undefined)?.routeHot;
  const strong = kind === "http" || kind === "sql" || !!routeHot;
  const width = Math.min(2 + Math.log2((data?.count ?? 1) + 1) * 0.9, 6) + (strong ? 1.2 : 0);
  return (
    <>
      <BaseEdge
        id={id}
        path={path}
        className={`ak-edge ak-edge-${kind} ${selected ? "ak-edge-selected" : ""}`}
        style={{
          stroke: color,
          strokeWidth: width,
          opacity: dim ? 0.12 : kind === "import" ? 0.7 : 1,
        }}
        interactionWidth={18}
      />
      {strong && !dim && (
        <path
          d={path}
          className="ak-edge-flow"
          style={{ strokeWidth: Math.max(width - 1, 2) }}
          fill="none"
        />
      )}
      {travelling && (
        <g>
          <circle
            r={13}
            fill="oklch(90.9% 0.163 97)"
            stroke="oklch(24.6% 0.047 286)"
            strokeWidth={2.5}
          >
            <animateMotion
              dur="0.7s"
              repeatCount="1"
              path={path}
              fill="freeze"
              keyPoints="0;1"
              keyTimes="0;1"
              calcMode="spline"
              keySplines="0.4 0 0.2 1"
            />
          </circle>
          <circle r={4} fill="oklch(24.6% 0.047 286)">
            <animateMotion
              dur="0.7s"
              repeatCount="1"
              path={path}
              fill="freeze"
              keyPoints="0;1"
              keyTimes="0;1"
              calcMode="spline"
              keySplines="0.4 0 0.2 1"
            />
          </circle>
        </g>
      )}
      {data?.label && !dim && (selected || travelling || zoom >= 0.7) && (
        <EdgeLabelRenderer>
          <div
            className="ak-edge-label nodrag nopan"
            style={{
              transform: `translate(-50%, -50%) translate(${lx}px, ${ly}px)`,
              borderColor: color,
              color,
            }}
          >
            {data.label}
          </div>
        </EdgeLabelRenderer>
      )}
    </>
  );
}

export const edgeTypes = { flow: FlowEdge };
