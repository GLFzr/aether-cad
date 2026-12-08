/**
 * AETHER-CAD · Inspector test fixtures (WP-G5)
 * ============================================================================
 * Deterministic contract fixtures shared by the inspector test files. They are
 * plain contract objects (no magic values beyond clearly-labelled defaults) so
 * every assertion can point at the fixture field it verifies.
 */
import type {
  ConstructiveStepSnapshot,
  EdgeMetadataContract,
  FaceMetadataContract,
  TessellatedSolidContract,
} from "../../types/contracts";

/** Empty tessellation (the inspector never reads mesh arrays). */
export const EMPTY_MESH: TessellatedSolidContract = {
  positions: [],
  normals: [],
  dist_to_intersection: [],
  indices: [],
  triangle_face_ids: [],
  edge_polylines: [],
};

/** Overrides accepted by {@link makeSnapshot} — includes the optional WP-D1 keys. */
export type SnapshotOverrides = Partial<ConstructiveStepSnapshot> & Record<string, unknown>;

/** Build a face contract with deterministic defaults. */
export function makeFace(overrides: Partial<FaceMetadataContract> = {}): FaceMetadataContract {
  return {
    face_id: 12,
    surface_kind: "Plane",
    area_mm2: 412.7,
    centroid_mm: [10, 20, 30],
    normal: [0, 0, 1],
    bbox_min_mm: [0, 0, 30],
    bbox_max_mm: [40, 20, 30],
    provenance_feature: "valve_housing_base",
    is_inner_cavity: false,
    cylinder_radius_mm: null,
    ...overrides,
  };
}

/** Build an edge contract with deterministic defaults. */
export function makeEdge(overrides: Partial<EdgeMetadataContract> = {}): EdgeMetadataContract {
  return {
    edge_id: 3,
    length_mm: 120,
    midpoint_mm: [60, 0, 25],
    tangent: [1, 0, 0],
    dihedral_angle_deg: 90,
    convexity: "Convex",
    adjacent_face_ids: [2, 5],
    ...overrides,
  };
}

/** Build a constructive step snapshot with deterministic defaults. */
export function makeSnapshot(overrides: SnapshotOverrides = {}): ConstructiveStepSnapshot {
  const base: ConstructiveStepSnapshot = {
    step_index: 0,
    feature_name: "valve_housing_base",
    op_kind: "Extrude",
    source_span: {
      start_byte: 0,
      end_byte: 10,
      start_line: 13,
      start_col: 1,
      end_line: 13,
      end_col: 70,
    },
    volume_before_mm3: 0,
    volume_after_mm3: 480000,
    volume_delta_mm3: 480000,
    surface_area_mm2: 31200,
    center_of_mass_mm: [60, 40, 25],
    bbox_min_mm: [0, 0, 0],
    bbox_max_mm: [120, 80, 50],
    is_watertight: true,
    execution_time_ms: 4.2,
    main_solid_mesh: EMPTY_MESH,
    ghost_tool_mesh: null,
    faces: [],
    edges: [],
    healing_warning: null,
  };
  return { ...base, ...overrides } as ConstructiveStepSnapshot;
}

/**
 * Snapshot carrying the WP-D1 mass channel in its real (snake_case) payload
 * shape, as serialized by `crates/aether-contracts/src/lib.rs:605-668`.
 */
export function makeMassSnapshot(): ConstructiveStepSnapshot {
  return makeSnapshot({
    density_kg_m3: 7850,
    mass_kg: 3.768,
    inertia_world_origin_kg_m2: [
      [0.016, 0.001, 0.002],
      [0.001, 0.021, 0.003],
      [0.002, 0.003, 0.028],
    ],
    inertia_components_kg_m2: [0.016, 0.021, 0.028, 0.001, 0.002, 0.003],
    mass_property_accuracy: "BrepIntegration",
    mass_property_note: null,
    density_source: "AssumedDefault",
  });
}

/** Snapshot whose backend has no second-moment integrator (inertia unknown). */
export function makeAnalyticMassSnapshot(): ConstructiveStepSnapshot {
  return makeSnapshot({
    density_kg_m3: 7850,
    mass_kg: 3.768,
    inertia_world_origin_kg_m2: null,
    inertia_components_kg_m2: null,
    mass_property_accuracy: "AnalyticVolumeOnly",
    mass_property_note:
      "the owning backend has no second-moment integrator (the pure-Rust analytic kernel always reports inertia as unavailable, contract D5); the inertia tensor is unknown, not zero",
    density_source: "AssumedDefault",
  });
}
