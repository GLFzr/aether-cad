/**
 * AETHER-CAD · Viewport3D (WP-G3)
 * ============================================================================
 * React mount point of the rewritten 3D viewport.
 *
 * Responsibilities (deliberately thin):
 *  - mount an engine into a container div (`SceneManager` owns the canvas),
 *  - bridge `cadStore` (mesh / selection / section / anchors) into the engine
 *    with **fine-grained selectors + imperative subscriptions** (hover never
 *    re-renders this component, let alone recreate the renderer),
 *  - sample engine stats/camera at ~4 Hz into `viewportStore` for the HUD,
 *  - render the HUD + honest fallbacks (no geometry / no WebGL / mesh fallback),
 *  - expose the keyboard command table and the right-click menu.
 *
 * It never calls `new THREE.WebGLRenderer`: that lives behind `SceneManager`'s
 * injectable `RendererFactory` (see engine/types.ts).
 * ============================================================================
 */

import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import {
  EmptyState,
  ErrorState,
  Skeleton,
  Spinner,
  cn,
} from "../../components/primitives";
import { OverlayPortal } from "../../components/primitives/overlayLayer";
import type { ThemeName } from "../../design/tokens";
import { formatLengthMm } from "../../lib/format";
import { resolveMeshSource } from "../../lib/meshSource";
import { useCadStore } from "../../store/cadStore";
import { useViewportStore } from "../../store/viewportStore";
import { legacyZebraMapping } from "./engine/Materials";
import type { RendererFactory, FrameScheduler } from "./engine/types";
import { ViewportEngine } from "./engine/ViewportEngine";
import { ViewportHUD } from "./ViewportHUD";
import {
  contextMenuItems,
  matchViewportKey,
  registerViewportCommandHandlers,
  runViewportCommand,
} from "./viewportCommands";
import {
  VIEWPORT_COPY,
  type CornerView,
  type DisplayStyle,
  type ViewportContextMenuItem,
} from "./types";
import type { Vec3Tuple } from "../../lib/viewportMath";

/** Props for {@link Viewport3D}. */
export interface Viewport3DProps {
  readonly className?: string;
  /** Force a theme; defaults to `<html data-theme>` (design token source). */
  readonly theme?: ThemeName;
  /** Injection seam (tests / future WebGPU): the only way a renderer is made. */
  readonly rendererFactory?: RendererFactory;
  /** Injection seam for deterministic tests; defaults to requestAnimationFrame. */
  readonly scheduler?: FrameScheduler;
  readonly reducedMotion?: boolean;
  readonly showHUD?: boolean;
  readonly onReady?: (engine: ViewportEngine | null) => void;
}

const STATS_SAMPLE_INTERVAL_MS = 250;

interface ContextMenuState {
  readonly x: number;
  readonly y: number;
  readonly items: readonly ViewportContextMenuItem[];
}

/** The React viewport. */
export function Viewport3D({
  className,
  theme,
  rendererFactory,
  scheduler,
  reducedMotion,
  showHUD = true,
  onReady,
}: Viewport3DProps) {
  const wrapperRef = useRef<HTMLDivElement | null>(null);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const engineRef = useRef<ViewportEngine | null>(null);

  const [webglAvailable, setWebglAvailable] = useState(true);
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);

  /* ── cadStore selectors (low frequency only) ─────────────────────────── */
  const stepsCount = useCadStore((state) => state.steps.length);
  const activeStepIndex = useCadStore((state) => state.activeStepIndex);
  const activeStep = useCadStore((state) => state.steps[state.activeStepIndex]);
  const growthProgress = useCadStore((state) => state.growthProgress);
  const showGhostVolumes = useCadStore((state) => state.showGhostVolumes);
  const showZebraStripes = useCadStore((state) => state.showZebraStripes);
  const meshLoading = useCadStore((state) => state.meshLoading);
  const meshLoadError = useCadStore((state) => state.meshLoadError);
  const mockMode = useCadStore((state) => state.mockMode);
  const sketchMode = useCadStore((state) => state.sketchMode);
  const spatialAnchorCount = useCadStore((state) => state.spatialAnchors.length);
  const activeDecodedMesh = useCadStore((state) => state.activeDecodedMesh);
  const decodedStepIndex = useCadStore((state) => state.activeDecodedMeshStepIndex);
  const healingWarning = useCadStore(
    (state) => state.steps[state.activeStepIndex]?.healing_warning ?? null
  );

  /* ── viewportStore selectors (HUD / warnings) ────────────────────────── */

  const zebraMapping = useMemo(() => legacyZebraMapping(showZebraStripes), [showZebraStripes]);

  /** Honest viewport warnings (H2/H3/H9/H13/H14/H17). */
  const warnings = useMemo(() => {
    const list: string[] = [];
    if (zebraMapping) list.push(zebraMapping.note);
    if (meshLoadError) list.push(`${VIEWPORT_COPY.fallbackTitle}：${meshLoadError}`);
    else if (activeStep && !mockMode && !meshLoading && decodedStepIndex !== activeStepIndex) {
      // Only say "JSON fallback" when the binary packet for THIS step is genuinely absent;
      // claiming it while a decoded packet is loaded is a fake degraded state (G3 review P1-1).
      list.push(VIEWPORT_COPY.binaryEndpointNote);
    }
    if (mockMode && activeStep) list.push(VIEWPORT_COPY.mockMeshNote);
    if (sketchMode) list.push(VIEWPORT_COPY.sketchExperimental);
    if (healingWarning) {
      list.push(
        `自愈降级：请求 ${formatLengthMm(healingWarning.requested_value_mm)} → 实际 ${formatLengthMm(
          healingWarning.fallback_value_mm
        )}（${healingWarning.reason}）`
      );
    }
    if (spatialAnchorCount > 0) list.push(VIEWPORT_COPY.anchorsReadOnly);
    if (!webglAvailable) list.push(`${VIEWPORT_COPY.webglUnavailableTitle}（降级）`);
    return list;
  }, [
    zebraMapping,
    meshLoadError,
    activeStep,
    mockMode,
    meshLoading,
    sketchMode,
    healingWarning,
    spatialAnchorCount,
    webglAvailable,
  ]);

  // Warnings are pushed to the store from an effect, never from the render loop.
  useEffect(() => {
    useViewportStore.getState().setMeshWarnings(warnings);
  }, [warnings]);

  const hasGeometry = useMemo(() => {
    if (!activeStep) return false;
    const decoded = decodedStepIndex === activeStepIndex ? activeDecodedMesh : null;
    const source = resolveMeshSource(activeStep, decoded);
    return Boolean(source && source.main.positions.length > 0);
  }, [activeStep, activeStepIndex, activeDecodedMesh, decodedStepIndex, growthProgress]);

  /* ── engine lifecycle ────────────────────────────────────────────────── */
  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const initialViewportState = useViewportStore.getState();
    const engine = new ViewportEngine({
      container,
      rendererFactory,
      scheduler,
      reducedMotion,
      theme: theme ?? resolveDocumentTheme(),
      initialCamera: initialViewportState.cameraSnapshot,
      initialSection: initialViewportState.section,
      callbacks: {
        onHoverFace: (faceId) => {
          const cad = useCadStore.getState();
          if (cad.hoveredFaceId !== faceId) cad.setHoveredFaceId(faceId);
          useViewportStore.getState().setHoveredFace(faceId);
        },
        onHoverEdge: (edgeId) => useViewportStore.getState().setHoveredEdge(edgeId),
        onToggleFace: (faceId) => useCadStore.getState().toggleSelectedFaceId(faceId),
        onToggleEdge: () => {
          /* edge selection is mirrored through onEdgeSelectionChange */
        },
        onClearSelection: () => {
          const cad = useCadStore.getState();
          for (const faceId of [...cad.selectedFaceIds]) cad.toggleSelectedFaceId(faceId);
          engine.clearEdgeSelection();
        },
        onBoxSelect: (faceIds, edgeIds) => {
          const cad = useCadStore.getState();
          for (const faceId of [...cad.selectedFaceIds]) {
            if (!faceIds.includes(faceId)) cad.toggleSelectedFaceId(faceId);
          }
          for (const faceId of faceIds) {
            if (!cad.selectedFaceIds.includes(faceId)) cad.toggleSelectedFaceId(faceId);
          }
          void edgeIds;
        },
        onEdgeSelectionChange: (edgeIds) =>
          useViewportStore.getState().setSelectedEdgeIds(edgeIds),
        onMeasurement: (measurement) => useViewportStore.getState().addMeasurement(measurement),
        onSectionChange: (nextSection) => useViewportStore.getState().setSection(nextSection),
        onContextMenu: ({ x, y }) => {
          const current = engineRef.current;
          if (!current) return;
          setContextMenu({
            x,
            y,
            items: contextMenuItems(current.getContextMenuContext()),
          });
        },
        onToolChange: (tool) => useViewportStore.getState().setTool(tool),
      },
    });
    engineRef.current = engine;
    const available = engine.manager.webglAvailable;
    setWebglAvailable(available);
    useViewportStore.getState().setWebglAvailable(available);
    onReady?.(engine);

    // Initial sync: mesh, selection, section, style, tool, grid.
    applyMeshFromCad(engine);
    applyEffectiveDisplayStyle(engine);
    engine.setSelection(useCadStore.getState().selectedFaceIds);
    engine.setSelectionFilter(useViewportStore.getState().selectionFilter);
    engine.setShowGrid(useViewportStore.getState().showGrid);
    engine.setProjection(useViewportStore.getState().projection);
    engine.setTool(useViewportStore.getState().tool);
    applyAnchorMarkers(engine);

    // The legacy `sectionCutZ` slider stays a read-only source of the section
    // depth until G1 replaces the old shell header (see REPORT §8).
    const legacySectionValue = useCadStore.getState().sectionCutZ;
    if (Number.isFinite(legacySectionValue)) {
      const store = useViewportStore.getState();
      if (Math.abs(store.section.value - legacySectionValue) > 1e-9) {
        store.setSection({ value: legacySectionValue });
        engine.setSection(useViewportStore.getState().section);
      }
    }

    const unregisterCommands = registerViewportCommandHandlers({
      fit: () => engine.fit(),
      setStandardView: (view) => {
        engine.setStandardView(view);
        useViewportStore.getState().setViewLabel(view);
      },
      toggleSection: () => {
        useViewportStore.getState().toggleSection();
        engine.setSection(useViewportStore.getState().section);
      },
      flipSection: () => {
        useViewportStore.getState().flipSection();
        engine.setSection(useViewportStore.getState().section);
      },
      cycleSectionAxis: () => {
        useViewportStore.getState().cycleSectionAxis();
        engine.setSection(useViewportStore.getState().section);
      },
      setDisplayStyle: (style) => useViewportStore.getState().setDisplayStyle(style),
      cycleDisplayStyle: () => useViewportStore.getState().cycleDisplayStyle(),
      toggleProjection: () => {
        const next = useViewportStore.getState().toggleProjection();
        engine.setProjection(next);
      },
      toggleViewCube: () => useViewportStore.getState().toggleViewCube(),
      toggleGrid: () => {
        const visible = useViewportStore.getState().toggleGrid();
        engine.setShowGrid(visible);
      },
      setTool: (tool) => {
        useViewportStore.getState().setTool(tool);
        engine.setTool(tool);
      },
      cancelTool: () => {
        const cancelled = engine.cancelTool();
        if (cancelled) useViewportStore.getState().setTool(engine.getTool());
        return cancelled;
      },
      clearSelection: () => {
        const cad = useCadStore.getState();
        for (const faceId of [...cad.selectedFaceIds]) cad.toggleSelectedFaceId(faceId);
        engine.clearEdgeSelection();
      },
    });

    // cadStore → engine (mesh / selection / section mirror / sketch / anchors).
    const unsubscribeCad = useCadStore.subscribe((state, previous) => {
      if (
        state.steps !== previous.steps ||
        state.activeStepIndex !== previous.activeStepIndex ||
        state.activeDecodedMesh !== previous.activeDecodedMesh ||
        state.activeDecodedMeshStepIndex !== previous.activeDecodedMeshStepIndex ||
        state.growthProgress !== previous.growthProgress ||
        state.showGhostVolumes !== previous.showGhostVolumes
      ) {
        applyMeshFromCad(engine, state);
      }
      if (state.selectedFaceIds !== previous.selectedFaceIds) {
        engine.setSelection(state.selectedFaceIds);
      }
      if (state.showZebraStripes !== previous.showZebraStripes) {
        applyEffectiveDisplayStyle(engine);
      }
      if (state.sectionCutZ !== previous.sectionCutZ) {
        // The legacy slider stays a read-only source until G1 removes it.
        useViewportStore.getState().setSection({ value: state.sectionCutZ });
        engine.setSection(useViewportStore.getState().section);
      }
      if (state.sketchMode !== previous.sketchMode && state.sketchMode) {
        // H3: "2D sketch" was only a top-view camera; the label says so.
        engine.setStandardView("top");
        useViewportStore.getState().setViewLabel("top");
      }
      if (state.spatialAnchors !== previous.spatialAnchors) {
        applyAnchorMarkers(engine, state.spatialAnchors);
      }
    });

    // viewportStore → engine (chrome state changes only; low frequency).
    const unsubscribeViewport = useViewportStore.subscribe((state, previous) => {
      if (state.displayStyle !== previous.displayStyle) applyEffectiveDisplayStyle(engine);
      if (state.section !== previous.section) engine.setSection(state.section);
      if (state.tool !== previous.tool) engine.setTool(state.tool);
      if (state.selectionFilter !== previous.selectionFilter) {
        engine.setSelectionFilter(state.selectionFilter);
      }
      if (state.showGrid !== previous.showGrid) engine.setShowGrid(state.showGrid);
      if (state.projection !== previous.projection) engine.setProjection(state.projection);
      if (state.showViewCube !== previous.showViewCube) {
        /* HUD-only state; nothing to do in the engine */
      }
    });

    // HUD sampler: rAF produces the numbers, this interval is the throttle that
    // keeps React updates at ~4 Hz (never setState inside the render loop).
    const sampler = window.setInterval(() => {
      if (engine.isDisposed) return;
      const store = useViewportStore.getState();
      store.setStats(engine.getStats());
      const info = engine.getCameraInfo();
      store.setViewLabel(info.view);
      store.setSelectedFaceIds(useCadStore.getState().selectedFaceIds);
      store.setSelectedEdgeIds(engine.getSelectedEdgeIds());
      store.setCameraSnapshot(engine.serializeCamera());
      store.setWebglAvailable(engine.manager.webglAvailable);
    }, STATS_SAMPLE_INTERVAL_MS);

    // Theme follows the document (`data-theme`) without prop drilling.
    let themeObserver: MutationObserver | null = null;
    if (typeof MutationObserver !== "undefined") {
      themeObserver = new MutationObserver(() => engine.setTheme(resolveDocumentTheme()));
      themeObserver.observe(document.documentElement, {
        attributes: true,
        attributeFilter: ["data-theme"],
      });
    }

    return () => {
      unsubscribeCad();
      unsubscribeViewport();
      unregisterCommands();
      window.clearInterval(sampler);
      themeObserver?.disconnect();
      engineRef.current = null;
      onReady?.(null);
      engine.dispose();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  /* ── keyboard ────────────────────────────────────────────────────────── */
  const handleKeyDown = useCallback((event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (isEditableTarget(event.target)) return;
    const command = matchViewportKey(event);
    if (!command) return;
    event.preventDefault();
    event.stopPropagation();
    setContextMenu(null);
    runViewportCommand(command);
  }, []);

  const focusViewport = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    // The viewport owns single-letter shortcuts only while focused (plan §5.1).
    const wrapper = wrapperRef.current;
    if (!wrapper) return;
    if (event.target === wrapper || wrapper.contains(event.target as Node)) {
      wrapper.focus({ preventScroll: true });
    }
  }, []);

  /* ── right-click menu lifecycle ──────────────────────────────────────── */
  useEffect(() => {
    if (!contextMenu) return;
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key === "Escape") setContextMenu(null);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [contextMenu]);

  const retryMesh = useCallback(() => {
    void useCadStore.getState().loadBinaryMeshForStep(useCadStore.getState().activeStepIndex);
  }, []);

  const stepLabel =
    activeStepIndex >= 0 && stepsCount > 0 ? `${activeStepIndex + 1}/${stepsCount}` : undefined;

  /**
   * Right-click menu position, in viewport (client) coordinates.
   *
   * The menu used to be an `absolute` child of this `overflow-hidden` wrapper,
   * so near the edges it was clipped by the viewport and partially unreachable
   * (W9 / A4 P1-2: opening at (330,640) left only ~148 of 413 px visible), and
   * the command line painted over its lower part. It is now portaled to the
   * body-level overlay layer and clamped into the viewport like every other
   * floating surface.
   */
  const contextMenuRef = useRef<HTMLDivElement | null>(null);
  const [contextMenuPosition, setContextMenuPosition] = useState<{
    left: number;
    top: number;
  } | null>(null);

  useLayoutEffect(() => {
    if (!contextMenu) {
      setContextMenuPosition(null);
      return;
    }
    const node = contextMenuRef.current;
    const width = node?.offsetWidth || 200;
    const height = node?.offsetHeight || 240;
    const margin = 8;
    const viewportWidth = document.documentElement.clientWidth || window.innerWidth;
    const viewportHeight = document.documentElement.clientHeight || window.innerHeight;
    setContextMenuPosition({
      left: Math.min(
        Math.max(margin, contextMenu.x),
        Math.max(margin, viewportWidth - margin - width)
      ),
      top: Math.min(
        Math.max(margin, contextMenu.y),
        Math.max(margin, viewportHeight - margin - height)
      ),
    });
  }, [contextMenu]);

  return (
    <div
      ref={wrapperRef}
      data-testid="viewport3d"
      data-webgl={webglAvailable ? "true" : "false"}
      data-has-geometry={hasGeometry ? "true" : "false"}
      data-interactive="true"
      tabIndex={0}
      role="application"
      aria-label="3D 视口"
      className={cn(
        "relative h-full w-full select-none overflow-hidden bg-surface-3 outline-none",
        "focus-visible:ring-1 focus-visible:ring-inset focus-visible:ring-focus",
        className
      )}
      onKeyDown={handleKeyDown}
      onPointerDownCapture={focusViewport}
    >
      {/* Canvas/overlay host — SceneManager owns everything inside it. */}
      <div
        ref={containerRef}
        data-testid="viewport-canvas-host"
        className="absolute inset-0"
        style={{ touchAction: "none" }}
      />

      {!webglAvailable ? (
        <div
          className="pointer-events-none absolute inset-0 flex items-center justify-center p-6"
          data-testid="viewport-fallback"
        >
          <div className="max-w-sm rounded-panel bg-surface-1/92 p-5 text-center shadow-panel ring-1 ring-inset ring-border">
            <p className="text-body text-ink">{VIEWPORT_COPY.webglUnavailableTitle}</p>
            <p className="mt-1 text-footnote text-ink-3">
              {VIEWPORT_COPY.webglUnavailableDescription}
            </p>
          </div>
        </div>
      ) : null}

      {!hasGeometry && !meshLoading && stepsCount === 0 ? (
        <div
          className="pointer-events-none absolute inset-0 flex items-center justify-center p-6"
          data-testid="viewport-empty"
        >
          <EmptyState
            title={VIEWPORT_COPY.emptyTitle}
            description={VIEWPORT_COPY.emptyDescription}
            compact
          />
        </div>
      ) : null}

      {/* H14: the kernel can omit the mesh entirely; that is a degraded result,
          not an empty model — show the error surface with a real retry. */}
      {!hasGeometry && !meshLoading && stepsCount > 0 && !meshLoadError ? (
        <div
          className="pointer-events-none absolute inset-0 flex items-center justify-center p-6"
          data-testid="viewport-no-mesh"
        >
          <EmptyState
            title={VIEWPORT_COPY.noMeshTitle}
            description={VIEWPORT_COPY.noMeshDescription}
            compact
          />
        </div>
      ) : null}

      {meshLoadError && !hasGeometry && !meshLoading ? (
        <div
          className="absolute inset-0 flex items-center justify-center p-6"
          data-testid="viewport-error"
        >
          <ErrorState
            title={VIEWPORT_COPY.fallbackTitle}
            description={VIEWPORT_COPY.binaryEndpointNote}
            details={meshLoadError}
            onRetry={retryMesh}
            retryLabel={VIEWPORT_COPY.retry}
            className="w-full max-w-md"
          />
        </div>
      ) : null}

      {meshLoading ? (
        <div
          className="pointer-events-none absolute bottom-16 left-3 flex items-center gap-2 rounded-chip bg-surface-1/92 px-2 py-1 shadow-control ring-1 ring-inset ring-border"
          data-testid="mesh-loading"
        >
          <Spinner size={16} />
          <span className="text-caption text-ink-2">{VIEWPORT_COPY.loadingMesh}</span>
          <Skeleton width={48} height={8} radius="chip" />
        </div>
      ) : null}

      {showHUD ? (
        <ViewportHUD
          stepLabel={stepLabel}
          showMeshRetry={Boolean(meshLoadError)}
          onRetryMesh={retryMesh}
          onSelectCorner={(_corner: CornerView, direction: Vec3Tuple) =>
            engineRef.current?.setViewDirection(direction)
          }
        />
      ) : null}

      {contextMenu ? (
        <OverlayPortal>
          <div
            className="pointer-events-auto fixed inset-0"
            data-testid="viewport-context-backdrop"
            onPointerDown={() => setContextMenu(null)}
            onContextMenu={(event) => {
              event.preventDefault();
              setContextMenu(null);
            }}
          />
          <div
            ref={contextMenuRef}
            data-testid="viewport-context-menu"
            role="menu"
            aria-label={VIEWPORT_COPY.contextMenuLabel}
            className={cn(
              "pointer-events-auto fixed z-10 min-w-44 rounded-menu bg-surface-2/98 p-1",
              "shadow-popover ring-1 ring-border-strong"
            )}
            style={contextMenuPosition ?? { left: 8, top: 8 }}
          >
            {contextMenu.items.map((item) => {
              if (item.kind === "separator") {
                return <div key={item.id} className="my-1 h-px bg-separator" aria-hidden="true" />;
              }
              if (item.kind === "header") {
                return (
                  <div
                    key={item.id}
                    className="px-2 py-0.5 text-caption2 uppercase tracking-wide text-ink-4"
                  >
                    {item.label}
                  </div>
                );
              }
              const disabled = item.disabled === true || item.action === undefined;
              return (
                <button
                  key={item.id}
                  type="button"
                  role="menuitem"
                  disabled={disabled}
                  title={disabled ? item.disabledReason : item.label}
                  data-menu-id={item.id}
                  onClick={() => {
                    if (disabled) return;
                    item.action?.();
                    setContextMenu(null);
                  }}
                  className={cn(
                    "flex h-control w-full items-center justify-between gap-4 rounded-control px-2 text-left",
                    "font-ui text-body text-ink",
                    disabled
                      ? "cursor-default opacity-40"
                      : "hover:bg-fill-hover active:bg-fill-press"
                  )}
                >
                  <span className="flex items-center gap-1.5">
                    <span className="w-3 text-caption text-accent" aria-hidden="true">
                      {item.checked ? "✓" : ""}
                    </span>
                    {item.label}
                  </span>
                  {item.shortcut ? (
                    <span className="font-mono text-caption2 text-ink-4">{item.shortcut}</span>
                  ) : null}
                </button>
              );
            })}
          </div>
        </OverlayPortal>
      ) : null}

      {/* Honest screen-reader摘要 (visible chips live in the HUD). */}
      <div className="sr-only" data-testid="viewport-status-announcer" aria-live="polite">
        {warnings.length > 0 ? warnings.join("；") : ""}
      </div>
    </div>
  );
}

/* ==========================================================================
 * Bridge helpers (kept outside the component so they are unit-testable)
 * ========================================================================== */

/** Resolve the theme from the document (theme provider owns `<html data-theme>`). */
export function resolveDocumentTheme(): ThemeName {
  if (typeof document === "undefined") return "dark";
  return document.documentElement.dataset.theme === "light" ? "light" : "dark";
}

/** Push the current cadStore mesh into the engine. */
export function applyMeshFromCad(
  engine: ViewportEngine,
  state: ReturnType<typeof useCadStore.getState> = useCadStore.getState()
): void {
  const activeStep = state.steps[state.activeStepIndex];
  const decoded =
    state.activeDecodedMeshStepIndex === state.activeStepIndex ? state.activeDecodedMesh : null;
  const source = resolveMeshSource(activeStep, decoded);
  engine.setMesh({
    source,
    growthProgress: state.growthProgress,
    showGhost: state.showGhostVolumes,
  });
}

/** Apply the effective display style (legacy zebra flag maps to wireframe). */
export function applyEffectiveDisplayStyle(engine: ViewportEngine): void {
  const cad = useCadStore.getState();
  const mapping = legacyZebraMapping(cad.showZebraStripes);
  const style: DisplayStyle = mapping ? mapping.style : useViewportStore.getState().displayStyle;
  engine.setDisplayStyle(style);
}

/** Project spatial anchors onto the overlay layer (read-only markers, H17). */
export function applyAnchorMarkers(
  engine: ViewportEngine,
  anchors: ReturnType<typeof useCadStore.getState>["spatialAnchors"] = useCadStore.getState()
    .spatialAnchors
): void {
  const markers = anchors.map((anchor) => {
    const points = anchor.brush_stroke_world_pts;
    const count = Math.max(points.length, 1);
    const centre: Vec3Tuple = [0, 0, 0];
    for (const point of points) {
      centre[0] += point[0] / count;
      centre[1] += point[1] / count;
      centre[2] += point[2] / count;
    }
    return {
      id: anchor.anchor_id,
      label: anchor.anchor_id,
      point: centre,
    };
  });
  engine.setAnchorMarkers(markers);
}

/** True when the key event comes from a text-entry surface (never steal keys). */
export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName.toLowerCase();
  if (tag === "input" || tag === "textarea" || tag === "select") return true;
  if (target.isContentEditable) return true;
  return target.closest('[contenteditable="true"]') !== null;
}
