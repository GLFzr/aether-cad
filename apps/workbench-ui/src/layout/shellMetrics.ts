/**
 * AETHER-CAD · Application-shell metrics (WP-G1)
 * ============================================================================
 * Single source of truth for the *shell* dimensions. The design system owns the
 * control/token scale (`src/design/tokens.ts`), but the window skeleton has its
 * own frozen numbers, taken from:
 *
 *   - docs/GUI_OVERHAUL_PLAN.md §4       (26 / 26 / 44 / 24 / 88, 280 / 320)
 *   - docs/evidence/gui_research/03_industrial_cad_ux_patterns.md §1.4
 *       AppBar 26 · menu 26 · command bar 44 (collapsed → icon row) ·
 *       left dock 280 clamp(220, 22vw, 340) · right dock 320 clamp(260, 24vw, 380) ·
 *       timeline 88 / expanded 200 / track 22 · status 24 ·
 *       viewport min 480×320 · both docks open + narrow window → icon-only commands
 *   - docs/evidence/gui_research/02_macos_design_language.md §3.7 / §4.2
 *       toolbar buttons 28×28 with 16px icons, menu rows 24, hit area ≥28
 *
 * `data-density` (compact | regular) only remaps *shell-owned* row/button
 * heights; G0 primitives keep their token defaults (compact by design, D-050).
 * The mapping table is exported so later WPs can follow the same rule.
 * ============================================================================
 */
import type { Density } from "../design/contracts";
import { control } from "../design/tokens";

/** Which side a dock is anchored to. */
export type DockSide = "left" | "right";

/** Responsive dock specification (px + viewport ratio). */
export interface DockSpec {
  readonly defaultWidth: number;
  readonly minWidth: number;
  readonly maxWidth: number;
  /** Fraction of the window width used for the responsive upper bound. */
  readonly viewportRatio: number;
}

/**
 * Shell skeleton metrics. Kept `as const` so tests and the REPORT can cite the
 * exact numbers without re-deriving them.
 */
export const SHELL_METRICS = {
  /** Top window bar (brand / backend state / quick actions). */
  appBarHeight: 26,
  /** Self-drawn menu strip. */
  menuBarHeight: 26,
  /** Command bar: segmented stages + 12–16 high-frequency commands. */
  commandBarHeight: 44,
  /** Collapsed command bar: icon-only strip (§1.4 "仅 ⌘K 与图标行"). */
  commandBarCollapsedHeight: 26,
  /** Bottom status bar. */
  statusBarHeight: 24,
  /** Timeline drawer, expanded default. */
  timelineHeight: 88,
  /** Timeline drawer, user-expanded. */
  timelineExpandedHeight: 200,
  /** Timeline drawer, collapsed to a step/progress rail. */
  timelineTrackHeight: 22,
  /** Collapsed side dock: a thin rail that keeps the expander reachable. */
  dockRailWidth: 28,
  /** Left dock (source list / design history). */
  leftDock: {
    defaultWidth: 280,
    minWidth: 220,
    maxWidth: 340,
    viewportRatio: 0.22,
  } satisfies DockSpec,
  /** Right dock (inspector; opaque per the two-layer model). */
  rightDock: {
    defaultWidth: 320,
    minWidth: 260,
    maxWidth: 380,
    viewportRatio: 0.24,
  } satisfies DockSpec,
  /** The viewport must never be squeezed below this (G-4). */
  viewportMinWidth: 480,
  viewportMinHeight: 320,
  /** Below this window width both docks auto-collapse so the viewport survives. */
  autoCollapseBelowWidth: 960,
  /** Both docks open below this width ⇒ command bar switches to icon-only. */
  commandIconOnlyBelowWidth: 1280,
} as const;

/** Density-driven shell row/button heights (token-linked). */
export interface DensityShellMetrics {
  /** Menu / status zone row height (docs table row scale). */
  readonly rowHeight: number;
  /** Command-bar icon button box. */
  readonly commandButton: number;
  /** Side-dock rail row. */
  readonly dockRail: number;
}

/**
 * Map a design-system `Density` onto shell heights.
 * compact → 22px rows (token `--row-compact`), regular → 24px (`--row-regular`).
 * Font sizes never change (D-050 / contracts.ts `Density` doc comment).
 */
export const DENSITY_SHELL_METRICS: Readonly<Record<Density, DensityShellMetrics>> = {
  compact: { rowHeight: control.rowCompact, commandButton: 28, dockRail: 24 },
  regular: { rowHeight: control.row, commandButton: 30, dockRail: 26 },
};

/** Density → shell metrics lookup with an exhaustive default. */
export function densityMetrics(density: Density): DensityShellMetrics {
  return DENSITY_SHELL_METRICS[density] ?? DENSITY_SHELL_METRICS.compact;
}

/**
 * Clamp a remembered dock width against both the absolute spec and the
 * responsive `clamp(min, ratio·vw, max)` rule from 03 §1.4.
 *
 * A missing/zero viewport width (jsdom, headless bootstrap) falls back to the
 * absolute spec bounds so persisted sizes are never corrupted by layout-less
 * environments.
 */
export function clampDockWidth(side: DockSide, requested: number, viewportWidth?: number): number {
  const spec = side === "left" ? SHELL_METRICS.leftDock : SHELL_METRICS.rightDock;
  const safeRequested = Number.isFinite(requested) ? requested : spec.defaultWidth;
  if (!viewportWidth || viewportWidth <= 0) {
    return Math.round(Math.min(spec.maxWidth, Math.max(spec.minWidth, safeRequested)));
  }
  const responsiveMax = Math.max(
    spec.minWidth,
    Math.min(spec.maxWidth, Math.round(spec.viewportRatio * viewportWidth))
  );
  return Math.round(Math.min(responsiveMax, Math.max(spec.minWidth, safeRequested)));
}

/** Below `autoCollapseBelowWidth` both docks collapse so the viewport survives. */
/** Below `autoCollapseBelowWidth` both docks collapse so the viewport survives. */
export function shouldAutoCollapseDocks(viewportWidth: number): boolean {
  // Inclusive: at exactly 960px both docks still squeezed the viewport below
  // its 480px minimum and the canvas was clipped (W9 / A3-O1).
  return viewportWidth > 0 && viewportWidth <= SHELL_METRICS.autoCollapseBelowWidth;
}

/**
 * 03 §1.4: when both side docks are open on a narrow window, the command bar
 * drops its text labels to keep the command row on one line.
 */
export function shouldUseIconOnlyCommands(
  viewportWidth: number,
  bothDocksOpen: boolean
): boolean {
  return bothDocksOpen && viewportWidth > 0 && viewportWidth < SHELL_METRICS.commandIconOnlyBelowWidth;
}

/** Window size used by the shell (guarded for jsdom / non-DOM environments). */
export interface ShellViewportSize {
  readonly width: number;
  readonly height: number;
}

/** Fallback window size when `window` is unavailable or reports 0. */
export const FALLBACK_VIEWPORT: ShellViewportSize = { width: 1440, height: 900 };

/** Read the live window size without touching layout (safe in jsdom). */
export function readViewportSize(): ShellViewportSize {
  if (typeof window === "undefined") return FALLBACK_VIEWPORT;
  return {
    width: window.innerWidth > 0 ? window.innerWidth : FALLBACK_VIEWPORT.width,
    height: window.innerHeight > 0 ? window.innerHeight : FALLBACK_VIEWPORT.height,
  };
}
