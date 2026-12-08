/**
 * AETHER-CAD · Materials (WP-G3)
 * ============================================================================
 * Display styles, highlight materials and geometry-subset helpers.
 *
 * Honesty rules encoded here (capability matrix H2):
 *  - the four styles are Fusion's engineering modes: `shaded`,
 *    `shaded-edges`, `wireframe`, `transparent`;
 *  - `wireframe` is **线框** — the legacy "Class-A Zebra" toggle is only mapped
 *    onto it and the mapping carries a caveat string; nothing here pretends to
 *    compute curvature or zebra reflections.
 *
 * All colours are derived from `design/tokens.ts`; no literal hex is allowed in
 * this module (the only literals are `0x000000` for "no emission").
 * ============================================================================
 */

import * as THREE from "three";
import { palette, viewportColors, type ThemeName } from "../../../design/tokens";
import { DISPLAY_STYLE_DESCRIPTORS, type DisplayStyle } from "../types";

/** How one display style is realised on the material set. */
export interface DisplayStyleSpec {
  /** Draw triangles as lines (three.js `wireframe`). */
  readonly wireframe: boolean;
  /** Blend with the background. */
  readonly transparent: boolean;
  /** Effective opacity (1 when opaque). */
  readonly opacity: number;
  /** Whether the kernel edge polylines are shown. */
  readonly edgesVisible: boolean;
  /** Whether the ghost/tool volume is rendered in this style. */
  readonly ghostVisible: boolean;
}

/** Style → material/visibility mapping (pure; unit-tested). */
export function resolveDisplayStyleSpec(style: DisplayStyle): DisplayStyleSpec {
  switch (style) {
    case "shaded":
      return { wireframe: false, transparent: false, opacity: 1, edgesVisible: false, ghostVisible: true };
    case "shaded-edges":
      return { wireframe: false, transparent: false, opacity: 1, edgesVisible: true, ghostVisible: true };
    case "wireframe":
      return { wireframe: true, transparent: false, opacity: 1, edgesVisible: false, ghostVisible: false };
    case "transparent":
      return { wireframe: false, transparent: true, opacity: 0.32, edgesVisible: true, ghostVisible: true };
  }
}

/** Numeric colours derived from the design tokens for one theme. */
export interface MaterialPalette {
  readonly background: number;
  readonly grid: number;
  readonly gridMajor: number;
  readonly body: number;
  readonly edge: number;
  readonly hover: number;
  readonly selection: number;
  readonly ghost: number;
}

/** Blend two CSS colour strings and return a three.js colour. */
export function mixColors(from: string, to: string, amount: number): THREE.Color {
  const start = new THREE.Color(from);
  const end = new THREE.Color(to);
  return start.lerp(end, Math.max(0, Math.min(1, amount)));
}

/**
 * Derive the viewport palette for a theme.
 *
 * The body colour is a tokenised steel gray: `surface3` mixed toward `ink1`
 * (light theme) / `ink1` toward `surface3` (dark theme) — no invented hex.
 */
export function materialPalette(theme: ThemeName): MaterialPalette {
  const colors = viewportColors(theme);
  const tokens = palette[theme];
  const body = mixColors(
    tokens.semantic.surface3,
    tokens.semantic.ink1,
    theme === "light" ? 0.28 : 0.16
  ).getHex();
  const edge = mixColors(
    tokens.semantic.ink1,
    theme === "light" ? tokens.semantic.surface3 : tokens.semantic.ink1,
    theme === "light" ? 0 : 0.45
  ).getHex();
  return {
    background: colors.background,
    grid: colors.grid,
    gridMajor: colors.gridMajor,
    body,
    edge,
    hover: new THREE.Color(tokens.status.cyan).getHex(),
    selection: new THREE.Color(tokens.semantic.selection).getHex(),
    ghost: new THREE.Color(tokens.status.orange).getHex(),
  };
}

/** The reusable material set one viewport owns (disposed with the engine). */
export interface ViewportMaterialSet {
  readonly body: THREE.MeshStandardMaterial;
  readonly edges: THREE.LineBasicMaterial;
  readonly hover: THREE.MeshStandardMaterial;
  readonly selection: THREE.MeshStandardMaterial;
  readonly hoverEdge: THREE.LineBasicMaterial;
  readonly selectedEdge: THREE.LineBasicMaterial;
  readonly ghost: THREE.MeshStandardMaterial;
  dispose(): void;
}

/** Create the engineered material set for a theme. */
export function createMaterialSet(theme: ThemeName): ViewportMaterialSet {
  const colors = materialPalette(theme);

  const body = new THREE.MeshStandardMaterial({
    color: colors.body,
    metalness: 0.28,
    roughness: 0.52,
    side: THREE.FrontSide,
    polygonOffset: true,
    polygonOffsetFactor: 1,
    polygonOffsetUnits: 1,
  });

  const edges = new THREE.LineBasicMaterial({
    color: colors.edge,
    transparent: true,
    opacity: 0.85,
  });

  // Hover: a translucent cyan "pre-highlight" overlay pinned to the face. It is
  // a separate mesh (subset geometry), never a recolour of the whole solid
  // (audit VP-2).
  const hover = new THREE.MeshStandardMaterial({
    color: colors.hover,
    emissive: colors.hover,
    emissiveIntensity: 0.55,
    transparent: true,
    opacity: 0.5,
    depthWrite: false,
    side: THREE.FrontSide,
    polygonOffset: true,
    polygonOffsetFactor: -2,
    polygonOffsetUnits: -2,
  });

  const selection = new THREE.MeshStandardMaterial({
    color: colors.selection,
    emissive: colors.selection,
    emissiveIntensity: 0.4,
    transparent: true,
    opacity: 0.72,
    depthWrite: false,
    side: THREE.FrontSide,
    polygonOffset: true,
    polygonOffsetFactor: -3,
    polygonOffsetUnits: -3,
  });

  const hoverEdge = new THREE.LineBasicMaterial({
    color: colors.hover,
    transparent: true,
    opacity: 0.95,
  });
  const selectedEdge = new THREE.LineBasicMaterial({
    color: colors.selection,
    transparent: true,
    opacity: 1,
  });

  const ghost = new THREE.MeshStandardMaterial({
    color: colors.ghost,
    transparent: true,
    opacity: 0.36,
    depthWrite: false,
    side: THREE.DoubleSide,
    metalness: 0,
    roughness: 0.8,
  });

  const materials = [body, edges, hover, selection, hoverEdge, selectedEdge, ghost];
  return {
    body,
    edges,
    hover,
    selection,
    hoverEdge,
    selectedEdge,
    ghost,
    dispose(): void {
      for (const material of materials) material.dispose();
    },
  };
}

/**
 * Apply a display style to a material set.
 * Returns the resolved spec so the engine can toggle line objects + ghost.
 */
export function applyDisplayStyleToSet(
  set: ViewportMaterialSet,
  style: DisplayStyle
): DisplayStyleSpec {
  const spec = resolveDisplayStyleSpec(style);
  const body = set.body;
  const needsUpdate =
    body.wireframe !== spec.wireframe ||
    body.transparent !== spec.transparent ||
    Math.abs(body.opacity - spec.opacity) > 1e-6;
  body.wireframe = spec.wireframe;
  body.transparent = spec.transparent;
  body.opacity = spec.opacity;
  body.depthWrite = spec.transparent ? false : true;
  if (needsUpdate) body.needsUpdate = true;
  return spec;
}

/** Recolour an existing material set for a theme change (no re-creation). */
export function applyThemeToSet(set: ViewportMaterialSet, theme: ThemeName): void {
  const colors = materialPalette(theme);
  set.body.color.setHex(colors.body);
  set.edges.color.setHex(colors.edge);
  set.hover.color.setHex(colors.hover);
  set.hover.emissive.setHex(colors.hover);
  set.selection.color.setHex(colors.selection);
  set.selection.emissive.setHex(colors.selection);
  set.hoverEdge.color.setHex(colors.hover);
  set.selectedEdge.color.setHex(colors.selection);
  set.ghost.color.setHex(colors.ghost);
}

/**
 * Legacy `showZebraStripes` → display style mapping.
 *
 * Returns null when the flag is off. The note is mandatory: the old toggle was
 * named "Class-A Zebra" but only enabled a wireframe/shiny material, so it is
 * disclosed as a rename, not as a curvature check (H2/H9).
 */
export function legacyZebraMapping(
  enabled: boolean
): { readonly style: DisplayStyle; readonly note: string } | null {
  if (!enabled) return null;
  return {
    style: "wireframe",
    note:
      DISPLAY_STYLE_DESCRIPTORS.wireframe.honestyNote ??
      "旧「Class-A Zebra」开关已映射为「线框」；不提供曲率/斑马渲染 (H2)。",
  };
}

/* ==========================================================================
 * Geometry subset helpers (highlight overlays)
 * ========================================================================== */

/**
 * Build a non-indexed geometry containing only the triangles of `wantedFaces`.
 *
 * Used for the hover/selection overlays: a hover only rebuilds a handful of
 * triangles, never the whole solid (the old viewport rebuilt the entire scene,
 * audit VP-1).
 */
export function createFaceSubsetGeometry(
  geometry: THREE.BufferGeometry,
  triangleFaceIds: ArrayLike<number> | null,
  wantedFaces: ReadonlySet<number>
): THREE.BufferGeometry | null {
  if (wantedFaces.size === 0 || !triangleFaceIds) return null;
  const position = geometry.getAttribute("position");
  if (!position) return null;
  const normal = geometry.getAttribute("normal") as THREE.BufferAttribute | undefined;
  const index = geometry.getIndex();
  const triangleCount = index ? Math.floor(index.count / 3) : Math.floor(position.count / 3);
  if (triangleCount <= 0) return null;

  const positions: number[] = [];
  const normals: number[] = [];
  const hasNormals = Boolean(normal && normal.itemSize === 3);

  for (let triangle = 0; triangle < triangleCount; triangle += 1) {
    const faceId = Number(triangleFaceIds[triangle]);
    if (!wantedFaces.has(faceId)) continue;
    for (let corner = 0; corner < 3; corner += 1) {
      const vertexIndex = index ? index.getX(triangle * 3 + corner) : triangle * 3 + corner;
      positions.push(position.getX(vertexIndex), position.getY(vertexIndex), position.getZ(vertexIndex));
      if (hasNormals && normal) {
        normals.push(normal.getX(vertexIndex), normal.getY(vertexIndex), normal.getZ(vertexIndex));
      }
    }
  }
  if (positions.length === 0) return null;

  const subset = new THREE.BufferGeometry();
  subset.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  if (hasNormals) {
    subset.setAttribute("normal", new THREE.Float32BufferAttribute(normals, 3));
  }
  return subset;
}

/** Build a line geometry for the selected ids out of a 7-float polyline stream. */
export function createEdgeSubsetGeometry(
  edgePolylines: ArrayLike<number> | null,
  wantedEdges: ReadonlySet<number>
): THREE.BufferGeometry | null {
  if (!edgePolylines || wantedEdges.size === 0) return null;
  const positions: number[] = [];
  for (let index = 0; index + 6 < edgePolylines.length; index += 7) {
    const edgeId = Number(edgePolylines[index + 6]);
    if (!wantedEdges.has(edgeId)) continue;
    positions.push(
      edgePolylines[index],
      edgePolylines[index + 1],
      edgePolylines[index + 2],
      edgePolylines[index + 3],
      edgePolylines[index + 4],
      edgePolylines[index + 5]
    );
  }
  if (positions.length === 0) return null;
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  return geometry;
}

/**
 * Display-edge fallback: when the kernel ships no `edge_polylines` (e.g. a JSON
 * snapshot without edges) we derive feature edges from the tessellation with
 * `THREE.EdgesGeometry`. The kernel topology edges stay authoritative when
 * present; this is only the honest fallback so "着色 + 边线" still shows edges.
 */
export function createEdgesGeometryFallback(
  geometry: THREE.BufferGeometry,
  thresholdDeg = 20
): THREE.BufferGeometry | null {
  try {
    const edges = new THREE.EdgesGeometry(geometry, thresholdDeg);
    const position = edges.getAttribute("position");
    if (!position || position.count === 0) {
      edges.dispose();
      return null;
    }
    return edges;
  } catch {
    return null;
  }
}
