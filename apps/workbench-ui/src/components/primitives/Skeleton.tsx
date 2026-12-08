/**
 * AETHER-CAD · Skeleton
 * ---------------------------------------------------------------------------
 * Loading placeholder that reserves the final box size (no layout jump when the
 * real content arrives). Purely decorative: `aria-hidden`, with the loading
 * state announced by a neighbouring Spinner / live region.
 */
import { cn } from "./cn";

/** Props for {@link Skeleton}. */
export interface SkeletonProps {
  readonly width?: number | string;
  readonly height?: number | string;
  /** Token radius: `control` (6), `chip` (6), `panel` (12) or `full`. */
  readonly radius?: "control" | "chip" | "panel" | "full" | "none";
  readonly className?: string;
}

const RADIUS_CLASSES = {
  control: "rounded-control",
  chip: "rounded-chip",
  panel: "rounded-panel",
  full: "rounded-full",
  none: "rounded-none",
} as const;

/** Animated placeholder block. */
export function Skeleton({ width, height = 12, radius = "control", className }: SkeletonProps) {
  return (
    <div
      aria-hidden="true"
      data-testid="skeleton"
      className={cn("animate-pulse bg-fill", RADIUS_CLASSES[radius], className)}
      style={{ width, height }}
    />
  );
}

/** Props for {@link SkeletonText}. */
export interface SkeletonTextProps {
  readonly lines?: number;
  readonly gap?: number;
  readonly className?: string;
}

/** Multi-line text placeholder with a short last line. */
export function SkeletonText({ lines = 3, gap = 6, className }: SkeletonTextProps) {
  return (
    <div
      aria-hidden="true"
      data-testid="skeleton-text"
      className={cn("flex w-full flex-col", className)}
      style={{ gap }}
    >
      {Array.from({ length: Math.max(1, lines) }, (_, index) => (
        <Skeleton
          key={index}
          height={10}
          width={index === Math.max(1, lines) - 1 ? "60%" : "100%"}
        />
      ))}
    </div>
  );
}
