export type PhysicalUnit =
  | "Millimeter"
  | "Centimeter"
  | "Meter"
  | "Inch"
  | "Degree"
  | "Radian"
  | "Newton"
  | "MegaPascal"
  | "Dimensionless";

export type ParamMutabilityKind =
  | "DirectLiteral"
  | "SingleParamRef"
  | "CompoundExpression";

export interface SourceSpanContract {
  start_byte: number;
  end_byte: number;
  start_line: number;
  start_col: number;
  end_line: number;
  end_col: number;
}

export interface UiParameterContract {
  name: string;
  group: string;
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  unit: PhysicalUnit;
  tolerance_upper?: number | null;
  tolerance_lower?: number | null;
  literal_span: SourceSpanContract;
  mutability_kind: ParamMutabilityKind;
}

export interface FaceMetadataContract {
  face_id: number;
  surface_kind: string;
  area_mm2: number;
  centroid_mm: [number, number, number];
  normal: [number, number, number];
  bbox_min_mm: [number, number, number];
  bbox_max_mm: [number, number, number];
  provenance_feature: string;
  is_inner_cavity: boolean;
  cylinder_radius_mm?: number | null;
}

export interface EdgeMetadataContract {
  edge_id: number;
  length_mm: number;
  midpoint_mm: [number, number, number];
  tangent: [number, number, number];
  dihedral_angle_deg: number;
  convexity: "Any" | "Convex" | "Concave" | "SmoothTangent";
  adjacent_face_ids: number[];
}

export interface TessellatedSolidContract {
  positions: number[];
  normals: number[];
  dist_to_intersection: number[];
  indices: number[];
  triangle_face_ids: number[];
  edge_polylines: number[];
}

export interface SelfHealingWarningContract {
  feature_name: string;
  requested_value_mm: number;
  fallback_value_mm: number;
  reason: string;
  offending_edge_ids: number[];
  suggested_code_patch: string;
}

export interface ConstructiveStepSnapshot {
  step_index: number;
  feature_name: string;
  op_kind: string;
  source_span: SourceSpanContract;
  volume_before_mm3: number;
  volume_after_mm3: number;
  volume_delta_mm3: number;
  surface_area_mm2: number;
  center_of_mass_mm: [number, number, number];
  bbox_min_mm: [number, number, number];
  bbox_max_mm: [number, number, number];
  is_watertight: boolean;
  execution_time_ms: number;
  main_solid_mesh: TessellatedSolidContract;
  ghost_tool_mesh?: TessellatedSolidContract | null;
  faces: FaceMetadataContract[];
  edges: EdgeMetadataContract[];
  healing_warning?: SelfHealingWarningContract | null;
}

export interface SpatialAnchorContract {
  anchor_id: string;
  target_feature_name: string;
  picked_face_ids: number[];
  picked_edge_ids: number[];
  brush_stroke_world_pts: [number, number, number][];
  local_normal: [number, number, number];
  inferred_semantic_selector: string;
  user_prompt_note: string;
}
