/**
 * AETHER-CAD · Command search ranking (WP-G2)
 * ============================================================================
 * 03 §2.4 requires a *deterministic* order: **exact alias > prefix > fuzzy**.
 * Implemented by hand (no new dependency) with explicit tiers so the ranking is
 * unit-testable and the README table can quote the numbers:
 *
 *   1000  exact alias            "bool" → 布尔
 *    980  exact command id        "view.fit"
 *    960  exact title             "适配视图"
 *    900  title prefix
 *    880  alias prefix
 *    860  keyword prefix
 *    840  word prefix in title    "fit" matches "Zoom to fit"
 *    820  id prefix
 *    700  substring (title/alias/keyword/id)
 *    500  fuzzy subsequence (gaps penalised)
 *
 * Small deterministic bonuses/maluses then order ties:
 *   +40 recent use, +20 live, +5 pending, +0 disabled, and a shorter title wins.
 *
 * Empty query never reaches this scorer: the palette shows "recent 5" and then
 * the full catalog ordered by group/category (`orderCatalog`).
 */
import type { Command, CommandSearchHit, CommandStateKind } from "./types";
import { COMMAND_GROUP_ORDER } from "./types";
import type { CommandCategory } from "../design/contracts";
import { COMMAND_CATEGORIES } from "../design/contracts";

/** Options shared by both ordering functions. */
export interface SearchOptions {
  /** Max hits (default 50). */
  readonly limit?: number;
  /** Localized title resolver (defaults to the raw key — tests pass a real one). */
  readonly titleOf?: (command: Command) => string;
  /** Current resolved state (defaults to live). */
  readonly stateOf?: (command: Command) => CommandStateKind;
  /** Recent command ids, most recent first. */
  readonly recentIds?: readonly string[];
}

const DEFAULT_TITLE = (command: Command): string => command.titleKey;

function normalized(value: string): string {
  return value.trim().toLowerCase();
}

/** Score one command against a non-empty query; `null` when it does not match. */
export function scoreCommand(
  command: Command,
  query: string,
  title: string
): { readonly score: number; readonly matchKind: CommandSearchHit["matchKind"] } | null {
  const needle = normalized(query);
  if (needle.length === 0) return null;

  const titleText = normalized(title);
  const idText = normalized(command.id);
  const aliases = (command.aliases ?? []).map(normalized);
  const keywords = (command.keywords ?? []).map(normalized);

  if (aliases.some((alias) => alias === needle)) {
    return { score: 1000, matchKind: "alias-exact" };
  }
  if (idText === needle) return { score: 980, matchKind: "id-exact" };
  if (titleText === needle) return { score: 960, matchKind: "title-exact" };
  if (titleText.startsWith(needle)) return { score: 900, matchKind: "title-prefix" };
  if (aliases.some((alias) => alias.startsWith(needle))) {
    return { score: 880, matchKind: "alias-prefix" };
  }
  if (keywords.some((keyword) => keyword.startsWith(needle))) {
    return { score: 860, matchKind: "keyword-prefix" };
  }
  // Word-prefix inside the title (e.g. "fit" → "Zoom to fit").
  if (titleText.split(/[\s·/()（）:：,，]+/).some((word) => word.startsWith(needle))) {
    return { score: 840, matchKind: "title-prefix" };
  }
  if (idText.startsWith(needle)) return { score: 820, matchKind: "id-exact" };
  if (
    titleText.includes(needle) ||
    idText.includes(needle) ||
    aliases.some((alias) => alias.includes(needle)) ||
    keywords.some((keyword) => keyword.includes(needle))
  ) {
    return { score: 700, matchKind: "substring" };
  }
  const fuzzy = subsequenceScore(needle, `${titleText} ${idText} ${aliases.join(" ")}`);
  if (fuzzy !== null) return { score: fuzzy, matchKind: "fuzzy" };
  return null;
}

/**
 * Subsequence match ("bll" → "boolean…"), penalised by gaps and length.
 * Returns a 300–500 score, or null when the needle is not a subsequence.
 */
function subsequenceScore(needle: string, haystack: string): number | null {
  let haystackIndex = 0;
  let gaps = 0;
  let lastMatch = -1;
  for (const char of needle) {
    const found = haystack.indexOf(char, haystackIndex);
    if (found === -1) return null;
    if (lastMatch >= 0) gaps += found - lastMatch - 1;
    lastMatch = found;
    haystackIndex = found + 1;
  }
  return Math.max(300, 500 - gaps * 5 - Math.max(0, haystack.length - needle.length));
}

const STATE_ORDER: Readonly<Record<CommandStateKind, number>> = {
  live: 0,
  pending: 1,
  disabled: 2,
};

function categoryIndex(command: Command): number {
  const index = (COMMAND_CATEGORIES as readonly CommandCategory[]).indexOf(command.category);
  return index < 0 ? COMMAND_CATEGORIES.length : index;
}

function groupIndex(command: Command): number {
  const group = command.group ?? "model";
  const index = COMMAND_GROUP_ORDER.indexOf(group);
  return index < 0 ? COMMAND_GROUP_ORDER.length : index;
}

/**
 * Rank commands for a query. Deterministic: score desc → state → title length →
 * id. Hidden commands are excluded (keybinding-only).
 */
export function searchCommands(
  commands: readonly Command[],
  query: string,
  options: SearchOptions = {}
): readonly CommandSearchHit[] {
  const titleOf = options.titleOf ?? DEFAULT_TITLE;
  const stateOf = options.stateOf ?? (() => "live" as CommandStateKind);
  const recentIds = options.recentIds ?? [];
  const limit = options.limit ?? 50;
  const needle = normalized(query);
  if (needle.length === 0) return orderCatalog(commands, options).slice(0, limit);

  const hits: CommandSearchHit[] = [];
  for (const command of commands) {
    if (command.hidden) continue;
    const title = titleOf(command);
    const match = scoreCommand(command, query, title);
    if (!match) continue;
    let score = match.score;
    const recentIndex = recentIds.indexOf(command.id);
    if (recentIndex >= 0) score += 40 - Math.min(recentIndex, 4) * 5;
    const state = stateOf(command);
    score += state === "live" ? 20 : state === "pending" ? 5 : 0;
    hits.push({ command, score, matchKind: match.matchKind });
  }

  hits.sort((left, right) => {
    if (right.score !== left.score) return right.score - left.score;
    const stateDelta = STATE_ORDER[stateOf(left.command)] - STATE_ORDER[stateOf(right.command)];
    if (stateDelta !== 0) return stateDelta;
    const titleDelta = titleOf(left.command).length - titleOf(right.command).length;
    if (titleDelta !== 0) return titleDelta;
    return left.command.id.localeCompare(right.command.id);
  });
  return hits.slice(0, limit);
}

/**
 * Catalog order for the empty query: recent commands first (in recency order),
 * then group → category → title. Hidden commands excluded.
 */
export function orderCatalog(
  commands: readonly Command[],
  options: SearchOptions = {}
): readonly CommandSearchHit[] {
  const titleOf = options.titleOf ?? DEFAULT_TITLE;
  const recentIds = options.recentIds ?? [];
  const visible = commands.filter((command) => !command.hidden);
  const byId = new Map(visible.map((command) => [command.id, command] as const));
  const hits: CommandSearchHit[] = [];
  const seen = new Set<string>();

  for (const id of recentIds) {
    const command = byId.get(id);
    if (!command || seen.has(id)) continue;
    seen.add(id);
    hits.push({ command, score: 1000, matchKind: "recent" });
  }

  const rest = visible
    .filter((command) => !seen.has(command.id))
    .sort((left, right) => {
      const groupDelta = groupIndex(left) - groupIndex(right);
      if (groupDelta !== 0) return groupDelta;
      const categoryDelta = categoryIndex(left) - categoryIndex(right);
      if (categoryDelta !== 0) return categoryDelta;
      const titleDelta = titleOf(left).localeCompare(titleOf(right));
      if (titleDelta !== 0) return titleDelta;
      return left.id.localeCompare(right.id);
    });
  for (const command of rest) hits.push({ command, score: 0, matchKind: "catalog" });
  return hits;
}

/** Recent command ids as commands (most recent first), skipping unknown ids. */
export function recentCommands(
  commands: readonly Command[],
  recentIds: readonly string[],
  limit = 5
): readonly Command[] {
  const byId = new Map(commands.map((command) => [command.id, command] as const));
  const result: Command[] = [];
  for (const id of recentIds) {
    const command = byId.get(id);
    if (!command || command.hidden) continue;
    if (result.some((existing) => existing.id === id)) continue;
    result.push(command);
    if (result.length >= limit) break;
  }
  return result;
}
