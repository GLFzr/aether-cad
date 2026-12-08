/**
 * AETHER-CAD · Clipping / section (WP-G3)
 * ============================================================================
 * Client-side section planes. **Honesty (capability matrix H4)**: this is a
 * visual clipping plane in the browser, *not* precise section-cut geometry.
 * The UI label is therefore "可视裁剪（近似）" and the disclaimer string below is
 * exported so the HUD, the report and future panels cannot drift apart.
 *
 * three.js sign convention (verified against the r170 clipping shader):
 *   fragment discarded ⇔ `plane.distanceToPoint(position) < 0`
 * hence for "keep coordinate ≤ value" the plane normal points along the
 * **negative** axis with constant = value (this is what the legacy hard-coded
 * `Plane(0,0,-1, sectionCutZ)` did for Z).
 * ============================================================================
 */

import * as THREE from "three";
import {
  SECTION_AXES,
  type SectionAxis,
  type SectionState,
} from "../types";

/** UI copy for the approximate section (H4). */
export const SECTION_DISCLAIMER = "可视裁剪（近似）";

/** Longer honest explanation (tooltip / HUD chip title). */
export const SECTION_DISCLAIMER_DETAIL =
  "客户端裁剪平面：仅隐藏一侧像素，不是精确剖面几何；精确剖面需内核 MCP 通道 (H4)。";

/** Unit axis vectors. */
export const SECTION_AXIS_VECTORS: Readonly<Record<SectionAxis, THREE.Vector3>> = {
  x: new THREE.Vector3(1, 0, 0),
  y: new THREE.Vector3(0, 1, 0),
  z: new THREE.Vector3(0, 0, 1),
};

/** Human labels for axes (HUD slider). */
export const SECTION_AXIS_LABELS: Readonly<Record<SectionAxis, string>> = {
  x: "X 轴",
  y: "Y 轴",
  z: "Z 轴",
};

/** Next axis in UI order (Z → X → Y → Z). */
export function nextSectionAxis(axis: SectionAxis): SectionAxis {
  const index = SECTION_AXES.indexOf(axis);
  return SECTION_AXES[(index + 1) % SECTION_AXES.length];
}

/**
 * Compute the three.js clipping plane for a section state.
 *
 * `enabled:false` still returns a valid plane (callers decide whether to attach
 * it) so the same object can be mutated when the user drags the depth slider —
 * mutating the plane needs no shader recompile.
 */
export function computeClippingPlane(section: SectionState): THREE.Plane {
  const axis = SECTION_AXIS_VECTORS[section.axis] ?? SECTION_AXIS_VECTORS.z;
  const sign = section.flipped ? 1 : -1;
  // Avoid `-0` components (they break deep-equality tests and render no useful
  // information); `zeroSafe` normalises both signed zeroes to +0.
  const zeroSafe = (value: number): number => (value === 0 ? 0 : value);
  const normal = new THREE.Vector3(
    zeroSafe(axis.x * sign),
    zeroSafe(axis.y * sign),
    zeroSafe(axis.z * sign)
  );
  const constant = section.flipped ? -section.value : section.value;
  return new THREE.Plane(normal, constant);
}

/** True when a world point is removed by the section plane. */
export function isPointClipped(plane: THREE.Plane, point: [number, number, number]): boolean {
  return plane.distanceToPoint(new THREE.Vector3(point[0], point[1], point[2])) < 0;
}

/** Mutable material surface the controller can drive. */
interface ClippingMaterial {
  clippingPlanes: THREE.Plane[] | null;
  clipShadows?: boolean;
  needsUpdate: boolean;
}

/**
 * Owns the section state and one reusable `THREE.Plane` instance.
 * The engine pushes this plane into every material of the material set.
 */
export class ClippingController {
  private readonly plane = new THREE.Plane();
  private state: SectionState;

  constructor(initial: Partial<SectionState> = {}) {
    this.state = {
      enabled: initial.enabled ?? false,
      axis: initial.axis ?? "z",
      value: Number.isFinite(initial.value) ? (initial.value as number) : 50,
      flipped: initial.flipped ?? false,
    };
    this.syncPlane();
  }

  /** Current immutable section state. */
  getSection(): SectionState {
    return this.state;
  }

  /** True when the section is switched on. */
  get enabled(): boolean {
    return this.state.enabled;
  }

  /** The live plane object (mutated in place on every change). */
  getPlane(): THREE.Plane {
    return this.plane;
  }

  /** Planes to attach to materials: `[]` when disabled. */
  getPlanes(): THREE.Plane[] {
    return this.state.enabled ? [this.plane] : [];
  }

  /** Update (partially) the section state; returns the new state. */
  setSection(patch: Partial<SectionState>): SectionState {
    this.state = {
      enabled: patch.enabled ?? this.state.enabled,
      axis: patch.axis ?? this.state.axis,
      value: Number.isFinite(patch.value) ? (patch.value as number) : this.state.value,
      flipped: patch.flipped ?? this.state.flipped,
    };
    this.syncPlane();
    return this.state;
  }

  /** Toggle the section on/off. */
  toggle(): boolean {
    this.setSection({ enabled: !this.state.enabled });
    return this.state.enabled;
  }

  /** Flip which side is removed. */
  flip(): void {
    this.setSection({ flipped: !this.state.flipped });
  }

  /**
   * Attach/detach the current plane on the supplied materials.
   * Returns true when the plane count changed (a shader recompile is needed).
   */
  applyToMaterials(materials: readonly ClippingMaterial[]): boolean {
    const planes = this.getPlanes();
    let changed = false;
    for (const material of materials) {
      const currentCount = material.clippingPlanes?.length ?? 0;
      if (currentCount !== planes.length) changed = true;
      material.clippingPlanes = planes;
      if (planes.length > 0) material.clipShadows = false;
    }
    if (changed) {
      for (const material of materials) material.needsUpdate = true;
    }
    return changed;
  }

  private syncPlane(): void {
    const next = computeClippingPlane(this.state);
    this.plane.normal.copy(next.normal);
    this.plane.constant = next.constant;
  }
}
