/**
 * AETHER-CAD · Viewport command-line parsing (WP-G2)
 * ============================================================================
 * Rhino-style trimmed command line (03 §2.5) with three input modes:
 *
 *  1. **模式命令** — `style shaded|edges|wire|transparent`, `section on|off|flip`,
 *     `units mm|in`, `filter face|edge`, `view front|top|right|iso`, `fit`.
 *     Each maps to a registry command id; dispatch decides live/pending and the
 *     line shows the honest result.
 *  2. **DSL 直写** — a line that starts with a real operator call
 *     (`box(…)`, `fillet(…)`, …). The planner in `commands/dsl.ts` validates the
 *     operator and atomicity *before* anything is inserted; unknown or refused
 *     operators never reach the source.
 *  3. **参数追问** — when a command is pending, the line answers "该命令尚未接线：
 *     <reason>" instead of pretending (the old parameter prompt flow for live
 *     commands is ready via `command.arguments`).
 *
 * Everything here is pure (no React, no store) so the behaviour is unit-testable
 * without mounting the editor.
 */

/** One mode command understood by the line editor. */
export interface LineModeSpec {
  /** First token, lowercase. */
  readonly name: string;
  /** Accepted values (second token). */
  readonly values?: readonly string[];
  /** Map a value to a registry command id. */
  readonly commandFor?: (value: string) => string;
  /** Command dispatched when the mode is typed alone (e.g. `section` toggles). */
  readonly toggleCommand?: string;
}

/** Mode commands (03 §2.5 + the plan's required set). */
export const LINE_MODES: readonly LineModeSpec[] = [
  {
    name: "style",
    values: ["shaded", "edges", "wire", "transparent"],
    commandFor: (value) => `view.display.${value}`,
    toggleCommand: "view.display.cycle",
  },
  {
    name: "section",
    values: ["on", "off", "flip"],
    commandFor: (value) => `view.section.${value}`,
    toggleCommand: "view.section.toggle",
  },
  {
    name: "units",
    values: ["mm", "in"],
    commandFor: (value) => `view.units.${value}`,
  },
  {
    name: "filter",
    values: ["face", "edge"],
    commandFor: (value) => `view.filter.${value}`,
  },
  {
    name: "view",
    values: ["front", "back", "top", "bottom", "left", "right", "iso"],
    commandFor: (value) => (value === "iso" ? "view.iso" : `view.${value}`),
  },
  {
    name: "fit",
    toggleCommand: "view.fit",
  },
] as const;

/** Result of parsing one line of user input. */
export type LineParseResult =
  | { readonly kind: "empty" }
  | {
      /** Dispatch a registry command (mode command or bare command id/alias). */
      readonly kind: "dispatch";
      readonly commandId: string;
      readonly echo: string;
    }
  | {
      /** A DSL operator call; the caller validates/inserts it atomically. */
      readonly kind: "dsl";
      readonly text: string;
      readonly operator: string;
    }
  | {
      readonly kind: "error";
      /** Message key resolved by `commands/messages.ts`. */
      readonly messageKey: string;
      readonly vars?: Readonly<Record<string, string>>;
      readonly raw: string;
    };

/** Options for {@link parseLine}. */
export interface ParseLineOptions {
  /** Registered command ids (so `view.fit` typed verbatim works). */
  readonly commandIds?: readonly string[];
  /** Lowercased alias → command id (so `export` → `deliver.export.stp` works). */
  readonly aliases?: Readonly<Record<string, string>>;
}

const DSL_CALL = /^([A-Za-z_][A-Za-z0-9_]*)\s*\(/;

/** Parse one line. Never touches the store and never throws. */
export function parseLine(raw: string, options: ParseLineOptions = {}): LineParseResult {
  const input = raw.trim();
  if (input.length === 0) return { kind: "empty" };

  // ② DSL direct write: `identifier(` — validated later by the DSL planner.
  const call = DSL_CALL.exec(input);
  if (call) {
    return { kind: "dsl", text: input, operator: call[1].toLowerCase() };
  }

  const tokens = input.split(/\s+/);
  const head = tokens[0].toLowerCase();
  const mode = LINE_MODES.find((candidate) => candidate.name === head);
  if (mode) {
    const value = tokens[1]?.toLowerCase();
    if (!value) {
      if (mode.toggleCommand) {
        return { kind: "dispatch", commandId: mode.toggleCommand, echo: input };
      }
      return {
        kind: "error",
        messageKey: "cmd.line.paramPrompt",
        vars: { params: `${mode.name} ${(mode.values ?? []).join(" | ")}` },
        raw: input,
      };
    }
    if (mode.values && !mode.values.includes(value)) {
      return {
        kind: "error",
        messageKey: "cmd.line.paramPrompt",
        vars: { params: `${mode.name} ${mode.values.join(" | ")}` },
        raw: input,
      };
    }
    const commandId = mode.commandFor?.(value);
    if (!commandId) {
      return { kind: "error", messageKey: "cmd.line.unknownCommand", vars: { name: input }, raw: input };
    }
    return { kind: "dispatch", commandId, echo: input };
  }

  // ① Bare command: exact id, then alias (single token only).
  if (tokens.length === 1) {
    const product = options.aliases?.[head];
    if (product) return { kind: "dispatch", commandId: product, echo: input };
    if (options.commandIds?.includes(head)) {
      return { kind: "dispatch", commandId: head, echo: input };
    }
  }

  return {
    kind: "error",
    messageKey: "cmd.line.unknownCommand",
    vars: { name: input.length > 48 ? `${input.slice(0, 47)}…` : input },
    raw: input,
  };
}

/* ==========================================================================
 * Tab completion
 * ========================================================================== */

/** Data the completion needs (assembled from the registry + DSL table). */
export interface LineCompletionData {
  /** Mode command names (`style`, `section`, …). */
  readonly modeNames: readonly string[];
  /** Command ids + aliases accepted as a bare first token. */
  readonly commandTokens: readonly string[];
  /** Real DSL operator names. */
  readonly dslOperators: readonly string[];
  /** Parameter names of one operator (for `fillet(radius` completion). */
  readonly paramsForOperator: (operator: string) => readonly string[];
}

/** Completion result: full replacement lines + a stable cycling context. */
export interface LineCompletionResult {
  /** Full replacement values for the current line (what Tab writes). */
  readonly candidates: readonly string[];
  /** Candidate labels (without the surrounding line) for the status message. */
  readonly labels: readonly string[];
  /** Changes when the completion context changes (Tab then restarts cycling). */
  readonly contextKey: string;
}

const EMPTY_COMPLETION: LineCompletionResult = { candidates: [], labels: [], contextKey: "" };

/** Start index of the token/segment currently being completed. */
function segmentStart(raw: string, dslCall: boolean): number {
  if (dslCall) {
    const lastDelimiter = Math.max(raw.lastIndexOf("("), raw.lastIndexOf(","));
    if (lastDelimiter >= 0) {
      const rest = raw.slice(lastDelimiter + 1);
      const leading = /^\s*/.exec(rest)?.[0].length ?? 0;
      return lastDelimiter + 1 + leading;
    }
  }
  const match = /(\S*)$/.exec(raw);
  return match ? raw.length - match[1].length : raw.length;
}

/**
 * Compute Tab completions for the line:
 *  - `fillet(` / `fillet(rad` → parameter names of the operator,
 *  - `section ` / `section o` → mode values,
 *  - `` / `fi` → mode names + command tokens + DSL operators (an operator is
 *    completed with its opening parenthesis so the user can keep typing).
 */
export function getLineCompletions(raw: string, data: LineCompletionData): LineCompletionResult {
  const input = raw;
  const trimmed = input.trim();
  const callMatch = DSL_CALL.exec(trimmed);
  const dslCall = callMatch !== null;

  // Parameter completion inside an operator call.
  if (dslCall && callMatch) {
    const operator = callMatch[1].toLowerCase();
    const params = data.paramsForOperator(operator);
    if (params.length > 0) {
      const start = segmentStart(input, true);
      const prefix = input.slice(start).trim().toLowerCase();
      const matches = params.filter((param) => param.toLowerCase().startsWith(prefix));
      return {
        candidates: matches.map((param) => `${input.slice(0, start)}${param} = `),
        labels: matches,
        contextKey: `param:${operator}:${prefix}`,
      };
    }
    return EMPTY_COMPLETION;
  }

  const tokens = trimmed.length === 0 ? [] : trimmed.split(/\s+/);
  const endsWithSpace = /\s$/.test(input);

  // Mode value completion: `<mode> <prefix>`.
  if (tokens.length >= 2 || (tokens.length === 1 && endsWithSpace)) {
    const mode = LINE_MODES.find((candidate) => candidate.name === tokens[0]?.toLowerCase());
    if (mode?.values) {
      const start = segmentStart(input, false);
      const prefix = input.slice(start).trim().toLowerCase();
      const matches = mode.values.filter((value) => value.startsWith(prefix));
      return {
        candidates: matches.map((value) => `${input.slice(0, start)}${value}`),
        labels: matches,
        contextKey: `mode:${mode.name}:${prefix}`,
      };
    }
  }

  // First-token completion.
  const start = segmentStart(input, false);
  const prefix = input.slice(start).trim().toLowerCase();
  if (start > 0 && input.slice(0, start).trim().length > 0) return EMPTY_COMPLETION;
  const pool: { readonly value: string; readonly label: string }[] = [
    ...data.modeNames.map((name) => ({ value: name, label: name })),
    ...data.commandTokens.map((token) => ({ value: token, label: token })),
    ...data.dslOperators.map((operator) => ({ value: `${operator}(`, label: operator })),
  ];
  const seen = new Set<string>();
  const matches = pool.filter((entry) => {
    if (seen.has(entry.label)) return false;
    if (!entry.label.toLowerCase().startsWith(prefix)) return false;
    seen.add(entry.label);
    return true;
  });
  return {
    candidates: matches.map((entry) => `${input.slice(0, start)}${entry.value}`),
    labels: matches.map((entry) => entry.label),
    contextKey: `token:${prefix}`,
  };
}
