/**
 * AETHER-CAD · WP-G4 · Timeline barrel
 * ============================================================================
 * Stand-alone drawer + G1 slot-ready body + rAF playback hook + presentation
 * store. Kept in one barrel so the Lead registers one component and, if needed,
 * wires `⌘J` to `useTimelineStore.toggleCollapsed` for the stand-alone variant
 * (the integrated shell uses G1's `useUiStore.bottomCollapsed`).
 */
export { TimelineDrawer } from "./TimelineDrawer";
export type { TimelineDrawerProps } from "./TimelineDrawer";
export { TimelineSlotPanel } from "./TimelineSlotPanel";
export { TimelineTrack } from "./TimelineTrack";
export type { TimelineTrackProps } from "./TimelineTrack";
export { PlaybackControls } from "./PlaybackControls";
export type { PlaybackControlsProps } from "./PlaybackControls";
export {
  PLAYBACK_MAX_FRAME_MS,
  PLAYBACK_SPEEDS,
  PLAYBACK_STEP_MS,
  advancePlayback,
  usePlaybackLoop,
} from "./usePlaybackLoop";
export type { PlaybackAdvance } from "./usePlaybackLoop";
export {
  TIMELINE_COLLAPSED_STORAGE_KEY,
  TIMELINE_HEIGHT_COLLAPSED,
  TIMELINE_HEIGHT_EXPANDED,
  resetTimelineUi,
  useTimelineStore,
} from "../../store/timelineStore";
export type { TimelineUiState } from "../../store/timelineStore";
export { timelineCommandApi } from "./commandHost";
export { TIMELINE_COPY } from "./labels";
