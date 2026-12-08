/**
 * AETHER-CAD · UI state store (WP-G1)
 * ============================================================================
 * The shell's own state, deliberately separate from `cadStore` (D-049: the
 * data layer contract is untouched):
 *
 *   - work phase (`stage`: 建模 | 装配 | 检查 | 交付),
 *   - density (compact | regular),
 *   - dock widths / timeline height,
 *   - collapsed flags (left dock, right dock, timeline drawer, command bar),
 *   - active tab per dock slot (for multi-panel slots),
 *   - command palette open flag (G2 consumes it).
 *
 * Persistence: the shell writes the *layout subset* to `aether.ui.layout`
 * (`panelMemory.ts`). Theme mode stays in G0's ThemeProvider (`aether.theme`)
 * — this store does not duplicate it.
 * ============================================================================
 */
import { create } from "zustand";
import type { Density, PanelSlotId } from "../design/contracts";
import type { LayoutMemorySource, WorkbenchStage } from "../layout/panelMemory";
import { DEFAULT_LAYOUT_MEMORY, toLayoutMemory } from "../layout/panelMemory";

/** Which docks the shell can toggle. */
export type DockId = "left" | "right";

/** Actions + state of the workbench chrome. */
export interface UiState extends LayoutMemorySource {
  /** Active tab id per slot (null = first registered panel). */
  readonly activePanelTab: Readonly<Record<PanelSlotId, string | null>>;
  /** Command palette visibility (G2's ⌘K surface consumes this flag). */
  readonly commandPaletteOpen: boolean;

  readonly setStage: (stage: WorkbenchStage) => void;
  readonly setDensity: (density: Density) => void;
  readonly setDockWidth: (dock: DockId, width: number) => void;
  readonly setBottomHeight: (height: number) => void;
  readonly setDockCollapsed: (dock: DockId, collapsed: boolean) => void;
  readonly setBottomCollapsed: (collapsed: boolean) => void;
  readonly setCommandBarCollapsed: (collapsed: boolean) => void;
  readonly toggleDock: (dock: DockId) => void;
  readonly toggleTimeline: () => void;
  readonly toggleCommandBar: () => void;
  readonly setActivePanelTab: (slot: PanelSlotId, tabId: string | null) => void;
  readonly setCommandPaletteOpen: (open: boolean) => void;

  /** Apply a persisted layout snapshot (idempotent; used on boot). */
  readonly hydrateLayout: (memory: LayoutMemorySource) => void;
  /** Project the persisted subset of this state. */
  readonly toLayoutMemory: () => ReturnType<typeof toLayoutMemory>;
}

const INITIAL_LAYOUT = DEFAULT_LAYOUT_MEMORY;

/** Fresh state for tests and for a first launch (no storage entry). */
export function createInitialUiState(
  memory: LayoutMemorySource = INITIAL_LAYOUT
): UiState {
  return {
    stage: memory.stage,
    density: memory.density,
    leftWidth: memory.leftWidth,
    rightWidth: memory.rightWidth,
    bottomHeight: memory.bottomHeight,
    leftCollapsed: memory.leftCollapsed,
    rightCollapsed: memory.rightCollapsed,
    bottomCollapsed: memory.bottomCollapsed,
    commandBarCollapsed: memory.commandBarCollapsed,
    activePanelTab: { left: null, right: null, bottom: null },
    commandPaletteOpen: false,

    setStage: (stage) =>
      useUiStore.setState((state) =>
        state.stage === stage ? state : { stage }
      ),
    setDensity: (density) =>
      useUiStore.setState((state) =>
        state.density === density ? state : { density }
      ),
    setDockWidth: (dock, width) =>
      useUiStore.setState(
        dock === "left" ? { leftWidth: Math.round(width) } : { rightWidth: Math.round(width) }
      ),
    setBottomHeight: (height) =>
      useUiStore.setState({ bottomHeight: Math.round(height) }),
    setDockCollapsed: (dock, collapsed) =>
      useUiStore.setState(
        dock === "left" ? { leftCollapsed: collapsed } : { rightCollapsed: collapsed }
      ),
    setBottomCollapsed: (collapsed) => useUiStore.setState({ bottomCollapsed: collapsed }),
    setCommandBarCollapsed: (collapsed) =>
      useUiStore.setState({ commandBarCollapsed: collapsed }),
    toggleDock: (dock) =>
      useUiStore.setState((state) =>
        dock === "left"
          ? { leftCollapsed: !state.leftCollapsed }
          : { rightCollapsed: !state.rightCollapsed }
      ),
    toggleTimeline: () =>
      useUiStore.setState((state) => ({ bottomCollapsed: !state.bottomCollapsed })),
    toggleCommandBar: () =>
      useUiStore.setState((state) => ({ commandBarCollapsed: !state.commandBarCollapsed })),
    setActivePanelTab: (slot, tabId) =>
      useUiStore.setState((state) => ({
        activePanelTab: { ...state.activePanelTab, [slot]: tabId },
      })),
    setCommandPaletteOpen: (open) => useUiStore.setState({ commandPaletteOpen: open }),
    hydrateLayout: (memory) =>
      useUiStore.setState({
        stage: memory.stage,
        density: memory.density,
        leftWidth: memory.leftWidth,
        rightWidth: memory.rightWidth,
        bottomHeight: memory.bottomHeight,
        leftCollapsed: memory.leftCollapsed,
        rightCollapsed: memory.rightCollapsed,
        bottomCollapsed: memory.bottomCollapsed,
        commandBarCollapsed: memory.commandBarCollapsed,
      }),
    toLayoutMemory: () => {
      const state = useUiStore.getState();
      return toLayoutMemory({
        stage: state.stage,
        density: state.density,
        leftWidth: state.leftWidth,
        rightWidth: state.rightWidth,
        bottomHeight: state.bottomHeight,
        leftCollapsed: state.leftCollapsed,
        rightCollapsed: state.rightCollapsed,
        bottomCollapsed: state.bottomCollapsed,
        commandBarCollapsed: state.commandBarCollapsed,
      });
    },
  };
}

/**
 * The singleton UI store. Boots from defaults; `AppShell` hydrates the
 * persisted snapshot on its first render (see `useLayoutMemorySync`).
 */
export const useUiStore = create<UiState>(() => createInitialUiState());

/**
 * TEST-ONLY: reset every field (including non-persisted ones) to defaults.
 * Unit tests share the module singleton, so they call this in `beforeEach`.
 */
export function resetUiStoreForTests(
  memory: LayoutMemorySource = DEFAULT_LAYOUT_MEMORY
): void {
  useUiStore.setState(createInitialUiState(memory));
}

/** Convenience selectors (stable identities keep components from over-rendering). */
export const selectStage = (state: UiState): WorkbenchStage => state.stage;
export const selectDensity = (state: UiState): Density => state.density;
