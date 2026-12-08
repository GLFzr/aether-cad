/**
 * AETHER-CAD · ParamRow (WP-G5)
 * ============================================================================
 * One industrial-grade parameter row. Anatomy (03 §5.2):
 *
 *   label                            [ 120.00 mm ]      ← NumberInput + unit
 *   parameter_name                   [========o====]    ← slider (drag → debounce)
 *   [可编辑|引用|表达式]  滑杆范围 60–250  ⓘ   ±0.021      ← mutability / range / tolerance
 *
 * Honesty rules implemented here:
 *  - the slider range is labelled as a *slider* range, not a specification
 *    boundary (05 §6.2 H10): the ⓘ tooltip says so explicitly,
 *  - `min`/`max` validation is applied to TYPED input before it reaches the
 *    store; an out-of-range number produces an inline error and is NOT
 *    committed (the primitive would have clamped it silently),
 *  - a parameter without a declared tolerance shows no tolerance chip at all,
 *  - `CompoundExpression` rows are read-only (no slider, no commit path),
 *  - while `pendingBackendSync` is true the row shows "重建中…" + a spinner.
 *
 * Compatibility: the row is addressed by `param-control-<name>`
 * (`paramControlTestId`); the legacy `param-slider-<name>` test id maps to the
 * `role="slider"` inside this row (see WP-G5 REPORT §4).
 */
import { useCallback, useId, useRef, useState, type ChangeEvent } from "react";
import { Info } from "lucide-react";
import type { UiParameterContract } from "../../types/contracts";
import { unitSuffix } from "../../lib/format";
import {
  formatParamRange,
  isParamEditable,
  isValueOutsideParamRange,
  parameterTolerance,
} from "../../lib/paramFormat";
import { useUiText } from "../../lib/uiText";
import {
  Badge,
  IconButton,
  NumberInput,
  SliderField,
  Spinner,
  Tooltip,
  cn,
} from "../../components/primitives";
import { MutabilityBadge } from "./MutabilityBadge";
import { useParamDraft } from "./useParamDraft";

/** Canonical test id of a parameter row (`param-control-<name>`). */
export function paramControlTestId(name: string): string {
  return `param-control-${name}`;
}

/** Test id of the inline rebuild indicator. */
export function paramPendingTestId(name: string): string {
  return `param-pending-${name}`;
}

/** Props for {@link ParamRow}. */
export interface ParamRowProps {
  readonly parameter: UiParameterContract;
  /** True while the kernel is rebuilding after a parameter edit. */
  readonly pending?: boolean;
  /** Commit a validated value (wired to `updateParameterValue` by the panel). */
  readonly commitParameter: (name: string, value: number) => void;
  readonly className?: string;
}

/**
 * Single parameter row: numeric entry, tolerance, slider, mutability badge and
 * inline rebuild/error state.
 */
export function ParamRow({ parameter, pending = false, commitParameter, className }: ParamRowProps) {
  const text = useUiText();
  const labelId = useId();
  const [rangeError, setRangeError] = useState<string | null>(null);
  const rawInputRef = useRef<string | null>(null);

  const editable = isParamEditable(parameter.mutability_kind);
  const tolerance = parameterTolerance(parameter);
  const rangeLabel = formatParamRange(parameter);
  const unit = unitSuffix(parameter.unit);
  const controlId = paramControlTestId(parameter.name);

  const commitValue = useCallback(
    (next: number) => {
      if (isValueOutsideParamRange(next, parameter)) {
        setRangeError(
          text(
            "超出参数契约范围 {range}，未提交",
            "Outside the parameter contract range {range}; not submitted",
            { range: rangeLabel }
          )
        );
        return;
      }
      setRangeError(null);
      if (Math.abs(next - parameter.value) <= 1e-9) return;
      commitParameter(parameter.name, next);
    },
    [commitParameter, parameter, rangeLabel, text]
  );

  const draft = useParamDraft({
    value: parameter.value,
    min: parameter.min,
    max: parameter.max,
    onCommit: commitValue,
  });

  /**
   * Capture the raw text before the primitive clamps it. `NumberInput` clamps
   * `min`/`max` internally; without the raw value an out-of-range entry would
   * silently become the boundary value.
   */
  const handleRawChangeCapture = (event: ChangeEvent<HTMLInputElement>) => {
    if (!editable) return;
    const target = event.target;
    if (!(target instanceof HTMLInputElement) || target.type !== "text") return;
    rawInputRef.current = target.value;
  };

  const handleNumberCommit = (next: number) => {
    const raw = rawInputRef.current;
    rawInputRef.current = null;
    if (raw !== null && raw.trim() !== "") {
      const parsed = parseNumericInputFromRaw(raw);
      if (parsed !== null && isValueOutsideParamRange(parsed, parameter)) {
        setRangeError(
          text(
            "超出参数契约范围 {range}，未提交",
            "Outside the parameter contract range {range}; not submitted",
            { range: rangeLabel }
          )
        );
        return;
      }
    }
    setRangeError(null);
    if (!editable) return;
    if (Math.abs(next - parameter.value) <= 1e-9) return;
    commitParameter(parameter.name, next);
  };

  const handleSliderChange = (next: number) => {
    if (!editable) return;
    setRangeError(null);
    draft.setDraftValue(next);
  };

  const sliderTooltip = text(
    "滑杆范围（非规格边界）：min/max 来自参数契约，仅用于调参辅助；它不是公差带，也不代表可制造/可用边界。",
    "Slider range (NOT a spec limit): min/max come from the parameter contract as a drag aid. They are not a tolerance band and not a manufacturing boundary."
  );

  return (
    <div
      data-testid={controlId}
      data-param-name={parameter.name}
      data-mutability={parameter.mutability_kind}
      role="group"
      aria-labelledby={labelId}
      className={cn(
        "flex min-h-row flex-col gap-1 border-b border-separator/50 px-2 py-1.5 last:border-b-0",
        pending && "opacity-90",
        className
      )}
    >
      <div className="flex items-start gap-2">
        <div className="min-w-0 flex-1">
          <div id={labelId} className="truncate-line text-body text-ink" title={parameter.label}>
            {parameter.label}
          </div>
          <div className="truncate-line font-mono text-caption2 text-ink-3">
            {parameter.name}
            {parameter.group ? <span className="text-ink-4"> · {parameter.group}</span> : null}
          </div>
        </div>

        <div
          className="w-36 shrink-0"
          onPointerDownCapture={() => {
            rawInputRef.current = null;
          }}
          onChangeCapture={handleRawChangeCapture}
        >
          <NumberInput
            id={`${controlId}-input`}
            name={parameter.name}
            value={parameter.value}
            onChange={handleNumberCommit}
            min={parameter.min}
            max={parameter.max}
            step={parameter.step}
            precision={2}
            unit={unit}
            size="sm"
            stepper={editable}
            readOnly={!editable}
            error={rangeError ?? undefined}
            ariaLabel={text(
              `${parameter.label} 参数值（${parameter.name}）`,
              `${parameter.label} parameter value (${parameter.name})`
            )}
          />
        </div>
      </div>

      <div className="flex items-center gap-2" data-testid={`${controlId}-slider`}>
        {editable ? (
          <div
            className="min-w-0 flex-1"
            onPointerUpCapture={() => draft.commit()}
            onKeyUpCapture={(event) => {
              if (event.key.startsWith("Arrow") || event.key === "Home" || event.key === "End") {
                draft.commit();
              }
            }}
          >
            <SliderField
              value={draft.draftValue}
              onChange={handleSliderChange}
              min={parameter.min}
              max={parameter.max}
              step={parameter.step}
              ariaLabel={text(
                `${parameter.label} 滑杆（${parameter.name}）`,
                `${parameter.label} slider (${parameter.name})`
              )}
              unit={unit}
              precision={2}
              showValue={false}
              hint={text(
                "滑杆范围非规格边界",
                "Slider range is not a specification boundary"
              )}
            />
          </div>
        ) : (
          <p className="min-w-0 flex-1 text-caption2 text-ink-3">
            {text(
              "由表达式派生，无滑杆（只读）",
              "Derived by an expression; no slider (read-only)"
            )}
          </p>
        )}

        {tolerance ? (
          <Badge
            variant="neutral"
            title={text(
              `PMI 公差 ${tolerance.text}（来自参数契约）`,
              `PMI tolerance ${tolerance.text} (from the parameter contract)`
            )}
            className="shrink-0 font-mono"
          >
            {tolerance.text}
          </Badge>
        ) : null}
      </div>

      <div className="flex flex-wrap items-center gap-1.5">
        <MutabilityBadge kind={parameter.mutability_kind} />
        <span className="inline-flex items-center gap-0.5 font-mono text-caption2 text-ink-3">
          {text("滑杆范围", "Slider range")} {rangeLabel}
          <Tooltip content={sliderTooltip}>
            <IconButton
              icon={Info}
              label={text("滑杆范围说明", "Slider range explanation")}
              size="sm"
              className="h-4 w-4 text-ink-4"
            />
          </Tooltip>
        </span>
        {pending ? (
          <span
            data-testid={paramPendingTestId(parameter.name)}
            role="status"
            aria-live="polite"
            className="inline-flex items-center gap-1 rounded-chip bg-status-orange/10 px-1 text-caption2 text-status-orange"
          >
            <Spinner size={16} label={text("重建中", "Rebuilding")} />
            {text("重建中…", "Rebuilding…")}
          </span>
        ) : null}
      </div>
    </div>
  );
}

/**
 * Parse the raw text the user typed into the numeric input.
 * The unit suffix is rendered as a separate span, so the text is numeric; the
 * primitive parser tolerates a trailing unit and a Unicode minus anyway.
 */
function parseNumericInputFromRaw(raw: string): number | null {
  const trimmed = raw.trim().replace(/\u2212/g, "-").replace(/,/g, "");
  if (trimmed === "" || trimmed === "-" || trimmed === "+" || trimmed === ".") return null;
  if (!/^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/.test(trimmed)) return null;
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? parsed : null;
}
