/**
 * WP-G4 tree test fixtures (test-only module — never imported by the panel).
 *
 * The offline mock provider fabricates `source_span` values (audit R-7), so the
 * tree tests build their own small DSL + byte-accurate spans to exercise both
 * truncation paths (byte preferred, line fallback).
 */
import type { ConstructiveStepSnapshot } from "../../types/contracts";
import { makeFeatureSnapshot } from "../../test/fixtures";
import { useCadStore } from "../../store/cadStore";

/** Five-line DSL whose feature lines are 3, 4 and 5. */
export const TREE_TEST_SOURCE = [
  "// aether demo",
  "param w = 12mm;",
  "let a = box(dx = w, dy = 8mm, dz = 4mm);",
  "let b = a |> fillet(radius = 1mm);",
  "let c = b |> shell(thickness = 1mm);",
].join("\n");

/** 0-based byte offset where `line` (1-based) starts. */
export function lineStartByte(source: string, line: number): number {
  const parts = source.split("\n");
  return parts.slice(0, Math.max(0, line - 1)).reduce((sum, part) => sum + part.length + 1, 0);
}

/** Exclusive byte offset of the end of `line` (1-based, newline not included). */
export function lineEndByte(source: string, line: number): number {
  const start = lineStartByte(source, line);
  const lineText = source.split("\n")[line - 1] ?? "";
  return start + lineText.length;
}

function spanForLine(source: string, line: number): ConstructiveStepSnapshot["source_span"] {
  return {
    start_byte: lineStartByte(source, line),
    end_byte: lineEndByte(source, line),
    start_line: line,
    start_col: 1,
    end_line: line,
    end_col: (source.split("\n")[line - 1]?.length ?? 0) + 1,
  };
}

export interface TreeStepOptions {
  readonly healing?: boolean;
  readonly degraded?: boolean;
  readonly filletUnverifiable?: boolean;
  readonly nonWatertight?: boolean;
}

/** Three snapshot steps with real byte spans (lines 3/4/5 of the test source). */
export function makeTreeSteps(
  source: string = TREE_TEST_SOURCE,
  options: TreeStepOptions = {}
): ConstructiveStepSnapshot[] {
  const base = makeFeatureSnapshot();
  const names = ["box_a", "fillet_b", "shell_c"];
  const kinds = ["Extrude", "Fillet", "ShellHollow"];
  const deltas = [100_000, -3_200, -128_000];
  const times = [1.4, 2.5, 3.6];
  let after = 0;
  return names.map((name, index) => {
    after += deltas[index] as number;
    return {
      ...base,
      step_index: index,
      feature_name: name,
      op_kind: kinds[index] as string,
      source_span: spanForLine(source, 3 + index),
      volume_before_mm3: after - (deltas[index] as number),
      volume_after_mm3: after,
      volume_delta_mm3: deltas[index] as number,
      execution_time_ms: times[index] as number,
      is_watertight: !options.nonWatertight || index !== 0,
      healing_warning: options.healing && index === 1 ? healingWarning(base) : null,
      ...(options.degraded && index === 0
        ? { degraded: true, degraded_reason: "多根实体聚合，体积为各根体积之和" }
        : {}),
      ...(options.filletUnverifiable && index === 1
        ? { fillet_checks: { status: "unverifiable", reason: "半径测量差异 0.02mm" } }
        : {}),
    } as ConstructiveStepSnapshot;
  });
}

function healingWarning(base: ConstructiveStepSnapshot): NonNullable<ConstructiveStepSnapshot["healing_warning"]> {
  return {
    ...(base.healing_warning ?? {
      feature_name: "fillet_b",
      requested_value_mm: 8,
      fallback_value_mm: 2,
      reason: "radius exceeds safe max",
      offending_edge_ids: [17],
      suggested_code_patch: "fillet radius = 2mm",
    }),
    feature_name: "fillet_b",
    requested_value_mm: 8,
    fallback_value_mm: 2,
  };
}

/** Seed the cad store with an explicit snapshot chain (no mock provider). */
export function seedTreeStore(options: {
  readonly source?: string;
  readonly steps?: ConstructiveStepSnapshot[];
  readonly activeStepIndex?: number;
} = {}): void {
  const steps = options.steps ?? makeTreeSteps(options.source);
  useCadStore.setState({
    sourceCode: options.source ?? TREE_TEST_SOURCE,
    parameters: [],
    steps,
    activeStepIndex: options.activeStepIndex ?? Math.max(0, steps.length - 1),
    mockMode: false,
    mockDataReady: true,
    backendStatus: "live",
    pendingBackendSync: false,
    lastError: null,
    geometryRevision: 0,
    activeDecodedMesh: null,
    activeDecodedMeshStepIndex: null,
    meshLoading: false,
    meshLoadError: null,
  });
}
