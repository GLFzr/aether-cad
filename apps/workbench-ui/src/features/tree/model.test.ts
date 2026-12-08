import { beforeEach, describe, expect, it } from "vitest";

import {
  buildTreeRows,
  byteOffsetToCharIndex,
  describeOpKind,
  filterTreeRows,
  formatVolumeDelta,
  ordinalLabel,
  resolveStepStatus,
  spanContainsLine,
  stepIndexForLine,
  summarizeSteps,
  truncateSourceAtStep,
  volumeDeltaSign,
} from "./model";
import {
  TREE_TEST_SOURCE,
  lineEndByte,
  lineStartByte,
  makeTreeSteps,
  seedTreeStore,
} from "./fixtures";

beforeEach(() => {
  seedTreeStore();
});

describe("feature-tree model · volume delta formatting (NumberFormatSpec)", () => {
  it("formats signed deltas in cm³ with trimmed decimals", () => {
    expect(formatVolumeDelta(128_000)).toBe("+128 cm³");
    expect(formatVolumeDelta(-3_200)).toBe("-3.2 cm³");
    expect(formatVolumeDelta(-128_000)).toBe("-128 cm³");
    expect(formatVolumeDelta(0)).toBe("0 cm³");
    expect(formatVolumeDelta(Number.NaN)).toBe("—");
  });

  it("maps delta signs for data-driven colour", () => {
    expect(volumeDeltaSign(1)).toBe(1);
    expect(volumeDeltaSign(-1)).toBe(-1);
    expect(volumeDeltaSign(0)).toBe(0);
    expect(volumeDeltaSign(Number.POSITIVE_INFINITY)).toBe(0);
  });
});

describe("feature-tree model · operator metadata", () => {
  it("maps known op_kind values and never hides unknown ones", () => {
    expect(describeOpKind("Extrude").label).toBe("拉伸");
    expect(describeOpKind("BooleanSubtract").label).toBe("布尔减");
    expect(describeOpKind("MetricThread").label).toBe("公制螺纹");
    expect(describeOpKind("FutureOpKind").label).toBe("FutureOpKind");
    expect(describeOpKind("").label).toBe("未知算子");
  });
});

describe("feature-tree model · status projection (four honest states)", () => {
  it("reports normal steps as live", () => {
    const rows = buildTreeRows(makeTreeSteps(), 0);
    expect(rows[0]?.status).toEqual({ kind: "live", text: "正常" });
  });

  it("maps healing_warning to degraded with the fallback value", () => {
    const rows = buildTreeRows(makeTreeSteps(TREE_TEST_SOURCE, { healing: true }), 0);
    expect(rows[1]?.status.kind).toBe("degraded");
    expect(rows[1]?.status.text).toBe("自愈");
    expect(rows[1]?.status.detail).toBe("8 → 2 mm");
  });

  it("maps a defensive `degraded` flag to 降级 and keeps the reason", () => {
    const rows = buildTreeRows(makeTreeSteps(TREE_TEST_SOURCE, { degraded: true }), 0);
    expect(rows[0]?.status.kind).toBe("degraded");
    expect(rows[0]?.status.text).toBe("降级");
    expect(rows[0]?.status.detail).toContain("多根实体聚合");
  });

  it("maps fillet_checks.unverifiable to unknown (never green)", () => {
    const rows = buildTreeRows(
      makeTreeSteps(TREE_TEST_SOURCE, { filletUnverifiable: true }),
      0
    );
    expect(rows[1]?.status.kind).toBe("unknown");
    expect(rows[1]?.status.text).toContain("不可核验");
    expect(rows[1]?.status.detail).toBe("半径测量差异 0.02mm");
  });
});

describe("feature-tree model · rows and source linkage", () => {
  it("derives ordinal, line, delta and active/rollback flags", () => {
    const steps = makeTreeSteps();
    const rows = buildTreeRows(steps, 1);
    expect(rows.map((row) => row.ordinalLabel)).toEqual(["①", "②", "③"]);
    expect(rows.map((row) => row.lineText)).toEqual(["L3", "L4", "L5"]);
    expect(rows.map((row) => row.volumeText)).toEqual(["+100 cm³", "-3.2 cm³", "-128 cm³"]);
    expect(rows.map((row) => row.isActive)).toEqual([false, true, false]);
    expect(rows.map((row) => row.isAfterRollback)).toEqual([false, false, true]);
  });

  it("resolves the step that owns a source line", () => {
    const steps = makeTreeSteps();
    expect(stepIndexForLine(steps, 1)).toBeNull();
    expect(stepIndexForLine(steps, 3)).toBe(0);
    expect(stepIndexForLine(steps, 4)).toBe(1);
    expect(stepIndexForLine(steps, 99)).toBe(2);
    expect(stepIndexForLine(steps, null)).toBeNull();
    expect(spanContainsLine(steps[1]!.source_span, 4)).toBe(true);
    expect(spanContainsLine(steps[1]!.source_span, 5)).toBe(false);
  });

  it("marks the row containing the editor caret", () => {
    const rows = buildTreeRows(makeTreeSteps(), 0, 4);
    expect(rows.map((row) => row.isCursorLine)).toEqual([false, true, false]);
  });

  it("ordinal labels roll over after 20", () => {
    expect(ordinalLabel(1)).toBe("①");
    expect(ordinalLabel(20)).toBe("⑳");
    expect(ordinalLabel(21)).toBe("#21");
    expect(ordinalLabel(0)).toBe("#0");
  });
});

describe("feature-tree model · filtering and summary", () => {
  it("filters by feature name, op label, op kind and L line", () => {
    const rows = buildTreeRows(makeTreeSteps(), 0);
    expect(filterTreeRows(rows, "fillet")).toHaveLength(1);
    expect(filterTreeRows(rows, "圆角")).toHaveLength(1);
    expect(filterTreeRows(rows, "BooleanSubtract")).toHaveLength(0);
    expect(filterTreeRows(rows, "l5")).toHaveLength(1);
    expect(filterTreeRows(rows, "  ")).toHaveLength(3);
    expect(filterTreeRows(rows, "zzz")).toHaveLength(0);
  });

  it("counts degraded/unknown/non-watertight honestly", () => {
    const summary = summarizeSteps(
      makeTreeSteps(TREE_TEST_SOURCE, { healing: true, nonWatertight: true })
    );
    expect(summary.total).toBe(3);
    expect(summary.degraded).toBe(1);
    expect(summary.unknown).toBe(0);
    expect(summary.nonWatertight).toBe(1);
  });
});

describe("feature-tree model · rollback truncation", () => {
  it("prefers the byte-accurate source_span", () => {
    const steps = makeTreeSteps();
    const truncation = truncateSourceAtStep(TREE_TEST_SOURCE, steps, 1);
    expect(truncation).not.toBeNull();
    expect(truncation?.method).toBe("byte");
    expect(truncation?.source).toBe(TREE_TEST_SOURCE.slice(0, lineEndByte(TREE_TEST_SOURCE, 4)));
    expect(truncation?.removedCharacters).toBeGreaterThan(0);
    expect(truncation?.keptLines).toBe(4);
    // The kept prefix contains the first two features and not the third.
    expect(truncation?.source).toContain("let b = a |> fillet");
    expect(truncation?.source).not.toContain("shell(thickness");
  });

  it("falls back to whole lines when the span is not byte-accurate (mock provider)", () => {
    const steps = makeTreeSteps();
    const fakeSpans = steps.map((step) => ({
      ...step,
      source_span: { ...step.source_span, start_byte: 0, end_byte: 0 },
    }));
    const truncation = truncateSourceAtStep(TREE_TEST_SOURCE, fakeSpans, 0);
    expect(truncation?.method).toBe("line");
    expect(truncation?.keptLines).toBe(3);
    expect(truncation?.source).toBe(TREE_TEST_SOURCE.split("\n").slice(0, 3).join("\n"));
    expect(lineStartByte(TREE_TEST_SOURCE, 3)).toBeGreaterThan(0);
  });

  it("reports zero removed characters when nothing can be truncated", () => {
    const steps = makeTreeSteps().map((step) => ({
      ...step,
      source_span: { ...step.source_span, start_byte: 0, end_byte: 0, end_line: 99 },
    }));
    const truncation = truncateSourceAtStep(TREE_TEST_SOURCE, steps, 0);
    expect(truncation?.method).toBe("line");
    expect(truncation?.removedCharacters).toBe(0);
  });

  it("returns null for an unknown step index", () => {
    expect(truncateSourceAtStep(TREE_TEST_SOURCE, makeTreeSteps(), 9)).toBeNull();
  });
});

describe("rollback truncation boundaries (G4 review P0-1)", () => {
  const SOURCE = "let a = box(dx = 10.0mm);\nlet b = cylinder(diameter = 4.0mm);\nlet c = a |> drill_hole(center = [0, 0, 0], diameter = 1.0mm);\n";

  function spanOf(text: string, needle: string) {
    const start = text.indexOf(needle);
    return { start_byte: start, end_byte: start + needle.length, start_line: 1, start_col: 0, end_line: 1, end_col: 0 };
  }

  function stepsWithSpans(spans: Array<ReturnType<typeof spanOf>>) {
    const base = makeTreeSteps();
    return spans.map((span, index) => ({
      ...base[Math.min(index, base.length - 1)],
      source_span: span,
    }));
  }

  it("cuts at the enclosing statement even when the call span stops before the semicolon", () => {
    const steps = stepsWithSpans([
      spanOf(SOURCE, "box(dx = 10.0mm)"),
      spanOf(SOURCE, "cylinder(diameter = 4.0mm)"),
    ]);
    const truncation = truncateSourceAtStep(SOURCE, steps, 0);
    expect(truncation?.source).toBe("let a = box(dx = 10.0mm);");
  });

  it("refuses a per-step preview when later steps share the same pipeline statement", () => {
    const pipeline = "let c = base |> drill_hole(center = [0, 0, 0], diameter = 1.0mm) |> drill_hole(center = [5, 0, 0], diameter = 2.0mm);\n";
    const first = pipeline.indexOf("drill_hole");
    const second = pipeline.indexOf("drill_hole", first + 1);
    const steps = stepsWithSpans([
      { start_byte: first, end_byte: first + 10, start_line: 1, start_col: 0, end_line: 1, end_col: 0 },
      { start_byte: second, end_byte: second + 10, start_line: 1, start_col: 0, end_line: 1, end_col: 0 },
    ]);
    // both steps live inside the same `let c` statement → a per-step cut would show
    // the whole pipeline, so the preview must refuse instead of over-showing.
    expect(truncateSourceAtStep(pipeline, steps, 0)).toBeNull();
  });

  it("reports the kernel representation_honesty.degraded channel as degraded, never live", () => {
    const step = {
      ...makeTreeSteps()[0],
      representation_honesty: { degraded: true, degraded_reason: "多体聚合快照" },
    } as unknown as Parameters<typeof resolveStepStatus>[0];
    const status = resolveStepStatus(step);
    expect(status.kind).toBe("degraded");
    expect(status.detail).toContain("多体聚合");
  });
});

describe("UTF-8 byte offsets (G4 review P1-1)", () => {
  it("maps byte offsets to JS indices when the document contains non-ASCII text", () => {
    const source = "// 说明：带孔板\nlet a = box(dx = 10.0mm);";
    const comment = "// 说明：带孔板\n";
    const byteOffset = new TextEncoder().encode(comment).length;
    expect(byteOffset).toBeGreaterThan(comment.length); // bytes != JS code units
    expect(byteOffsetToCharIndex(source, byteOffset)).toBe(comment.length);
  });

  it("truncates at the statement boundary of a non-ASCII document", () => {
    const source = "// 说明：带孔板\nlet a = box(dx = 10.0mm);\nlet b = box(dx = 20.0mm);\n";
    const encoder = new TextEncoder();
    const callStart = byteOffsetToCharIndex(source, 0) + source.indexOf("box(dx = 10.0mm)");
    const callEndChar = source.indexOf("box(dx = 10.0mm)") + "box(dx = 10.0mm)".length;
    const secondStartChar = source.indexOf("box(dx = 20.0mm)");
    const span = (startChar: number, endChar: number) => ({
      start_byte: encoder.encode(source.slice(0, startChar)).length,
      end_byte: encoder.encode(source.slice(0, endChar)).length,
      start_line: 1,
      start_col: 0,
      end_line: 1,
      end_col: 0,
    });
    const base = makeTreeSteps();
    const steps = [
      { ...base[0], source_span: span(callStart, callEndChar) },
      { ...base[1], source_span: span(secondStartChar, secondStartChar + 10) },
    ];
    const truncation = truncateSourceAtStep(source, steps, 0);
    expect(truncation?.source).toBe("// 说明：带孔板\nlet a = box(dx = 10.0mm);");
  });
});

describe("UTF-8 + shared statement interaction (G4 review P1-1b)", () => {
  it("still refuses a per-step preview of a pipeline when a long Chinese prefix inflates byte offsets", () => {
    // >25 Chinese characters make (bytes - characters) larger than the distance
    // between a pipeline step and its statement end; a byte/char mixed comparison
    // would miss that the later step shares the statement (over-show the model).
    const prefix = "// 这是一个很长的中文注释用于放大字节偏移差异带孔安装板示例\n";
    const pipeline =
      "let part = base |> drill_hole(center = [10, 10, 0], diameter = 4.0mm) |> fillet(radius = 1.0mm);\n";
    const source = prefix + pipeline;
    const encoder = new TextEncoder();
    const firstChar = source.indexOf("drill_hole");
    const secondChar = source.indexOf("fillet(");
    const span = (startChar: number) => ({
      start_byte: encoder.encode(source.slice(0, startChar)).length,
      end_byte: encoder.encode(source.slice(0, startChar + 10)).length,
      start_line: 2,
      start_col: 0,
      end_line: 2,
      end_col: 0,
    });
    const base = makeTreeSteps();
    const steps = [
      { ...base[0], source_span: span(firstChar) },
      { ...base[1], source_span: span(secondChar) },
    ];
    expect(prefix.length).toBeGreaterThan(25);
    expect(truncateSourceAtStep(source, steps, 0)).toBeNull();
  });
});
