/**
 * Materials tests: the four engineering display styles, honest wireframe
 * naming (H2), token-derived colours, highlight geometry subsets.
 */

import * as THREE from "three";
import { afterEach, describe, expect, it, vi } from "vitest";
import { palette } from "../../../../design/tokens";
import {
  applyDisplayStyleToSet,
  applyThemeToSet,
  createEdgeSubsetGeometry,
  createEdgesGeometryFallback,
  createFaceSubsetGeometry,
  createMaterialSet,
  legacyZebraMapping,
  materialPalette,
  resolveDisplayStyleSpec,
} from "../Materials";

describe("Materials", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("maps the four display styles to their render state", () => {
    expect(resolveDisplayStyleSpec("shaded")).toMatchObject({
      wireframe: false,
      transparent: false,
      opacity: 1,
      edgesVisible: false,
    });
    expect(resolveDisplayStyleSpec("shaded-edges").edgesVisible).toBe(true);
    expect(resolveDisplayStyleSpec("wireframe")).toMatchObject({
      wireframe: true,
      edgesVisible: false,
      ghostVisible: false,
    });
    const transparent = resolveDisplayStyleSpec("transparent");
    expect(transparent.transparent).toBe(true);
    expect(transparent.opacity).toBeLessThan(1);
    expect(transparent.edgesVisible).toBe(true);
  });

  it("renames the legacy Class-A Zebra flag to wireframe with a mandatory caveat (H2)", () => {
    expect(legacyZebraMapping(false)).toBeNull();
    const mapping = legacyZebraMapping(true);
    expect(mapping?.style).toBe("wireframe");
    expect(mapping?.note).toContain("线框");
    expect(mapping?.note).toMatch(/H2|Zebra|斑马/);
  });

  it("derives material colours from design tokens for both themes", () => {
    const dark = materialPalette("dark");
    const light = materialPalette("light");
    expect(dark.body).not.toBe(light.body);
    expect(dark.selection).toBe(new THREE.Color(palette.dark.semantic.selection).getHex());
    expect(light.selection).toBe(new THREE.Color(palette.light.semantic.selection).getHex());
    expect(dark.hover).toBe(new THREE.Color(palette.dark.status.cyan).getHex());
    expect(dark.ghost).toBe(new THREE.Color(palette.dark.status.orange).getHex());
  });

  it("applies display styles to the material set without recreating it", () => {
    const set = createMaterialSet("dark");
    const body = set.body;

    applyDisplayStyleToSet(set, "wireframe");
    expect(set.body.wireframe).toBe(true);
    expect(set.body).toBe(body);

    applyDisplayStyleToSet(set, "transparent");
    expect(set.body.wireframe).toBe(false);
    expect(set.body.transparent).toBe(true);
    expect(set.body.opacity).toBeCloseTo(0.32, 6);
    expect(set.body.depthWrite).toBe(false);

    applyDisplayStyleToSet(set, "shaded");
    expect(set.body.transparent).toBe(false);
    expect(set.body.opacity).toBe(1);
    set.dispose();
  });

  it("recolours an existing set on theme switch", () => {
    const set = createMaterialSet("dark");
    const darkBody = set.body.color.getHex();
    applyThemeToSet(set, "light");
    expect(set.body.color.getHex()).toBe(materialPalette("light").body);
    expect(set.body.color.getHex()).not.toBe(darkBody);
    set.dispose();
  });

  it("disposes every material exactly once", () => {
    const set = createMaterialSet("dark");
    const spies = [
      vi.spyOn(set.body, "dispose"),
      vi.spyOn(set.edges, "dispose"),
      vi.spyOn(set.hover, "dispose"),
      vi.spyOn(set.selection, "dispose"),
      vi.spyOn(set.ghost, "dispose"),
    ];
    set.dispose();
    for (const spy of spies) expect(spy).toHaveBeenCalledTimes(1);
  });

  it("builds face highlight geometry for a subset of face ids", () => {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute(
      "position",
      new THREE.Float32BufferAttribute(
        [
          0, 0, 0, 1, 0, 0, 0, 1, 0,
          1, 0, 0, 1, 1, 0, 0, 1, 0,
          2, 0, 0, 3, 0, 0, 2, 1, 0,
        ],
        3
      )
    );
    const faceIds = [1, 1, 2];

    const selected = createFaceSubsetGeometry(geometry, faceIds, new Set([2]));
    expect(selected?.getAttribute("position").count).toBe(3);
    const both = createFaceSubsetGeometry(geometry, faceIds, new Set([1, 2]));
    expect(both?.getAttribute("position").count).toBe(9);
    expect(createFaceSubsetGeometry(geometry, faceIds, new Set())).toBeNull();
    expect(createFaceSubsetGeometry(geometry, faceIds, new Set([99]))).toBeNull();
    expect(createFaceSubsetGeometry(geometry, null, new Set([1]))).toBeNull();
    selected?.dispose();
    both?.dispose();
    geometry.dispose();
  });

  it("builds edge highlight geometry from the 7-float polyline stream", () => {
    const polylines = [
      0, 0, 0, 10, 0, 0, 1,
      10, 0, 0, 10, 10, 0, 2,
    ];
    const subset = createEdgeSubsetGeometry(polylines, new Set([2]));
    expect(subset?.getAttribute("position").count).toBe(2);
    expect(createEdgeSubsetGeometry(polylines, new Set())).toBeNull();
    expect(createEdgeSubsetGeometry(null, new Set([1]))).toBeNull();
    subset?.dispose();
  });

  it("falls back to EdgesGeometry feature edges when the kernel ships none", () => {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute(
      "position",
      new THREE.Float32BufferAttribute(
        [-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0],
        3
      )
    );
    geometry.setIndex([0, 1, 2, 0, 2, 3]);
    const edges = createEdgesGeometryFallback(geometry);
    expect(edges).not.toBeNull();
    // A coplanar quad keeps only its 4 boundary edges (8 line vertices).
    expect(edges?.getAttribute("position").count).toBe(8);
    edges?.dispose();
    geometry.dispose();
  });
});
