import { BackendError, type ManufacturingExportKind } from "../api/backendClient";
import type {
  ConstructiveStepSnapshot,
  TessellatedSolidContract,
  UiParameterContract,
} from "../types/contracts";

function makeBoxMesh(
  ox: number,
  oy: number,
  oz: number,
  dx: number,
  dy: number,
  dz: number
): TessellatedSolidContract {
  const x0 = ox,
    x1 = ox + dx;
  const y0 = oy,
    y1 = oy + dy;
  const z0 = oz,
    z1 = oz + dz;
  const positions = [
    x0, y0, z0, x1, y0, z0, x1, y1, z0, x0, y1, z0,
    x0, y0, z1, x1, y0, z1, x1, y1, z1, x0, y1, z1,
  ];
  const normals = [
    -0.5, -0.5, -0.5, 0.5, -0.5, -0.5, 0.5, 0.5, -0.5, -0.5, 0.5, -0.5,
    -0.5, -0.5, 0.5, 0.5, -0.5, 0.5, 0.5, 0.5, 0.5, -0.5, 0.5, 0.5,
  ];
  const indices = [
    0, 2, 1, 0, 3, 2,
    4, 5, 6, 4, 6, 7,
    0, 1, 5, 0, 5, 4,
    1, 2, 6, 1, 6, 5,
    2, 3, 7, 2, 7, 6,
    3, 0, 4, 3, 4, 7,
  ];
  const edge_polylines = [
    x0, y0, z0, x1, y0, z0, 1,
    x1, y0, z0, x1, y1, z0, 2,
    x1, y1, z0, x0, y1, z0, 3,
    x0, y1, z0, x0, y0, z0, 4,
    x0, y0, z1, x1, y0, z1, 5,
    x1, y0, z1, x1, y1, z1, 6,
    x1, y1, z1, x0, y1, z1, 7,
    x0, y1, z1, x0, y0, z1, 8,
    x0, y0, z0, x0, y0, z1, 9,
    x1, y0, z0, x1, y0, z1, 10,
    x1, y1, z0, x1, y1, z1, 11,
    x0, y1, z0, x0, y1, z1, 12,
  ];
  return {
    positions,
    normals,
    dist_to_intersection: new Array(8).fill(1.0),
    indices,
    triangle_face_ids: [1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6],
    edge_polylines,
  };
}

export const DEFAULT_SERVO_VALVE_AETHER = `// AETHER-CAD Aerospace Hydraulic Servo Valve Housing
@param(group = "Valve Body", min = 60mm, max = 250mm)
param body_length = 120.000mm;
@param(group = "Valve Body", min = 40mm, max = 180mm)
param body_width = 80.000mm;
@param(group = "Valve Body", min = 20mm, max = 120mm)
param body_height = 50.000mm;
@param(group = "Main Bore (H7)", min = 8mm, max = 40mm)
param bore_diam = 24.000mm +-0.021mm;
@param(group = "Finishing", min = 0.5mm, max = 10mm)
param edge_fillet = 2.500mm;

let valve_housing = box(dx = body_length, dy = body_width, dz = body_height)
    |> drill_hole(center = [60.0mm, 40.0mm, 0.0mm], diameter = bore_diam, depth = body_height)
    |> pattern_circular(count = 6, pcd = 64.0mm, hole_diam = 6.5mm, center = [60.0mm, 40.0mm, 0.0mm], depth = body_height)
    |> fillet(target = edges(convex && axis_max(+Z)), radius = edge_fillet);
`;

export function parseMockParams(src: string): UiParameterContract[] {
  const regex =
    /@param\(group\s*=\s*"([^"]+)",\s*min\s*=\s*([\d.]+)mm,\s*max\s*=\s*([\d.]+)mm\)\s*\nparam\s+([a-zA-Z0-9_]+)\s*=\s*([\d.]+)mm(?:\s*\+-([\d.]+)mm)?;/g;
  const params: UiParameterContract[] = [];
  let m: RegExpExecArray | null;
  while ((m = regex.exec(src)) !== null) {
    const full = m[0];
    const valStr = m[5] + "mm";
    const relValIdx = full.lastIndexOf(valStr);
    const startByte = m.index + relValIdx;
    const endByte = startByte + valStr.length;
    const tol = m[6] ? parseFloat(m[6]) : null;
    params.push({
      name: m[4],
      group: m[1],
      label: m[4],
      value: parseFloat(m[5]),
      min: parseFloat(m[2]),
      max: parseFloat(m[3]),
      step: 0.5,
      unit: "Millimeter",
      tolerance_upper: tol,
      tolerance_lower: tol ? -tol : null,
      literal_span: {
        start_byte: startByte,
        end_byte: endByte,
        start_line: src.slice(0, startByte).split("\n").length,
        start_col: 1,
        end_line: src.slice(0, endByte).split("\n").length,
        end_col: 1,
      },
      mutability_kind: "SingleParamRef",
    });
  }
  return params;
}

export function buildMockSnapshots(params: UiParameterContract[]): ConstructiveStepSnapshot[] {
  const getP = (name: string, def: number) =>
    params.find((p) => p.name === name)?.value ?? def;
  const L = getP("body_length", 120);
  const W = getP("body_width", 80);
  const H = getP("body_height", 50);
  const D = getP("bore_diam", 24);
  const R = D * 0.5;
  const baseVol = L * W * H;
  const boreVol = Math.PI * R * R * H;
  const patVol = 6 * Math.PI * 3.25 * 3.25 * H;

  return [
    {
      step_index: 0,
      feature_name: "valve_housing_base",
      op_kind: "Extrude",
      source_span: { start_byte: 0, end_byte: 0, start_line: 13, start_col: 1, end_line: 13, end_col: 70 },
      volume_before_mm3: 0,
      volume_after_mm3: baseVol,
      volume_delta_mm3: baseVol,
      surface_area_mm2: 2 * (L * W + W * H + L * H),
      center_of_mass_mm: [L * 0.5, W * 0.5, H * 0.5],
      bbox_min_mm: [0, 0, 0],
      bbox_max_mm: [L, W, H],
      is_watertight: true,
      execution_time_ms: 1.4,
      main_solid_mesh: makeBoxMesh(0, 0, 0, L, W, H),
      ghost_tool_mesh: null,
      faces: [
        {
          face_id: 2,
          surface_kind: "Plane",
          area_mm2: L * W,
          centroid_mm: [L * 0.5, W * 0.5, H],
          normal: [0, 0, 1],
          bbox_min_mm: [0, 0, H],
          bbox_max_mm: [L, W, H],
          provenance_feature: "valve_housing_base",
          is_inner_cavity: false,
        },
      ],
      edges: [],
      healing_warning: null,
    },
    {
      step_index: 1,
      feature_name: "main_servo_bore",
      op_kind: "BooleanSubtract",
      source_span: { start_byte: 0, end_byte: 0, start_line: 14, start_col: 1, end_line: 14, end_col: 80 },
      volume_before_mm3: baseVol,
      volume_after_mm3: baseVol - boreVol,
      volume_delta_mm3: -boreVol,
      surface_area_mm2: 2 * (L * W + W * H + L * H) + Math.PI * D * H,
      center_of_mass_mm: [L * 0.5, W * 0.5, H * 0.5],
      bbox_min_mm: [0, 0, 0],
      bbox_max_mm: [L, W, H],
      is_watertight: true,
      execution_time_ms: 4.8,
      main_solid_mesh: makeBoxMesh(0, 0, 0, L, W, H),
      ghost_tool_mesh: makeBoxMesh(L * 0.5 - R, W * 0.5 - R, 0, D, D, H),
      faces: [
        {
          face_id: 7,
          surface_kind: "Cylinder",
          area_mm2: Math.PI * D * H,
          centroid_mm: [L * 0.5, W * 0.5, H * 0.5],
          normal: [0, 0, 1],
          bbox_min_mm: [L * 0.5 - R, W * 0.5 - R, 0],
          bbox_max_mm: [L * 0.5 + R, W * 0.5 + R, H],
          provenance_feature: "main_servo_bore",
          is_inner_cavity: true,
          cylinder_radius_mm: R,
        },
      ],
      edges: [],
      healing_warning: null,
    },
    {
      step_index: 2,
      feature_name: "bolt_circle_6xM6",
      op_kind: "CircularPattern",
      source_span: { start_byte: 0, end_byte: 0, start_line: 15, start_col: 1, end_line: 15, end_col: 95 },
      volume_before_mm3: baseVol - boreVol,
      volume_after_mm3: baseVol - boreVol - patVol,
      volume_delta_mm3: -patVol,
      surface_area_mm2: 2 * (L * W + W * H + L * H) + Math.PI * D * H + 6 * Math.PI * 6.5 * H,
      center_of_mass_mm: [L * 0.5, W * 0.5, H * 0.5],
      bbox_min_mm: [0, 0, 0],
      bbox_max_mm: [L, W, H],
      is_watertight: true,
      execution_time_ms: 7.2,
      main_solid_mesh: makeBoxMesh(0, 0, 0, L, W, H),
      ghost_tool_mesh: makeBoxMesh(L * 0.5 + 28, W * 0.5 - 3.25, 0, 6.5, 6.5, H),
      faces: [],
      edges: [],
      healing_warning: null,
    },
    {
      step_index: 3,
      feature_name: "top_edge_fillet",
      op_kind: "Fillet",
      source_span: { start_byte: 0, end_byte: 0, start_line: 16, start_col: 1, end_line: 16, end_col: 72 },
      volume_before_mm3: baseVol - boreVol - patVol,
      volume_after_mm3: baseVol - boreVol - patVol - 240,
      volume_delta_mm3: -240,
      surface_area_mm2: 2 * (L * W + W * H + L * H),
      center_of_mass_mm: [L * 0.5, W * 0.5, H * 0.5],
      bbox_min_mm: [0, 0, 0],
      bbox_max_mm: [L, W, H],
      is_watertight: true,
      execution_time_ms: 3.1,
      main_solid_mesh: makeBoxMesh(0, 0, 0, L, W, H),
      ghost_tool_mesh: null,
      faces: [],
      edges: [],
      healing_warning:
        getP("edge_fillet", 2.5) > 8.0
          ? {
              feature_name: "top_edge_fillet",
              requested_value_mm: getP("edge_fillet", 2.5),
              fallback_value_mm: 7.5,
              reason: "Fillet ribbon self-intersection above 8.0mm; auto-degraded.",
              offending_edge_ids: [5, 6, 7, 8],
              suggested_code_patch: "fillet(radius = 7.5mm)",
            }
          : null,
    },
  ];
}

export function generateMockStepAp242(name: string, params: UiParameterContract[]): string {
  const L = params.find((p) => p.name === "body_length")?.value ?? 120;
  const W = params.find((p) => p.name === "body_width")?.value ?? 80;
  const H = params.find((p) => p.name === "body_height")?.value ?? 50;
  const D = params.find((p) => p.name === "bore_diam")?.value ?? 24;
  return [
    "ISO-10303-21;",
    "HEADER;",
    "FILE_DESCRIPTION(('AETHER-CAD Industrial Exact B-Rep Export'),'2;1');",
    `FILE_NAME('${name}.stp','2026-11-26T00:00:00',('AETHER-CAD'),('AETHER-KERNEL'),'AETHER-1.0','AETHER-CAD','');`,
    "FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 }'));",
    "ENDSEC;",
    "DATA;",
    "#1 = APPLICATION_CONTEXT('core data for automotive mechanical design processes');",
    `#2 = PRODUCT('${name}','${name}','',(#1));`,
    `#3 = CARTESIAN_POINT('',(0.0, 0.0, ${H.toFixed(6)}));`,
    `#4 = CARTESIAN_POINT('',(${(L * 0.5).toFixed(6)}, ${(W * 0.5).toFixed(6)}, 0.0));`,
    `#5 = CYLINDRICAL_SURFACE('',#4,${(D * 0.5).toFixed(6)});`,
    "#6 = CLOSED_SHELL('',(#5));",
    `#7 = MANIFOLD_SOLID_BREP('${name}',#6);`,
    "ENDSEC;",
    "END-ISO-10303-21;",
  ].join("\n");
}

export function generateMockIges53(name: string): string {
  const pad80 = (s: string, sec: string, idx: number) =>
    `${s.padEnd(72, " ")}${sec}${String(idx).padStart(7, "0")}`;
  return [
    pad80("AETHER-CAD Industrial IGES 5.3 Export", "S", 1),
    pad80(`1H,,1H;,${name.length + 4}H${name}.igs,10HAETHER-CAD;`, "G", 1),
    pad80("S0000001G0000001D0000000P0000000", "T", 1),
  ].join("\n");
}

export function generateMockLaserDxf(params: UiParameterContract[]): string {
  const L = params.find((p) => p.name === "body_length")?.value ?? 120;
  const W = params.find((p) => p.name === "body_width")?.value ?? 80;
  const R = (params.find((p) => p.name === "bore_diam")?.value ?? 24) * 0.5;
  return [
    "0", "SECTION", "2", "HEADER", "9", "$ACADVER", "1", "AC1027", "9", "$INSUNITS", "70", "4", "0", "ENDSEC",
    "0", "SECTION", "2", "ENTITIES",
    "0", "LINE", "8", "CUT_OUTER", "10", "0.0", "20", "0.0", "30", "0.0", "11", `${L}`, "21", "0.0", "31", "0.0",
    "0", "LINE", "8", "CUT_OUTER", "10", `${L}`, "20", "0.0", "30", "0.0", "11", `${L}`, "21", `${W}`, "31", "0.0",
    "0", "CIRCLE", "8", "CUT_INNER", "10", `${L * 0.5}`, "20", `${W * 0.5}`, "30", "0.0", "40", `${R}`,
    "0", "LINE", "8", "BEND_UP", "10", "30.0", "20", "0.0", "30", "0.0", "11", "30.0", "21", `${W}`, "31", "0.0",
    "0", "ENDSEC", "0", "EOF",
  ].join("\n");
}

export interface BinaryMeshHeader {
  magic: number;
  version: number;
  stepIndex: number;
  vertexCount: number;
  indexCount: number;
  triangleCount: number;
  edgePolylineFloatCount: number;
  hasGhostMesh: boolean;
  ghostVertexCount: number;
  ghostIndexCount: number;
  volumeAfterMm3: number;
  volumeDeltaMm3: number;
}

export function parseBinaryMeshPacketHeader(buf: ArrayBuffer): BinaryMeshHeader | null {
  if (buf.byteLength < 64) return null;
  const view = new DataView(buf);
  const magic = view.getUint32(0, true);
  if (magic !== 0x41455448) return null;
  return {
    magic,
    version: view.getUint32(4, true),
    stepIndex: view.getUint32(8, true),
    vertexCount: view.getUint32(12, true),
    indexCount: view.getUint32(16, true),
    triangleCount: view.getUint32(20, true),
    edgePolylineFloatCount: view.getUint32(24, true),
    hasGhostMesh: view.getUint32(28, true) !== 0,
    ghostVertexCount: view.getUint32(32, true),
    ghostIndexCount: view.getUint32(36, true),
    volumeAfterMm3: view.getFloat64(40, true),
    volumeDeltaMm3: view.getFloat64(48, true),
  };
}

// ===========================================================================
// Offline workbench scenario
//
// Everything below fabricates geometry/export data for the deterministic
// offline demo. It lives in this module (and only this module) so that a
// production build — which never enables `VITE_USE_MOCK=1` — can replace the
// whole file with a stub and ship none of it.
// ===========================================================================

export interface MockWorkbenchData {
  sourceCode: string;
  parameters: UiParameterContract[];
  steps: ConstructiveStepSnapshot[];
}

/** The complete deterministic offline scenario. */
export function createMockWorkbenchData(): MockWorkbenchData {
  const parameters = parseMockParams(DEFAULT_SERVO_VALVE_AETHER);
  const steps = buildMockSnapshots(parameters);
  return { sourceCode: DEFAULT_SERVO_VALVE_AETHER, parameters, steps };
}

/**
 * Fabricated manufacturing exports for mock mode. The `MOCK_` filename prefix is
 * deliberate: a user must never mistake these for kernel output.
 */
export function createMockExport(
  kind: ManufacturingExportKind,
  parameters: UiParameterContract[]
): { filename: string; content: string } {
  switch (kind) {
    case "stp":
      return {
        filename: "MOCK_AetherServoValve_AP242.stp",
        content: generateMockStepAp242("MOCK_AetherServoValve_AP242", parameters),
      };
    case "igs":
      return {
        filename: "MOCK_AetherServoValve.igs",
        content: generateMockIges53("MOCK_AetherServoValve"),
      };
    case "dxf":
      return {
        filename: "MOCK_AetherServoValve_LaserFlat.dxf",
        content: generateMockLaserDxf(parameters),
      };
    default:
      throw new BackendError(
        `Mock mode does not implement the '${kind}' exporter. Disable VITE_USE_MOCK and run the live kernel (crates/aether-app) to export it.`
      );
  }
}

/** Fabricated VLM 4-quadrant inspection report shown only in mock mode. */
export function createMockVlmReport(
  activeStep: ConstructiveStepSnapshot | undefined
): string {
  if (!activeStep) return "No active snapshot";
  return `[MOCK] VLM 4-Quad Inspection: ${activeStep.feature_name} | Vol=${activeStep.volume_after_mm3.toFixed(1)}mm³ | Watertight=${activeStep.is_watertight}`;
}
