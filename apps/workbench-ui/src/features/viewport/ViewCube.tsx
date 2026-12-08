/**
 * AETHER-CAD · ViewCube (WP-G3)
 * ============================================================================
 * SVG ViewCube chrome: six clickable faces + eight corner handles, projected
 * from the live camera orientation by `viewCubeMath` (no CSS-3D quirks, fully
 * testable in jsdom). Clicking a face aligns the camera to that standard view;
 * clicking a corner aligns to the diagonal view. Transitions are animated by
 * the camera controller (180 ms, reduced-motion aware).
 * ============================================================================
 */

import { useMemo, type KeyboardEvent } from "react";
import { cn } from "../../components/primitives";
import {
  STANDARD_VIEW_DIRECTIONS,
  type StandardView,
  type Vec3Tuple,
} from "../../lib/viewportMath";
import {
  CORNER_VIEW_DIRECTIONS,
  STANDARD_VIEW_LABELS_ZH,
  type CornerView,
  type ViewLabel,
} from "./types";
import { cornerLabelZh, projectViewCube } from "./viewCubeMath";

/** Single-character face labels (fit inside a 96px cube). */
const FACE_TEXT: Readonly<Record<StandardView, string>> = {
  front: "前",
  back: "后",
  left: "左",
  right: "右",
  top: "顶",
  bottom: "底",
  iso: "轴",
};

/** Props for {@link ViewCube}. */
export interface ViewCubeProps {
  /** Orbit azimuth (radians, Z-up convention). */
  readonly theta: number;
  /** Orbit polar angle (radians). */
  readonly phi: number;
  readonly size?: number;
  /** Current view label, so the matching face can be highlighted. */
  readonly activeView?: ViewLabel;
  readonly onSelectView?: (view: StandardView) => void;
  readonly onSelectCorner?: (corner: CornerView, direction: Vec3Tuple) => void;
  readonly className?: string;
}

/** Projected, clickable ViewCube. */
export function ViewCube({
  theta,
  phi,
  size = 96,
  activeView,
  onSelectView,
  onSelectCorner,
  className,
}: ViewCubeProps) {
  const projection = useMemo(() => projectViewCube(theta, phi, size), [theta, phi, size]);

  const activateWithKeyboard = (event: KeyboardEvent<SVGElement>, run: () => void): void => {
    if (event.key === "Enter" || event.key === " " || event.key === "Spacebar") {
      event.preventDefault();
      run();
    }
  };

  return (
    <div
      role="group"
      aria-label="视图立方 (ViewCube)"
      data-testid="viewcube"
      data-visible-faces={projection.faces.filter((face) => face.visible).length}
      className={cn("pointer-events-auto select-none", className)}
      style={{ width: size, height: size }}
    >
      <svg
        width={size}
        height={size}
        viewBox={`0 0 ${size} ${size}`}
        className="overflow-visible"
        aria-hidden="false"
      >
        {projection.faces.map((face) => {
          const active = activeView === face.id;
          const points = face.polygon.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
          return (
            <g
              key={face.id}
              role="button"
              tabIndex={0}
              aria-label={`${STANDARD_VIEW_LABELS_ZH[face.id]}（标准视图）`}
              data-testid={`viewcube-face-${face.id}`}
              data-face={face.id}
              data-visible={face.visible ? "true" : "false"}
              className={cn(
                "cursor-pointer outline-none focus-visible:opacity-80",
                face.visible ? "" : "opacity-40"
              )}
              onClick={() => onSelectView?.(face.id)}
              onKeyDown={(event) => activateWithKeyboard(event, () => onSelectView?.(face.id))}
            >
              <polygon
                points={points}
                strokeWidth={1}
                strokeLinejoin="round"
                className={cn(
                  "transition-colors duration-fast",
                  active
                    ? "fill-accent/25 stroke-accent"
                    : face.visible
                      ? "fill-surface-2 stroke-border-strong"
                      : "fill-surface-3 stroke-separator"
                )}
              />
              {face.visible ? (
                <text
                  x={face.labelPoint[0]}
                  y={face.labelPoint[1]}
                  textAnchor="middle"
                  dominantBaseline="central"
                  className="pointer-events-none fill-ink-2 text-caption2"
                >
                  {FACE_TEXT[face.id]}
                </text>
              ) : null}
            </g>
          );
        })}

        {projection.corners.map((corner) => (
          <circle
            key={corner.id}
            role="button"
            tabIndex={0}
            aria-label={`${corner.label}角视图`}
            data-testid={`viewcube-corner-${corner.id}`}
            data-corner={corner.id}
            cx={corner.x}
            cy={corner.y}
            r={corner.visible ? 3 : 2}
            className={cn(
              "cursor-pointer outline-none transition-colors duration-fast",
              corner.visible ? "fill-accent hover:fill-accent/80" : "fill-ink-4 opacity-40"
            )}
            onClick={() => onSelectCorner?.(corner.id, CORNER_VIEW_DIRECTIONS[corner.id])}
            onKeyDown={(event) =>
              activateWithKeyboard(event, () =>
                onSelectCorner?.(corner.id, CORNER_VIEW_DIRECTIONS[corner.id])
              )
            }
          >
            <title>{corner.label}</title>
          </circle>
        ))}
      </svg>
      <span className="sr-only">
        视图立方：六个标准视图面与八个角视图，用于快速对齐相机；也可用 1–7 快捷键。
      </span>
      <span className="hidden" data-testid="viewcube-standard-direction">
        {STANDARD_VIEW_DIRECTIONS.iso.join(",")}
      </span>
    </div>
  );
}

/** Convenience: ViewCube corner ids in display order (used by tests/menus). */
export const VIEW_CUBE_CORNERS: readonly CornerView[] = Object.keys(
  CORNER_VIEW_DIRECTIONS
) as CornerView[];

/** Corner label helper re-export (feature consumers). */
export { cornerLabelZh };
