/**
 * AETHER-CAD · ViewportEngine (WP-G3)
 * ============================================================================
 * The imperative viewport engine: composes the shared `SceneManager` with the
 * camera, picker, materials, clipping, overlays and tool registry, and owns the
 * three.js objects of the current mesh generation.
 *
 * Design rules
 *  - **Single context**: the renderer comes from `sharedSceneManager`; nothing in
 *    this file ever constructs one. Hover/selection/style/section/theme changes
 *    only mutate materials, geometry subsets or uniforms.
 *  - **No React**: the engine is pure TS. `Viewport3D` passes callbacks that
 *    write the stores; all scene work stays imperative.
 *  - **No setState in the frame loop**: reactive UI data is sampled by the
 *    component at a low rate; the loop only renders and projects overlays.
 *  - **Disposal**: every geometry of the current generation is tracked and
 *    disposed on rebuild/dispose; shared materials are disposed once.
 * ============================================================================
 */

import * as THREE from "three";
import type { ThemeName } from "../../../design/tokens";
import { createDisposalRegistry, scalePositionsForGrowth } from "../../../lib/meshSource";
import type { RenderMeshSource } from "../../../lib/meshSource";
import {
  formatGridAngle,
  formatGridLength,
  measureAngleDegrees,
  measureDistance,
  worldUnitsPerPixel,
  zoomFactorForWheel,
  type StandardView,
  type Vec3Tuple,
} from "../../../lib/viewportMath";
import { CameraController, type CameraSnapshot } from "./CameraController";
import { ClippingController } from "./Clipping";
import {
  applyDisplayStyleToSet,
  applyThemeToSet,
  createEdgeSubsetGeometry,
  createEdgesGeometryFallback,
  createFaceSubsetGeometry,
  createMaterialSet,
  type DisplayStyleSpec,
  type ViewportMaterialSet,
} from "./Materials";
import { Overlays, type OverlayAnchorMarker } from "./Overlays";
import { Picker } from "./Picker";
import { SceneManager } from "./SceneManager";
import { acquireSharedSceneManager, releaseSharedSceneManager } from "./sharedSceneManager";
import { ToolRegistry } from "./ToolRegistry";
import {
  nowMs,
  type FrameScheduler,
  type RendererFactory,
} from "./types";
import type {
  DisplayStyle,
  SectionState,
  SelectionFilter,
  StandardView as StandardViewAlias,
  ViewportContextMenuContext,
  ViewportMeasurement,
  ViewportProjection,
  ViewportSelectionStats,
  ViewportTool,
} from "../types";

// Re-export so consumers only import the engine barrel.
export type { StandardView };

/** Geometry for one mesh update. */
export interface ViewportMeshInput {
  readonly source: RenderMeshSource | null;
  readonly growthProgress: number;
  readonly showGhost: boolean;
}

/** All React-facing notifications of the engine. */
export interface ViewportEngineCallbacks {
  readonly onHoverFace?: (faceId: number | null) => void;
  readonly onHoverEdge?: (edgeId: number | null) => void;
  readonly onToggleFace?: (faceId: number) => void;
  readonly onToggleEdge?: (edgeId: number) => void;
  readonly onClearSelection?: () => void;
  readonly onBoxSelect?: (faceIds: readonly number[], edgeIds: readonly number[]) => void;
  readonly onEdgeSelectionChange?: (edgeIds: readonly number[]) => void;
  readonly onMeasurement?: (measurement: ViewportMeasurement) => void;
  readonly onSectionChange?: (section: SectionState) => void;
  readonly onContextMenu?: (position: { x: number; y: number }) => void;
  readonly onToolChange?: (tool: ViewportTool) => void;
  readonly onInteractionChange?: (interacting: boolean) => void;
}

/** Construction options. */
export interface ViewportEngineOptions {
  readonly container: HTMLElement;
  readonly rendererFactory?: RendererFactory;
  readonly scheduler?: FrameScheduler;
  readonly theme?: ThemeName;
  readonly reducedMotion?: boolean;
  readonly initialCamera?: CameraSnapshot | null;
  readonly initialSection?: Partial<SectionState>;
  readonly callbacks?: ViewportEngineCallbacks;
  /** Tests pass `false` to own a private manager instead of the shared one. */
  readonly shareSceneManager?: boolean;
}

interface PointerDragState {
  active: boolean;
  mode: "orbit" | "pan" | "section" | "box";
  pointerId: number;
  startX: number;
  startY: number;
  lastX: number;
  lastY: number;
  moved: boolean;
}

const CLICK_TOLERANCE_PX = 4;
const EDGE_TOLERANCE_PX = 6;
const INTERACTION_IDLE_MS = 180;

/** DOM events the engine binds on the canvas/container. */
type ViewportDomEventType =
  | "pointerdown"
  | "pointermove"
  | "pointerup"
  | "pointerleave"
  | "wheel"
  | "contextmenu"
  | "dblclick";

/** Imperative 3D viewport engine. */
export class ViewportEngine {
  readonly manager: SceneManager;
  readonly cameraController: CameraController;
  readonly picker = new Picker();
  readonly clipping: ClippingController;
  readonly materials: ViewportMaterialSet;
  readonly tools = new ToolRegistry();
  readonly overlays: Overlays;
  readonly container: HTMLElement;

  private readonly callbacks: ViewportEngineCallbacks;
  private readonly shareSceneManager: boolean;
  private readonly overlayHost: HTMLDivElement;
  private theme: ThemeName;
  private disposed = false;

  private currentSource: RenderMeshSource | null = null;
  private currentGrowth = 1;
  private showGhost = true;
  private displayStyle: DisplayStyle = "shaded";
  private displayStyleSpec: DisplayStyleSpec;
  private projection: ViewportProjection = "perspective";
  private selectionFilter: SelectionFilter = "all";

  private generation = createDisposalRegistry();
  private disposedResourceCount = 0;

  private mainMesh: THREE.Mesh | null = null;
  private edgeLines: THREE.LineSegments | null = null;
  private ghostMesh: THREE.Mesh | null = null;
  private hoverMesh: THREE.Mesh | null = null;
  private hoverEdgeLines: THREE.LineSegments | null = null;
  private selectionMesh: THREE.Mesh | null = null;
  private selectedEdgeLines: THREE.LineSegments | null = null;

  private hoveredFace: number | null = null;
  private hoveredEdge: number | null = null;
  private selectedFaceIds: readonly number[] = [];
  private readonly selectedEdges = new Set<number>();
  private currentFaceIds: ArrayLike<number> | null = null;
  private currentEdgePolylines: ArrayLike<number> | null = null;

  private drag: PointerDragState | null = null;
  private pendingHover: { x: number; y: number } | null = null;
  private measurePoints: Vec3Tuple[] = [];
  private measurements: ViewportMeasurement[] = [];
  private measureCounter = 0;
  private hasFitted = false;
  private interactionTimer: number | null = null;
  private readonly boxSelectionHost: HTMLDivElement;

  private readonly listeners: Array<{
    target: HTMLElement;
    type: ViewportDomEventType;
    handler: EventListener;
    options?: AddEventListenerOptions;
  }> = [];

  private readonly resizeUnsubscribe: () => void;
  private readonly frameUnsubscribe: () => void;

  constructor(options: ViewportEngineOptions) {
    this.container = options.container;
    this.callbacks = options.callbacks ?? {};
    this.shareSceneManager = options.shareSceneManager ?? true;
    this.theme = options.theme ?? "dark";

    const managerOptions = {
      container: options.container,
      rendererFactory: options.rendererFactory,
      scheduler: options.scheduler,
      theme: this.theme,
    };
    this.manager = this.shareSceneManager
      ? acquireSharedSceneManager(managerOptions)
      : new SceneManager(managerOptions);

    const size = this.manager.getSize();
    this.cameraController = new CameraController({
      aspect: size.width / Math.max(size.height, 1),
      reducedMotion: options.reducedMotion,
    });
    this.manager.camera = this.cameraController.camera;
    this.clipping = new ClippingController(options.initialSection ?? {});

    this.materials = createMaterialSet(this.theme);
    this.displayStyleSpec = applyDisplayStyleToSet(this.materials, this.displayStyle);
    this.applyClipping();
    this.manager.renderer && (this.manager.renderer.localClippingEnabled = true);

    // Overlay layer sits above the canvas but below the React HUD.
    this.overlayHost = document.createElement("div");
    this.overlayHost.className = "pointer-events-none absolute inset-0 z-[1] overflow-hidden";
    this.overlayHost.setAttribute("data-testid", "viewport-overlay-host");
    this.container.appendChild(this.overlayHost);
    this.overlays = new Overlays(this.overlayHost);

    // Box-selection rubber band (Alt+drag with the select tool).
    this.boxSelectionHost = document.createElement("div");
    this.boxSelectionHost.className =
      "pointer-events-none absolute z-[2] hidden border border-accent bg-accent/10";
    this.boxSelectionHost.setAttribute("data-testid", "viewport-box-selection");
    this.overlayHost.appendChild(this.boxSelectionHost);

    this.resizeUnsubscribe = this.manager.addResizeListener((next) => {
      this.cameraController.setAspect(next.width / Math.max(next.height, 1));
      this.manager.invalidate();
    });
    this.frameUnsubscribe = this.manager.addFrameListener(this.handleFrame);

    if (options.initialCamera) {
      this.cameraController.restore(options.initialCamera);
      this.projection = this.cameraController.getProjection();
      this.hasFitted = true;
    }
    this.installInputHandlers();
    this.updateCursor();
    this.manager.invalidate();
  }

  /* ======================================================================
   * Mesh lifecycle
   * ==================================================================== */

  /** Push a mesh generation (idempotent for identical input). */
  setMesh(input: ViewportMeshInput): void {
    if (this.disposed) return;
    const sameSource = input.source === this.currentSource;
    const sameGrowth = Math.abs(input.growthProgress - this.currentGrowth) < 1e-6;
    const sameGhost = input.showGhost === this.showGhost;
    if (sameSource && sameGrowth && sameGhost) return;
    this.currentSource = input.source;
    this.currentGrowth = Math.max(0.1, Math.min(1, input.growthProgress));
    this.showGhost = input.showGhost;
    this.rebuildMesh();
  }

  /** Current mesh source (diagnostics/tests). */
  get meshSource(): RenderMeshSource | null {
    return this.currentSource;
  }

  /** The main solid (null before the first mesh). */
  get solidMesh(): THREE.Mesh | null {
    return this.mainMesh;
  }

  /** Bounding box of the current solid, or null. */
  getBounds(): THREE.Box3 | null {
    const geometry = this.mainMesh?.geometry;
    if (!geometry) return null;
    if (!geometry.boundingBox) geometry.computeBoundingBox();
    return geometry.boundingBox ? geometry.boundingBox.clone() : null;
  }

  /* ======================================================================
   * Appearance
   * ==================================================================== */

  /** Switch the four engineering display styles. */
  setDisplayStyle(style: DisplayStyle): void {
    if (this.disposed || style === this.displayStyle) return;
    this.displayStyle = style;
    this.displayStyleSpec = applyDisplayStyleToSet(this.materials, style);
    if (this.edgeLines) this.edgeLines.visible = this.displayStyleSpec.edgesVisible;
    if (this.ghostMesh) this.ghostMesh.visible = this.showGhost && this.displayStyleSpec.ghostVisible;
    this.manager.invalidate();
  }

  /** Current display style. */
  getDisplayStyle(): DisplayStyle {
    return this.displayStyle;
  }

  /** Theme switch: recolour materials + scene chrome without rebuilding. */
  setTheme(theme: ThemeName): void {
    if (this.disposed || theme === this.theme) return;
    this.theme = theme;
    applyThemeToSet(this.materials, theme);
    this.manager.setTheme(theme);
    this.manager.invalidate();
  }

  /** Projection toggle (perspective ⇄ orthographic). */
  setProjection(projection: ViewportProjection): void {
    if (this.disposed || projection === this.projection) return;
    this.projection = projection;
    this.cameraController.setProjection(projection);
    this.manager.camera = this.cameraController.camera;
    this.manager.invalidate();
  }

  /** Toggle projection and return the new mode. */
  toggleProjection(): ViewportProjection {
    this.setProjection(this.projection === "perspective" ? "orthographic" : "perspective");
    return this.projection;
  }

  /** Current projection. */
  getProjection(): ViewportProjection {
    return this.projection;
  }

  /** Show/hide the ground grid. */
  setShowGrid(visible: boolean): void {
    this.manager.setGridVisible(visible);
  }

  /** Section state (visual clipping, approximate — see Clipping.ts). */
  setSection(section: SectionState): void {
    if (this.disposed) return;
    const previous = this.clipping.getSection();
    if (
      previous.enabled === section.enabled &&
      previous.axis === section.axis &&
      previous.flipped === section.flipped &&
      Math.abs(previous.value - section.value) < 1e-9
    ) {
      return;
    }
    this.clipping.setSection(section);
    this.applyClipping();
    this.callbacks.onSectionChange?.(this.clipping.getSection());
    this.manager.invalidate();
  }

  /** Current section state. */
  getSection(): SectionState {
    return this.clipping.getSection();
  }

  /** Toggle/axis/flip helpers used by the command table. */
  toggleSection(): SectionState {
    this.clipping.toggle();
    this.applyClipping();
    this.callbacks.onSectionChange?.(this.clipping.getSection());
    this.manager.invalidate();
    return this.clipping.getSection();
  }

  flipSection(): SectionState {
    this.clipping.flip();
    this.applyClipping();
    this.callbacks.onSectionChange?.(this.clipping.getSection());
    this.manager.invalidate();
    return this.clipping.getSection();
  }

  /* ======================================================================
   * Selection
   * ==================================================================== */

  /** Update which faces are highlighted as selected (owned by cadStore). */
  setSelection(faceIds: readonly number[]): void {
    if (this.disposed) return;
    if (
      faceIds.length === this.selectedFaceIds.length &&
      faceIds.every((id, index) => id === this.selectedFaceIds[index])
    ) {
      return;
    }
    this.selectedFaceIds = [...faceIds];
    this.updateSelectionOverlay();
    this.manager.invalidate();
  }

  /** Selection filter used by clicks/box selection. */
  setSelectionFilter(filter: SelectionFilter): void {
    this.selectionFilter = filter;
  }

  /** Current filter. */
  getSelectionFilter(): SelectionFilter {
    return this.selectionFilter;
  }

  /** Current edge selection (engine-local; faces live in cadStore). */
  getSelectedEdgeIds(): readonly number[] {
    return [...this.selectedEdges];
  }

  /** Aggregate selection counts for the HUD. */
  getSelectionStats(): ViewportSelectionStats {
    return { faces: this.selectedFaceIds.length, edges: this.selectedEdges.size };
  }

  /** Remove every edge selection (faces are cleared through cadStore). */
  clearEdgeSelection(): void {
    if (this.selectedEdges.size === 0) return;
    this.selectedEdges.clear();
    this.updateSelectedEdgeOverlay();
    this.callbacks.onEdgeSelectionChange?.([]);
    this.manager.invalidate();
  }

  /** Register anchor markers (read-only semantic records, H17). */
  setAnchorMarkers(markers: readonly OverlayAnchorMarker[]): void {
    this.overlays.setAnchors(markers);
    this.manager.invalidate();
  }

  /* ======================================================================
   * Tools
   * ==================================================================== */

  /** Activate a tool and update the canvas cursor. */
  setTool(tool: ViewportTool): void {
    if (this.disposed) return;
    this.tools.setTool(tool);
    if (tool !== "measure") this.cancelMeasurementDraft();
    this.updateCursor();
    this.callbacks.onToolChange?.(this.tools.current);
    this.manager.invalidate();
  }

  /** Current tool. */
  getTool(): ViewportTool {
    return this.tools.current;
  }

  /** Esc behaviour: leave the active tool (or clear a draft). */
  cancelTool(): boolean {
    const hadDraft = this.cancelMeasurementDraft();
    const cancelled = this.tools.cancel();
    if (cancelled) {
      this.callbacks.onToolChange?.(this.tools.current);
      this.updateCursor();
      this.manager.invalidate();
    }
    return cancelled || hadDraft;
  }

  /** Add a measurement record programmatically (used by tests / future G2). */
  addMeasurement(measurement: ViewportMeasurement): void {
    this.measurements = [...this.measurements, measurement];
    this.overlays.setMeasurements(this.measurements);
    this.manager.invalidate();
  }

  /** Remove every measurement annotation. */
  clearMeasurements(): void {
    if (this.measurements.length === 0 && this.measurePoints.length === 0) return;
    this.measurements = [];
    this.measurePoints = [];
    this.overlays.setMeasurements([]);
    this.manager.invalidate();
  }

  /** Measurement records currently rendered. */
  getMeasurements(): readonly ViewportMeasurement[] {
    return this.measurements;
  }

  /* ======================================================================
   * Camera commands
   * ==================================================================== */

  /** Frame the current solid (or reset framing when empty). */
  fit(): void {
    const bounds = this.getBounds();
    if (bounds) {
      this.cameraController.fit(bounds, { animate: true });
      this.hasFitted = true;
    } else {
      this.cameraController.reset({ animate: true });
    }
    this.manager.invalidate();
  }

  /** Align to a standard view (animated, reduced-motion aware). */
  setStandardView(view: StandardViewAlias): void {
    this.cameraController.setStandardView(view, { animate: true });
    this.manager.invalidate();
  }

  /** Reset to the default framing (G2 `resetView`). */
  resetView(): void {
    this.cameraController.reset({ animate: true });
    this.manager.invalidate();
  }

  /** Align to an arbitrary direction (ViewCube corners). */
  setViewDirection(direction: Vec3Tuple): void {
    this.cameraController.setViewDirection(direction, { animate: true });
    this.manager.invalidate();
  }

  /** Camera info for the HUD (view label, angles, projection). */
  getCameraInfo() {
    return this.cameraController.getCameraInfo();
  }

  /** Serializable camera state for persistence. */
  serializeCamera(): CameraSnapshot {
    return this.cameraController.serialize();
  }

  /** Restore a persisted camera state. */
  restoreCamera(snapshot: CameraSnapshot | null | undefined): void {
    this.cameraController.restore(snapshot);
    this.projection = this.cameraController.getProjection();
    this.hasFitted = Boolean(snapshot);
    this.manager.camera = this.cameraController.camera;
    this.manager.invalidate();
  }

  /* ======================================================================
   * Diagnostics
   * ==================================================================== */

  /** Frame stats (sampled by the HUD at a low rate). */
  getStats() {
    return this.manager.getStats();
  }

  /** Context for the right-click menu. */
  getContextMenuContext(): ViewportContextMenuContext {
    return {
      selectedFaceCount: this.selectedFaceIds.length,
      selectedEdgeCount: this.selectedEdges.size,
      displayStyle: this.displayStyle,
      projection: this.projection,
      sectionEnabled: this.clipping.enabled,
      tool: this.tools.current,
    };
  }

  /** Number of tracked GPU resources disposed so far (leak probe). */
  get disposedResources(): number {
    return this.disposedResourceCount;
  }

  /** True after `dispose()`. */
  get isDisposed(): boolean {
    return this.disposed;
  }

  /* ======================================================================
   * Dispose
   * ==================================================================== */

  /** Release every listener, geometry, material and the (shared) manager. */
  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;

    this.finishInteraction();
    this.hideBoxBand();
    this.boxSelectionHost.remove();
    for (const listener of this.listeners) {
      listener.target.removeEventListener(listener.type, listener.handler, listener.options);
    }
    this.listeners.length = 0;
    this.resizeUnsubscribe();
    this.frameUnsubscribe();
    this.tools.dispose();

    this.clearMeshObjects();
    // Highlight overlays are not part of the mesh generation registry: remove
    // them from the scene here so the shared manager's final traversal never
    // touches (and never double-disposes) engine-owned resources.
    for (const overlay of [
      this.hoverMesh,
      this.selectionMesh,
      this.hoverEdgeLines,
      this.selectedEdgeLines,
    ]) {
      if (!overlay) continue;
      this.manager.scene.remove(overlay);
      overlay.geometry?.dispose();
    }
    this.hoverMesh = null;
    this.selectionMesh = null;
    this.hoverEdgeLines = null;
    this.selectedEdgeLines = null;
    this.edgeLines = null;
    this.ghostMesh = null;
    this.mainMesh = null;

    this.materials.dispose();
    this.overlays.dispose();
    this.overlayHost.remove();

    if (this.shareSceneManager) {
      releaseSharedSceneManager(this.manager);
    } else {
      this.manager.dispose();
    }
  }

  /* ======================================================================
   * Mesh building
   * ==================================================================== */

  private rebuildMesh(): void {
    const previousFitted = this.hasFitted;
    this.clearMeshObjects();

    const source = this.currentSource;
    if (!source) {
      this.picker.setTarget(null);
      this.manager.invalidate();
      return;
    }

    const growth = this.currentGrowth;
    const geometry = this.buildSolidGeometry(source.main, growth);
    this.generation.track(geometry);
    geometry.computeBoundingBox();
    geometry.computeBoundingSphere();
    const mesh = new THREE.Mesh(geometry, this.materials.body);
    mesh.name = "solid";
    this.mainMesh = mesh;
    this.manager.scene.add(mesh);

    const polylineGeometry =
      this.buildEdgeGeometry(source.main.edgePolylines, growth) ??
      // Kernel edge polylines are authoritative; when absent (JSON snapshot
      // without edges) derive feature edges from the tessellation.
      createEdgesGeometryFallback(geometry);
    if (polylineGeometry) {
      this.generation.track(polylineGeometry);
      const lines = new THREE.LineSegments(polylineGeometry, this.materials.edges);
      lines.name = "solid-edges";
      lines.visible = this.displayStyleSpec.edgesVisible;
      this.edgeLines = lines;
      this.manager.scene.add(lines);
    }

    if (source.ghost) {
      const ghostGeometry = this.buildSolidGeometry(source.ghost, growth);
      this.generation.track(ghostGeometry);
      const ghost = new THREE.Mesh(ghostGeometry, this.materials.ghost);
      ghost.name = "ghost-volume";
      ghost.visible = this.showGhost && this.displayStyleSpec.ghostVisible;
      this.ghostMesh = ghost;
      this.manager.scene.add(ghost);
    }

    this.currentFaceIds = source.main.triangleFaceIds;
    this.currentEdgePolylines = source.main.edgePolylines;
    this.picker.setTarget({
      mesh,
      faceIds: source.main.triangleFaceIds,
      edgePolylines: source.main.edgePolylines,
    });

    // Re-apply the current highlight state to the new geometry (ids may have
    // changed with the step; the picker returns null subsets safely).
    this.updateHoverOverlay();
    this.updateSelectionOverlay();
    this.updateSelectedEdgeOverlay();

    if (!previousFitted) {
      this.cameraController.fit(geometry.boundingBox ?? new THREE.Box3(), { animate: false });
      this.hasFitted = true;
    }
    this.manager.invalidate();
  }

  private buildSolidGeometry(arrays: RenderMeshSource["main"], growth: number): THREE.BufferGeometry {
    const geometry = new THREE.BufferGeometry();
    const positions = scalePositionsForGrowth(arrays.positions, growth);
    geometry.setAttribute("position", toBufferAttribute(positions, 3));
    const normals = arrays.normals;
    if (normals && normals.length === positions.length && normals.length > 0) {
      // PERF-6: the kernel already ships normals; never recompute them when the
      // arrays are complete (the old viewport always did).
      geometry.setAttribute("normal", toBufferAttribute(normals, 3));
    } else {
      geometry.computeVertexNormals();
    }
    geometry.setIndex(toIndexAttribute(arrays.indices));
    return geometry;
  }

  private buildEdgeGeometry(
    polylines: ArrayLike<number> | null | undefined,
    growth: number
  ): THREE.BufferGeometry | null {
    if (!polylines || polylines.length < 7) return null;
    const segmentCount = Math.floor(polylines.length / 7);
    const positions = new Float32Array(segmentCount * 6);
    for (let index = 0, offset = 0; index < polylines.length; index += 7, offset += 6) {
      positions[offset] = polylines[index];
      positions[offset + 1] = polylines[index + 1];
      positions[offset + 2] = polylines[index + 2] * growth;
      positions[offset + 3] = polylines[index + 3];
      positions[offset + 4] = polylines[index + 4];
      positions[offset + 5] = polylines[index + 5] * growth;
    }
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    return geometry;
  }

  private clearMeshObjects(): void {
    // Only the mesh-generation objects leave the scene; the hover/selection
    // overlay objects stay mounted and get an empty geometry so the next
    // highlight can reuse them without touching the scene graph.
    for (const object of [this.mainMesh, this.edgeLines, this.ghostMesh]) {
      if (object) this.manager.scene.remove(object);
    }
    for (const overlay of [
      this.hoverMesh,
      this.selectionMesh,
      this.hoverEdgeLines,
      this.selectedEdgeLines,
    ]) {
      overlay?.geometry?.dispose();
    }
    if (this.hoverMesh) {
      this.hoverMesh.geometry = new THREE.BufferGeometry();
      this.hoverMesh.visible = false;
    }
    if (this.selectionMesh) {
      this.selectionMesh.geometry = new THREE.BufferGeometry();
      this.selectionMesh.visible = false;
    }
    if (this.hoverEdgeLines) {
      this.hoverEdgeLines.geometry = new THREE.BufferGeometry();
      this.hoverEdgeLines.visible = false;
    }
    if (this.selectedEdgeLines) {
      this.selectedEdgeLines.geometry = new THREE.BufferGeometry();
      this.selectedEdgeLines.visible = false;
    }

    this.disposedResourceCount += this.generation.disposeAll();
    this.generation = createDisposalRegistry();
    this.mainMesh = null;
    this.edgeLines = null;
    this.ghostMesh = null;
    this.currentFaceIds = null;
    this.currentEdgePolylines = null;
    if (this.hoveredFace !== null) {
      this.hoveredFace = null;
      this.callbacks.onHoverFace?.(null);
    }
    this.hoveredEdge = null;
  }

  /* ======================================================================
   * Highlight overlays
   * ==================================================================== */

  private ensureHoverMesh(): THREE.Mesh {
    if (!this.hoverMesh) {
      this.hoverMesh = new THREE.Mesh(new THREE.BufferGeometry(), this.materials.hover);
      this.hoverMesh.name = "hover-highlight";
      this.hoverMesh.visible = false;
      this.hoverMesh.renderOrder = 1;
      this.manager.scene.add(this.hoverMesh);
    }
    return this.hoverMesh;
  }

  private ensureSelectionMesh(): THREE.Mesh {
    if (!this.selectionMesh) {
      this.selectionMesh = new THREE.Mesh(new THREE.BufferGeometry(), this.materials.selection);
      this.selectionMesh.name = "selection-highlight";
      this.selectionMesh.visible = false;
      this.selectionMesh.renderOrder = 2;
      this.manager.scene.add(this.selectionMesh);
    }
    return this.selectionMesh;
  }

  private ensureHoverEdgeLines(): THREE.LineSegments {
    if (!this.hoverEdgeLines) {
      this.hoverEdgeLines = new THREE.LineSegments(new THREE.BufferGeometry(), this.materials.hoverEdge);
      this.hoverEdgeLines.name = "hover-edge";
      this.hoverEdgeLines.visible = false;
      this.manager.scene.add(this.hoverEdgeLines);
    }
    return this.hoverEdgeLines;
  }

  private ensureSelectedEdgeLines(): THREE.LineSegments {
    if (!this.selectedEdgeLines) {
      this.selectedEdgeLines = new THREE.LineSegments(
        new THREE.BufferGeometry(),
        this.materials.selectedEdge
      );
      this.selectedEdgeLines.name = "selection-edges";
      this.selectedEdgeLines.visible = false;
      this.manager.scene.add(this.selectedEdgeLines);
    }
    return this.selectedEdgeLines;
  }

  private setHoverFace(faceId: number | null): void {
    if (faceId === this.hoveredFace) return;
    this.hoveredFace = faceId;
    this.updateHoverOverlay();
    this.callbacks.onHoverFace?.(faceId);
    this.manager.invalidate();
  }

  private setHoverEdge(edgeId: number | null): void {
    if (edgeId === this.hoveredEdge) return;
    this.hoveredEdge = edgeId;
    this.updateHoverEdgeOverlay();
    this.callbacks.onHoverEdge?.(edgeId);
    this.manager.invalidate();
  }

  private updateHoverOverlay(): void {
    const mesh = this.ensureHoverMesh();
    const faceId = this.hoveredFace;
    if (faceId === null || !this.currentFaceIds || !this.mainMesh) {
      mesh.visible = false;
      return;
    }
    const geometry = createFaceSubsetGeometry(this.mainMesh.geometry, this.currentFaceIds, new Set([faceId]));
    if (!geometry) {
      mesh.visible = false;
      return;
    }
    mesh.geometry.dispose();
    mesh.geometry = geometry;
    mesh.visible = true;
  }

  private updateHoverEdgeOverlay(): void {
    const lines = this.ensureHoverEdgeLines();
    const edgeId = this.hoveredEdge;
    const geometry =
      edgeId === null ? null : createEdgeSubsetGeometry(this.currentEdgePolylines, new Set([edgeId]));
    if (!geometry) {
      lines.visible = false;
      if (lines.geometry.attributes.position) {
        lines.geometry.dispose();
        lines.geometry = new THREE.BufferGeometry();
      }
      return;
    }
    lines.geometry.dispose();
    lines.geometry = geometry;
    lines.visible = true;
  }

  private updateSelectionOverlay(): void {
    const mesh = this.ensureSelectionMesh();
    if (!this.currentFaceIds || !this.mainMesh || this.selectedFaceIds.length === 0) {
      mesh.visible = false;
      return;
    }
    const geometry = createFaceSubsetGeometry(
      this.mainMesh.geometry,
      this.currentFaceIds,
      new Set(this.selectedFaceIds)
    );
    if (!geometry) {
      mesh.visible = false;
      return;
    }
    mesh.geometry.dispose();
    mesh.geometry = geometry;
    mesh.visible = true;
  }

  private updateSelectedEdgeOverlay(): void {
    const lines = this.ensureSelectedEdgeLines();
    const geometry =
      this.selectedEdges.size === 0
        ? null
        : createEdgeSubsetGeometry(this.currentEdgePolylines, this.selectedEdges);
    if (!geometry) {
      lines.visible = false;
      return;
    }
    lines.geometry.dispose();
    lines.geometry = geometry;
    lines.visible = true;
  }

  private toggleSelectedEdge(edgeId: number): void {
    if (this.selectedEdges.has(edgeId)) {
      this.selectedEdges.delete(edgeId);
    } else {
      this.selectedEdges.add(edgeId);
    }
    this.updateSelectedEdgeOverlay();
    this.callbacks.onEdgeSelectionChange?.([...this.selectedEdges]);
    this.manager.invalidate();
  }

  /* ======================================================================
   * Frame loop
   * ==================================================================== */

  private handleFrame = (timeMs: number): boolean => {
    if (this.disposed) return false;
    this.processPendingHover();
    const animating = this.cameraController.update(timeMs);
    this.overlays.update(this.cameraController.camera, this.manager.getSize());
    return animating;
  };

  private processPendingHover(): void {
    const pending = this.pendingHover;
    if (!pending) return;
    this.pendingHover = null;
    const rect = this.container.getBoundingClientRect();
    const localX = pending.x - rect.left;
    const localY = pending.y - rect.top;
    const hit = this.picker.pickAtScreen(
      { x: localX, y: localY },
      this.cameraController.camera,
      this.manager.getSize(),
      { filter: this.selectionFilter, edgeTolerancePx: EDGE_TOLERANCE_PX }
    );
    if (hit?.kind === "face") {
      this.setHoverEdge(null);
      this.setHoverFace(hit.faceId);
    } else if (hit?.kind === "edge") {
      this.setHoverFace(null);
      this.setHoverEdge(hit.edgeId);
    } else {
      this.setHoverFace(null);
      this.setHoverEdge(null);
    }
  }

  /* ======================================================================
   * Input handling
   * ==================================================================== */

  private installInputHandlers(): void {
    const target = this.manager.renderer?.domElement ?? this.container;
    this.addListener(target, "pointerdown", this.handlePointerDown as EventListener);
    this.addListener(target, "pointermove", this.handlePointerMove as EventListener);
    this.addListener(target, "pointerup", this.handlePointerUp as EventListener);
    this.addListener(target, "pointerleave", this.handlePointerLeave as EventListener);
    this.addListener(target, "wheel", this.handleWheel as EventListener, { passive: false });
    this.addListener(target, "contextmenu", this.handleContextMenu as EventListener);
    this.addListener(target, "dblclick", this.handleDoubleClick as EventListener);
  }

  private addListener(
    target: HTMLElement,
    type: ViewportDomEventType,
    handler: EventListener,
    options?: AddEventListenerOptions
  ): void {
    target.addEventListener(type, handler, options);
    this.listeners.push({ target, type, handler, options });
  }

  private handlePointerDown = (event: PointerEvent): void => {
    if (this.disposed) return;
    if (event.button === 2) return;
    this.beginInteraction();
    const panRequested = event.button === 1 || event.shiftKey;
    const tool = this.tools.current;
    const boxRequested = event.altKey && event.button === 0 && !panRequested && tool === "select";
    const mode: PointerDragState["mode"] = panRequested
      ? "pan"
      : boxRequested
        ? "box"
        : tool === "section"
          ? "section"
          : "orbit";
    if (mode === "box") this.showBoxBand(event.clientX, event.clientY, event.clientX, event.clientY);
    this.drag = {
      active: true,
      mode,
      pointerId: typeof event.pointerId === "number" ? event.pointerId : 0,
      startX: event.clientX,
      startY: event.clientY,
      lastX: event.clientX,
      lastY: event.clientY,
      moved: false,
    };
    try {
      (event.currentTarget as HTMLElement | null)?.setPointerCapture?.(event.pointerId);
    } catch {
      // Pointer capture is an optimisation; jsdom and old engines may reject it.
    }
  };

  private handlePointerMove = (event: PointerEvent): void => {
    if (this.disposed) return;
    const drag = this.drag;
    if (!drag || !drag.active) {
      this.pendingHover = { x: event.clientX, y: event.clientY };
      this.manager.invalidate();
      return;
    }
    const dx = event.clientX - drag.lastX;
    const dy = event.clientY - drag.lastY;
    drag.lastX = event.clientX;
    drag.lastY = event.clientY;
    if (Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY) > CLICK_TOLERANCE_PX) {
      drag.moved = true;
    }
    if (dx === 0 && dy === 0) return;
    this.beginInteraction();
    if (drag.mode === "orbit") {
      this.cameraController.orbitBy(dx, dy);
    } else if (drag.mode === "pan") {
      this.cameraController.panBy(dx, dy, this.manager.getSize().height);
    } else if (drag.mode === "box") {
      this.showBoxBand(drag.startX, drag.startY, drag.lastX, drag.lastY);
      return;
    } else {
      this.dragSectionBy(dy);
    }
    this.manager.invalidate();
  };

  private handlePointerUp = (event: PointerEvent): void => {
    if (this.disposed) return;
    const drag = this.drag;
    if (!drag || !drag.active) return;
    drag.active = false;
    this.drag = null;
    try {
      (event.currentTarget as HTMLElement | null)?.releasePointerCapture?.(event.pointerId);
    } catch {
      // Ignore: capture may never have been granted.
    }
    if (drag.mode === "box") {
      this.hideBoxBand();
      if (drag.moved) {
        this.finishBoxSelection(drag.startX, drag.startY, event.clientX, event.clientY);
      } else {
        this.handleClick(event.clientX, event.clientY);
      }
    } else if (!drag.moved) {
      this.handleClick(event.clientX, event.clientY);
    }
    this.scheduleInteractionEnd();
  };

  private handlePointerLeave = (): void => {
    if (this.disposed) return;
    if (!this.drag) {
      this.pendingHover = null;
      this.setHoverFace(null);
      this.setHoverEdge(null);
    }
  };

  private handleWheel = (event: WheelEvent): void => {
    if (this.disposed) return;
    event.preventDefault();
    this.beginInteraction();
    const rect = this.container.getBoundingClientRect();
    const size = this.manager.getSize();
    const localX = event.clientX - rect.left;
    const localY = event.clientY - rect.top;
    const ndc = {
      x: (localX / Math.max(size.width, 1)) * 2 - 1,
      y: -(localY / Math.max(size.height, 1)) * 2 + 1,
    };
    const factor = zoomFactorForWheel(event.deltaY);
    this.cameraController.zoomAtNdc(ndc, factor);
    this.manager.invalidate();
    this.scheduleInteractionEnd();
  };

  private handleContextMenu = (event: MouseEvent): void => {
    if (this.disposed) return;
    event.preventDefault();
    if (this.tools.current !== "select") {
      this.cancelTool();
      return;
    }
    this.callbacks.onContextMenu?.({ x: event.clientX, y: event.clientY });
  };

  private handleDoubleClick = (): void => {
    if (this.disposed) return;
    this.fit();
  };

  private handleClick(clientX: number, clientY: number): void {
    const rect = this.container.getBoundingClientRect();
    const size = this.manager.getSize();
    const screen = { x: clientX - rect.left, y: clientY - rect.top };
    const tool = this.tools.current;
    if (tool === "measure") {
      this.handleMeasureClick(screen);
      return;
    }
    if (tool === "section") return;
    const hit = this.picker.pickAtScreen(screen, this.cameraController.camera, size, {
      filter: this.selectionFilter,
      edgeTolerancePx: EDGE_TOLERANCE_PX,
    });
    if (hit?.kind === "face") {
      if (hit.faceId !== null) {
        this.callbacks.onToggleFace?.(hit.faceId);
      }
      return;
    }
    if (hit?.kind === "edge") {
      this.toggleSelectedEdge(hit.edgeId);
      return;
    }
    // VP-4: clicking empty space clears the selection; it never selects faces[0].
    this.clearEdgeSelection();
    this.callbacks.onClearSelection?.();
  }

  /* ======================================================================
   * Box selection
   * ==================================================================== */

  private showBoxBand(x0: number, y0: number, x1: number, y1: number): void {
    const rect = this.container.getBoundingClientRect();
    const left = Math.min(x0, x1) - rect.left;
    const top = Math.min(y0, y1) - rect.top;
    const width = Math.abs(x1 - x0);
    const height = Math.abs(y1 - y0);
    this.boxSelectionHost.style.display = "block";
    this.boxSelectionHost.style.left = `${left.toFixed(1)}px`;
    this.boxSelectionHost.style.top = `${top.toFixed(1)}px`;
    this.boxSelectionHost.style.width = `${width.toFixed(1)}px`;
    this.boxSelectionHost.style.height = `${height.toFixed(1)}px`;
  }

  private hideBoxBand(): void {
    this.boxSelectionHost.style.display = "none";
  }

  private finishBoxSelection(x0: number, y0: number, x1: number, y1: number): void {
    const rect = this.container.getBoundingClientRect();
    const selection = this.picker.boxSelect(
      {
        x0: x0 - rect.left,
        y0: y0 - rect.top,
        x1: x1 - rect.left,
        y1: y1 - rect.top,
      },
      this.cameraController.camera,
      this.manager.getSize(),
      { filter: this.selectionFilter }
    );
    if (selection.edgeIds.length > 0) {
      for (const edgeId of selection.edgeIds) this.selectedEdges.add(edgeId);
      this.updateSelectedEdgeOverlay();
      this.callbacks.onEdgeSelectionChange?.([...this.selectedEdges]);
    }
    this.callbacks.onBoxSelect?.(selection.faceIds, selection.edgeIds);
    this.manager.invalidate();
  }

  /* ======================================================================
   * Section dragging
   * ==================================================================== */

  private dragSectionBy(deltaY: number): void {
    const section = this.clipping.getSection();
    const size = this.manager.getSize();
    const perPixel = worldUnitsPerPixel(
      this.cameraController.getSphericalState().radius,
      this.cameraController.fovDeg,
      size.height
    );
    const nextValue = roundTo(section.value - deltaY * perPixel, 3);
    this.setSection({ ...section, value: nextValue });
  }

  /* ======================================================================
   * Measurement
   * ==================================================================== */

  private handleMeasureClick(screen: { x: number; y: number }): void {
    const size = this.manager.getSize();
    const hit = this.picker.pickAtScreen(screen, this.cameraController.camera, size, {
      filter: "all",
      edgeTolerancePx: EDGE_TOLERANCE_PX,
    });
    if (!hit) return;
    const point: Vec3Tuple = [hit.point.x, hit.point.y, hit.point.z];
    this.measurePoints = [...this.measurePoints, point].slice(0, 3);

    if (this.measurePoints.length === 2) {
      // Two picked points complete a distance measurement immediately (G3 review P1-2);
      // Esc must cancel a draft, never commit it.
      this.finishMeasurement();
    } else if (this.measurePoints.length === 3) {
      this.finishMeasurement();
    }
  }

  private renderMeasurePreview(): void {
    if (this.measurePoints.length < 2) return;
    const [a, b] = this.measurePoints;
    const distance = measureDistance(a, b);
    const preview: ViewportMeasurement = {
      id: "measure-preview",
      kind: "distance",
      points: [a, b],
      valueMm: distance,
      label: formatGridLength(distance),
    };
    this.overlays.setMeasurements([...this.measurements, preview]);
    this.manager.invalidate();
  }

  private finishMeasurement(): void {
    const points = this.measurePoints;
    if (points.length === 2) {
      const distance = measureDistance(points[0], points[1]);
      const record: ViewportMeasurement = {
        id: `measure-${++this.measureCounter}`,
        kind: "distance",
        points: [...points],
        valueMm: distance,
        label: formatGridLength(distance),
      };
      this.measurements = [...this.measurements, record];
      this.callbacks.onMeasurement?.(record);
    } else if (points.length === 3) {
      const angle = measureAngleDegrees(points[0], points[1], points[2]);
      if (angle !== null) {
        const record: ViewportMeasurement = {
          id: `measure-${++this.measureCounter}`,
          kind: "angle",
          points: [...points],
          valueDeg: angle,
          label: formatGridAngle(angle),
        };
        this.measurements = [...this.measurements, record];
        this.callbacks.onMeasurement?.(record);
      }
    }
    this.measurePoints = [];
    this.overlays.setMeasurements(this.measurements);
    this.manager.invalidate();
  }

  private cancelMeasurementDraft(): boolean {
    if (this.measurePoints.length === 0) return false;
    // Discard the draft; committed measurements stay untouched (Esc = cancel).
    this.measurePoints = [];
    this.overlays.setMeasurements(this.measurements);
    this.manager.invalidate();
    return true;
  }

  /* ======================================================================
   * Interaction dataset + cursor
   * ==================================================================== */

  private beginInteraction(): void {
    if (typeof document === "undefined") return;
    document.documentElement.dataset.interacting = "true";
    if (this.interactionTimer !== null) {
      window.clearTimeout(this.interactionTimer);
      this.interactionTimer = null;
    }
    this.callbacks.onInteractionChange?.(true);
  }

  private scheduleInteractionEnd(): void {
    if (typeof window === "undefined") return;
    if (this.interactionTimer !== null) window.clearTimeout(this.interactionTimer);
    this.interactionTimer = window.setTimeout(() => {
      this.interactionTimer = null;
      this.finishInteraction();
    }, INTERACTION_IDLE_MS);
  }

  private finishInteraction(): void {
    if (this.interactionTimer !== null && typeof window !== "undefined") {
      window.clearTimeout(this.interactionTimer);
    }
    this.interactionTimer = null;
    if (typeof document !== "undefined") {
      delete document.documentElement.dataset.interacting;
    }
    this.callbacks.onInteractionChange?.(false);
  }

  private updateCursor(): void {
    const target = this.manager.renderer?.domElement ?? this.container;
    target.style.cursor = this.tools.getCursor();
  }

  /* ======================================================================
   * Misc internals
   * ==================================================================== */

  private applyClipping(): void {
    this.clipping.applyToMaterials([
      this.materials.body,
      this.materials.edges,
      this.materials.hover,
      this.materials.selection,
      this.materials.hoverEdge,
      this.materials.selectedEdge,
      this.materials.ghost,
    ]);
    if (this.manager.renderer) this.manager.renderer.localClippingEnabled = true;
  }
}

/* ==========================================================================
 * Helpers
 * ========================================================================== */

function toBufferAttribute(
  values: Float32Array | number[],
  itemSize: number
): THREE.BufferAttribute {
  return values instanceof Float32Array
    ? new THREE.BufferAttribute(values, itemSize)
    : new THREE.Float32BufferAttribute(values, itemSize);
}

function toIndexAttribute(values: Float32Array | number[] | Uint32Array): THREE.BufferAttribute {
  if (values instanceof Uint32Array) {
    return new THREE.BufferAttribute(values, 1);
  }
  return new THREE.Uint32BufferAttribute(Array.from(values), 1);
}

/** Wheel delta → zoom factor (trackpad-friendly, clamped). */
function roundTo(value: number, decimals: number): number {
  const factor = 10 ** decimals;
  return Math.round(value * factor) / factor;
}

/** Clock re-export so tests can assert timing without importing engine internals. */
export { nowMs };
