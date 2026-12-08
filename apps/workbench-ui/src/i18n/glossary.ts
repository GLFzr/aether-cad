/**
 * AETHER-CAD · Bilingual glossary (术语表)
 * ---------------------------------------------------------------------------
 * Terms that a CAD user or a reviewer may not know, and that the UI must never
 * silently reword. Consumed by `Tooltip` / insp/help surfaces through
 * `glossaryText(key, locale)`; the i18n layer interpolates them into
 * `glossary.tooltip` ("{term}：{definition}").
 *
 * Rule: definitions are *capability-honest*. Degraded/refused/unknown describe
 * exactly what the kernel does, because these words are the product's honesty
 * story (03 §6.2, plan §2 C12).
 */

import type { Locale } from "../design/contracts";

/** One term, localised. */
export interface GlossaryEntry {
  /** Short display term (zh-CN). */
  readonly termZh: string;
  /** Short display term (en). */
  readonly termEn: string;
  /** One-sentence definition (zh-CN). */
  readonly definitionZh: string;
  /** One-sentence definition (en). */
  readonly definitionEn: string;
  /** Related i18n keys, for "learn more" links; empty when no target exists. */
  readonly relatedKeys?: readonly string[];
}

/**
 * Glossary keys. Keys are stable identifiers; the display strings live in the
 * entry so a Tooltip never has to guess which language to use.
 */
export const glossary = {
  boolean: {
    termZh: "布尔",
    termEn: "Boolean",
    definitionZh: "两个或多个实体之间的并、差、交运算；失败时不修改模型。",
    definitionEn:
      "Union, subtract or intersect between solids; a failed boolean leaves the model unchanged.",
  },
  shell: {
    termZh: "抽壳",
    termEn: "Shell",
    definitionZh: "把实心体挖空成给定壁厚的薄壳；壁厚超过局部厚度时会被拒绝。",
    definitionEn:
      "Hollows a solid to a given wall thickness; refused when the wall exceeds local thickness.",
  },
  fillet: {
    termZh: "圆角",
    termEn: "Fillet",
    definitionZh: "沿边生成定半径或变半径的圆滑过渡；半径过大时可能被降级或拒绝。",
    definitionEn:
      "Rounds an edge with a constant or variable radius; may be degraded or refused when the radius is too large.",
  },
  chamfer: {
    termZh: "倒角",
    termEn: "Chamfer",
    definitionZh: "沿边切出斜面的过渡特征。",
    definitionEn: "Bevels an edge into a planar transition face.",
  },
  watertight: {
    termZh: "水密",
    termEn: "Watertight",
    definitionZh: "壳体封闭、没有开放边；非水密实体不能可靠导出为实体格式。",
    definitionEn:
      "Closed shell with no open edges; non-watertight solids cannot be reliably exported as solids.",
  },
  degraded: {
    termZh: "降级",
    termEn: "Degraded",
    definitionZh: "操作达成了，但用了回退值或近似几何；必须同时显示回退值。",
    definitionEn:
      "The operation succeeded with a fallback value or approximate geometry; the fallback must be shown.",
  },
  refused: {
    termZh: "拒绝",
    termEn: "Refused",
    definitionZh: "内核明确拒绝执行，并且没有修改模型；必须同时显示原因。",
    definitionEn:
      "The kernel explicitly refused and made no change; the reason must be shown.",
  },
  unknown: {
    termZh: "未知",
    termEn: "Unknown",
    definitionZh: "数据缺失或尚未结算，不能当作通过；默认显示为灰色。",
    definitionEn:
      "Data is missing or unsettled and must not be treated as passing; rendered grey by default.",
  },
  pmi: {
    termZh: "PMI",
    termEn: "PMI",
    definitionZh: "产品制造信息：尺寸、公差、基准、注释等标注集合。",
    definitionEn:
      "Product Manufacturing Information: dimensions, tolerances, datums and annotations.",
  },
  hlr: {
    termZh: "HLR",
    termEn: "HLR",
    definitionZh: "隐藏线消除，把三维模型投影成工程图线条的算法。",
    definitionEn:
      "Hidden Line Removal — projects a 3D model into visible and hidden 2D drawing edges.",
  },
  brep: {
    termZh: "B-Rep",
    termEn: "B-Rep",
    definitionZh: "边界表示法：用面、边、顶点与拓扑关系精确描述实体。",
    definitionEn:
      "Boundary Representation: an exact solid described by faces, edges, vertices and topology.",
  },
  tessellation: {
    termZh: "网格化",
    termEn: "Tessellation",
    definitionZh: "把解析曲面离散成三角网格；视口与 STL 导出使用网格。",
    definitionEn:
      "Discretising analytic surfaces into triangles; the viewport and STL export consume this mesh.",
  },
  tolerance: {
    termZh: "公差",
    termEn: "Tolerance",
    definitionZh: "几何允许的偏差范围，影响布尔与缝合是否成功。",
    definitionEn:
      "Allowed geometric deviation; governs whether booleans and stitching succeed.",
  },
  massProperties: {
    termZh: "质量属性",
    termEn: "Mass properties",
    definitionZh: "体积、表面积、质心与惯量；密度未知时质量与惯量为未知态。",
    definitionEn:
      "Volume, surface area, centre of gravity and inertia; mass/inertia are unknown when density is missing.",
  },
  featureTree: {
    termZh: "特征树",
    termEn: "Feature tree",
    definitionZh: "按顺序记录建模步骤的树；回滚表示视口与检查器只显示到该步。",
    definitionEn:
      "Ordered history of modelling steps; rolling back makes the viewport and inspector show that step only.",
  },
  activeHandle: {
    termZh: "活动句柄",
    termEn: "Active handle",
    definitionZh: "当前可编辑的几何对象引用；导出通道按句柄归属决定是否可用。",
    definitionEn:
      "The geometry reference currently editable; export availability depends on which handle owns it.",
  },
} as const satisfies Record<string, GlossaryEntry>;

/** Valid glossary keys. */
export type GlossaryKey = keyof typeof glossary;

/** All glossary keys, for tests and the help dialog. */
export const GLOSSARY_KEYS = Object.keys(glossary) as GlossaryKey[];

/** Look up a glossary entry; returns `undefined` for unknown keys (never throws). */
export function getGlossaryEntry(key: string): GlossaryEntry | undefined {
  return (glossary as Record<string, GlossaryEntry | undefined>)[key];
}

/**
 * Localised "term — definition" pair for a glossary key.
 * Returns `null` when the key is unknown so callers can decide to hide the UI.
 */
export function glossaryText(
  key: string,
  locale: Locale
): { term: string; definition: string } | null {
  const entry = getGlossaryEntry(key);
  if (!entry) return null;
  return locale === "en"
    ? { term: entry.termEn, definition: entry.definitionEn }
    : { term: entry.termZh, definition: entry.definitionZh };
}
