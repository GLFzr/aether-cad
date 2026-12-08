/**
 * AETHER-CAD · WP-G4 · Timeline drawer UI store
 * ============================================================================
 * The playback *state* stays in `cadStore` (`isPlaying` / `playbackSpeed` /
 * `growthProgress` / `activeStepIndex`) — those fields are part of the frozen
 * contract and are what the viewport growth animation consumes.
 *
 * Only presentation state lives here:
 *  - whether the bottom drawer is collapsed to its 22px track,
 *  - persisted so the shell (G1) and the `⌘J` command can share it.
 *
 * The drawer heights are exported constants because G1's layout/grid needs the
 * same numbers (88 expanded / 22 collapsed, plan §4).
 */
import { create } from "zustand";

/** localStorage key for the collapsed flag (shell-owned persistence convention). */
export const TIMELINE_COLLAPSED_STORAGE_KEY = "aether.timeline.collapsed";

/** Expanded drawer height (px) — plan §4 / 03 §1.4. */
export const TIMELINE_HEIGHT_EXPANDED = 88;

/** Collapsed track-strip height (px) — keeps step + progress visible. */
export const TIMELINE_HEIGHT_COLLAPSED = 22;

function readCollapsed(): boolean {
  try {
    if (typeof window === "undefined") return false;
    return window.localStorage.getItem(TIMELINE_COLLAPSED_STORAGE_KEY) === "1";
  } catch {
    // Private mode / disabled storage: session-local default.
    return false;
  }
}

function persistCollapsed(collapsed: boolean): void {
  try {
    window.localStorage.setItem(TIMELINE_COLLAPSED_STORAGE_KEY, collapsed ? "1" : "0");
  } catch {
    // Persistence is best-effort; the drawer still collapses for this session.
  }
}

/** Timeline presentation state. */
export interface TimelineUiState {
  readonly collapsed: boolean;
  readonly setCollapsed: (collapsed: boolean) => void;
  readonly toggleCollapsed: () => void;
}

/** Zustand store for the bottom drawer's collapsed state. */
export const useTimelineStore = create<TimelineUiState>((set, get) => ({
  collapsed: readCollapsed(),
  setCollapsed: (collapsed) => {
    const next = Boolean(collapsed);
    if (next === get().collapsed) return;
    persistCollapsed(next);
    set({ collapsed: next });
  },
  toggleCollapsed: () => get().setCollapsed(!get().collapsed),
}));

/** Reset collapsed state (test helper; also usable by a future "reset layout"). */
export function resetTimelineUi(): void {
  try {
    window.localStorage.removeItem(TIMELINE_COLLAPSED_STORAGE_KEY);
  } catch {
    // ignore
  }
  useTimelineStore.setState({ collapsed: false });
}
