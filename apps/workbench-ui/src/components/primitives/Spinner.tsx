/**
 * AETHER-CAD · Spinner
 * ---------------------------------------------------------------------------
 * Indeterminate progress. Uses a lucide `LoaderCircle` with `animate-spin`
 * (never a character glyph). Carries `role="status"` + an accessible label.
 * §4.17: keep it in place — inside the button or row, never as a big overlay.
 */
import { LoaderCircle } from "lucide-react";
import { useT } from "../../i18n";
import { Icon } from "./Icon";
import { cn } from "./cn";

/** Props for the inline spinner. */
export interface SpinnerProps {
  /** Token size; defaults to 16 (buttons / rows). */
  readonly size?: 16 | 20 | 24;
  /** Accessible label; defaults to the localised "Loading". */
  readonly label?: string;
  readonly className?: string;
}

/** Indeterminate spinner with a live-region label. */
export function Spinner({ size = 16, label, className }: SpinnerProps) {
  const t = useT();
  const resolvedLabel = label ?? t("a11y.loading");

  return (
    <span
      role="status"
      aria-live="polite"
      aria-label={resolvedLabel}
      className={cn("inline-flex items-center justify-center text-ink-3", className)}
    >
      <Icon icon={LoaderCircle} size={size} className="animate-spin" />
    </span>
  );
}
