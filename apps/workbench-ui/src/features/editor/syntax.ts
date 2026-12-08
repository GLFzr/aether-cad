/**
 * AETHER-CAD · WP-G4 · Lightweight AetherScript tokenizer
 * ============================================================================
 * No editor dependency is allowed (no Monaco / CodeMirror / Prism — the offline
 * pnpm store cannot resolve them and the single-chunk budget forbids it), so
 * highlighting is a hand-written tokenizer plus a `<pre>` layer behind the
 * `<textarea>`.
 *
 * Design rules:
 *  - **Total**: any input produces a token list; no input throws. Unknown
 *    characters become `invalid` tokens (rendered red) but tokens always cover
 *    the whole source (`concat(values) === source`), which keeps the overlay
 *    aligned with the textarea.
 *  - **Line-safe**: comments/strings never span a newline (the grammar does not
 *    allow it either), so highlighting one line can never corrupt the next.
 *  - Operator names come from the kernel capability matrix §3.3 (30 canonical
 *    operators + 6 aliases). The list is frozen data, not a parser.
 */
import type { LucideIcon } from "lucide-react";

/** Lexical classes the highlighter distinguishes. */
export type TokenType =
  | "keyword"
  | "annotation"
  | "operator"
  | "selectorFunc"
  | "selector"
  | "axis"
  | "number"
  | "unit"
  | "string"
  | "comment"
  | "logical"
  | "punct"
  | "identifier"
  | "invalid"
  | "whitespace";

/** One token with absolute half-open `[start, end)` offsets. */
export interface Token {
  readonly type: TokenType;
  readonly start: number;
  readonly end: number;
  readonly value: string;
}

/** One rendered source line (1-based) with its absolute-offset tokens. */
export interface TokenLine {
  readonly line: number;
  readonly text: string;
  readonly tokens: Token[];
}

/** Top-level DSL keywords (`crates/aether-lang/src/parser.rs:131-415`). */
export const DSL_KEYWORDS: readonly string[] = [
  "let",
  "param",
  "sketch",
  "surface",
  "part",
  "mate",
] as const;

/** `@`-annotations the parser understands (also `@datum`, `@geometric_tolerance`). */
export const DSL_ANNOTATIONS: readonly string[] = [
  "@param",
  "@datum",
  "@geometric_tolerance",
] as const;

/**
 * The **30 canonical** operators from 05_kernel_capability_matrix.md §3.3
 * (`sweep_profile` is the explicit-path sweep referenced in §3.8 and exists in
 * `aether-lang/src/evaluator.rs:2653`).
 */
export const DSL_OPERATORS: readonly string[] = [
  "box",
  "extrude",
  "revolve",
  "sweep",
  "cylinder",
  "sphere",
  "cone",
  "torus",
  "nurbs_patch",
  "nurbs_surface",
  "gear",
  "helix",
  "thread",
  "boolean_union",
  "boolean_intersect",
  "boolean_subtract",
  "drill_hole",
  "counterbore",
  "pattern_circular",
  "linear_pattern",
  "mirror",
  "translate",
  "rotate",
  "scale",
  "rib",
  "fillet",
  "chamfer",
  "shell",
  "loft_g3",
  "sweep_profile",
] as const;

/** Aliases accepted by the parser for the operators above (05 §3.3). */
export const DSL_OPERATOR_ALIASES: readonly string[] = [
  "frustum",
  "involute_gear",
  "helical_sweep",
  "metric_thread",
  "hole_wizard",
  "blend_surface",
] as const;

const OPERATOR_SET: ReadonlySet<string> = new Set([
  ...DSL_OPERATORS,
  ...DSL_OPERATOR_ALIASES,
]);
const KEYWORD_SET: ReadonlySet<string> = new Set(DSL_KEYWORDS);
const ANNOTATION_SET: ReadonlySet<string> = new Set(DSL_ANNOTATIONS);

/** Zero-TNP selector functions (`faces(...)` / `edges(...)` / `vertices(...)`). */
export const SELECTOR_FUNCTIONS: readonly string[] = ["faces", "edges", "vertices"] as const;

/** Selector predicates from 05 §3.4 (writeable syntax only). */
export const SELECTOR_PREDICATES: readonly string[] = [
  "convex",
  "concave",
  "smooth",
  "plane",
  "cylinder",
  "normal",
  "normal_parallel",
  "axis_max",
  "axis_min",
  "parallel",
  "from_feature",
  "adjacent_to",
  "within_sphere",
  "within_box",
] as const;

const SELECTOR_FUNCTION_SET: ReadonlySet<string> = new Set(SELECTOR_FUNCTIONS);
const SELECTOR_PREDICATE_SET: ReadonlySet<string> = new Set(SELECTOR_PREDICATES);

/** Unit suffixes accepted by the lexer (`crates/aether-lang/src/lexer.rs:299-316`). */
export const DSL_UNITS: readonly string[] = [
  "mm",
  "cm",
  "m",
  "in",
  "deg",
  "rad",
  "N",
  "MPa",
] as const;

const UNIT_SET: ReadonlySet<string> = new Set(DSL_UNITS);

/** Tailwind text classes per token type (token colours only — no hex here). */
export const TOKEN_CLASSES: Readonly<Record<TokenType, string>> = {
  keyword: "text-status-purple",
  annotation: "text-status-purple",
  operator: "text-status-cyan",
  selectorFunc: "text-status-indigo",
  selector: "text-status-indigo",
  axis: "text-status-pink",
  number: "text-status-teal",
  unit: "text-ink-3",
  string: "text-status-green",
  comment: "text-ink-4 italic",
  logical: "text-status-cyan",
  punct: "text-ink-3",
  identifier: "text-ink",
  invalid: "text-status-red underline decoration-wavy",
  whitespace: "",
};

/** Token-type label used by the legend / status bar (not an i18n key). */
export const TOKEN_LEGEND: ReadonlyArray<{ type: TokenType; label: string }> = [
  { type: "keyword", label: "关键字" },
  { type: "operator", label: "算子" },
  { type: "selector", label: "选择器" },
  { type: "number", label: "数值" },
  { type: "unit", label: "单位" },
  { type: "string", label: "字符串" },
  { type: "comment", label: "注释" },
];

/** Optional icon for a legend row (kept out of this module to stay React-free). */
export type LegendIcon = LucideIcon | undefined;

const IDENT_START = /[A-Za-z_]/;
const IDENT_PART = /[A-Za-z0-9_]/;
const DIGIT = /[0-9]/;
const NUMBER_RE = /^(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?/;
const ANNOTATION_RE = /^@[A-Za-z_][A-Za-z0-9_]*/;
const AXIS_RE = /^[+-][XYZ]\b/;

function pushToken(
  tokens: Token[],
  type: TokenType,
  source: string,
  start: number,
  end: number
): void {
  tokens.push({ type, start, end, value: source.slice(start, end) });
}

/** True when `char` can never start a token and must be shown as invalid. */
function isInvalidStart(char: string): boolean {
  // Everything the scanner does not recognise ends up here (e.g. `$`, `？`, `\`).
  return !/[\sA-Za-z0-9_@|&!~"+\-*/<>=.,;:()[\]{}%°²³]/.test(char);
}

/**
 * Tokenize the whole source. **Never throws** and always covers every byte
 * (`tokens.map(t => t.value).join("") === source`).
 */
export function tokenize(source: string): Token[] {
  const tokens: Token[] = [];
  let index = 0;

  while (index < source.length) {
    const rest = source.slice(index);
    const char = source[index] as string;

    // Whitespace (including newlines) — kept so the overlay can rebuild lines.
    if (char === " " || char === "\t" || char === "\n" || char === "\r") {
      let end = index + 1;
      while (end < source.length && /[\s]/.test(source[end] as string)) end += 1;
      pushToken(tokens, "whitespace", source, index, end);
      index = end;
      continue;
    }

    // Comments: `//` up to (but excluding) the newline.
    if (char === "/" && source[index + 1] === "/") {
      const newline = source.indexOf("\n", index);
      const end = newline === -1 ? source.length : newline;
      pushToken(tokens, "comment", source, index, end);
      index = end;
      continue;
    }

    // Strings: `"..."`; unterminated strings stop at the newline (no throw).
    if (char === '"') {
      let end = index + 1;
      let closed = false;
      while (end < source.length) {
        const current = source[end] as string;
        if (current === "\\" && end + 1 < source.length) {
          end += 2;
          continue;
        }
        if (current === '"') {
          end += 1;
          closed = true;
          break;
        }
        if (current === "\n") break;
        end += 1;
      }
      pushToken(tokens, closed ? "string" : "invalid", source, index, end);
      index = end;
      continue;
    }

    // Annotations: `@param`, `@datum`, `@geometric_tolerance`, …
    if (char === "@") {
      const match = ANNOTATION_RE.exec(rest);
      if (match) {
        const value = match[0];
        pushToken(
          tokens,
          ANNOTATION_SET.has(value) ? "annotation" : "keyword",
          source,
          index,
          index + value.length
        );
        index += value.length;
        continue;
      }
      pushToken(tokens, "invalid", source, index, index + 1);
      index += 1;
      continue;
    }

    // Pipeline / operators: `|>`, `&&`, `||`.
    if (char === "|" && source[index + 1] === ">") {
      pushToken(tokens, "operator", source, index, index + 2);
      index += 2;
      continue;
    }
    if (char === "&" && source[index + 1] === "&") {
      pushToken(tokens, "logical", source, index, index + 2);
      index += 2;
      continue;
    }
    if (char === "|" && source[index + 1] === "|") {
      pushToken(tokens, "logical", source, index, index + 2);
      index += 2;
      continue;
    }
    if (char === "!" && source[index + 1] !== "=") {
      pushToken(tokens, "logical", source, index, index + 1);
      index += 1;
      continue;
    }

    // Axes: +Z / -Y (selector predicates).
    if ((char === "+" || char === "-") && /[XYZ]/.test(source[index + 1] ?? "")) {
      const match = AXIS_RE.exec(rest);
      if (match) {
        pushToken(tokens, "axis", source, index, index + match[0].length);
        index += match[0].length;
        continue;
      }
    }

    // Numbers (sign stays a punctuation token; the DSL writes `-12.5mm` rarely).
    if (DIGIT.test(char) || (char === "." && DIGIT.test(source[index + 1] ?? ""))) {
      const match = NUMBER_RE.exec(rest);
      if (match) {
        pushToken(tokens, "number", source, index, index + match[0].length);
        index += match[0].length;
        continue;
      }
    }

    // Words: keywords / operators / selectors / units / identifiers.
    if (IDENT_START.test(char)) {
      let end = index + 1;
      while (end < source.length && IDENT_PART.test(source[end] as string)) end += 1;
      const value = source.slice(index, end);
      let previous: Token | undefined = tokens[tokens.length - 1];
      if (previous?.type === "whitespace") previous = tokens[tokens.length - 2];
      const gluedToNumber =
        previous?.type === "number" && previous.end === index && UNIT_SET.has(value);

      let type: TokenType = "identifier";
      if (gluedToNumber) type = "unit";
      else if (KEYWORD_SET.has(value)) type = "keyword";
      else if (OPERATOR_SET.has(value)) type = "operator";
      else if (SELECTOR_FUNCTION_SET.has(value)) type = "selectorFunc";
      else if (SELECTOR_PREDICATE_SET.has(value)) type = "selector";
      else if (UNIT_SET.has(value) && previous?.type === "number") type = "unit";

      pushToken(tokens, type, source, index, end);
      index = end;
      continue;
    }

    // Everything else: single-character punctuation, or an invalid glyph.
    if (isInvalidStart(char)) {
      pushToken(tokens, "invalid", source, index, index + 1);
      index += 1;
      continue;
    }
    pushToken(tokens, "punct", source, index, index + 1);
    index += 1;
  }

  return tokens;
}

/**
 * Tokenize and split the tokens at newline boundaries so each source line can be
 * rendered as its own row in the highlight overlay. Blank lines produce an
 * empty token list and still occupy one entry (the overlay needs the height).
 */
export function tokenizeLines(source: string): TokenLine[] {
  const textLines = source.split("\n");
  const lines: TokenLine[] = textLines.map((text, index) => ({
    line: index + 1,
    text,
    tokens: [],
  }));
  const mutable = lines as Array<{ line: number; text: string; tokens: Token[] }>;
  const tokens = tokenize(source);

  let lineIndex = 0;
  for (const token of tokens) {
    let cursor = token.start;
    while (cursor < token.end) {
      const newline = source.indexOf("\n", cursor);
      const segmentEnd = newline === -1 || newline >= token.end ? token.end : newline;
      const target = mutable[lineIndex];
      if (target && segmentEnd > cursor) {
        target.tokens.push({
          type: token.type,
          start: cursor,
          end: segmentEnd,
          value: source.slice(cursor, segmentEnd),
        });
      }
      if (segmentEnd < token.end) {
        lineIndex += 1;
        cursor = segmentEnd + 1;
      } else {
        break;
      }
    }
  }

  return lines;
}

/** Rebuild the source from a token list (coverage invariant used by tests). */
export function tokensToText(tokens: readonly Token[]): string {
  return tokens.map((token) => token.value).join("");
}

/** Count real tokens of one type (used by the parser-status footer). */
export function countTokens(tokens: readonly Token[], type: TokenType): number {
  return tokens.reduce((count, token) => (token.type === type ? count + 1 : count), 0);
}
