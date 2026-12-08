/**
 * AETHER-CAD · Overlay layer — body-level host for floating surfaces
 * ============================================================================
 * WHY THIS EXISTS (W9 interaction audit, field defect)
 * ---------------------------------------------------------------------------
 * `Popover` / `Menu` / `Select` used to render their panel as an `absolute`
 * child of a small `relative inline-flex` wrapper. `z-popover` (40) only
 * applies *inside* the nearest stacking context, so a panel opened from a
 * chrome bar was trapped inside that bar's context (`z-chrome`, 10) and painted
 * **underneath every later sibling stacking context** — the command bar, the
 * left/right docks (`data-testid="left-dock"` etc., also `z-chrome`).
 *
 * Measured before the fix (1440x900, Chromium; `elementFromPoint` at the panel
 * centre):
 *   - menu bar → 文件 menu  (2,47,176,124)  → hit `div[data-testid=empty-state]`
 *                                             inside `right-dock` (z 10)
 *   - app bar  → 更多 menu (1260,27,176,288) → hit `div[data-testid=empty-state]`
 *   - app bar  → info popover (1142,27,268,108) → hit a div inside `commandbar`
 *   - menu bar → 文件 menu over `commandbar`  → hit a div inside `commandbar`
 * In other words the surface was open in the DOM but *invisible and unclickable*
 * for a real user: exactly the reported "top-bar buttons are blocked".
 *
 * THE RULE
 * ---------------------------------------------------------------------------
 * Floating, interactive surfaces always render through {@link OverlayPortal}
 * (a single `#aether-overlay-root` at `<body>` level, above every page stacking
 * context, below modal dialogs at `z-modal` 50) and are positioned with
 * `position: fixed` from the trigger's *live* client rect, re-measured on
 * scroll/resize so an anchored panel follows its trigger.
 *
 * The layer itself is `pointer-events: none` so the empty area never blocks the
 * page; each panel opts back in with `pointer-events: auto`.
 * ============================================================================
 */
import {
  useCallback,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";

/** Id of the single overlay host appended to `<body>`. */
export const OVERLAY_ROOT_ID = "aether-overlay-root";

/**
 * Return the overlay host, creating it on first use.
 * The same element is reused by every floating surface so DOM order stays
 * deterministic (panels open later are simply later children).
 */
export function overlayRoot(): HTMLElement {
  const existing = document.getElementById(OVERLAY_ROOT_ID);
  if (existing) return existing;
  const root = document.createElement("div");
  root.id = OVERLAY_ROOT_ID;
  root.dataset.overlayRoot = "true";
  root.style.position = "fixed";
  root.style.inset = "0";
  // Above the app's own stacking contexts (chrome bars / docks are 10), below
  // modal dialogs (50) — a floating menu must never cover a modal scrim.
  root.style.zIndex = "var(--z-popover)";
  // The empty layer must not intercept input; panels re-enable events.
  root.style.pointerEvents = "none";
  document.body.appendChild(root);
  return root;
}

/** Render `children` into the shared overlay host. */
export function OverlayPortal({ children }: { readonly children: ReactNode }) {
  return createPortal(children, overlayRoot());
}

/** Placement of an anchored panel relative to its trigger. */
export type PanelPlacement = "bottom-start" | "bottom-end" | "top-start" | "top-end";

/** Options for {@link useAnchoredPanel}. */
export interface AnchoredPanelOptions {
  /** Whether the panel is currently mounted. */
  readonly open: boolean;
  /** Trigger element the panel is anchored to. */
  readonly triggerRef: RefObject<HTMLElement | null>;
  /** Panel element (used for collision detection / width matching). */
  readonly panelRef: RefObject<HTMLElement | null>;
  /** Preferred side + alignment (default `bottom-start`). */
  readonly placement?: PanelPlacement;
  /** Gap between trigger and panel in px (default 4 = macOS menu offset). */
  readonly gap?: number;
  /** Minimum distance from the viewport edges in px (default 8). */
  readonly margin?: number;
  /** Stretch the panel to the trigger width (Select semantics). */
  readonly matchTriggerWidth?: boolean;
  /** Centre the panel horizontally on the trigger (Tooltip semantics). */
  readonly alignCenter?: boolean;
  /** Preferred maximum panel height in px (clamped to the viewport). */
  readonly maxPanelHeight?: number;
}

/** Fixed-position style for a panel, tracking the trigger. */
export type AnchoredPanelStyle = CSSProperties;

/**
 * Pre-measurement style. Deliberately NOT `visibility: hidden`: a hidden element
 * cannot receive focus, and the owning primitive focuses its panel in a passive
 * effect that can run on this very first frame — that made Esc/arrow keys dead
 * in the opened menu (field regression, W9 A1 P2-1). `opacity: 0` keeps the
 * one-frame pre-position invisible while the panel stays focusable.
 */
const HIDDEN_STYLE: AnchoredPanelStyle = {
  position: "fixed",
  top: 0,
  left: 0,
  opacity: 0,
  pointerEvents: "none",
};

/**
 * Compute the `position: fixed` style for a floating panel anchored to a
 * trigger. Re-measures with `useLayoutEffect` (before paint, so there is no
 * visible jump), then keeps the panel glued to the trigger while the document
 * or any scroll container moves it, and when the panel resizes.
 */
export function useAnchoredPanel({
  open,
  triggerRef,
  panelRef,
  placement = "bottom-start",
  gap = 4,
  margin = 8,
  matchTriggerWidth = false,
  alignCenter = false,
  maxPanelHeight,
}: AnchoredPanelOptions): AnchoredPanelStyle {
  const [style, setStyle] = useState<AnchoredPanelStyle>(HIDDEN_STYLE);
  const frameRef = useRef<number | null>(null);

  const update = useCallback(() => {
    const trigger = triggerRef.current;
    if (!trigger) return;
    const panel = panelRef.current;
    const rect = trigger.getBoundingClientRect();
    const panelWidth = panel ? panel.offsetWidth : 0;
    const panelHeight = panel ? panel.offsetHeight : 0;
    const viewportWidth = document.documentElement.clientWidth || window.innerWidth;
    const viewportHeight = document.documentElement.clientHeight || window.innerHeight;

    let left: number;
    if (alignCenter) {
      left = rect.left + rect.width / 2 - panelWidth / 2;
    } else if (matchTriggerWidth) {
      left = rect.left;
    } else if (placement.endsWith("end")) {
      left = rect.right - panelWidth;
    } else {
      left = rect.left;
    }
    const maxLeft = Math.max(margin, viewportWidth - margin - panelWidth);
    left = Math.min(Math.max(margin, left), maxLeft);

    const below = rect.bottom + gap;
    const above = rect.top - gap - panelHeight;
    let top: number;
    if (placement.startsWith("top")) {
      top = above >= margin ? above : below;
    } else if (below + panelHeight <= viewportHeight - margin) {
      top = below;
    } else if (above >= margin) {
      top = above;
    } else {
      top = Math.max(margin, viewportHeight - margin - panelHeight);
    }

    setStyle({
      position: "fixed",
      left: Math.round(left),
      top: Math.round(top),
      ...(matchTriggerWidth ? { width: Math.round(rect.width) } : null),
      maxHeight: Math.min(
        maxPanelHeight ?? Number.POSITIVE_INFINITY,
        Math.max(120, viewportHeight - margin * 2)
      ),
      overflowY: "auto",
      pointerEvents: "auto",
      opacity: 1,
      zIndex: "var(--z-popover)",
    });
  }, [
    alignCenter,
    gap,
    margin,
    matchTriggerWidth,
    maxPanelHeight,
    panelRef,
    placement,
    triggerRef,
  ]);

  useLayoutEffect(() => {
    if (!open) {
      setStyle(HIDDEN_STYLE);
      return;
    }
    update();
    // Second pass: fonts / async content can change the panel size after the
    // first layout; one animation frame later the size is final in practice.
    frameRef.current = requestAnimationFrame(update);

    const schedule = () => {
      if (frameRef.current !== null) cancelAnimationFrame(frameRef.current);
      frameRef.current = requestAnimationFrame(update);
    };
    window.addEventListener("scroll", schedule, true);
    window.addEventListener("resize", schedule);
    const observer =
      typeof ResizeObserver !== "undefined" && panelRef.current
        ? new ResizeObserver(schedule)
        : null;
    if (observer && panelRef.current) observer.observe(panelRef.current);
    return () => {
      if (frameRef.current !== null) cancelAnimationFrame(frameRef.current);
      window.removeEventListener("scroll", schedule, true);
      window.removeEventListener("resize", schedule);
      observer?.disconnect();
    };
  }, [open, panelRef, update]);

  return style;
}
