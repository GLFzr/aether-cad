/**
 * AETHER-CAD · WP-G4 · Feature-tree filter control bridge
 * ============================================================================
 * G1's left-dock title row already ships a disabled "过滤" button whose tooltip
 * says "过滤（G4 接入后启用）". WP-G4 owns the real filter, but `layout/**` is
 * outside this work package's write scope and the shell must not import feature
 * internals.
 *
 * This tiny module is the seam: the panel registers a controller while mounted
 * (exactly one - idempotent), and the shell can call `focusTreeFilter()` from its
 * title-row button without importing the panel. When no panel is mounted the
 * call is a no-op (`false`), so the shell can keep the button honestly disabled.
 *
 * FROZEN API (report §11):
 *   registerFeatureTreeFilterController(controller): () => void
 *   focusFeatureTreeFilter(): boolean
 *   getFeatureTreeFilterController(): FeatureTreeFilterController | null
 */
/** The operations the shell may invoke on the feature-tree filter. */
export interface FeatureTreeFilterController {
  /** Focus the filter input (reveals the filtering affordance). */
  readonly focus: () => void;
  /** True when the filter currently has text (for a title-row "clear" state). */
  readonly hasFilter?: () => boolean;
  readonly clear?: () => void;
}

let controller: FeatureTreeFilterController | null = null;

/**
 * Register the mounted panel's filter controller.
 * Returns an idempotent unsubscribe (a stale panel cannot unregister a newer one).
 */
export function registerFeatureTreeFilterController(
  next: FeatureTreeFilterController
): () => void {
  controller = next;
  let active = true;
  return () => {
    if (!active) return;
    active = false;
    if (controller === next) controller = null;
  };
}

/** Focus the feature-tree filter input. Returns `false` when no panel is mounted. */
export function focusFeatureTreeFilter(): boolean {
  if (!controller) return false;
  controller.focus();
  return true;
}

/** Current controller (tests / shell state queries). */
export function getFeatureTreeFilterController(): FeatureTreeFilterController | null {
  return controller;
}
