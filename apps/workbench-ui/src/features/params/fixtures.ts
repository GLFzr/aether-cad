/**
 * AETHER-CAD · Parameter panel test fixtures (WP-G5)
 * ============================================================================
 * Deterministic `UiParameterContract` fixtures. They cover the three
 * `mutability_kind` states, symmetric/asymmetric/absent tolerances and the
 * literal spans used by the real `rewriteParamInSource` path.
 */
import type {
  ParamMutabilityKind,
  PhysicalUnit,
  SourceSpanContract,
  UiParameterContract,
} from "../../types/contracts";

/** Span helper: `[start, end)` bytes in the fixture source. */
export function makeSpan(startByte: number, endByte: number, line = 2): SourceSpanContract {
  return {
    start_byte: startByte,
    end_byte: endByte,
    start_line: line,
    start_col: 1,
    end_line: line,
    end_col: endByte - startByte + 1,
  };
}

/** Build one parameter contract with deterministic defaults. */
export function makeParameter(overrides: Partial<UiParameterContract> = {}): UiParameterContract {
  return {
    name: "width",
    group: "Body",
    label: "宽度",
    value: 40,
    min: 12,
    max: 120,
    step: 1,
    unit: "Millimeter" as PhysicalUnit,
    tolerance_upper: null,
    tolerance_lower: null,
    literal_span: makeSpan(20, 26),
    mutability_kind: "DirectLiteral" as ParamMutabilityKind,
    ...overrides,
  };
}

/** Three parameters covering the three mutability states (with tolerances). */
export function makeMutabilityParameters(): UiParameterContract[] {
  return [
    makeParameter({
      name: "width",
      group: "Body",
      label: "宽度",
      value: 40,
      min: 12,
      max: 120,
      step: 1,
      tolerance_upper: 0.02,
      tolerance_lower: -0.02,
      literal_span: makeSpan(30, 36),
      mutability_kind: "DirectLiteral",
    }),
    makeParameter({
      name: "height",
      group: "Body",
      label: "高度",
      value: 24.5,
      min: 5,
      max: 60,
      step: 0.5,
      tolerance_upper: 0.02,
      tolerance_lower: -0.01,
      literal_span: makeSpan(60, 66),
      mutability_kind: "SingleParamRef",
    }),
    makeParameter({
      name: "thickness",
      group: "Derived",
      label: "厚度",
      value: 3,
      min: 0.5,
      max: 20,
      step: 0.1,
      tolerance_upper: null,
      tolerance_lower: null,
      literal_span: makeSpan(90, 96),
      mutability_kind: "CompoundExpression",
    }),
  ];
}
