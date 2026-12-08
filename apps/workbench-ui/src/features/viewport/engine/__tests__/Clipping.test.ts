/**
 * Clipping tests: plane orientation/sign convention, flip, axis switching and
 * material attachment (all labelled "可视裁剪（近似）" for H4).
 */

import * as THREE from "three";
import { describe, expect, it } from "vitest";
import {
  ClippingController,
  SECTION_DISCLAIMER,
  SECTION_DISCLAIMER_DETAIL,
  computeClippingPlane,
  isPointClipped,
  nextSectionAxis,
} from "../Clipping";

function materialLike(): {
  clippingPlanes: THREE.Plane[] | null;
  clipShadows?: boolean;
  needsUpdate: boolean;
} {
  return { clippingPlanes: null, needsUpdate: false };
}

describe("Clipping", () => {
  it("keeps the lower side for an unflipped section and clips above it (H4 semantics)", () => {
    const plane = computeClippingPlane({ enabled: true, axis: "z", value: 50, flipped: false });
    expect(plane.normal.toArray()).toEqual([0, 0, -1]);
    expect(plane.constant).toBe(50);
    expect(isPointClipped(plane, [0, 0, 80])).toBe(true);
    expect(isPointClipped(plane, [0, 0, 20])).toBe(false);
    expect(isPointClipped(plane, [0, 0, 50])).toBe(false);
  });

  it("flips which side is kept", () => {
    const plane = computeClippingPlane({ enabled: true, axis: "z", value: 50, flipped: true });
    expect(plane.normal.toArray()).toEqual([0, 0, 1]);
    expect(plane.constant).toBe(-50);
    expect(isPointClipped(plane, [0, 0, 80])).toBe(false);
    expect(isPointClipped(plane, [0, 0, 20])).toBe(true);
  });

  it("supports arbitrary axes", () => {
    const xPlane = computeClippingPlane({ enabled: true, axis: "x", value: 10, flipped: false });
    expect(xPlane.normal.toArray()).toEqual([-1, 0, 0]);
    expect(xPlane.constant).toBe(10);
    expect(isPointClipped(xPlane, [20, 0, 0])).toBe(true);

    const yPlane = computeClippingPlane({ enabled: true, axis: "y", value: -5, flipped: true });
    expect(yPlane.normal.toArray()).toEqual([0, 1, 0]);
    expect(yPlane.constant).toBe(5);
    expect(isPointClipped(yPlane, [0, -10, 0])).toBe(true);
  });

  it("attaches and detaches the plane on materials", () => {
    const controller = new ClippingController({ axis: "z", value: 40 });
    const material = materialLike();

    expect(controller.applyToMaterials([material])).toBe(false);
    expect(material.clippingPlanes).toHaveLength(0);

    controller.setSection({ enabled: true });
    expect(controller.applyToMaterials([material])).toBe(true);
    expect(material.clippingPlanes).toHaveLength(1);
    expect(material.needsUpdate).toBe(true);

    // Depth changes mutate the same plane object → no shader recompile.
    const plane = controller.getPlane();
    material.needsUpdate = false;
    controller.setSection({ value: 12 });
    expect(controller.applyToMaterials([material])).toBe(false);
    expect(material.needsUpdate).toBe(false);
    expect(plane.constant).toBe(12);

    controller.toggle();
    expect(controller.enabled).toBe(false);
    controller.applyToMaterials([material]);
    expect(material.clippingPlanes).toHaveLength(0);
  });

  it("cycles section axes in Z → X → Y order", () => {
    expect(nextSectionAxis("z")).toBe("x");
    expect(nextSectionAxis("x")).toBe("y");
    expect(nextSectionAxis("y")).toBe("z");
  });

  it("states the approximate nature of the section in its copy", () => {
    expect(SECTION_DISCLAIMER).toBe("可视裁剪（近似）");
    expect(SECTION_DISCLAIMER_DETAIL).toMatch(/近似|不是精确|H4/);
  });

  it("starts disabled and can be flipped back and forth", () => {
    const controller = new ClippingController();
    expect(controller.enabled).toBe(false);
    expect(controller.getPlanes()).toHaveLength(0);
    controller.setSection({ enabled: true });
    controller.flip();
    expect(controller.getSection().flipped).toBe(true);
    controller.flip();
    expect(controller.getSection().flipped).toBe(false);
  });
});
