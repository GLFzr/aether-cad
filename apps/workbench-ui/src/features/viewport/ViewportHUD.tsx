/**
 * AETHER-CAD · ViewportHUD (WP-G3)
 * ============================================================================
 * The industrial CAD viewport chrome, rebuilt on the G0 design system:
 *
 *   top-left      view label (view + projection)
 *   top-centre    tool hint / command prompt
 *   top-right     ViewCube (6 faces + 8 corners)
 *   bottom-left   tool + display-style + filter + fit + grid + projection
 *   bottom-right  axis triad + performance HUD (frame ms / triangles / step)
 *   bottom/top    honest warning chips (mesh fallback, section ≈, legacy zebra)
 *
 * Rules
 *  - chrome lives only in the corners/edges (model centre stays clear),
 *  - no fake indicators: stats are the values the engine actually measured,
 *    WebGL absence is stated, section says "可视裁剪（近似）", measurement says
 *    "网格精度",
 *  - no React state writes from the render loop: this component reads the store
 *    which `Viewport3D` samples at ~4 Hz.
 * ============================================================================
 */

import { useMemo } from "react";
import {
  BoxSelect,
  Cuboid,
  Eraser,
  Grid3x3,
  Maximize2,
  MousePointer2,
  Ruler,
  Scissors,
} from "lucide-react";
import {
  Button,
  Icon,
  SegmentedControl,
  SliderField,
  StatusPill,
  ToggleButton,
  cn,
} from "../../components/primitives";
import { formatNumber } from "../../lib/format";
import { useCadStore } from "../../store/cadStore";
import { useViewportStore } from "../../store/viewportStore";
import {
  DISPLAY_STYLES,
  DISPLAY_STYLE_DESCRIPTORS,
  PROJECTION_LABELS,
  SELECTION_FILTER_LABELS,
  STANDARD_VIEW_DIRECTIONS,
  STANDARD_VIEW_LABELS_ZH,
  VIEWPORT_COPY,
  type CornerView,
  type DisplayStyle,
  type SelectionFilter,
  type StandardView,
  type ViewportCommandId,
} from "./types";
import { TOOL_DEFINITIONS } from "./engine/ToolRegistry";
import { directionToAngles, type Vec3Tuple } from "../../lib/viewportMath";
import { projectAxisDirections } from "./viewCubeMath";
import { runViewportCommand, type ViewportCommandHandlers } from "./viewportCommands";
import { ViewCube } from "./ViewCube";

/** Props for {@link ViewportHUD}. */
export interface ViewportHUDProps {
  readonly className?: string;
  /** e.g. "3/4" — step index inside the constructive timeline. */
  readonly stepLabel?: string;
  /** Show the "retry binary mesh" affordance (mesh fell back to JSON). */
  readonly showMeshRetry?: boolean;
  readonly onRetryMesh?: () => void;
  /** Override the command dispatcher (tests / G2 wiring). */
  readonly onCommand?: (id: ViewportCommandId) => void;
  /** Corner-view selection from the ViewCube. */
  readonly onSelectCorner?: (corner: CornerView, direction: Vec3Tuple) => void;
  /** Corner-view via command handlers (G2 integration). */
  readonly commandHandlers?: ViewportCommandHandlers;
}

const DEFAULT_ISO_ANGLES = directionToAngles(STANDARD_VIEW_DIRECTIONS.iso);

const SECTION_SLIDER_FALLBACK_MIN = 0;
const SECTION_SLIDER_FALLBACK_MAX = 300;

/** Industrial viewport chrome (corner-anchored, pointer-transparent shell). */
export function ViewportHUD({
  className,
  stepLabel,
  showMeshRetry = false,
  onRetryMesh,
  onCommand,
  onSelectCorner,
}: ViewportHUDProps) {
  const displayStyle = useViewportStore((state) => state.displayStyle);
  const projection = useViewportStore((state) => state.projection);
  const viewLabel = useViewportStore((state) => state.viewLabel);
  const tool = useViewportStore((state) => state.tool);
  const section = useViewportStore((state) => state.section);
  const showViewCube = useViewportStore((state) => state.showViewCube);
  const showGrid = useViewportStore((state) => state.showGrid);
  const selectionFilter = useViewportStore((state) => state.selectionFilter);
  const selectionStats = useViewportStore((state) => state.selectionStats);
  const stats = useViewportStore((state) => state.stats);
  const meshWarnings = useViewportStore((state) => state.meshWarnings);
  const webglAvailable = useViewportStore((state) => state.webglAvailable);
  const cameraSnapshot = useViewportStore((state) => state.cameraSnapshot);
  const activeStep = useCadStore((state) => state.steps[state.activeStepIndex]);

  const dispatch = (id: ViewportCommandId): void => {
    if (onCommand) onCommand(id);
    else runViewportCommand(id);
  };

  const orientation = cameraSnapshot?.state ?? {
    ...DEFAULT_ISO_ANGLES,
    radius: 1,
    target: [0, 0, 0] as Vec3Tuple,
  };

  const viewText =
    viewLabel === "custom" ? "自定义视图" : STANDARD_VIEW_LABELS_ZH[viewLabel];

  const sectionRange = useMemo(() => {
    if (!activeStep) {
      return { min: SECTION_SLIDER_FALLBACK_MIN, max: SECTION_SLIDER_FALLBACK_MAX };
    }
    const axisIndex = section.axis === "x" ? 0 : section.axis === "y" ? 1 : 2;
    const minimum = activeStep.bbox_min_mm[axisIndex];
    const maximum = activeStep.bbox_max_mm[axisIndex];
    const span = Math.max(maximum - minimum, 1);
    return {
      min: Math.min(minimum - span * 0.1, minimum),
      max: Math.max(maximum + span * 0.1, maximum),
    };
  }, [activeStep, section.axis]);

  const displayOptions = DISPLAY_STYLES.map((style) => ({
    value: style,
    label: DISPLAY_STYLE_DESCRIPTORS[style].labelZh,
    title: DISPLAY_STYLE_DESCRIPTORS[style].honestyNote ?? DISPLAY_STYLE_DESCRIPTORS[style].labelZh,
  }));

  const filterOptions: Array<{ value: SelectionFilter; label: string }> = (
    ["all", "face", "edge"] as const
  ).map((value) => ({ value, label: SELECTION_FILTER_LABELS[value] }));

  const warnings = meshWarnings.filter((warning) => warning.length > 0);

  return (
    <div
      className={cn("pointer-events-none absolute inset-0 z-10 select-none", className)}
      data-testid="viewport-hud"
      data-webgl={webglAvailable ? "true" : "false"}
    >
      {/* ── top-left: view label ─────────────────────────────────────────── */}
      <div className="absolute left-2 top-2 flex items-center gap-1">
        <button
          type="button"
          data-testid="viewport-view-label"
          data-view={viewLabel}
          data-projection={projection}
          title={`${viewText} · ${PROJECTION_LABELS[projection]}（⇧P 切换投影）`}
          onClick={() => dispatch("projection.toggle")}
          className={cn(
            "pointer-events-auto inline-flex h-control-sm items-center gap-1 rounded-chip px-1.5",
            "bg-surface-1/90 font-mono text-caption text-ink-2 shadow-control ring-1 ring-inset ring-border",
            "hover:bg-fill-hover hover:text-ink"
          )}
        >
          <span className="text-ink">{viewText}</span>
          <span className="text-ink-3">·</span>
          <span>{PROJECTION_LABELS[projection]}</span>
        </button>
      </div>

      {/* ── top-centre: tool hint + warnings ─────────────────────────────── */}
      <div className="absolute left-1/2 top-2 flex max-w-[min(52%,520px)] -translate-x-1/2 flex-col items-center gap-1">
        <div
          data-testid="viewport-tool-hint"
          data-tool={tool}
          className={cn(
            "pointer-events-none max-w-full truncate rounded-chip bg-surface-1/85 px-2 py-0.5",
            "font-ui text-caption text-ink-2 shadow-control ring-1 ring-inset ring-border"
          )}
          title={TOOL_DEFINITIONS[tool].hintZh}
        >
          {TOOL_DEFINITIONS[tool].hintZh}
        </div>
        {warnings.length > 0 ? (
          <div
            data-testid="viewport-warnings"
            className="flex max-h-24 flex-col items-center gap-1 overflow-hidden"
          >
            {warnings.map((warning) => (
              <StatusPill key={warning} status="degraded" text={warning} compact className="max-w-full" />
            ))}
            {showMeshRetry && onRetryMesh ? (
              <span className="pointer-events-auto" data-testid="viewport-mesh-retry">
                <Button size="sm" variant="secondary" onClick={onRetryMesh}>
                  {VIEWPORT_COPY.retry}
                </Button>
              </span>
            ) : null}
          </div>
        ) : null}
      </div>

      {/* ── top-right: ViewCube ──────────────────────────────────────────── */}
      {showViewCube ? (
        <div className="absolute right-2 top-2">
          <ViewCube
            theta={orientation.theta}
            phi={orientation.phi}
            activeView={viewLabel}
            onSelectView={(view: StandardView) => dispatch(`view.${view}` as ViewportCommandId)}
            onSelectCorner={(corner, direction) => {
              if (onSelectCorner) onSelectCorner(corner, direction);
              else dispatch("view.iso");
            }}
          />
        </div>
      ) : null}

      {/* ── bottom-left: toolbar ─────────────────────────────────────────── */}
      {/*
       * The viewport command line (WP-G2) is docked at the bottom-left of the
       * same region and paints above the HUD (z 20 vs 10). Without the offset
       * the 22px command line covers this toolbar and every tool button became
       * unclickable (W9 / A4 P1-1: 17 controls hit `line-editor-input`).
       * The shell sets `--viewport-line-editor-offset`; standalone usage keeps
       * the original 0.5rem.
       */}
      <div className="absolute bottom-[var(--viewport-line-editor-offset,0.5rem)] left-2 flex max-w-[calc(100%-136px)] flex-col gap-1">        {section.enabled ? (
          <div
            data-testid="viewport-section-panel"
            className={cn(
              "pointer-events-auto flex items-center gap-2 rounded-panel bg-surface-1/92 px-2 py-1",
              "shadow-panel ring-1 ring-inset ring-border"
            )}
          >
            <span data-testid="viewport-section-disclaimer">
              <StatusPill
                status="degraded"
                text={VIEWPORT_COPY.sectionDisclaimer}
                detail={VIEWPORT_COPY.sectionDisclaimerDetail}
                compact
              />
            </span>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => dispatch("section.axis.next")}
              title="切换剖切轴（Z/X/Y）"
            >
              {section.axis.toUpperCase()} 轴
            </Button>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => dispatch("section.flip")}
              title="翻转保留侧（Shift+X）"
            >
              翻转
            </Button>
            <SliderField
              ariaLabel="剖切深度（近似）"
              value={section.value}
              onChange={(value) => useViewportStore.getState().setSection({ value })}
              min={sectionRange.min}
              max={sectionRange.max}
              step={0.1}
              precision={2}
              unit="mm"
              showValue
              className="w-44"
            />
          </div>
        ) : null}

        <div
          data-testid="viewport-toolbar"
          className={cn(
            "pointer-events-auto flex flex-wrap items-center gap-1 rounded-panel bg-surface-1/92 p-1",
            "shadow-panel ring-1 ring-inset ring-border"
          )}
        >
          <span className="mx-0.5 h-4 w-px bg-separator" aria-hidden="true" />
          <ToggleButton
            iconOnly
            size="sm"
            icon={MousePointer2}
            label="选择工具"
            pressed={tool === "select"}
            onPressedChange={() => dispatch("tool.select")}
            title="选择（点击面/边）"
          />
          <ToggleButton
            iconOnly
            size="sm"
            icon={Ruler}
            label="测量工具：两点距离（网格精度）"
            pressed={tool === "measure"}
            onPressedChange={() => (tool === "measure" ? dispatch("tool.select") : dispatch("tool.measure"))}
            title="测量：点选 2 点测距离（网格精度）"
          />
          <ToggleButton
            iconOnly
            size="sm"
            icon={Scissors}
            label="剖切工具（近似）"
            pressed={tool === "section"}
            onPressedChange={() => (tool === "section" ? dispatch("tool.select") : dispatch("tool.section"))}
            title="可视裁剪（近似）：拖动调整深度"
          />
          <span className="mx-0.5 h-4 w-px bg-separator" aria-hidden="true" />

          <button
            type="button"
            aria-label={`${VIEWPORT_COPY.fitLabel} (F)`}
            title={`${VIEWPORT_COPY.fitLabel} (F)`}
            onClick={() => dispatch("fit")}
            className={cn(
              "hit-area inline-flex h-control-sm w-control-sm items-center justify-center rounded-control",
              "text-ink-2 hover:bg-fill-hover hover:text-ink"
            )}
          >
            <Icon icon={Maximize2} size={16} />
          </button>
          <ToggleButton
            iconOnly
            size="sm"
            icon={Grid3x3}
            label="显示网格 (G)"
            title="显示网格 (G)"
            pressed={showGrid}
            onPressedChange={() => dispatch("grid.toggle")}
          />
          <ToggleButton
            iconOnly
            size="sm"
            icon={Cuboid}
            label={`投影：${PROJECTION_LABELS[projection]} (⇧P)`}
            title={`投影：${PROJECTION_LABELS[projection]} (⇧P)`}
            pressed={projection === "orthographic"}
            onPressedChange={() => dispatch("projection.toggle")}
          />

          <span className="mx-0.5 h-4 w-px bg-separator" aria-hidden="true" />
          <div data-testid="viewport-display-style" className="min-w-0">
            <SegmentedControl<DisplayStyle>
              size="sm"
              ariaLabel="显示样式"
              value={displayStyle}
              options={displayOptions}
              onChange={(style) => dispatch(`display.${style}` as ViewportCommandId)}
            />
          </div>
          <span className="mx-0.5 h-4 w-px bg-separator" aria-hidden="true" />
          <div data-testid="viewport-selection-filter" title="选择过滤：面 / 边 / 全部">
            <SegmentedControl<SelectionFilter>
              size="sm"
              ariaLabel="选择过滤"
              value={selectionFilter}
              options={filterOptions}
              onChange={(filter) => useViewportStore.getState().setSelectionFilter(filter)}
            />
          </div>
          {selectionStats.faces + selectionStats.edges > 0 ? (
            <button
              type="button"
              aria-label={VIEWPORT_COPY.clearSelection}
              title={VIEWPORT_COPY.clearSelection}
              onClick={() => dispatch("selection.clear")}
              className={cn(
                "hit-area inline-flex h-control-sm w-control-sm items-center justify-center rounded-control",
                "text-ink-2 hover:bg-fill-hover hover:text-ink"
              )}
            >
              <Icon icon={Eraser} size={16} />
            </button>
          ) : null}
        </div>
      </div>

      {/* ── bottom-right: triad + perf HUD ───────────────────────────────── */}
      <div className="absolute bottom-2 right-2 flex flex-col items-end gap-1">
        <Triad theta={orientation.theta} phi={orientation.phi} />
        <div
          data-testid="viewport-stats"
          title={
            webglAvailable
              ? `帧时间 ${formatNumber(stats.frameMs, 2)} ms · 三角形 ${stats.triangles} · 绘制调用 ${stats.calls} · 已渲染 ${stats.frames} 帧`
              : VIEWPORT_COPY.webglUnavailableTitle
          }
          className={cn(
            "inline-flex h-4 items-center gap-1 rounded-chip bg-surface-1/85 px-1.5",
            "font-mono text-caption2 text-ink-2 ring-1 ring-inset ring-border"
          )}
        >
          {webglAvailable ? (
            <>
              <span className="text-status-green" aria-hidden="true">
                ●
              </span>
              <span>{formatNumber(stats.frameMs, 1)} ms</span>
              <span className="text-ink-4">·</span>
              <span>{formatTriangleCount(stats.triangles)} tri</span>
              <span className="text-ink-4">·</span>
              <span>{stats.calls} calls</span>
            </>
          ) : (
            <span className="text-status-orange">WebGL 不可用（降级）</span>
          )}
        </div>
        <div className="flex items-center gap-1">
          <span
            data-testid="viewport-selection"
            className="rounded-chip bg-surface-1/80 px-1.5 font-mono text-caption2 text-ink-3 ring-1 ring-inset ring-border"
          >
            {selectionStats.faces} 面 · {selectionStats.edges} 边
          </span>
          {stepLabel ? (
            <span
              data-testid="viewport-step"
              className="rounded-chip bg-surface-1/80 px-1.5 font-mono text-caption2 text-ink-3 ring-1 ring-inset ring-border"
            >
              步 {stepLabel}
            </span>
          ) : null}
        </div>
        <div className="pointer-events-none flex items-center gap-1 text-caption2 text-ink-4">
          <Icon icon={BoxSelect} size={16} className="opacity-60" />
          <span>网格精度测量 · 剖面为近似</span>
        </div>
      </div>
    </div>
  );
}

/* ==========================================================================
 * Triad
 * ========================================================================== */

const AXIS_CLASSES = {
  x: { stroke: "stroke-status-red", fill: "fill-status-red" },
  y: { stroke: "stroke-status-green", fill: "fill-status-green" },
  z: { stroke: "stroke-accent", fill: "fill-accent" },
} as const;

/** 44px axis triad in the bottom-right corner (clicking is a G2 extension). */
function Triad({ theta, phi }: { theta: number; phi: number }) {
  const size = 44;
  const centre = size / 2;
  const axes = useMemo(
    () => projectAxisDirections(theta, phi, 14).sort((left, right) => left.depth - right.depth),
    [theta, phi]
  );
  return (
    <svg
      width={size}
      height={size}
      viewBox={`0 0 ${size} ${size}`}
      role="img"
      aria-label={VIEWPORT_COPY.triadLabel}
      data-testid="viewport-triad"
      className="pointer-events-none drop-shadow-sm"
    >
      {axes.map(({ axis, x, y }) => {
        const classes = AXIS_CLASSES[axis];
        return (
          <g key={axis}>
            <line
              x1={centre}
              y1={centre}
              x2={centre + x}
              y2={centre + y}
              strokeWidth={1.5}
              strokeLinecap="round"
              className={classes.stroke}
            />
            <text
              x={centre + x * 1.24}
              y={centre + y * 1.24}
              textAnchor="middle"
              dominantBaseline="central"
              className={cn("pointer-events-none text-caption2", classes.fill)}
            >
              {axis.toUpperCase()}
            </text>
          </g>
        );
      })}
      <circle cx={centre} cy={centre} r={1.6} className="fill-ink-3" />
    </svg>
  );
}

/* ==========================================================================
 * Helpers
 * ========================================================================== */

function formatTriangleCount(triangles: number): string {
  if (!Number.isFinite(triangles) || triangles <= 0) return "0";
  if (triangles >= 1_000_000) return `${formatNumber(triangles / 1_000_000, 1)}M`;
  if (triangles >= 1000) return `${formatNumber(triangles / 1000, 1)}k`;
  return String(Math.round(triangles));
}
