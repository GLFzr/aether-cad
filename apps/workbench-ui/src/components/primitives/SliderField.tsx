/**
 * AETHER-CAD · SliderField
 * ---------------------------------------------------------------------------
 * Continuous numeric field built on the native `<input type="range">` (free
 * keyboard support: arrows, Home/End, PageUp/Down) plus a formatted read-out.
 *
 * §4.10 rules implemented here:
 *  - the track is 4px, the thumb is the native one tinted with the accent,
 *  - the read-out is always visible (`aria-valuetext` reports "12.5 mm", not
 *    "12.5"), so the control is never the only input — NumberInput stays the
 *    precise entry point,
 *  - the slider is explicitly labelled and supports hints/errors.
 */
import { useId, type ReactNode } from "react";
import { Field, describedBy } from "./Field";
import { formatNumber, resolveNumberFormatSpec } from "./format";
import { cn } from "./cn";

/** Props for {@link SliderField}. */
export interface SliderFieldProps {
  readonly value: number;
  readonly onChange: (value: number) => void;
  readonly min: number;
  readonly max: number;
  readonly step?: number;
  /** Visible label; omit only when `ariaLabel` is supplied. */
  readonly label?: string;
  readonly ariaLabel?: string;
  readonly unit?: string;
  readonly precision?: number;
  readonly hint?: string;
  readonly error?: string;
  readonly disabled?: boolean;
  readonly showValue?: boolean;
  /** Extra content after the value (e.g. a "reset" button). */
  readonly action?: ReactNode;
  readonly id?: string;
  readonly className?: string;
}

/** Native range slider with a formatted value read-out. */
export function SliderField({
  value,
  onChange,
  min,
  max,
  step,
  label,
  ariaLabel,
  unit,
  precision = 2,
  hint,
  error,
  disabled = false,
  showValue = true,
  action,
  id,
  className,
}: SliderFieldProps) {
  const autoId = useId();
  const inputId = id ?? `slider-${autoId}`;
  const hintId = hint ? `${inputId}-hint` : undefined;
  const errorId = error ? `${inputId}-error` : undefined;
  const spec = resolveNumberFormatSpec({ unit, precision, min, max });
  const resolvedStep = step && step > 0 ? step : (max - min) / 100 || 0.1;
  const valueText = formatNumber(value, spec);

  const control = (
    <div className="flex flex-col gap-1">
      <div className="flex items-center gap-2">
        <input
          id={inputId}
          type="range"
          min={min}
          max={max}
          step={resolvedStep}
          value={value}
          disabled={disabled}
          aria-label={label ? undefined : ariaLabel}
          aria-valuenow={value}
          aria-valuemin={min}
          aria-valuemax={max}
          aria-valuetext={valueText}
          aria-invalid={error ? true : undefined}
          aria-describedby={describedBy(hintId, errorId)}
          onChange={(event) => onChange(Number(event.target.value))}
          className={cn(
            "h-1 min-w-0 flex-1 cursor-pointer appearance-none rounded-full bg-fill-press accent-accent",
            "[&::-webkit-slider-thumb]:h-3.5 [&::-webkit-slider-thumb]:w-3.5",
            "[&::-webkit-slider-thumb]:appearance-none [&::-webkit-slider-thumb]:rounded-full",
            "[&::-webkit-slider-thumb]:bg-surface-2 [&::-webkit-slider-thumb]:shadow-control",
            "[&::-webkit-slider-thumb]:ring-1 [&::-webkit-slider-thumb]:ring-border-strong",
            "disabled:cursor-not-allowed",
            error && "ring-1 ring-status-red"
          )}
        />
        {showValue ? (
          <output
            htmlFor={inputId}
            className="w-16 shrink-0 text-right font-mono text-num tabular-nums text-ink"
          >
            {valueText}
          </output>
        ) : null}
        {action}
      </div>
    </div>
  );

  if (!label) {
    return (
      <div className={cn("flex min-w-0 flex-col gap-1", className)}>
        {control}
        {hint && !error ? (
          <p id={hintId} className="text-caption text-ink-3">
            {hint}
          </p>
        ) : null}
        {error ? (
          <p id={errorId} role="alert" className="text-caption text-status-red">
            {error}
          </p>
        ) : null}
      </div>
    );
  }

  return (
    <Field
      label={label}
      htmlFor={inputId}
      hint={hint}
      error={error}
      hintId={hintId}
      errorId={errorId}
      className={className}
    >
      {control}
    </Field>
  );
}
