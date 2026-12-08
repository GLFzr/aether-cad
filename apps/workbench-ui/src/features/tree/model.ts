/**
 * AETHER-CAD · WP-G4 · Feature-tree data model (pure, no React)
 * ============================================================================
 * The tree is a *projection* of `cadStore.steps` — it never owns a second copy
 * of the document. Everything in this module is a pure function so it can be
 * unit-tested without a DOM and reused by the timeline drawer later.
 *
 * Sources of truth (read-only in this WP):
 *  - `types/contracts.ts::ConstructiveStepSnapshot` — step_index, feature_name,
 *    op_kind, source_span (byte + line/col), volume_*, is_watertight,
 *    execution_time_ms, healing_warning.
 *  - `design/contracts.ts::NumberFormatSpec` — every displayed number goes
 *    through the frozen formatter (`components/primitives` → formatNumber).
 *
 * Optional per-step fields that the contract does NOT yet declare are read
 * defensively (`degraded`, `degraded_reason`, `fillet_checks`). They are typed
 * in {@link StepDiagnosticExtras}; missing data simply means "not reported",
 * never "green".
 */
import {
  Aperture,
  Box,
  Boxes,
  CircleDot,
  Cog,
  Combine,
  CornerDownRight,
  Frame,
  Grid2x2,
  Grid3x3,
  Hash,
  Layers2,
  Move3d,
  Pencil,
  Repeat,
  RotateCw,
  Route,
  Scaling,
  Scissors,
  Shapes,
  Spline,
  Triangle,
  Waves,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";

import type { NumberFormatSpec, StatusKind } from "../../design/contracts";
import { formatNumber } from "../../components/primitives";
import type { ConstructiveStepSnapshot, SourceSpanContract } from "../../types/contracts";

/* ==========================================================================
 * Operator metadata (icon + localized label per `op_kind`)
 * ========================================================================== */

/** Display metadata for one snapshot `op_kind` (Rust `ConstructiveOpKind`). */
export interface OpKindMeta {
  /** Short zh-CN label (secondary text / tooltip). */
  readonly label: string;
  readonly icon: LucideIcon;
}

/**
 * `ConstructiveOpKind` → icon/label. The Rust enum serialises variant names
 * verbatim (`"Extrude"`, `"BooleanSubtract"`, …), so keys are the exact names
 * from `crates/aether-contracts/src/lib.rs:372-…`. Unknown kinds degrade to a
 * neutral box icon plus the raw kind — an unknown op is never hidden.
 */
export const OP_KIND_META: Readonly<Record<string, OpKindMeta>> = {
  Sketch2D: { label: "草图", icon: Pencil },
  Extrude: { label: "拉伸", icon: Box },
  Revolve: { label: "旋转", icon: RotateCw },
  LoftClassA: { label: "Class-A 放样", icon: Spline },
  SweepG2: { label: "G2 扫掠", icon: Move3d },
  BooleanUnion: { label: "布尔并", icon: Combine },
  BooleanSubtract: { label: "布尔减", icon: Scissors },
  BooleanIntersect: { label: "布尔交", icon: CircleDot },
  Fillet: { label: "圆角", icon: CornerDownRight },
  Chamfer: { label: "倒角", icon: Triangle },
  ShellHollow: { label: "抽壳", icon: Layers2 },
  CircularPattern: { label: "圆周阵列", icon: Repeat },
  LinearPattern: { label: "线性阵列", icon: Grid2x2 },
  SdfGyroidLattice: { label: "晶格", icon: Grid3x3 },
  SheetMetalFlange: { label: "钣金翻边", icon: Frame },
  TubeRouteYbc: { label: "管路走线", icon: Route },
  Transform: { label: "变换", icon: Scaling },
  SurfacePrimitive: { label: "曲面基元", icon: Shapes },
  NurbsPatch: { label: "NURBS 片体", icon: Waves },
  NurbsSurface: { label: "NURBS 曲面", icon: Aperture },
  MultiBodyAggregate: { label: "多体聚合", icon: Boxes },
  InvoluteGear: { label: "渐开线齿轮", icon: Cog },
  HelicalSweep: { label: "螺旋扫掠", icon: Waves },
  MetricThread: { label: "公制螺纹", icon: Hash },
} as const;

/** Resolve display metadata for an `op_kind`; never throws, never hides unknowns. */
export function describeOpKind(opKind: string): OpKindMeta {
  const meta = OP_KIND_META[opKind];
  if (meta) return meta;
  return { label: opKind || "未知算子", icon: Box };
}

/* ==========================================================================
 * Volume delta formatting (NumberFormatSpec — frozen contract)
 * ========================================================================== */

/**
 * Volume deltas are shown in **cm³** (1 cm³ = 1000 mm³), signed, two decimals
 * trimmed — the industrial CAD convention for feature volume impact
 * (`+128 cm³`, `−3.2 cm³`). The contract values stay in mm³.
 */
export const VOLUME_DELTA_SPEC: NumberFormatSpec = {
  unit: "cm³",
  factor: 0.001,
  precision: 2,
  trimTrailingZeros: true,
  showSign: true,
  spaceBeforeUnit: true,
  min: null,
  max: null,
} as const;

/** Format a signed volume delta (mm³ in, `+128 cm³` out). Non-finite → `—`. */
export function formatVolumeDelta(deltaMm3: number): string {
  if (!Number.isFinite(deltaMm3)) return "—";
  return formatNumber(deltaMm3, VOLUME_DELTA_SPEC);
}

/** -1 / 0 / +1 sign of a volume delta (drives the data-driven colour). */
export function volumeDeltaSign(deltaMm3: number): -1 | 0 | 1 {
  if (!Number.isFinite(deltaMm3) || deltaMm3 === 0) return 0;
  return deltaMm3 > 0 ? 1 : -1;
}

/* ==========================================================================
 * Per-step status (four-state honest vocabulary)
 * ========================================================================== */

/** Optional diagnostics some backends attach to a step (typed defensively). */
export interface StepDiagnosticExtras {
  /** Contract extension not yet declared in `types/contracts.ts`. */
  readonly degraded?: boolean;
  readonly degraded_reason?: string | null;
  readonly fillet_checks?: {
    readonly status?: string;
    readonly reason?: string | null;
  } | null;
}

/** Status badge projection for one row. */
export interface StepStatusInfo {
  readonly kind: StatusKind;
  /** Short visible text ("正常" / "降级" / "自愈" / "不可核验（UNKNOWN）"). */
  readonly text: string;
  /** Honest secondary detail (fallback value / reason). */
  readonly detail?: string;
}

/** Localized status copy (i18n merge is a Lead step — see REPORT §pending). */
const STATUS_COPY = {
  live: "正常",
  degraded: "降级",
  healing: "自愈",
  unknown: "不可核验（UNKNOWN）",
} as const;

/**
 * Project a snapshot onto the four-state vocabulary.
 *
 * Priority (most specific first):
 *  1. `fillet_checks.status === "unverifiable"` → `unknown`（几何半径不可核验）
 *  2. `healing_warning` → `degraded`（内核自愈，必须带 fallback 值）
 *  3. defensive `degraded === true` → `degraded`（聚合/多体等降级快照）
 *  4. otherwise → `live`（正常）
 *
 * A step is never reported green just because a field is missing.
 */
export function resolveStepStatus(step: ConstructiveStepSnapshot): StepStatusInfo {
  const extras = step as ConstructiveStepSnapshot & StepDiagnosticExtras;
  // The kernel reports multi-body aggregation / approximation through
  // `representation_honesty.degraded` (contract v3). Reading only the top-level
  // `degraded` flag painted those snapshots as a fake "live" green (G4 review P0-2).
  const honesty = (step as { representation_honesty?: { degraded?: boolean; degraded_reason?: string | null } })
    .representation_honesty;
  const filletStatus = extras.fillet_checks?.status;
  if (filletStatus === "unverifiable") {
    return {
      kind: "unknown",
      text: STATUS_COPY.unknown,
      detail: extras.fillet_checks?.reason ?? "内核未给出圆角半径可核验结果",
    };
  }
  if (step.healing_warning) {
    const warning = step.healing_warning;
    return {
      kind: "degraded",
      text: STATUS_COPY.healing,
      detail: `${warning.requested_value_mm} → ${warning.fallback_value_mm} mm`,
    };
  }
  const degraded = honesty?.degraded === true || extras.degraded === true;
  if (degraded) {
    return {
      kind: "degraded",
      text: STATUS_COPY.degraded,
      detail:
        honesty?.degraded_reason ?? extras.degraded_reason ?? "内核声明该快照为降级结果",
    };
  }
  return { kind: "live", text: STATUS_COPY.live };
}

/* ==========================================================================
 * Rows
 * ========================================================================== */

/** One row of the design-history tree (a projection of one snapshot). */
export interface TreeRowData {
  readonly index: number;
  /** 1-based ordinal shown in the row (①…⑳, then `#21`). */
  readonly ordinal: number;
  readonly ordinalLabel: string;
  readonly step: ConstructiveStepSnapshot;
  readonly opLabel: string;
  readonly icon: LucideIcon;
  readonly lineText: string;
  readonly startLine: number;
  readonly endLine: number;
  readonly volumeText: string;
  readonly volumeSign: -1 | 0 | 1;
  readonly status: StepStatusInfo;
  /** Currently-viewed step (`cadStore.activeStepIndex`). */
  readonly isActive: boolean;
  /** After the rollback point — de-emphasised, still clickable (view rollback only). */
  readonly isAfterRollback: boolean;
  /** Editor caret currently sits inside this step's `source_span`. */
  readonly isCursorLine: boolean;
  readonly watertight: boolean;
  readonly executionTimeMs: number;
}

const CIRCLED = "①②③④⑤⑥⑦⑧⑨⑩⑪⑫⑬⑭⑮⑯⑰⑱⑲⑳";

/** Ordinal label: circled glyphs for 1…20, `#n` after that. */
export function ordinalLabel(ordinal: number): string {
  if (ordinal >= 1 && ordinal <= CIRCLED.length) return CIRCLED[ordinal - 1] as string;
  return `#${ordinal}`;
}

/** True when `line` (1-based) falls inside a snapshot span. */
export function spanContainsLine(span: SourceSpanContract, line: number): boolean {
  const start = Number.isFinite(span.start_line) ? span.start_line : 0;
  const end = Number.isFinite(span.end_line) ? span.end_line : start;
  return line >= start && line <= Math.max(start, end);
}

/**
 * Index of the step that owns `line` (1-based), or `null` when the line is
 * before the first feature.
 *
 * Ownership rule: a line inside a span belongs to that step; when several
 * steps share a line (e.g. `box(...); hole(5)`), the **last** start wins — the
 * same rule the editor gutter uses (`④⑤` shows both, the tree highlights ⑤).
 */
export function stepIndexForLine(
  steps: readonly ConstructiveStepSnapshot[],
  line: number | null
): number | null {
  if (line === null || !Number.isFinite(line)) return null;
  let owner: number | null = null;
  for (let index = 0; index < steps.length; index += 1) {
    const step = steps[index] as ConstructiveStepSnapshot;
    if (spanContainsLine(step.source_span, line) && step.source_span.start_line <= line) {
      owner = index;
    }
  }
  if (owner !== null) return owner;
  // Fall back to "nearest feature above the caret" so the tree still follows
  // the cursor in the header/comment block of the source.
  for (let index = steps.length - 1; index >= 0; index -= 1) {
    const step = steps[index] as ConstructiveStepSnapshot;
    if (step.source_span.start_line <= line) return index;
  }
  return null;
}

/** Build every tree row from the snapshot chain (no filtering). */
export function buildTreeRows(
  steps: readonly ConstructiveStepSnapshot[],
  activeStepIndex: number,
  cursorLine: number | null = null
): TreeRowData[] {
  const cursorOwner = stepIndexForLine(steps, cursorLine);
  return steps.map((step, index) => {
    const meta = describeOpKind(step.op_kind);
    const startLine = Number.isFinite(step.source_span.start_line)
      ? Math.max(1, step.source_span.start_line)
      : 0;
    const endLine = Number.isFinite(step.source_span.end_line)
      ? Math.max(startLine, step.source_span.end_line)
      : startLine;
    return {
      index,
      ordinal: index + 1,
      ordinalLabel: ordinalLabel(index + 1),
      step,
      opLabel: meta.label,
      icon: meta.icon,
      lineText: startLine > 0 ? `L${startLine}` : "L—",
      startLine,
      endLine,
      volumeText: formatVolumeDelta(step.volume_delta_mm3),
      volumeSign: volumeDeltaSign(step.volume_delta_mm3),
      status: resolveStepStatus(step),
      isActive: index === activeStepIndex,
      isAfterRollback: index > activeStepIndex,
      isCursorLine: cursorOwner === index,
      watertight: step.is_watertight !== false,
      executionTimeMs: Number.isFinite(step.execution_time_ms) ? step.execution_time_ms : 0,
    };
  });
}

/* ==========================================================================
 * Filtering
 * ========================================================================== */

/** Case-insensitive substring filter over name / op kind / label / line / time. */
export function filterTreeRows(
  rows: readonly TreeRowData[],
  query: string
): TreeRowData[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return [...rows];
  return rows.filter((row) => {
    const haystack = [
      row.step.feature_name,
      row.step.op_kind,
      row.opLabel,
      row.lineText,
      String(row.step.step_index + 1),
      `${formatNumber(row.executionTimeMs, { unit: "ms", precision: 0 })}`,
    ]
      .join(" ")
      .toLowerCase();
    return haystack.includes(needle);
  });
}

/** Header summary used by the tree toolbar / status chips. */
export interface StepSummary {
  readonly total: number;
  readonly degraded: number;
  readonly unknown: number;
  readonly nonWatertight: number;
}

/** Aggregate honest counters for the panel header. */
export function summarizeSteps(steps: readonly ConstructiveStepSnapshot[]): StepSummary {
  let degraded = 0;
  let unknown = 0;
  let nonWatertight = 0;
  for (const step of steps) {
    const status = resolveStepStatus(step);
    if (status.kind === "degraded") degraded += 1;
    if (status.kind === "unknown") unknown += 1;
    if (step.is_watertight === false) nonWatertight += 1;
  }
  return { total: steps.length, degraded, unknown, nonWatertight };
}

/* ==========================================================================
 * Rollback truncation (R2 preview — real kernel re-evaluation)
 * ========================================================================== */

/** How the source was truncated for a preview rollback. */
export type TruncationMethod = "byte" | "line";

/** Result of truncating the source at a step boundary. */
export interface SourceTruncation {
  /** Truncated DSL sent to `/api/evaluate` (never written to the document). */
  readonly source: string;
  readonly method: TruncationMethod;
  /** Last 1-based line kept (for the honest banner copy). */
  readonly keptLines: number;
  readonly removedCharacters: number;
}

/**
 * Truncate `source` so that only the features up to and including `stepIndex`
 * remain, for a **preview** re-evaluation (03 §4.3 "R2 语义回滚 P0 版").
 *
 * Byte path: `source.slice(0, source_span.end_byte)` — the exact contract
 * requested by the plan. It is used only when the span is byte-accurate
 * (`end_byte > 0`, within the source, after `start_byte`).
 *
 * Line fallback: the offline mock provider documents byte-inexact spans
 * (`start_byte = end_byte = 0`, audit R-7), so for those — and for any backend
 * that returns a 0-byte span — we keep whole lines `1…end_line` instead. The
 * chosen method is surfaced in the UI so the user knows which truncation ran.
 *
 * Returns `null` when there is nothing to truncate (unknown step index).
 */
/**
 * Convert a UTF-8 byte offset into a JS string index.
 *
 * The kernel reports `source_span` in UTF-8 **bytes**; JS `String#slice` counts
 * UTF-16 code units. For ASCII they coincide, which is why this stayed latent
 * until a document contained a Chinese comment or a symbol (G4 review P1-1).
 */
export function byteOffsetToCharIndex(source: string, byteOffset: number): number {
  if (!Number.isFinite(byteOffset) || byteOffset <= 0) return 0;
  try {
    const bytes = new TextEncoder().encode(source);
    if (byteOffset >= bytes.length) return source.length;
    const prefix = new TextDecoder().decode(bytes.subarray(0, byteOffset));
    return Math.min(source.length, prefix.length);
  } catch {
    // No TextEncoder (very old runtime): fall back to the raw offset.
    return Math.min(source.length, Math.trunc(byteOffset));
  }
}

export function truncateSourceAtStep(
  source: string,
  steps: readonly ConstructiveStepSnapshot[],
  stepIndex: number
): SourceTruncation | null {
  const step = steps[stepIndex];
  if (!step) return null;
  const span = step.source_span;
  const endByte = span.end_byte;
  const startByte = span.start_byte;

  const sourceBytes = (() => {
    try {
      return new TextEncoder().encode(source).length;
    } catch {
      return source.length;
    }
  })();
  const byteAccurate =
    Number.isInteger(endByte) &&
    Number.isInteger(startByte) &&
    endByte > 0 &&
    endByte <= sourceBytes &&
    endByte > startByte;
  const endIndex = byteAccurate ? byteOffsetToCharIndex(source, endByte) : 0;

  if (byteAccurate) {
    // Span end_byte is the *call* span: it can stop inside a `|>` pipeline and leave
    // dangling tokens ("|>"), so a naive slice produces a syntax error. Cut at the
    // enclosing statement's `;` instead, and refuse when the step shares that
    // statement with later steps (a per-step preview would then silently show more
    // than the selected step). G4 review P0-1.
    const head = source.slice(0, endIndex);
    const trimmed = head.replace(/\s+$/, "");
    let statementEnd: number;
    if (trimmed.endsWith(";")) {
      statementEnd = trimmed.length;
    } else {
      const semicolon = source.indexOf(";", endIndex);
      if (semicolon === -1 || semicolon - endIndex > 2000) return null;
      statementEnd = semicolon + 1;
    }
    const startIndex = byteOffsetToCharIndex(source, startByte);
    const sharesStatement = steps.some((candidate, index) => {
      if (index <= stepIndex) return false;
      // `statementEnd` is a JS character index, so the candidate offset must be
      // converted too; comparing raw UTF-8 bytes against characters silently
      // misses shared pipeline statements in documents with a non-ASCII prefix
      // (G4 review P1-1b).
      const candidateStart = byteOffsetToCharIndex(source, candidate.source_span.start_byte);
      return candidateStart >= startIndex && candidateStart < statementEnd;
    });
    if (sharesStatement) return null;
    const truncated = source.slice(0, statementEnd);
    const keptLines = truncated.length === 0 ? 0 : truncated.split("\n").length;
    return {
      source: truncated,
      method: "byte",
      keptLines,
      removedCharacters: Math.max(0, source.length - truncated.length),
    };
  }

  const lines = source.split("\n");
  const endLine = Number.isFinite(span.end_line) ? Math.max(1, Math.trunc(span.end_line)) : 1;
  const keptLines = Math.min(endLine, lines.length);
  const truncated = lines.slice(0, keptLines).join("\n");
  return {
    source: truncated,
    method: "line",
    keptLines,
    // Keeping every line (including a trailing newline difference) removes no
    // feature: report 0 so the caller can refuse a meaningless preview.
    removedCharacters: keptLines >= lines.length ? 0 : Math.max(0, source.length - truncated.length),
  };
}

/** Highest step index that can be preview-rolled-back to (last step is a no-op). */
export function highestRollbackIndex(steps: readonly ConstructiveStepSnapshot[]): number {
  return Math.max(0, steps.length - 2);
}
