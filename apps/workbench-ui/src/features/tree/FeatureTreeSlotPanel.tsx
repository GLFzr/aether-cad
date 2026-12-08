/**
 * AETHER-CAD · WP-G4 · FeatureTreeSlotPanel
 * ============================================================================
 * Slot-ready wrapper for the frozen G1 panel registry
 * (`layout/panelApi.ts::registerPanel`).
 *
 * G1 owns the dock chrome and renders exactly ONE title row per dock (03 §1.5);
 * a panel registered through `registerPanel` is rendered **bare** inside the
 * dock body. This wrapper therefore mounts {@link FeatureTreePanel} with
 * `chrome={false}` — same content, no second title row.
 *
 * Registration (Lead integration wave):
 *
 * ```ts
 * useEffect(() => registerPanel("left", {
 *   id: "tree.feature",
 *   titleKey: "inspect.tree",
 *   icon: "History",
 *   component: FeatureTreeSlotPanel,
 *   order: 10,
 * }), []);
 * ```
 */
import { FeatureTreePanel } from "./FeatureTreePanel";

/** Bare-body feature tree for the G1 left dock. */
export function FeatureTreeSlotPanel() {
  return <FeatureTreePanel chrome={false} />;
}
