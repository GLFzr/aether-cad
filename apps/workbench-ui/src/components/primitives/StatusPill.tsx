/**
 * AETHER-CAD · StatusPill
 * ---------------------------------------------------------------------------
 * The six honest states from plan C12 / 05 §0.1, encoded THREE ways:
 *   1. colour   — green / amber / red / cyan / grey / grey-blue,
 *   2. shape    — circle-check / triangle-alert / square-x / library / ban / dashed circle,
 *   3. text     — REQUIRED, never optional.
 *
 * Hard rules enforced by the props type and by code:
 *  - `text` is mandatory (a colour alone is never the message),
 *  - `unknown` is grey and never rendered as success,
 *  - `degraded` / `refused` expectations are documented on the `detail` field:
 *    degraded must pass the fallback value, refused must pass the reason and
 *    the "nothing changed" guarantee.
 */
import { Ban, CircleCheck, CircleDashed, Library, SquareX, TriangleAlert } from "lucide-react";
import { useT } from "../../i18n";
import type { StatusKind } from "../../design/contracts";
import { STATUS_LABEL_KEYS } from "../../design/contracts";
import { Icon } from "./Icon";
import { cn } from "./cn";

/** Props for {@link StatusPill}. */
export interface StatusPillProps {
  readonly status: StatusKind;
  /** Required human-readable message (already translated by the caller). */
  readonly text: string;
  /**
   * Secondary honest detail:
   *  - `degraded`: the fallback value, e.g. "R 2.4→2.0 · 影响 2 个面",
   *  - `refused`: the reason plus "未修改模型",
   *  - `live` / `unknown`: optional evidence/caveat.
   */
  readonly detail?: string;
  /** Compact rows hide the detail and tighten the padding. */
  readonly compact?: boolean;
  readonly className?: string;
}

const STATUS_ICON = {
  live: CircleCheck,
  degraded: TriangleAlert,
  refused: SquareX,
  "library-only": Library,
  absent: Ban,
  unknown: CircleDashed,
} as const;

const STATUS_CLASSES: Record<StatusKind, string> = {
  live: "text-status-green ring-status-green/30 bg-status-green/10",
  degraded: "text-status-orange ring-status-orange/30 bg-status-orange/10",
  refused: "text-status-red ring-status-red/30 bg-status-red/10",
  "library-only": "text-status-cyan ring-status-cyan/30 bg-status-cyan/10",
  absent: "text-ink-3 ring-separator bg-transparent",
  unknown: "text-ink-3 ring-separator bg-fill",
};

/**
 * Status badge with triple encoding and a mandatory text label.
 * Exposes `data-status` so tests (and the acceptance sheet) can assert the
 * four-state contract without depending on copy.
 */
export function StatusPill({ status, text, detail, compact = false, className }: StatusPillProps) {
  const t = useT();
  const stateLabel = t(STATUS_LABEL_KEYS[status] ?? "common.unknown");
  const accessibleLabel = detail ? `${stateLabel}: ${text} — ${detail}` : `${stateLabel}: ${text}`;

  return (
    <span
      role="status"
      data-status={status}
      data-testid="status-pill"
      aria-label={accessibleLabel}
      title={accessibleLabel}
      className={cn(
        "inline-flex max-w-full items-center gap-1 rounded-chip font-ui ring-1 ring-inset",
        // --space-4 is 8px in this token scale, so `h-4` was shorter than the
        // 16px status icon and the ring cut through it (W9 / A1-P3-A). The chip
        // now fits its icon: compact 20px inside the 28px app bar, regular 22px.
        compact ? "h-control-xs px-2 text-caption2" : "h-control-sm px-3 text-caption",
        STATUS_CLASSES[status],
        className
      )}
    >
      <Icon icon={STATUS_ICON[status]} size={compact ? 16 : 16} strokeWidth={1.75} />
      <span className="truncate-line">{text}</span>
      {detail && !compact ? (
        <span className="truncate-line text-ink-3">· {detail}</span>
      ) : null}
    </span>
  );
}
