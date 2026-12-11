/**
 * AETHER-CAD · NumberInput
 * ---------------------------------------------------------------------------
 * The precise numeric entry point of the workbench (inspector, parameter grid,
 * design table). Behaviour (§4.7 / §4.10 of the design report):
 *  - controlled value + `onChange` per keystroke commit (blur/Enter) and
 *    `onCommit` for "one transaction" semantics (G5 uses it for history),
 *  - optional unit suffix, optional ±  stepper, optional horizontal drag-scrub,
 *  - `inputMode="decimal"` so touch/AT keyboards show digits,
 *  - ↑ / ↓ step (Shift ×10, Alt ×0.1), Enter commits, Esc reverts,
 *  - values are clamped to [min, max] and rounded to the display precision;
 *    an unparsable draft shows an aria-invalid message and never mutates data,
 *  - `role="spinbutton"` + aria-value* expose the numeric semantics of the
 *    text input (we format the text ourselves, so we cannot use type=number).
 */
import { useEffect, useId, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { Minus, Plus } from "lucide-react";
import { useT } from "../../i18n";
import {
  clampNumber,
  formatNumber,
  parseNumericInput,
  resolveNumberFormatSpec,
  roundToPrecision,
  stepNumber,
} from "./format";
import { Icon } from "./Icon";
import { cn } from "./cn";

/** Props for {@link NumberInput}. */
export interface NumberInputProps {
  readonly value: number;
  /** Called with the committed, clamped value — only when it actually changed. */
  readonly onChange: (next: number) => void;
  /**
   * Called after a user commit (Enter/blur/step/scrub end) for history.
   * One user action = at most one commit: repeated commits of an unchanged
   * value (Enter followed by blur, Esc then blur, ↑ at a clamp boundary) are
   * suppressed so the history layer never records empty transactions.
   */
  readonly onCommit?: (next: number) => void;
  readonly min?: number;
  readonly max?: number;
  readonly step?: number;
  readonly precision?: number;
  readonly unit?: string;
  readonly label?: string;
  /** Accessible name when no visible label is rendered. */
  readonly ariaLabel?: string;
  readonly hint?: string;
  readonly error?: string;
  readonly placeholder?: string;
  readonly disabled?: boolean;
  readonly readOnly?: boolean;
  readonly size?: "sm" | "md";
  /** Show − / + buttons. Default true. */
  readonly stepper?: boolean;
  /** Enable drag-to-scrub on the label. Default false. */
  readonly scrub?: boolean;
  readonly id?: string;
  readonly name?: string;
  readonly className?: string;
}

/** Pixels of horizontal drag per step while scrubbing. */
const SCRUB_PIXELS_PER_STEP = 2;

/** Precision implied by the step (0.1 → 1 decimal, 0.01 → 2, 1 → 0). */
function precisionFromStep(step: number | undefined): number {
  if (!step || !Number.isFinite(step) || step <= 0) return 2;
  const text = String(step);
  const dot = text.indexOf(".");
  return dot < 0 ? 0 : Math.min(9, text.length - dot - 1);
}

/** Editable text (no unit suffix: the suffix is a separate, non-editable span). */
function editableText(value: number, precision: number): string {
  if (!Number.isFinite(value)) return "";
  return formatNumber(value, { precision, unit: undefined });
}

/**
 * Controlled numeric input with stepper, scrub and clamping.
 */
export function NumberInput({
  value,
  onChange,
  onCommit,
  min,
  max,
  step,
  precision,
  unit,
  label,
  ariaLabel,
  hint,
  error,
  placeholder,
  disabled = false,
  readOnly = false,
  size = "md",
  stepper = true,
  scrub = false,
  id,
  name,
  className,
}: NumberInputProps) {
  const t = useT();
  const autoId = useId();
  const inputId = id ?? `number-input-${autoId}`;
  const hintId = hint ? `${inputId}-hint` : undefined;
  const errorId = error ? `${inputId}-error` : undefined;

  const spec = resolveNumberFormatSpec({
    unit,
    precision: precision ?? precisionFromStep(step),
    min: min ?? null,
    max: max ?? null,
    step,
  });
  const displayPrecision = spec.precision;
  const formatted = editableText(value, displayPrecision);

  const [focused, setFocused] = useState(false);
  const [draft, setDraft] = useState(formatted);
  const [internalError, setInternalError] = useState<string | null>(null);
  const [scrubbing, setScrubbing] = useState(false);
  const scrubRef = useRef<{ startX: number; startValue: number } | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  // Keep the displayed text in sync with external value changes while idle.
  useEffect(() => {
    if (!focused && !scrubbing) {
      setDraft(editableText(value, displayPrecision));
    }
  }, [value, displayPrecision, focused, scrubbing]);

  const resolvedError = error ?? internalError ?? undefined;

  /**
   * Last value emitted through `onChange`/`onCommit`.
   * Guards the "one transaction" promise: Enter commits, then blur fires with
   * the same text — and Esc restores the draft, then blur fires with the
   * restored value. Comparing against both the latest prop and this ref keeps
   * the history layer free of duplicate / empty transactions (review P1-4).
   */
  const lastCommittedRef = useRef(value);
  useEffect(() => {
    lastCommittedRef.current = value;
  }, [value]);

  /** `onChange` + `onCommit` only when `next` is a real change. */
  const emit = (next: number) => {
    if (next === value || next === lastCommittedRef.current) return;
    lastCommittedRef.current = next;
    onChange(next);
    onCommit?.(next);
  };

  const commit = (raw: string) => {
    const parsed = parseNumericInput(raw, spec);
    if (parsed === null) {
      if (raw.trim() === "") {
        setDraft(formatted);
        setInternalError(null);
        return;
      }
      setInternalError(t("error.invalidNumber"));
      return;
    }
    const next = clampNumber(roundToPrecision(parsed, displayPrecision), spec.min, spec.max);
    setInternalError(null);
    setDraft(editableText(next, displayPrecision));
    emit(next);
  };

  const applyStep = (direction: 1 | -1, modifiers?: { shift?: boolean; alt?: boolean }) => {
    const next = stepNumber(value, direction, spec, modifiers);
    setInternalError(null);
    setDraft(editableText(next, displayPrecision));
    emit(next);
  };

  const onInputKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      event.preventDefault();
      applyStep(event.key === "ArrowUp" ? 1 : -1, {
        shift: event.shiftKey,
        alt: event.altKey,
      });
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      commit(draft);
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      setInternalError(null);
      setDraft(formatted);
    }
  };

  const startScrub = (event: ReactPointerEvent<HTMLLabelElement>) => {
    if (!scrub || disabled || readOnly) return;
    event.preventDefault();
    scrubRef.current = { startX: event.clientX, startValue: value };
    setScrubbing(true);
    (event.currentTarget as HTMLElement).setPointerCapture?.(event.pointerId);
  };

  const onScrubMove = (event: ReactPointerEvent<HTMLLabelElement>) => {
    if (!scrubRef.current) return;
    const deltaSteps = Math.round((event.clientX - scrubRef.current.startX) / SCRUB_PIXELS_PER_STEP);
    const multiplier = event.shiftKey ? 10 : event.altKey ? 0.1 : 1;
    const next = clampNumber(
      roundToPrecision(
        scrubRef.current.startValue + deltaSteps * spec.step * multiplier,
        displayPrecision
      ),
      spec.min,
      spec.max
    );
    if (next === value) return;
    onChange(next);
    setDraft(editableText(next, displayPrecision));
  };

  const endScrub = () => {
    const session = scrubRef.current;
    if (!session) return;
    scrubRef.current = null;
    setScrubbing(false);
    // A click-without-drag on the label must not record a transaction either.
    if (value === session.startValue) return;
    lastCommittedRef.current = value;
    onCommit?.(value);
  };

  const showStepper = stepper && !readOnly;
  const controlHeight = size === "sm" ? "h-control-sm" : "h-control";

  return (
    <div className={cn("flex min-w-0 flex-col gap-1", className)}>
      {label ? (
        <label
          htmlFor={inputId}
          onPointerDown={scrub ? startScrub : undefined}
          onPointerMove={scrub ? onScrubMove : undefined}
          onPointerUp={scrub ? endScrub : undefined}
          onPointerCancel={scrub ? endScrub : undefined}
          title={scrub ? t("a11y.scrubHint") : undefined}
          className={cn(
            "flex items-center gap-1 text-caption text-ink-2",
            scrub && !disabled && "cursor-ew-resize select-none touch-none"
          )}
        >
          {label}
        </label>
      ) : null}

      <div
        data-testid="number-input"
        data-scrubbing={scrubbing || undefined}
        className={cn(
          "flex min-w-0 items-center gap-0.5 rounded-control bg-surface-2 px-1.5",
          "ring-1 ring-inset ring-border-strong focus-within:ring-accent",
          "transition-colors duration-fast ease-out-apple",
          controlHeight,
          disabled && "opacity-40",
          resolvedError && "ring-status-red"
        )}
      >
        <input
          ref={inputRef}
          id={inputId}
          name={name}
          type="text"
          role="spinbutton"
          inputMode="decimal"
          autoComplete="off"
          spellCheck={false}
          value={focused || scrubbing ? draft : formatted}
          placeholder={placeholder}
          disabled={disabled}
          readOnly={readOnly}
          aria-label={label ? undefined : ariaLabel}
          aria-valuenow={Number.isFinite(value) ? value : undefined}
          aria-valuemin={spec.min ?? undefined}
          aria-valuemax={spec.max ?? undefined}
          aria-valuetext={formatNumber(value, spec)}
          aria-invalid={resolvedError ? true : undefined}
          aria-describedby={[hintId, errorId].filter(Boolean).join(" ") || undefined}
          onFocus={() => {
            setFocused(true);
            setDraft(editableText(value, displayPrecision));
          }}
          onChange={(event) => {
            setDraft(event.target.value);
            if (internalError) setInternalError(null);
          }}
          onBlur={() => {
            setFocused(false);
            commit(draft);
          }}
          onKeyDown={onInputKeyDown}
          className={cn(
            "min-w-0 flex-1 bg-transparent text-right font-mono text-num tabular-nums text-ink",
            "outline-none placeholder:text-ink-3 disabled:cursor-not-allowed",
            size === "sm" && "text-caption"
          )}
        />

        {unit ? (
          <span aria-hidden="true" className="shrink-0 pr-0.5 text-caption text-ink-3">
            {unit}
          </span>
        ) : null}

        {showStepper ? (
          <div className="flex shrink-0 items-center">
            <button
              type="button"
              tabIndex={-1}
              disabled={disabled}
              aria-label={t("a11y.decrease")}
              title={`${t("a11y.decrease")} (${t("a11y.stepperHint")})`}
              onClick={() => applyStep(-1)}
              className="hit-area relative flex h-icon w-icon items-center justify-center rounded-control-sm text-ink-3 hover:bg-fill-hover hover:text-ink disabled:pointer-events-none"
            >
              <Icon icon={Minus} size={16} strokeWidth={1.75} />
            </button>
            <button
              type="button"
              tabIndex={-1}
              disabled={disabled}
              aria-label={t("a11y.increase")}
              title={`${t("a11y.increase")} (${t("a11y.stepperHint")})`}
              onClick={() => applyStep(1)}
              className="hit-area relative flex h-icon w-icon items-center justify-center rounded-control-sm text-ink-3 hover:bg-fill-hover hover:text-ink disabled:pointer-events-none"
            >
              <Icon icon={Plus} size={16} strokeWidth={1.75} />
            </button>
          </div>
        ) : null}
      </div>

      {hint && !resolvedError ? (
        <p id={hintId} className="text-caption text-ink-3">
          {hint}
        </p>
      ) : null}
      {resolvedError ? (
        <p id={errorId} role="alert" className="text-caption text-status-red">
          {resolvedError}
        </p>
      ) : null}
    </div>
  );
}
