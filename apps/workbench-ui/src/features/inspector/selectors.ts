/**
 * AETHER-CAD · Inspector selectors (WP-G5)
 * ============================================================================
 * Pure derivations over the frozen contract slices of `cadStore`:
 *
 *   steps / activeStepIndex ──► active snapshot ──► face/edge metadata
 *   selectedFaceIds          ──► selected faces (+ ids the snapshot does not have)
 *   faces/edges              ──► multi-selection aggregates
 *   provenance_feature       ──► the constructive step that produced the entity
 *
 * Everything here is React-free and never mutates a contract. "Missing" is a
 * first-class outcome: a selection id that the active snapshot does not know
 * about is reported as missing (e.g. after a rebuild), never silently dropped.
 */
import type {
  ConstructiveStepSnapshot,
  EdgeMetadataContract,
  FaceMetadataContract,
} from "../../types/contracts";

/** Result of resolving the active step snapshot. */
export interface ActiveSnapshotView {
  readonly snapshot: ConstructiveStepSnapshot | null;
  readonly activeStepIndex: number;
  readonly stepCount: number;
}

/** Resolve `steps[activeStepIndex]`, guarding an out-of-range index. */
export function selectActiveSnapshot(
  state: Pick<{ steps?: readonly ConstructiveStepSnapshot[]; activeStepIndex?: number }, "steps" | "activeStepIndex">
): ActiveSnapshotView {
  const steps = state.steps ?? [];
  const rawIndex = Number.isFinite(state.activeStepIndex) ? Math.trunc(state.activeStepIndex!) : 0;
  const activeStepIndex = Math.max(0, Math.min(rawIndex, Math.max(0, steps.length - 1)));
  return {
    snapshot: steps[activeStepIndex] ?? null,
    activeStepIndex,
    stepCount: steps.length,
  };
}

/** Selected faces resolved against the active snapshot. */
export interface SelectedFaceView {
  readonly faces: readonly FaceMetadataContract[];
  /** Selected ids the snapshot does not know (rebuilt model / stale selection). */
  readonly missingIds: readonly number[];
}

/** Resolve selected face ids against the snapshot's face metadata. */
export function selectSelectedFaces(
  selectedFaceIds: readonly number[],
  snapshot: ConstructiveStepSnapshot | null | undefined
): SelectedFaceView {
  const facesById = new Map<number, FaceMetadataContract>();
  for (const face of snapshot?.faces ?? []) facesById.set(face.face_id, face);
  const faces: FaceMetadataContract[] = [];
  const missingIds: number[] = [];
  for (const id of selectedFaceIds) {
    const face = facesById.get(id);
    if (face) faces.push(face);
    else missingIds.push(id);
  }
  return { faces, missingIds };
}

/** Selected edges resolved against the active snapshot. */
export interface SelectedEdgeView {
  readonly edges: readonly EdgeMetadataContract[];
  readonly missingIds: readonly number[];
}

/** Resolve selected edge ids against the snapshot's edge metadata. */
export function selectSelectedEdges(
  selectedEdgeIds: readonly number[],
  snapshot: ConstructiveStepSnapshot | null | undefined
): SelectedEdgeView {
  const edgesById = new Map<number, EdgeMetadataContract>();
  for (const edge of snapshot?.edges ?? []) edgesById.set(edge.edge_id, edge);
  const edges: EdgeMetadataContract[] = [];
  const missingIds: number[] = [];
  for (const id of selectedEdgeIds) {
    const edge = edgesById.get(id);
    if (edge) edges.push(edge);
    else missingIds.push(id);
  }
  return { edges, missingIds };
}

/** One entry of a kind-distribution aggregate. */
export interface KindCount {
  /** Raw contract string (never normalised away). */
  readonly kind: string;
  readonly count: number;
}

/** Multi-face aggregate shown in the selection summary. */
export interface FaceAggregate {
  readonly count: number;
  readonly totalAreaMm2: number;
  readonly bySurfaceKind: readonly KindCount[];
  readonly provenanceFeatures: readonly string[];
  readonly innerCavityCount: number;
  /** True when at least one area is non-finite — the total is then incomplete. */
  readonly hasUnknownArea: boolean;
}

/** Aggregate faces by kind / provenance / total area. */
export function aggregateFaces(faces: readonly FaceMetadataContract[]): FaceAggregate {
  const kindCounts = new Map<string, number>();
  const provenance: string[] = [];
  let totalAreaMm2 = 0;
  let innerCavityCount = 0;
  let hasUnknownArea = false;
  for (const face of faces) {
    const kind = face.surface_kind || "unknown";
    kindCounts.set(kind, (kindCounts.get(kind) ?? 0) + 1);
    if (typeof face.area_mm2 === "number" && Number.isFinite(face.area_mm2)) {
      totalAreaMm2 += face.area_mm2;
    } else {
      hasUnknownArea = true;
    }
    if (face.provenance_feature && !provenance.includes(face.provenance_feature)) {
      provenance.push(face.provenance_feature);
    }
    if (face.is_inner_cavity) innerCavityCount += 1;
  }
  return {
    count: faces.length,
    totalAreaMm2,
    bySurfaceKind: [...kindCounts.entries()].map(([kind, count]) => ({ kind, count })),
    provenanceFeatures: provenance,
    innerCavityCount,
    hasUnknownArea,
  };
}

/** Multi-edge aggregate shown in the selection summary. */
export interface EdgeAggregate {
  readonly count: number;
  readonly totalLengthMm: number;
  readonly byConvexity: readonly KindCount[];
  readonly hasUnknownLength: boolean;
}

/** Aggregate edges by convexity / total length. */
export function aggregateEdges(edges: readonly EdgeMetadataContract[]): EdgeAggregate {
  const convexityCounts = new Map<string, number>();
  let totalLengthMm = 0;
  let hasUnknownLength = false;
  for (const edge of edges) {
    const convexity = edge.convexity || "Any";
    convexityCounts.set(convexity, (convexityCounts.get(convexity) ?? 0) + 1);
    if (typeof edge.length_mm === "number" && Number.isFinite(edge.length_mm)) {
      totalLengthMm += edge.length_mm;
    } else {
      hasUnknownLength = true;
    }
  }
  return {
    count: edges.length,
    totalLengthMm,
    byConvexity: [...convexityCounts.entries()].map(([kind, count]) => ({ kind, count })),
    hasUnknownLength,
  };
}

/** One provenance feature resolved against the step timeline. */
export interface ProvenanceEntry {
  readonly featureName: string;
  /** Every step whose `feature_name` equals this provenance value. */
  readonly steps: readonly ConstructiveStepSnapshot[];
}

/**
 * Resolve `face.provenance_feature` values against the constructive timeline.
 *
 * A face's provenance name must equal a step `feature_name`; when it does not
 * (e.g. the face came from a feature that was later suppressed/rolled back) the
 * entry keeps an empty `steps` list and the UI reports it as unavailable.
 */
export function selectProvenanceEntries(
  steps: readonly ConstructiveStepSnapshot[],
  featureNames: readonly string[]
): ProvenanceEntry[] {
  const seen = new Set<string>();
  const entries: ProvenanceEntry[] = [];
  for (const featureName of featureNames) {
    if (!featureName || seen.has(featureName)) continue;
    seen.add(featureName);
    entries.push({
      featureName,
      steps: steps.filter((step) => step.feature_name === featureName),
    });
  }
  return entries;
}

/** Normalised surface kind used for localised labels. */
export type SurfaceKindKey =
  | "Plane"
  | "Cylinder"
  | "Cone"
  | "Sphere"
  | "Torus"
  | "NurbsFreeform"
  | "Any"
  | "unknown";

/** Normalise the contract's `surface_kind` string; unknown values are kept. */
export function surfaceKindKey(kind: string | null | undefined): SurfaceKindKey {
  switch (kind) {
    case "Plane":
    case "Cylinder":
    case "Cone":
    case "Sphere":
    case "Torus":
    case "NurbsFreeform":
    case "Any":
      return kind;
    default:
      return "unknown";
  }
}

/** Normalised edge convexity tag. */
export type ConvexityKey = "Convex" | "Concave" | "SmoothTangent" | "Any" | "unknown";

/** Normalise the contract's `convexity` string; unknown values are kept. */
export function convexityKey(convexity: string | null | undefined): ConvexityKey {
  switch (convexity) {
    case "Convex":
    case "Concave":
    case "SmoothTangent":
    case "Any":
      return convexity;
    default:
      return "unknown";
  }
}
