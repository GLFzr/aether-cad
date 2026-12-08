/**
 * AETHER-CAD · WP-G4 · Timeline command-host adapter
 * ============================================================================
 * G2's frozen `CommandHost.timeline` expects `{ toggleDrawer, setOpen? }`
 * (`commands/host.ts::TimelineCommandApi`). Which drawer owns that depends on
 * the integration wave:
 *
 *  - **G1 shell (default)**: the shell's `layout/TimelineDrawer` owns collapse
 *    through `useUiStore.bottomCollapsed`, so G1/Lead registers
 *      `timeline: { toggleDrawer: () => useUiStore.getState().toggleTimeline() }`.
 *  - **Stand-alone G4 drawer** (e.g. an isolated route/test harness): this
 *    adapter toggles the WP-G4 drawer state (`store/timelineStore.ts`).
 *
 * Both are honest because each toggles the drawer that is actually mounted.
 * Do not register this adapter in the G1 shell — it would toggle a state the
 * shell does not read.
 */
import { useTimelineStore } from "../../store/timelineStore";

/** `CommandHost.timeline` adapter for the stand-alone WP-G4 drawer. */
export const timelineCommandApi = {
  toggleDrawer: (): void => {
    useTimelineStore.getState().toggleCollapsed();
  },
  setOpen: (open: boolean): void => {
    useTimelineStore.getState().setCollapsed(!open);
  },
} as const;
