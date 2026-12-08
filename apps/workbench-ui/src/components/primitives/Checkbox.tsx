/**
 * AETHER-CAD · Checkbox
 * ---------------------------------------------------------------------------
 * Native `<input type="checkbox">` for free keyboard/a11y semantics, styled via
 * `accent-color` so the check mark follows the system accent in both themes
 * (§4.11 note: switches are for instant booleans, checkboxes for form values).
 * Supports the third visual state (`indeterminate`) used by tree parents.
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
      <input
        {...rest}
        ref={inputRef}
        id={inputId}
        type="checkbox"
        checked={checked}
        disabled={disabled}
        aria-describedby={describedById}
        onChange={(event) => onCheckedChange(event.target.checked)}
        className={cn(
          "mt-0.5 h-3.5 w-3.5 shrink-0 cursor-pointer rounded-[3px] accent-accent",
          disabled && "cursor-not-allowed"
        )}
      />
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
