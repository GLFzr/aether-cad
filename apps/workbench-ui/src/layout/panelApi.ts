/**
 * AETHER-CAD · Panel registration API (WP-G1, FROZEN for G4/G5/G6)
 * ============================================================================
 * Later feature waves inject their dock panels into the shell instead of the
 * shell importing feature code. The frozen contract is `PanelSlot` from
 * `design/contracts.ts`; this module is the runtime registry plus the small
 * convenience input that feature code actually writes:
 *
 *   const unregister = registerPanel("left", {
 *     id: "tree.feature",
 *     titleKey: "inspect.tree",
 *     icon: "ListTree",
 *     order: 10,
 *     component: FeatureTreePanel,
 *   });
 *
 *   // on unmount / hot reload:
 *   unregister();
 *
 * Guarantees (see REPORT §4):
 *  - `getPanels(slot)` returns a **stable frozen array** (safe for
 *    `useSyncExternalStore`; identity only changes when the slot changes),
 *  - panels are ordered by `order` ascending, then `id` for determinism,
 *  - one panel per slot renders bare (the dock owns the single title row,
 *    03 §1.5); two or more panels render as G0 `Tabs`,
 *  - register/unregister is idempotent for stale unsubscribe callbacks,
 *  - no React import at module scope beyond hooks (`ComponentType` is type-only),
 *  - `resetPanelRegistry()` exists for tests only.
 *
 * The shape registered here is `RegisteredPanel`: `PanelSlot` minus the
 * required `titleKey` (the shell accepts a plain translated `title` too) plus
 * the injected `render()` used by `PanelSlotHost`.
 * ============================================================================
 */
import { createElement, useSyncExternalStore } from "react";
import type { ComponentType, ReactNode } from "react";
import type { PanelSlot, PanelSlotId } from "../design/contracts";
import { PANEL_SLOT_IDS } from "../design/contracts";

/**
 * Input accepted by {@link registerPanel}.
 *
 * `title` may be either an already-translated string or, when `titleKey` is
 * supplied, the translated fallback. Prefer `titleKey` so a language switch
 * re-renders the tab label.
 */
export interface PanelRegistration {
  /** Stable registry key (never derive from the title). */
  readonly id: string;
  /** Display title (or fallback when `titleKey` is absent). */
  readonly title: string;
  /** Frozen i18n key; preferred over `title`. */
  readonly titleKey?: string;
  /** lucide name resolved by `iconRegistry.ts`. */
  readonly icon?: string;
  /** The feature component rendered inside the dock body. */
  readonly component: ComponentType;
  /** Ascending order inside the slot (default 0). */
  readonly order?: number;
  /* Optional chrome overrides from the frozen PanelSlot contract. */
  readonly defaultSizePx?: number;
  readonly minSizePx?: number;
  readonly maxSizePx?: number;
  readonly collapsible?: boolean;
  readonly defaultCollapsed?: boolean;
  readonly persistKey?: string;
}

/**
 * Registered descriptor handed back to the shell. Extends the frozen
 * `PanelSlot` (titleKey relaxed: the registration may use a plain title) and
 * carries the injected `render()`.
 */
export interface RegisteredPanel extends Omit<PanelSlot, "titleKey"> {
  /** Frozen i18n key when the feature supplied one. */
  readonly titleKey?: string;
  /** Display title (fallback for `titleKey`-less registrations). */
  readonly title: string;
  /** Render the feature panel body. */
  readonly render: () => ReactNode;
}

interface SlotState {
  /** Ordered panels for the slot. */
  readonly panels: RegisteredPanel[];
  /** Cached frozen snapshot consumed by `useSyncExternalStore`. */
  snapshot: readonly RegisteredPanel[];
  /** Registration token per panel id (guards stale unsubscribes). */
  readonly owners: Map<string, object>;
}

const EMPTY_SNAPSHOT: readonly RegisteredPanel[] = Object.freeze([]);

const SLOTS: Record<PanelSlotId, SlotState> = {
  left: { panels: [], snapshot: EMPTY_SNAPSHOT, owners: new Map() },
  right: { panels: [], snapshot: EMPTY_SNAPSHOT, owners: new Map() },
  bottom: { panels: [], snapshot: EMPTY_SNAPSHOT, owners: new Map() },
};

const listeners = new Set<() => void>();

function comparePanels(a: RegisteredPanel, b: RegisteredPanel): number {
  if (a.order !== b.order) return a.order - b.order;
  return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
}

function refreshSnapshot(slot: PanelSlotId): void {
  const state = SLOTS[slot];
  state.panels.sort(comparePanels);
  state.snapshot = Object.freeze(state.panels.map((panel) => panel));
}

function emit(): void {
  for (const listener of listeners) listener();
}

function assertSlot(slot: PanelSlotId): void {
  if (!(PANEL_SLOT_IDS as readonly string[]).includes(slot)) {
    throw new Error(`[panelApi] unknown panel slot "${String(slot)}"`);
  }
}

/** Build the frozen `PanelSlot`-compatible descriptor from a registration. */
function normalize(slot: PanelSlotId, input: PanelRegistration): RegisteredPanel {
  const order = Number.isFinite(input.order) ? Number(input.order) : 0;
  const render = (): ReactNode => createElement(input.component);
  return {
    id: input.id,
    slot,
    title: input.title,
    ...(input.titleKey ? { titleKey: input.titleKey } : {}),
    ...(input.icon ? { icon: input.icon } : {}),
    order,
    render,
    defaultSizePx: input.defaultSizePx ?? 0,
    minSizePx: input.minSizePx ?? 0,
    maxSizePx: input.maxSizePx ?? 0,
    collapsible: input.collapsible ?? false,
    defaultCollapsed: input.defaultCollapsed ?? false,
    persistKey: input.persistKey ?? `panel.${input.id}`,
  };
}

/**
 * Register (or replace) one panel inside a dock slot.
 *
 * @returns an idempotent unregister callback (safe to call twice, safe after a
 *          newer registration replaced the same id).
 */
export function registerPanel(slot: PanelSlotId, input: PanelRegistration): () => void {
  assertSlot(slot);
  if (!input || typeof input.id !== "string" || input.id.trim().length === 0) {
    throw new Error("[panelApi] registerPanel requires a non-empty id");
  }
  if (typeof input.component !== "function") {
    throw new Error(`[panelApi] panel "${input.id}" requires a component`);
  }

  const state = SLOTS[slot];
  const token = {};
  const panel = normalize(slot, input);

  // Replace an existing registration with the same id (hot reload / duplicate
  // import); the old unsubscribe callback then becomes a no-op.
  const existingIndex = state.panels.findIndex((candidate) => candidate.id === panel.id);
  if (existingIndex >= 0) state.panels.splice(existingIndex, 1);
  state.panels.push(panel);
  state.owners.set(panel.id, token);
  refreshSnapshot(slot);
  emit();

  let active = true;
  return () => {
    if (!active) return;
    active = false;
    if (state.owners.get(panel.id) !== token) return; // superseded registration
    const index = state.panels.findIndex((candidate) => candidate.id === panel.id);
    if (index >= 0) state.panels.splice(index, 1);
    state.owners.delete(panel.id);
    refreshSnapshot(slot);
    emit();
  };
}

/** Stable ordered panels for a slot (identity changes only on mutation). */
export function getPanels(slot: PanelSlotId): readonly RegisteredPanel[] {
  assertSlot(slot);
  return SLOTS[slot].snapshot;
}

/** Look up one panel by id inside its slot (unknown id → undefined). */
export function getPanel(slot: PanelSlotId, id: string): RegisteredPanel | undefined {
  return getPanels(slot).find((panel) => panel.id === id);
}

/** Subscribe to any slot mutation (used by `useRegisteredPanels`). */
export function subscribePanels(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** React hook: live list of panels registered in one slot. */
export function useRegisteredPanels(slot: PanelSlotId): readonly RegisteredPanel[] {
  return useSyncExternalStore(
    subscribePanels,
    () => getPanels(slot),
    () => getPanels(slot)
  );
}

/**
 * TEST-ONLY: clear every slot. Production boots with an empty registry anyway
 * (feature WPs register on mount and unregister on unmount), so this exists so
 * one unit test cannot leak panels into the next.
 */
export function resetPanelRegistry(): void {
  for (const slot of PANEL_SLOT_IDS) {
    const state = SLOTS[slot];
    state.panels.length = 0;
    state.owners.clear();
    state.snapshot = EMPTY_SNAPSHOT;
  }
  emit();
}
