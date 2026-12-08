/**
 * AETHER-CAD · Field
 * ---------------------------------------------------------------------------
 * Label + control + hint + error group. Owns the id wiring so every control
 * gets `htmlFor`-style association and `aria-describedby` for its hint/error.
 *
 * The primitive never wraps arbitrary input state: callers render their control
 * inside and pass `htmlFor` / `hintId` / `errorId` (the controls in this
 * library compute those ids themselves, so consumers rarely touch this file
 * directly).
 */
import type { ReactNode } from "react";
import { cn } from "./cn";

/** Props for {@link Field}. */
export interface FieldProps {
  readonly label: string;
  readonly children: ReactNode;
  /** Id of the control this label describes (`<label htmlFor>`). */
  readonly htmlFor?: string;
  readonly hint?: string;
  readonly error?: string;
  /** Explicit ids for the hint/error nodes (derived from `htmlFor` otherwise). */
  readonly hintId?: string;
  readonly errorId?: string;
  /** Renders a `*` marker; also conveyed to AT through the control's `required`. */
  readonly required?: boolean;
  readonly className?: string;
  readonly labelClassName?: string;
}

/** Resolve the describedby id list for a control. */
export function describedBy(
  hintId?: string,
  errorId?: string
): string | undefined {
  const ids = [hintId, errorId].filter((id): id is string => Boolean(id));
  return ids.length > 0 ? ids.join(" ") : undefined;
}

/**
 * Labelled form row. Label uses `text-caption`/secondary ink; hint uses
 * tertiary ink; error uses the destructive status colour and `role="alert"`.
 */
export function Field({
  label,
  children,
  htmlFor,
  hint,
  error,
  hintId,
  errorId,
  required = false,
  className,
  labelClassName,
}: FieldProps) {
  const resolvedHintId = hint ? (hintId ?? (htmlFor ? `${htmlFor}-hint` : undefined)) : undefined;
  const resolvedErrorId = error ? (errorId ?? (htmlFor ? `${htmlFor}-error` : undefined)) : undefined;

  return (
    <div className={cn("flex min-w-0 flex-col gap-1", className)}>
      <label
        htmlFor={htmlFor}
        className={cn(
          "flex items-center gap-1 text-caption text-ink-2",
          required && "after:text-status-red after:content-['*']",
          labelClassName
        )}
      >
        {label}
      </label>

      {children}

      {hint && !error ? (
        <p id={resolvedHintId} className="text-caption text-ink-3">
          {hint}
        </p>
      ) : null}

      {error ? (
        <p id={resolvedErrorId} role="alert" className="text-caption text-status-red">
          {error}
        </p>
      ) : null}
    </div>
  );
}
