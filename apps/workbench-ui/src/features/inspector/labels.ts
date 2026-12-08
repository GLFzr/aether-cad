/**
 * AETHER-CAD · Localised label tables for the inspector (WP-G5)
 * ============================================================================
 * The frozen i18n dictionary (WP-G0) does not carry geometry-vocabulary keys
 * yet, so the inspector owns a small zh-CN/en table for CONTRACT ENUM VALUES.
 * Every label maps 1:1 to a value produced by the kernel
 * (`SurfaceTypeTag`, `EdgeConvexityTag`, `ConstructiveOpKind`,
 * `MaterialDensitySource`, `MassPropertyAccuracy`); unknown values fall back to
 * the raw contract string instead of a guessed label.
 */
import type { ConvexityKey, SurfaceKindKey } from "./selectors";

/** One bilingual label. */
export interface LabelPair {
  readonly zh: string;
  readonly en: string;
}

/** Resolve a pair with the panel's locale-bound `text()` helper. */
export type TextFn = (zh: string, en: string, vars?: Record<string, string | number>) => string;

/** `SurfaceTypeTag` labels (`crates/aether-contracts/src/lib.rs:92`). */
export const SURFACE_KIND_LABELS: Readonly<Record<SurfaceKindKey, LabelPair>> = {
  Plane: { zh: "平面", en: "Plane" },
  Cylinder: { zh: "圆柱面", en: "Cylinder" },
  Cone: { zh: "圆锥面", en: "Cone" },
  Sphere: { zh: "球面", en: "Sphere" },
  Torus: { zh: "环面", en: "Torus" },
  NurbsFreeform: { zh: "自由曲面（NURBS）", en: "Freeform (NURBS)" },
  Any: { zh: "任意曲面（未指定）", en: "Any surface (unspecified)" },
  unknown: { zh: "未知表面类型", en: "Unknown surface type" },
};

/** `EdgeConvexityTag` labels (`crates/aether-contracts/src/lib.rs:103`). */
export const CONVEXITY_LABELS: Readonly<Record<ConvexityKey, LabelPair>> = {
  Convex: { zh: "凸边", en: "Convex" },
  Concave: { zh: "凹边", en: "Concave" },
  SmoothTangent: { zh: "相切边", en: "Tangent" },
  Any: { zh: "未分类", en: "Unclassified" },
  unknown: { zh: "未知凸性", en: "Unknown convexity" },
};

/** `ConstructiveOpKind` labels (`crates/aether-contracts/src/lib.rs:371`). */
export const OP_KIND_LABELS: Readonly<Record<string, LabelPair>> = {
  Sketch2D: { zh: "草图", en: "Sketch" },
  Extrude: { zh: "拉伸", en: "Extrude" },
  Revolve: { zh: "旋转", en: "Revolve" },
  LoftClassA: { zh: "放样（Class-A）", en: "Loft (Class-A)" },
  SweepG2: { zh: "扫掠（G2）", en: "Sweep (G2)" },
  BooleanUnion: { zh: "布尔并", en: "Boolean union" },
  BooleanSubtract: { zh: "布尔差", en: "Boolean subtract" },
  BooleanIntersect: { zh: "布尔交", en: "Boolean intersect" },
  Fillet: { zh: "圆角", en: "Fillet" },
  Chamfer: { zh: "倒角", en: "Chamfer" },
  ShellHollow: { zh: "抽壳", en: "Shell" },
  CircularPattern: { zh: "圆周阵列", en: "Circular pattern" },
  LinearPattern: { zh: "线性阵列", en: "Linear pattern" },
  SdfGyroidLattice: { zh: "晶格填充（SDF）", en: "Lattice fill (SDF)" },
  SheetMetalFlange: { zh: "钣金折弯", en: "Sheet-metal flange" },
  TubeRouteYbc: { zh: "管路走线", en: "Tube routing" },
  Transform: { zh: "变换", en: "Transform" },
  SurfacePrimitive: { zh: "解析曲面体", en: "Analytic surface body" },
  NurbsPatch: { zh: "NURBS 面片加厚", en: "NURBS patch (thickened)" },
  NurbsSurface: { zh: "NURBS 封闭面", en: "NURBS surface body" },
  MultiBodyAggregate: { zh: "多体聚合", en: "Multi-body aggregate" },
  InvoluteGear: { zh: "渐开线齿轮", en: "Involute gear" },
  HelicalSweep: { zh: "螺旋扫掠", en: "Helical sweep" },
  MetricThread: { zh: "公制螺纹", en: "Metric thread" },
};

/** `MaterialDensitySource` labels (`crates/aether-contracts/src/lib.rs:277`). */
export const DENSITY_SOURCE_LABELS: Readonly<Record<string, LabelPair>> = {
  Assigned: {
    zh: "已指定材料密度",
    en: "Assigned material density",
  },
  AssumedDefault: {
    zh: "假设默认 7850（未指定材料）",
    en: "Assumed default 7850 (no material assigned)",
  },
};

/** `MassPropertyAccuracy` labels (`crates/aether-contracts/src/lib.rs:290`). */
export const MASS_ACCURACY_LABELS: Readonly<Record<string, LabelPair>> = {
  BrepIntegration: {
    zh: "B-Rep 边界积分（二阶矩来自真实几何）",
    en: "B-Rep boundary integration (second moments from real geometry)",
  },
  AnalyticVolumeOnly: {
    zh: "解析体积（该后端无二阶矩积分器，惯量不可用）",
    en: "Analytic volume only (this backend has no second-moment integrator; inertia unavailable)",
  },
};

/** Resolve a table pair, falling back to the raw contract value. */
export function resolveLabel(
  table: Readonly<Record<string, LabelPair>>,
  raw: string | null | undefined,
  text: TextFn,
  fallbackZh: string,
  fallbackEn: string
): string {
  if (!raw) return text(fallbackZh, fallbackEn);
  const pair = table[raw];
  if (!pair) return text(`${fallbackZh}（${raw}）`, `${fallbackEn} (${raw})`);
  return text(pair.zh, pair.en);
}
