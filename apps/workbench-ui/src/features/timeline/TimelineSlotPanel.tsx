/**
 * AETHER-CAD · WP-G4 · TimelineSlotPanel
 * ============================================================================
 * Slot-ready wrapper for the frozen G1 panel registry. G1's
 * `layout/TimelineDrawer` already owns the bottom drawer (88px default /
 * expandable / 22px rail / collapse via `useUiStore.bottomCollapsed`) and
 * renders its `PanelSlotHost slot="bottom"` body bare; this wrapper mounts the
 * WP-G4 transport as that body (`embedded`), so no nested drawer chrome and no
 * duplicate collapse control appear.
 *
 * ```ts
 * useEffect(() => registerPanel("bottom", {
 *   id: "timeline.playback",
 *   titleKey: "panel.timelineTitle",
 *   icon: "AlignJustify",
 *   component: TimelineSlotPanel,
 *   order: 10,
 * }), []);
 * ```
 */
import { TimelineDrawer } from "./TimelineDrawer";

/** Bottom dock-slot body: step chips + transport + counter + pending export. */
export function TimelineSlotPanel() {
  return <TimelineDrawer embedded />;
}
