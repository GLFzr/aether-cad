/**
 * AETHER-CAD · Command host (WP-G2 integration seam)
 * ============================================================================
 * The command layer must never import the shell, the viewport engine, the
 * inspector or the delivery panel (they are other work packages and may not
 * even exist yet). Instead each owner registers a *capability object* here once
 * its UI is mounted:
 *
 *   setCommandHost({
 *     viewport: { fit, setStandardView, setDisplayStyle, ... },
 *     panels:   { toggle },
 *     history:  { undo, redo },
 *   });
 *
 * Commands declare `requires: [{ wp: "G3", capability: "viewport.fit",
 * isAvailable: () => Boolean(getCommandHost().viewport?.fit) }]`. Until the
 * host registers that function the command resolves to `pending` and dispatch
 * only explains the missing wiring — it never pretends to run.
 *
 * Registration is a merge at the top level (per capability object) and is
 * observable, so open palettes/help sheets re-render when a host appears.
 */
import type { PanelSlotId } from "../design/contracts";

/**
 * Standard camera views (03 §2.3: 1..7).
 * Vocabulary matches WP-G3's `lib/viewportMath.StandardView` (`iso`, not
 * `isometric`) so `createViewportHostApi()` is structurally assignable without
 * a remap — see `features/viewport/hostAdapter.ts`.
 */
export type StandardView =
  | "front"
  | "back"
  | "top"
  | "bottom"
  | "left"
  | "right"
  | "iso";

/** The four display styles required by the plan (03 §2.3 `W`). */
export type DisplayStyle = "shaded" | "edges" | "wire" | "transparent";

/** What the G3 viewport exposes to the command layer. */
export interface ViewportCommandApi {
  fit(): void;
  resetView(): void;
  setStandardView(view: StandardView): void;
  setDisplayStyle(style: DisplayStyle): void;
  /** Explicit on/off (line editor `section on|off`); omit when only a toggle exists. */
  setSection?(enabled: boolean): void;
  toggleSection(): void;
  flipSection(): void;
  setViewCubeVisible(visible: boolean): void;
  /** Start the measure tool (G3 picking + annotation). */
  startMeasure?(): void;
  /** Camera zoom helpers (`view.zoomIn` / `view.zoomOut`). */
  zoomIn?(): void;
  zoomOut?(): void;
  /** Optional current state, used for honest toggle labels/tests. */
  getState?(): {
    readonly displayStyle: DisplayStyle;
    readonly sectionEnabled: boolean;
    readonly viewCubeVisible: boolean;
  };
}

/** What the G1 shell exposes for docked panels. */
export interface PanelCommandApi {
  toggle(slot: PanelSlotId): void;
  isVisible?(slot: PanelSlotId): boolean;
}

/** What the G4/G1 timeline drawer exposes. */
export interface TimelineCommandApi {
  toggleDrawer(): void;
  setOpen?(open: boolean): void;
}

/** What the G1 command bar exposes. */
export interface CommandBarApi {
  toggle(): void;
}

/** What the G4 history layer exposes (text-transaction undo/redo). */
export interface HistoryCommandApi {
  undo(): void;
  redo(): void;
  canUndo?(): boolean;
  canRedo?(): boolean;
}

/** What the G4 feature tree exposes. */
export interface SelectionCommandApi {
  deleteSelectedFeature(): void;
  rollbackToSelectedStep(): void;
  canDelete?(): boolean;
  canRollback?(): boolean;
}

/** What the G5 inspector exposes. */
export interface InspectorCommandApi {
  focusFace?(faceId: number): void;
  /** Focus one inspector section (material / tolerance are G5 content). */
  focusSection?(section: "material" | "tolerance"): void;
  openParameterPanel(): void;
}

/** What the G6 delivery surface exposes. */
export interface DeliveryCommandApi {
  openExportPanel(): void;
  openDrawing(): void;
  openImportWizard(): void;
}

/** What the G6 diagnostics surface exposes. */
export interface DiagnosticsCommandApi {
  open(): void;
  openCapabilities(): void;
}

/** What the G1 settings surface exposes. */
export interface SettingsCommandApi {
  openPreferences(): void;
}

/** Display units owned by the G1 uiStore / G5 parameter display. */
export interface UnitsCommandApi {
  setDisplayUnit(unit: "mm" | "in"): void;
  getDisplayUnit?(): "mm" | "in";
}

/** Picking filter owned by the G3 Picker. */
export interface FilterCommandApi {
  setPickingFilter(filter: "face" | "edge"): void;
  getPickingFilter?(): "face" | "edge";
}

/** Feature tree focus/rollback owned by G4. */
export interface TreeCommandApi {
  focus(): void;
  rollbackToSelectedStep?(): void;
}

/**
 * MCP gateway (G6 `/api/mcp`, 29 tools). `isReady()` reports whether the client
 * is wired at all; the optional run methods are the real bridges a command
 * needs before it may claim to work.
 */
export interface McpCommandApi {
  isReady(): boolean;
  runDfm?(): void | Promise<void>;
  runDesignTable?(): void | Promise<void>;
}

/**
 * The registrable host. Every field is optional: a partially wired workbench
 * simply leaves the matching commands pending.
 */
export interface CommandHost {
  readonly viewport?: Partial<ViewportCommandApi>;
  readonly panels?: Partial<PanelCommandApi>;
  readonly timeline?: Partial<TimelineCommandApi>;
  readonly commandBar?: Partial<CommandBarApi>;
  readonly history?: Partial<HistoryCommandApi>;
  readonly selection?: Partial<SelectionCommandApi>;
  readonly tree?: Partial<TreeCommandApi>;
  readonly inspector?: Partial<InspectorCommandApi>;
  readonly delivery?: Partial<DeliveryCommandApi>;
  readonly diagnostics?: Partial<DiagnosticsCommandApi>;
  readonly settings?: Partial<SettingsCommandApi>;
  readonly units?: Partial<UnitsCommandApi>;
  readonly filter?: Partial<FilterCommandApi>;
  readonly mcp?: Partial<McpCommandApi>;
}

let host: CommandHost = {};
const listeners = new Set<() => void>();

function mergeHost(current: CommandHost, patch: CommandHost | null): CommandHost {
  if (patch === null) return {};
  const next: Record<string, unknown> = { ...current };
  for (const key of Object.keys(patch) as (keyof CommandHost)[]) {
    const value = patch[key];
    if (value === undefined) continue;
    const currentValue = current[key] as Record<string, unknown> | undefined;
    // Merge one level deep so a second WP can add capabilities without wiping
    // the object the first WP registered.
    next[key] = {
      ...(currentValue && typeof currentValue === "object" ? currentValue : {}),
      ...(value as Record<string, unknown>),
    };
  }
  return next as CommandHost;
}

/**
 * Replace/merge the registered host. Passing `null` clears everything (used by
 * teardown and tests). Listeners fire once per call with a real change.
 */
export function setCommandHost(patch: CommandHost | null): void {
  host = mergeHost(host, patch);
  for (const listener of listeners) listener();
}

/** Current host (never null; empty object when nothing is wired). */
export function getCommandHost(): CommandHost {
  return host;
}

/** Subscribe to host registration changes. */
export function subscribeCommandHost(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/**
 * True when a capability object + method exist in the host.
 * Convenience for `requires[].isAvailable` declarations.
 */
export function hasHostCapability<K extends keyof CommandHost>(
  area: K,
  method: keyof NonNullable<CommandHost[K]>
): boolean {
  const api = host[area] as Record<string, unknown> | undefined;
  return typeof api?.[method as string] === "function";
}
