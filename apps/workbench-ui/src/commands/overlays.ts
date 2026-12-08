/**
 * AETHER-CAD · Command overlay state (WP-G2)
 * ============================================================================
 * The ⌘K palette, the shortcut help sheet and the About dialog are global
 * overlays with no natural React owner (the shell mounts `<CommandLayer/>`, the
 * menu bar and the line editor may also open them). A tiny observable store
 * keeps them in sync without adding a dependency:
 *
 *  - `useSyncExternalStore` for components,
 *  - plain functions for commands (`openPalette()` from `B`, `openHelp()` from
 *    `F1`, `openAbout()` from the menu bar),
 *  - `resetOverlays()` for tests.
 *
 * Only one overlay is open at a time: opening one closes the others. That keeps
 * the single `aria-modal` surface and the `modal` shortcut scope unambiguous.
 */
import { useSyncExternalStore } from "react";

/** The three global command overlays. */
export interface OverlayState {
  readonly paletteOpen: boolean;
  /** Pre-filled palette query (e.g. `B` → "bool"). */
  readonly paletteQuery: string;
  readonly helpOpen: boolean;
  readonly aboutOpen: boolean;
}

const INITIAL: OverlayState = {
  paletteOpen: false,
  paletteQuery: "",
  helpOpen: false,
  aboutOpen: false,
};

let state: OverlayState = INITIAL;
const listeners = new Set<() => void>();

function publish(patch: Partial<OverlayState>): void {
  state = { ...state, ...patch };
  for (const listener of listeners) listener();
}

/** Open the ⌘K palette, optionally pre-filtered (e.g. `B` → "bool"). */
export function openPalette(query = ""): void {
  publish({ paletteOpen: true, paletteQuery: query, helpOpen: false, aboutOpen: false });
}

/** Close the palette and forget the query. */
export function closePalette(): void {
  publish({ paletteOpen: false, paletteQuery: "" });
}

/** Toggle the palette (⌘K behaviour). */
export function togglePalette(): void {
  if (state.paletteOpen) closePalette();
  else openPalette();
}

/** Replace the palette query (used by completion/Tab). */
export function setPaletteQuery(query: string): void {
  publish({ paletteQuery: query });
}

/** Open the shortcut help sheet (F1 / `?` / menu). */
export function openHelp(): void {
  publish({ paletteOpen: false, paletteQuery: "", helpOpen: true, aboutOpen: false });
}

/** Close the shortcut help sheet. */
export function closeHelp(): void {
  publish({ helpOpen: false });
}

/** Open the About dialog. */
export function openAbout(): void {
  publish({ paletteOpen: false, paletteQuery: "", helpOpen: false, aboutOpen: true });
}

/** Close the About dialog. */
export function closeAbout(): void {
  publish({ aboutOpen: false });
}

/** True when any overlay owns the modal shortcut scope. */
export function isOverlayOpen(): boolean {
  return state.paletteOpen || state.helpOpen || state.aboutOpen;
}

/** Current snapshot (stable identity until the next change). */
export function getOverlayState(): OverlayState {
  return state;
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** React hook: subscribe to overlay state. */
export function useOverlayState(): OverlayState {
  return useSyncExternalStore(subscribe, getOverlayState, getOverlayState);
}

/** Reset to the closed state (tests / shell teardown). */
export function resetOverlays(): void {
  state = INITIAL;
  for (const listener of listeners) listener();
}
