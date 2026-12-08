/**
 * AETHER-CAD · Inspector sub-tab channel (W9 audit fix)
 * ============================================================================
 * The right dock has two panels (属性检查器 / 参数). The dock's *panel* tab is
 * owned by `uiStore.activePanelTab`; the inspector's own 「属性 / 参数」sub-tabs
 * were local component state, so the `检查 > 参数` command could only focus the
 * dock — it could not open the parameter page. A real click therefore did
 * nothing at all (W9 / A2-D2: enabled menu item with no result and no reason).
 *
 * This tiny store is the missing channel: the command layer requests a sub-tab,
 * `InspectorPanel` subscribes and applies it. It owns no model state (the
 * inspector remains the only writer of its own view).
 */
import { create } from "zustand";

/** Inspector sub-tab ids (mirrors `InspectorTab` in `InspectorPanel`). */
export type InspectorSubTab = "inspect" | "params";

/** External sub-tab request. */
export interface InspectorTabState {
  /** Last requested sub-tab. */
  readonly requested: InspectorSubTab;
  /** Monotonic request counter: a repeated request for the same tab re-applies. */
  readonly revision: number;
  /** Ask the inspector to show `tab`. */
  readonly requestTab: (tab: InspectorSubTab) => void;
}

/** Sub-tab request channel (see module header). */
export const useInspectorTabStore = create<InspectorTabState>((set) => ({
  requested: "inspect",
  revision: 0,
  requestTab: (tab) => set((state) => ({ requested: tab, revision: state.revision + 1 })),
}));

/** Reset the channel (tests / document close). */
export function resetInspectorTab(): void {
  useInspectorTabStore.setState({ requested: "inspect", revision: 0 });
}
