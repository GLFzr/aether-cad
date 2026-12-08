/**
 * AETHER-CAD · Frozen cross-package contracts (WP-G0)
 * ============================================================================
 * These types are the ONLY interface later work packages (G1…G6) may rely on
 * when they exchange data with the design system / primitives. They are frozen
 * for the whole Phase-17 GUI rewrite:
 *
 *   - Do NOT change field names, semantics, or optionality in a later WP.
 *   - Do NOT redeclare local copies of these shapes.
 *   - Extension requests go to the Lead, who edits this file once and records
 *     the change in docs/evidence/gui_waves/WP-G0/REPORT.md.
 *
 * Everything here is type-only or a frozen constant table; this module must not
 * import React at runtime (a single `import type` is allowed for `ReactNode`).
 * ============================================================================
 */

import type { ReactNode } from "react";

/* ==========================================================================
 * Theme / density
 * ========================================================================== */

/**
 * User-facing theme preference.
 * - `light` / `dark`: explicit, persisted by `ThemeProvider`.
 * - `system`: follow `prefers-color-scheme` live; resolves to light|dark.
 */
export type ThemeMode = "light" | "dark" | "system";

/** The concrete theme actually applied to `<html data-theme>`. */
export type ResolvedTheme = "light" | "dark";

/**
 * UI density. `compact` is the CAD default (rows 22px, controls 22px);
 * `regular` keeps the same scale but gives rows 24px. Density never changes
 * font sizes — type scale is fixed (§7 #4 of the design report).
 */
export type Density = "compact" | "regular";

/** All theme modes, in menu order. Frozen for iteration in settings UI. */
export const THEME_MODES: readonly ThemeMode[] = ["light", "dark", "system"] as const;

/** All densities, in menu order. */
export const DENSITIES: readonly Density[] = ["compact", "regular"] as const;

/* ==========================================================================
 * Honest status vocabulary (Gate-S aligned, four states)
 * ========================================================================== */

/**
 * Four-state honesty vocabulary shared with the Rust Gate-S results.
 * - `live`     — fully achieved; the data is real and current.
 * - `degraded` — achieved with a fallback; MUST also carry the fallback value.
 * - `refused`  — explicitly rejected; MUST carry the reason and "nothing changed".
 * - `unknown`  — not settled / not wired; MUST be grey, never green.
 *
 * Hard rules (03 §6.2): every pill also carries text; colour is never the only
 * channel (shape + text required); `unknown` is never rendered as success.
 */
export type StatusKind =
  | "live"
  | "degraded"
  | "refused"
  | "library-only"
  | "absent"
  | "unknown";

/**
 * Six states in canonical display order.
 *
 * The first four mirror the Gate-S result vocabulary (`pass`/`refused`/`lie`/`unknown`
 * collapsed onto the product's honesty states); `library-only` and `absent` come from the
 * kernel capability matrix (05 §0.1) and describe *where* a capability lives rather than
 * how a particular run behaved:
 *  - `library-only` — implemented and tested in a crate, but reachable from neither the
 *    product HTTP surface nor `/api/mcp` (must read "库级，产品不可达");
 *  - `absent`       — no implementation at all (must read "未实现", never faked).
 * Plan C12 requires all six; see the G0 review P1-5 and the WP-G0 patch note.
 */
export const STATUS_KINDS: readonly StatusKind[] = [
  "live",
  "degraded",
  "refused",
  "library-only",
  "absent",
  "unknown",
] as const;

/** Default i18n label key for each state (StatusPill uses it for its title). */
export const STATUS_LABEL_KEYS: Readonly<Record<StatusKind, string>> = {
  live: "status.live",
  degraded: "status.degraded",
  refused: "status.refused",
  "library-only": "status.libraryOnly",
  absent: "status.absent",
  unknown: "status.unknown",
};

/* ==========================================================================
 * Toast
 * ========================================================================== */

/**
 * Toast severity. `error` is announced assertively; everything else politely.
 * `warning` is for degraded/partial success, not for refused operations — those
 * belong to the diagnostics centre (03 §6.4).
 */
export type ToastKind = "info" | "success" | "warning" | "error";

/** All toast kinds. */
export const TOAST_KINDS: readonly ToastKind[] = [
  "info",
  "success",
  "warning",
  "error",
] as const;

/* ==========================================================================
 * Panel registration (G1 mounts these; G0 freezes the shape)
 * ========================================================================== */

/** Which shell region a panel docks into (03 §1.4). */
export type PanelSlotId = "left" | "right" | "bottom";

/** All shell regions. */
export const PANEL_SLOT_IDS: readonly PanelSlotId[] = ["left", "right", "bottom"] as const;

/**
 * Descriptor for a dockable panel.
 *
 * Semantics:
 * - `id` is the stable registry key; never derive it from the title.
 * - `titleKey` is an i18n key, not a display string (zh-CN/en must both exist).
 * - `icon` is a **lucide icon name** resolved by the shell's icon registry, not
 *   a React component: keeps G0 free of G1 layout imports.
 * - Sizes are CSS pixels; the shell clamps to `[minSizePx, maxSizePx]`.
 * - `persistKey` is the localStorage key suffix the shell uses for size and
 *   collapsed state ("memory is passed in from outside" — the primitive never
 *   persists anything itself).
 * - `render` is injected by the owning feature WP; the design system never
 *   imports feature code.
 */
export interface PanelSlot {
  readonly id: string;
  readonly titleKey: string;
  readonly icon?: string;
  readonly slot: PanelSlotId;
  /** Ascending order inside the slot. */
  readonly order: number;
  readonly defaultSizePx: number;
  readonly minSizePx: number;
  readonly maxSizePx: number;
  readonly collapsible: boolean;
  readonly defaultCollapsed: boolean;
  /** localStorage key suffix owned by the shell (e.g. "left.tree"). */
  readonly persistKey: string;
  readonly render?: () => ReactNode;
}

/* ==========================================================================
 * Command descriptor (G2 consumes; menus / ⌘K / command bar share it)
 * ========================================================================== */

/** Menu groups of the workbench (IA §4 of the plan). */
export type CommandCategory =
  | "file"
  | "edit"
  | "view"
  | "model"
  | "inspect"
  | "deliver"
  | "help";

/** All command categories. */
export const COMMAND_CATEGORIES: readonly CommandCategory[] = [
  "file",
  "edit",
  "view",
  "model",
  "inspect",
  "deliver",
  "help",
] as const;

/** Command body. May be async; the caller owns error reporting. */
export type CommandExecute = () => void | Promise<void>;

/**
 * One command, shared by the menu bar, command bar, ⌘K palette, context menus
 * and the shortcut registry. A command is a *description* plus (optionally) its
 * action; the registry that owns execution is G2's.
 *
 * Honesty rule: a disabled command MUST carry `disabledReasonKey` so the UI can
 * tell the user why instead of silently greying out (plan §5.1 #5).
 */
export interface CommandDescriptor {
  readonly id: string;
  readonly titleKey: string;
  readonly category: CommandCategory;
  /** Extra search terms (English aliases, DSL verbs) for the palette. */
  readonly keywords?: readonly string[];
  /** Default keybinding in normalized form, e.g. ["Mod+K", "Shift+F5"]. */
  readonly defaultKeys?: readonly string[];
  /** lucide icon name resolved by the shell. */
  readonly icon?: string;
  /** false → disabled + reason required. */
  readonly enabled?: boolean;
  readonly disabledReasonKey?: string;
  /** Destructive commands require confirmation in menus and the palette. */
  readonly dangerous?: boolean;
  /** Hidden from menus/palette (keybinding-only). */
  readonly hidden?: boolean;
  readonly execute?: CommandExecute;
}

/* ==========================================================================
 * Number formatting (unit entry point for G5/G6)
 * ========================================================================== */

/**
 * Display specification for a numeric value.
 * Pure data: the design system owns formatting, callers own the numbers.
 *
 * - `unit` is appended after the value; `spaceBeforeUnit` controls "12.5mm"
 *   vs "12.5 mm".
 * - `factor` converts the stored value into the display unit
 *   (`display = value * factor`); keep conversions explicit at the call site.
 * - `precision` is the number of decimals kept; `trimTrailingZeros` removes
 *   trailing zeros *after* rounding ("12.500" → "12.5").
 * - `min` / `max` are display-domain bounds; `null` means unbounded.
 * - `showSign` prefixes positive values with "+" (coordinates, deltas).
 */
export interface NumberFormatSpec {
  readonly unit?: string;
  readonly precision?: number;
  readonly min?: number | null;
  readonly max?: number | null;
  readonly step?: number;
  readonly factor?: number;
  readonly trimTrailingZeros?: boolean;
  readonly spaceBeforeUnit?: boolean;
  readonly showSign?: boolean;
}

/** Canonical formatter signature: `format(value, spec)`. */
export type NumberFormatter = (value: number, spec?: NumberFormatSpec) => string;

/** Default spec: millimetres, 2 decimals, no forced sign. */
export const DEFAULT_NUMBER_FORMAT_SPEC: NumberFormatSpec = {
  unit: "mm",
  precision: 2,
  min: null,
  max: null,
  step: 0.1,
  factor: 1,
  trimTrailingZeros: false,
  spaceBeforeUnit: true,
  showSign: false,
} as const;

/* ==========================================================================
 * Locale (i18n module imports this; no second definition allowed)
 * ========================================================================== */

/** Supported UI locales. `zh-CN` is the default; `en` is the fallback. */
export type Locale = "zh-CN" | "en";

/** All locales, default first. */
export const LOCALES: readonly Locale[] = ["zh-CN", "en"] as const;

/** Default locale for a fresh profile. */
export const DEFAULT_LOCALE: Locale = "zh-CN";

/** Fallback locale used when a key is missing (with a DEV warning). */
export const FALLBACK_LOCALE: Locale = "en";
