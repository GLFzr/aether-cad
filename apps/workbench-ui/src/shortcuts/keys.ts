/**
 * AETHER-CAD · Shortcut keymap, chord parsing and display formatting (WP-G2)
 * ============================================================================
 * One declarative table — `KEY_BINDINGS` — is the only place a keyboard chord is
 * attached to a command id. Everything else (the global listener in
 * `useShortcuts.ts`, the ⌘K palette, the help sheet, menus and tooltips) reads
 * this table so the displayed cap and the executed command can never drift.
 *
 * ── Conflict resolution (03 §2.3 — do NOT "fix" these later) ────────────────
 * 1. `F` = Fit, NOT Fillet. SolidWorks and Onshape both map F to Zoom-to-fit;
 *    viewport navigation happens far more often than a fillet, and a missed Fit
 *    leaves the user lost in 3D. Fillet moves to `R` (Radius) and the palette
 *    still shows "圆角 (R)".
 * 2. `S` = command palette, NOT Shell. SolidWorks' shortcut bar and Fusion's
 *    searchable toolbox have taught S = search; rebinding it to Shell means
 *    overriding three products' muscle memory. Shell moves to `⇧S`.
 * 3. `X` = Section cut, NOT command search. Search is already `⌘K`; a section
 *    toggle is a high-frequency in-viewport action. Shapr3D's X=search is not
 *    copied.
 * 4. `⌘W / ⇧⌘W / ⌘Q / ⌘T / ⌘N / ⌘M / ⌥F4 / ⌘H` are RESERVED: under Chromium
 *    `--app` these are consumed by the window layer (or the OS), so page
 *    JavaScript never receives `keydown`. Binding them would create dead keys
 *    the help sheet advertises but nothing can trigger. `RESERVED_CHORDS`
 *    documents each one and `findKeyBinding()` refuses them defensively.
 * 5. `⌘⇧T` (command bar) is deliberately kept even though macOS "reopen closed
 *    tab" uses it: `--app` has no tab strip, and the plan (03 §2.3) assigns it.
 * 6. `F1` / `?` open the shortcut sheet (Rhino's F1 shows command help).
 *
 * Chord grammar (normalized, lowercase):
 *   `mod`   platform primary — ⌘ on macOS, Ctrl elsewhere
 *   `ctrl`  explicit Control (macOS only; ignored on Windows where it is `mod`)
 *   `alt`   ⌥ / Alt
 *   `shift` ⇧ / Shift
 *   key     single character, or `f1`…, `escape`, `enter`, `tab`, `backspace`,
 *           `delete`, `space`, `arrowup|down|left|right`, `?`
 * Example: `"mod+shift+z"`, `"shift+x"`, `"f1"`, `"?"`.
 */
import type { CommandCategory } from "../design/contracts";

/** Which platform conventions apply to modifier matching and cap glyphs. */
export type ShortcutPlatform = "mac" | "other";

/** Where a binding may fire (see `useShortcuts.ts` for the priority rules). */
export type ShortcutScope = "global" | "viewport" | "line-editor" | "modal";

/** A parsed chord: modifiers are explicit, `mod` is still platform-relative. */
export interface ParsedChord {
  readonly key: string;
  readonly mod: boolean;
  readonly ctrl: boolean;
  readonly alt: boolean;
  readonly shift: boolean;
}

/** One declarative binding. `commandId` must exist in the command registry. */
export interface KeyBinding {
  readonly commandId: string;
  /** Normalized chord string (see the grammar above). */
  readonly chord: string;
  /**
   * `viewport` bindings are suppressed while the viewport-line editor owns the
   * keyboard; `global` bindings are only suppressed by a `modal` scope. Omitted
   * means `global`.
   */
  readonly scope?: ShortcutScope;
  /** May fire while a modal overlay (palette/help) is open. Only `⌘K` + `F1`. */
  readonly allowInModal?: boolean;
  /** May fire while focus is inside a text entry. Only `⌘K` (macOS-like). */
  readonly allowInTextEntry?: boolean;
}

/* ==========================================================================
 * Reserved chords — window layer / OS owns them under Chromium `--app`
 * ========================================================================== */

/** One reserved chord plus the reason it must never be bound. */
export interface ReservedChord {
  readonly chord: string;
  /** i18n key describing why the chord is unusable. */
  readonly reasonKey: string;
}

/**
 * Chords that must never be bound (03 §2.3 + Chromium `--app` observations).
 * `findKeyBinding()` refuses them even if a caller injects one by mistake.
 */
export const RESERVED_CHORDS: readonly ReservedChord[] = [
  { chord: "mod+w", reasonKey: "cmd.reserved.closeWindow" },
  { chord: "mod+shift+w", reasonKey: "cmd.reserved.closeWindow" },
  { chord: "mod+q", reasonKey: "cmd.reserved.quit" },
  { chord: "mod+t", reasonKey: "cmd.reserved.newTab" },
  { chord: "mod+n", reasonKey: "cmd.reserved.newWindow" },
  { chord: "mod+m", reasonKey: "cmd.reserved.minimize" },
  { chord: "alt+f4", reasonKey: "cmd.reserved.closeWindow" },
  { chord: "mod+h", reasonKey: "cmd.reserved.hideApp" },
  { chord: "mod+ctrl+f", reasonKey: "cmd.reserved.nativeFullscreen" },
  { chord: "mod+r", reasonKey: "cmd.reserved.reload" },
  { chord: "mod+shift+r", reasonKey: "cmd.reserved.reload" },
  { chord: "f5", reasonKey: "cmd.reserved.reload" },
  { chord: "mod+p", reasonKey: "cmd.reserved.print" },
  { chord: "f11", reasonKey: "cmd.reserved.nativeFullscreen" },
] as const;

// Built lazily: `canonicalizeChord` reads `KEY_ALIASES`, which is declared later
// in this module, so the set must not be created during module evaluation.
let reservedCanonical: Set<string> | null = null;

function reservedCanonicalSet(): Set<string> {
  reservedCanonical ??= new Set(RESERVED_CHORDS.map((entry) => canonicalizeChord(entry.chord)));
  return reservedCanonical;
}

/** True when a chord string is in the reserved blacklist. */
export function isReservedChord(chord: string): boolean {
  return reservedCanonicalSet().has(canonicalizeChord(chord));
}

/** The reserved record for a chord, or `null`. */
export function getReservedChord(chord: string): ReservedChord | null {
  const canonical = canonicalizeChord(chord);
  return RESERVED_CHORDS.find((entry) => canonicalizeChord(entry.chord) === canonical) ?? null;
}

/* ==========================================================================
 * Parsing / canonicalization
 * ========================================================================== */

/** Key aliases accepted in chord strings, normalized to the canonical name. */
const KEY_ALIASES: Readonly<Record<string, string>> = {
  esc: "escape",
  return: "enter",
  del: "delete",
  " ": "space",
  spacebar: "space",
  up: "arrowup",
  down: "arrowdown",
  left: "arrowleft",
  right: "arrowright",
  plus: "+",
};

/** Normalize one key token (e.g. `Esc` → `escape`, `Z` → `z`). */
export function normalizeKeyName(raw: string): string {
  const lower = raw.trim().toLowerCase();
  const alias = KEY_ALIASES[lower];
  if (alias) return alias;
  return lower;
}

/**
 * Parse a normalized chord into explicit modifiers.
 * Throws on an empty chord or a modifier-only chord (programming error).
 */
export function parseChord(chord: string): ParsedChord {
  const trimmed = chord.trim().toLowerCase();
  if (trimmed.length === 0) throw new Error("Chord must not be empty.");
  const tokens = trimmed.split("+");
  let mod = false;
  let ctrl = false;
  let alt = false;
  let shift = false;
  let key = "";
  for (const token of tokens) {
    switch (token) {
      case "mod":
      case "cmd":
      case "command":
      case "meta":
        mod = true;
        break;
      case "ctrl":
      case "control":
        ctrl = true;
        break;
      case "alt":
      case "option":
        alt = true;
        break;
      case "shift":
        shift = true;
        break;
      default:
        if (key.length > 0) {
          throw new Error(`Chord "${chord}" has more than one non-modifier key.`);
        }
        key = normalizeKeyName(token);
    }
  }
  if (key.length === 0) throw new Error(`Chord "${chord}" has no key.`);
  return { key, mod, ctrl, alt, shift };
}

/** Canonical form used as the keymap lookup key, e.g. `shift+mod+z`. */
export function canonicalizeChord(chord: string): string {
  return chordFromParsed(parseChord(chord));
}

/** Serialize a parsed chord back to canonical form (modifier order is stable). */
export function chordFromParsed(parsed: ParsedChord): string {
  const parts: string[] = [];
  if (parsed.mod) parts.push("mod");
  if (parsed.ctrl) parts.push("ctrl");
  if (parsed.alt) parts.push("alt");
  if (parsed.shift) parts.push("shift");
  parts.push(parsed.key);
  return parts.join("+");
}

/** Detect the platform conventions to apply (exposed for tests). */
export function detectPlatform(): ShortcutPlatform {
  if (typeof navigator === "undefined") return "other";
  const withUaData = navigator as Navigator & {
    userAgentData?: { platform?: string };
  };
  const raw = [
    withUaData.userAgentData?.platform ?? "",
    navigator.platform ?? "",
    navigator.userAgent ?? "",
  ].join(" ");
  return /mac|iphone|ipad|ipod/i.test(raw) ? "mac" : "other";
}

/** The subset of a keyboard event the matcher needs (keeps it testable). */
export interface KeyboardEventLike {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly altKey: boolean;
  readonly shiftKey: boolean;
}

/**
 * Canonical chord for a live keyboard event.
 *
 * On macOS the platform primary is Meta; everywhere else it is Control. Layout
 * symbols that need Shift (`?`, `!`, `{`) are treated as their literal key with
 * no shift modifier, because the user pressed one physical key for them.
 */
export function normalizeKeyboardEvent(
  event: KeyboardEventLike,
  platform: ShortcutPlatform = detectPlatform()
): string {
  const key = normalizeKeyName(event.key);
  const literalSymbol = /^[^a-z0-9]$/.test(key);
  if (platform === "mac") {
    return chordFromParsed({
      key,
      mod: event.metaKey && !literalSymbol,
      ctrl: event.ctrlKey,
      alt: event.altKey,
      shift: literalSymbol ? false : event.shiftKey,
    });
  }
  return chordFromParsed({
    key,
    mod: event.ctrlKey && !literalSymbol,
    ctrl: false,
    alt: event.altKey,
    shift: literalSymbol ? false : event.shiftKey,
  });
}

/* ==========================================================================
 * Display formatting
 * ========================================================================== */

const MAC_KEY_GLYPHS: Readonly<Record<string, string>> = {
  escape: "⎋",
  enter: "↵",
  tab: "⇥",
  backspace: "⌫",
  delete: "⌦",
  arrowup: "↑",
  arrowdown: "↓",
  arrowleft: "←",
  arrowright: "→",
  space: "Space",
  "?": "?",
  "/": "/",
  "-": "-",
};

const OTHER_KEY_LABELS: Readonly<Record<string, string>> = {
  escape: "Esc",
  enter: "Enter",
  tab: "Tab",
  backspace: "Backspace",
  delete: "Delete",
  arrowup: "↑",
  arrowdown: "↓",
  arrowleft: "←",
  arrowright: "→",
  space: "Space",
  "?": "?",
  "/": "/",
  "-": "-",
};

function displayKey(key: string, platform: ShortcutPlatform): string {
  const table = platform === "mac" ? MAC_KEY_GLYPHS : OTHER_KEY_LABELS;
  const mapped = table[key];
  if (mapped) return mapped;
  return key.length === 1 ? key.toUpperCase() : key.charAt(0).toUpperCase() + key.slice(1);
}

/**
 * Human-readable cap string for a chord, e.g. `⌘K` / `Ctrl+K`, `⇧⌘Z`.
 * The macOS glyph order is ⌃⌥⇧⌘ (same as Apple's menus).
 */
export function formatChord(chord: string, platform: ShortcutPlatform = detectPlatform()): string {
  const parsed = parseChord(chord);
  const key = displayKey(parsed.key, platform);
  if (platform === "mac") {
    let prefix = "";
    if (parsed.ctrl) prefix += "⌃";
    if (parsed.alt) prefix += "⌥";
    if (parsed.shift) prefix += "⇧";
    if (parsed.mod) prefix += "⌘";
    return `${prefix}${key}`;
  }
  const prefix: string[] = [];
  if (parsed.mod) prefix.push("Ctrl");
  if (parsed.ctrl) prefix.push("Ctrl");
  if (parsed.alt) prefix.push("Alt");
  if (parsed.shift) prefix.push("Shift");
  return prefix.length > 0 ? `${prefix.join("+")}+${key}` : key;
}

/**
 * Cap glyphs for `Kbd` — one entry per cap (macOS) or one combined label
 * (Windows/mac hybrid where "Ctrl" is a word, not a glyph).
 */
export function formatChordCaps(
  chord: string,
  platform: ShortcutPlatform = detectPlatform()
): readonly string[] {
  const parsed = parseChord(chord);
  if (platform === "mac") {
    const caps: string[] = [];
    if (parsed.ctrl) caps.push("⌃");
    if (parsed.alt) caps.push("⌥");
    if (parsed.shift) caps.push("⇧");
    if (parsed.mod) caps.push("⌘");
    caps.push(displayKey(parsed.key, platform));
    return caps;
  }
  return [formatChord(chord, platform)];
}

/* ==========================================================================
 * The declarative keymap (id → chord)
 * ========================================================================== */

/**
 * Every keyboard binding in the workbench. Command ids must exist in
 * `commands/catalog.ts`; `assertKeymapValid()` (run by tests and by the
 * registry bootstrap) enforces that, together with the reserved blacklist.
 */
export const KEY_BINDINGS: readonly KeyBinding[] = [
  /* ── global / overlays ─────────────────────────────────────────────── */
  // ⌘K must work inside text entries and while an overlay is open (macOS-like).
  { commandId: "help.palette", chord: "mod+k", allowInModal: true, allowInTextEntry: true },
  // `S` is the documented "search" key (03 §2.3); `⇧S` is shell.
  { commandId: "help.palette", chord: "s" },
  { commandId: "help.shortcuts", chord: "f1" },
  { commandId: "help.shortcuts", chord: "?" },

  /* ── file ──────────────────────────────────────────────────────────── */
  { commandId: "file.open", chord: "mod+o" },
  { commandId: "file.saveCopy", chord: "mod+s" },

  /* ── edit ──────────────────────────────────────────────────────────── */
  { commandId: "edit.undo", chord: "mod+z" },
  { commandId: "edit.redo", chord: "shift+mod+z" },
  { commandId: "edit.deleteFeature", chord: "backspace", scope: "viewport" },
  { commandId: "edit.rollback", chord: "shift+r", scope: "viewport" },

  /* ── view (single key, viewport muscle memory) ─────────────────────── */
  { commandId: "view.fit", chord: "f", scope: "viewport" },
  { commandId: "view.front", chord: "1", scope: "viewport" },
  { commandId: "view.top", chord: "2", scope: "viewport" },
  { commandId: "view.right", chord: "3", scope: "viewport" },
  { commandId: "view.iso", chord: "4", scope: "viewport" },
  { commandId: "view.back", chord: "5", scope: "viewport" },
  { commandId: "view.left", chord: "6", scope: "viewport" },
  { commandId: "view.bottom", chord: "7", scope: "viewport" },
  { commandId: "view.section.toggle", chord: "x", scope: "viewport" },
  { commandId: "view.section.flip", chord: "shift+x", scope: "viewport" },
  { commandId: "view.display.cycle", chord: "w", scope: "viewport" },
  { commandId: "view.viewcube.toggle", chord: "v", scope: "viewport" },

  /* ── panels / chrome ───────────────────────────────────────────────── */
  { commandId: "panel.timeline.toggle", chord: "mod+j" },
  { commandId: "panel.commandbar.toggle", chord: "mod+shift+t" },

  /* ── modeling (single key = insert a DSL statement) ────────────────── */
  { commandId: "model.boolean", chord: "b", scope: "viewport" },
  { commandId: "model.hole", chord: "h", scope: "viewport" },
  { commandId: "model.shell", chord: "shift+s", scope: "viewport" },
  { commandId: "model.fillet", chord: "r", scope: "viewport" },
  { commandId: "model.chamfer", chord: "c", scope: "viewport" },
  { commandId: "model.pattern", chord: "p", scope: "viewport" },
  { commandId: "model.mirror", chord: "m", scope: "viewport" },
  { commandId: "model.nurbs", chord: "n", scope: "viewport" },
  { commandId: "model.gear", chord: "shift+g", scope: "viewport" },
  { commandId: "model.thread", chord: "shift+t", scope: "viewport" },

  /* ── assembly entries (declared, honestly refused — see catalog) ───── */
  { commandId: "model.mate", chord: "a", scope: "viewport" },
  { commandId: "model.insertComponent", chord: "shift+a", scope: "viewport" },

  /* ── inspect / deliver ─────────────────────────────────────────────── */
  { commandId: "inspect.measure", chord: "shift+m", scope: "viewport" },
  { commandId: "inspect.dfm", chord: "d", scope: "viewport" },
  { commandId: "inspect.interference", chord: "i", scope: "viewport" },
  { commandId: "inspect.designTable", chord: "mod+shift+p" },
  { commandId: "deliver.export.stp", chord: "e" },
  { commandId: "deliver.drawing", chord: "shift+e" },
  { commandId: "deliver.export.panel", chord: "mod+e" },
] as const;

/** id → normalized chords, derived from {@link KEY_BINDINGS}. */
export const KEYMAP: Readonly<Record<string, readonly string[]>> = Object.freeze(
  KEY_BINDINGS.reduce<Record<string, string[]>>((acc, binding) => {
    const canonical = canonicalizeChord(binding.chord);
    (acc[binding.commandId] ??= []).push(canonical);
    return acc;
  }, {})
);

/** Canonical primary chord for a command id, or `null`. */
export function primaryChord(commandId: string, platform?: ShortcutPlatform): string | null {
  const chords = KEYMAP[commandId];
  if (!chords || chords.length === 0) return null;
  return platform ? formatChord(chords[0], platform) : formatChord(chords[0]);
}

/** Formatted caps for a command id (empty when unbound). */
export function commandShortcutCaps(
  commandId: string,
  platform?: ShortcutPlatform
): readonly string[] {
  const chords = KEYMAP[commandId];
  if (!chords || chords.length === 0) return [];
  return formatChordCaps(chords[0], platform);
}

/* ==========================================================================
 * Lookup
 * ========================================================================== */

const BINDINGS_BY_CHORD: ReadonlyMap<string, KeyBinding> = new Map(
  KEY_BINDINGS.map((binding) => [canonicalizeChord(binding.chord), binding])
);

/** Look up the binding for a chord string (reserved chords never resolve). */
export function getBindingForChord(chord: string): KeyBinding | null {
  if (isReservedChord(chord)) return null;
  return BINDINGS_BY_CHORD.get(canonicalizeChord(chord)) ?? null;
}

/**
 * Resolve the binding for a live keyboard event.
 * Reserved chords are refused here too, so a mistakenly injected binding can
 * never produce a "key that does nothing but preventDefault".
 */
export function findKeyBinding(
  event: KeyboardEventLike,
  platform: ShortcutPlatform = detectPlatform()
): KeyBinding | null {
  const canonical = normalizeKeyboardEvent(event, platform);
  if (reservedCanonicalSet().has(canonical)) return null;
  return BINDINGS_BY_CHORD.get(canonical) ?? null;
}

/* ==========================================================================
 * Validation (tests + registry bootstrap)
 * ========================================================================== */

/** A chord used by more than one binding (only within compatible scopes). */
export interface KeymapConflict {
  readonly chord: string;
  readonly commandIds: readonly string[];
}

/**
 * Find duplicate chords. The same chord may legitimately appear for different
 * scopes only when one side is `global`; anything else is ambiguous and must be
 * resolved in the table.
 */
export function findKeymapConflicts(
  bindings: readonly KeyBinding[] = KEY_BINDINGS
): readonly KeymapConflict[] {
  const byChord = new Map<string, string[]>();
  for (const binding of bindings) {
    const canonical = canonicalizeChord(binding.chord);
    const list = byChord.get(canonical) ?? [];
    list.push(binding.commandId);
    byChord.set(canonical, list);
  }
  return [...byChord.entries()]
    .filter(([, ids]) => new Set(ids).size > 1)
    .map(([chord, ids]) => ({ chord, commandIds: [...new Set(ids)] }));
}

/**
 * Throw when the declarative keymap is unusable: invalid chord syntax, a
 * reserved chord, or a duplicate binding. Called by tests and by
 * `commands/registry.ts` at module bootstrap (fail fast in development).
 */
export function assertKeymapValid(bindings: readonly KeyBinding[] = KEY_BINDINGS): void {
  const problems: string[] = [];
  for (const binding of bindings) {
    try {
      canonicalizeChord(binding.chord);
    } catch (error) {
      problems.push(`${binding.commandId}: invalid chord "${binding.chord}" (${String(error)})`);
      continue;
    }
    if (isReservedChord(binding.chord)) {
      problems.push(`${binding.commandId}: reserved chord "${binding.chord}" must not be bound`);
    }
  }
  for (const conflict of findKeymapConflicts(bindings)) {
    problems.push(`chord "${conflict.chord}" bound to ${conflict.commandIds.join(", ")}`);
  }
  if (problems.length > 0) {
    throw new Error(`Invalid keymap:\n- ${problems.join("\n- ")}`);
  }
}

/** Categories that may own single-key bindings (used by the help sheet). */
export const SHORTCUT_CATEGORY_ORDER: readonly CommandCategory[] = [
  "file",
  "edit",
  "view",
  "model",
  "inspect",
  "deliver",
  "help",
] as const;
