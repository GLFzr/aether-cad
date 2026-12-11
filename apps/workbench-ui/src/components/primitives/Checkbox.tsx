/**
 * AETHER-CAD · Checkbox
 * ---------------------------------------------------------------------------
 * Native `<input type="checkbox">` for free keyboard/a11y semantics, with the
 * macOS look painted on top: a 16×16 filled square (5px radius, no border) that
 * is `--fill-primary` when off and `--accent` with a white glyph when on or
 * mixed (§4.11 note: switches are for instant booleans, checkboxes for form
 * values). The third visual state (`indeterminate`) is used by tree parents.
 */
import { useEffect, useId, useRef, type InputHTMLAttributes } from "react";
import { cn } from "./cn";

/** Props for {@link Checkbox}. */
export interface CheckboxProps
  extends Omit<
    InputHTMLAttributes<HTMLInputElement>,
    "type" | "checked" | "onChange" | "className" | "children"
  > {
  readonly checked: boolean;
  readonly onCheckedChange: (checked: boolean) => void;
  /** Visible label; also becomes the accessible name. */
  readonly label: string;
  readonly description?: string;
  /** Visual "mixed" state (does not change `checked`). */
  readonly indeterminate?: boolean;
  readonly className?: string;
}

/** Labelled checkbox row; the whole row is clickable. */
export function Checkbox({
  checked,
  onCheckedChange,
  label,
  description,
  indeterminate = false,
  disabled = false,
  id,
  className,
  ...rest
}: CheckboxProps) {
  const autoId = useId();
  const inputId = id ?? `checkbox-${autoId}`;
  const describedById = description ? `${inputId}-description` : undefined;
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (inputRef.current) inputRef.current.indeterminate = indeterminate;
  }, [indeterminate]);

  return (
    <div className={cn("flex min-w-0 items-start gap-2", disabled && "opacity-40", className)}>
      <span className="relative flex h-icon w-icon shrink-0 items-center justify-center">
        <input
          {...rest}
          ref={inputRef}
          id={inputId}
          type="checkbox"
          checked={checked}
          disabled={disabled}
          aria-describedby={describedById}
          data-mixed={indeterminate ? "true" : undefined}
          onChange={(event) => onCheckedChange(event.target.checked)}
          className={cn(
            "peer absolute inset-0 h-full w-full cursor-pointer appearance-none rounded-control-sm",
            "bg-fill transition-colors duration-fast ease-out-apple hover:bg-fill-hover",
            "checked:bg-accent data-[mixed=true]:bg-accent",
            "focus-visible:shadow-focus focus-visible:outline-none",
            disabled && "cursor-not-allowed"
          )}
        />
        {indeterminate ? (
          <svg
            viewBox="0 0 16 16"
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 h-full w-full text-accent-fg"
            fill="none"
            stroke="currentColor"
            strokeWidth={2}
            strokeLinecap="round"
          >
            <path d="M4.5 8H11.5" />
          </svg>
        ) : (
          <svg
            viewBox="0 0 16 16"
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 h-full w-full text-accent-fg opacity-0 peer-checked:opacity-100"
            fill="none"
            stroke="currentColor"
            strokeWidth={2}
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d="M3.75 8.4L6.7 11.3L12.3 4.9" />
          </svg>
        )}
      </span>
      <label htmlFor={inputId} className="min-w-0 cursor-pointer select-none">
        <span className="block truncate-line text-body text-ink">{label}</span>
        {description ? (
          <span id={describedById} className="block text-caption text-ink-3">
            {description}
          </span>
        ) : null}
      </label>
    </div>
  );
}
