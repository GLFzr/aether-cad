/**
 * AETHER-CAD · Command layer types (WP-G2)
 * ============================================================================
 * `Command` extends the frozen `CommandDescriptor` contract (design/contracts.ts)
 * with exactly the fields the command layer needs and nothing more:
 *
 *  - `requires` / `pendingReason` — honest "needs another work package wired"
 *    state. A command whose requirement is not satisfied renders as
 *    `pending`, NEVER as a working button.
 *  - `available` / `unavailableReason` — contextual gate evaluated on demand
 *    (e.g. "no source code to export"). This is a `disabled` state, distinct
 *    from pending.
 *  - `group` — display grouping for the ⌘K palette / help sheet. Categories are
 *    frozen to the seven menu rows, so panel toggles live under `view` but are
 *    *shown* in their own "面板" group.
 *  - `aliases` — exact-match search tier ("bool" → 布尔) and DSL verbs.
 *  - `arguments` — Tab-completion hint for the viewport line editor.
 *
 * Three states, one vocabulary (see `resolveCommandState` in registry.ts):
 *
 *   live     可用            → executes
 *   pending  需接线          → dispatch only explains the missing wiring
 *   disabled 当前上下文不可用 → dispatch only explains the context
 *
 * The contract's own honesty rule stands: `enabled === false` REQUIRES
 * `disabledReasonKey`; `requires` REQUIRES `pendingReason`. Both are enforced
 * by `validateCommandDescriptor()` at registration time.
 */
import type {
  CommandCategory,
  CommandDescriptor,
  PanelSlotId,
  StatusKind,
} from "../design/contracts";
import type { ShortcutPlatform } from "../shortcuts/keys";
import type { MessageKey } from "../i18n";

/* ==========================================================================
 * Localized text keys
 * ========================================================================== */

/**
 * A message key usable in the command layer: either a G2-owned key (declared in
 * `commands/messages.ts` — the G0 i18n files are frozen for this WP) or an
 * existing G0 i18n key. `commands/messages.ts` resolves G2 keys first and falls
 * back to the global `t()`.
 */
export type CommandTextKey = string;

/** Work packages whose wiring the command layer can wait for. */
export type WorkPackageId = "G1" | "G3" | "G4" | "G5" | "G6" | "G7";

/**
 * One wiring requirement: "this command needs `capability` from `wp`".
 * `isAvailable` must consult the live command host (`commands/host.ts`) — never
 * a hardcoded `true`, which would turn a pending command into a lie.
 */
export interface CommandRequirement {
  readonly wp: WorkPackageId;
  /** Stable capability id shown in diagnostics, e.g. "viewport.fit". */
  readonly capability: string;
  /** True when the owning work package has registered the capability. */
  readonly isAvailable: () => boolean;
}

/** Palette/help display groups (supersets the frozen command categories). */
export type CommandGroupId =
  | "context"
  | "file"
  | "edit"
  | "view"
  | "panel"
  | "model"
  | "inspect"
  | "deliver"
  | "help";

/** Display order of the groups in the palette and the help sheet. */
export const COMMAND_GROUP_ORDER: readonly CommandGroupId[] = [
  "context",
  "file",
  "edit",
  "view",
  "panel",
  "model",
  "inspect",
  "deliver",
  "help",
] as const;

/** The state a command is in *right now* (resolved on demand, never stored). */
export type CommandStateKind = "live" | "pending" | "disabled";

/** Resolved state + the honest reason that accompanies pending/disabled. */
export interface CommandState {
  readonly kind: CommandStateKind;
  /** Localized reason; always present for `pending` / `disabled`. */
  readonly reason?: string;
  /** Formatted shortcut cap for the current platform, if bound. */
  readonly shortcut?: string;
  /**
   * Contract `StatusKind` used by `StatusPill` (six-state vocabulary):
   * `live` when runnable, `library-only` for capabilities that exist in a crate
   * but are product-unreachable, `refused` for contextually unavailable
   * commands, `unknown` for "needs another WP wired".
   */
  readonly statusKind: StatusKind;
}

/** One argument of a command, used by Tab completion in the line editor. */
export interface CommandArgument {
  /** Parameter name, e.g. "radius". */
  readonly name: string;
  /** Short hint, e.g. "mm". */
  readonly hint?: string;
  /** Enumerated values, when the argument is a closed set. */
  readonly values?: readonly string[];
}

/**
 * A command the workbench can present, search and (maybe) run.
 *
 * Every field of `CommandDescriptor` keeps its frozen meaning. The additions are
 * optional so a G1/G4/G6 module can register a descriptor with only `execute`
 * if it does not need the extra honesty metadata.
 */
export interface Command extends CommandDescriptor {
  readonly titleKey: CommandTextKey;
  /** Required whenever `requires` is non-empty: why it cannot run yet. */
  readonly pendingReason?: CommandTextKey;
  /** Wiring requirements from other work packages. */
  readonly requires?: readonly CommandRequirement[];
  /** Contextual gate; false → `disabled` with `unavailableReason`. */
  readonly available?: () => boolean;
  /** Required whenever `available` is present (honest disabled reason). */
  readonly unavailableReason?: CommandTextKey;
  /** Display group; defaults to the category. */
  readonly group?: CommandGroupId;
  /** Exact-match aliases ("bool", "fit", "stp"). */
  readonly aliases?: readonly string[];
  /** Tab-completion argument specs. */
  readonly arguments?: readonly CommandArgument[];
  /** Panel this command toggles (used by the shell adapter). */
  readonly panelSlot?: PanelSlotId;
  /**
   * Explicit honesty state for a disabled command (six-state contract):
   * `library-only` for crate-only capabilities, `absent` for unimplemented ones.
   * Defaults to `refused` for contextual unavailability.
   */
  readonly statusKind?: StatusKind;
}

/** Search result: a command plus why it matched and how strongly. */
export interface CommandSearchHit {
  readonly command: Command;
  readonly score: number;
  /** Which tier produced the score — used by tests and the ranking docs. */
  readonly matchKind:
    | "alias-exact"
    | "title-exact"
    | "id-exact"
    | "title-prefix"
    | "alias-prefix"
    | "keyword-prefix"
    | "substring"
    | "fuzzy"
    | "recent"
    | "catalog";
}

/** Outcome of a dispatch attempt. Never throws for a command-level failure. */
export type DispatchOutcome = "executed" | "pending" | "disabled" | "missing" | "failed";

/** Result of `registry.dispatch()`; entry points decide how to surface it. */
export interface DispatchResult {
  readonly id: string;
  readonly outcome: DispatchOutcome;
  /** Localized human explanation (pending/disabled/failed). */
  readonly reason?: string;
  /** Raw error message when `outcome === "failed"`. */
  readonly error?: string;
}

/** Where a dispatch came from (diagnostics + recent-use ordering). */
export type DispatchSource = "palette" | "shortcut" | "menu" | "commandbar" | "line-editor" | "api";

/** Options for `registry.dispatch()`. */
export interface DispatchOptions {
  readonly source?: DispatchSource;
  /** Arguments completed from the line editor / Tab completion. */
  readonly arguments?: readonly string[];
}

/** Resolve-side options for `registry.resolveState()`. */
export interface ResolveStateOptions {
  readonly platform?: ShortcutPlatform;
}

/** Category label fallback for groups/categories (menu.* i18n keys). */
export function categoryLabelKey(category: CommandCategory): string {
  return `menu.${category}`;
}

/** Display group label key. */
export function groupLabelKey(group: CommandGroupId): string {
  return `cmd.group.${group}`;
}
