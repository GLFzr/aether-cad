import { describe, expect, it } from "vitest";

import {
  DSL_OPERATORS,
  DSL_OPERATOR_ALIASES,
  TOKEN_CLASSES,
  tokenize,
  tokenizeLines,
  tokensToText,
  countTokens,
} from "./syntax";

const SAMPLE = [
  '// demo pipeline',
  '@param(group = "Body", min = 10mm, max = 50mm)',
  "param width = 20mm;",
  "let part = box(dx = width) |> fillet(radius = 2mm);",
].join("\n");

function typesOf(source: string): string[] {
  return tokenize(source).map((token) => token.type);
}

describe("syntax tokenizer · lexical classes", () => {
  it("classifies keywords, annotations, operators, numbers, units, strings, comments", () => {
    const types = typesOf(SAMPLE);
    expect(types).toContain("comment");
    expect(types).toContain("annotation");
    expect(types).toContain("keyword");
    expect(types).toContain("operator");
    expect(types).toContain("number");
    expect(types).toContain("unit");
    expect(types).toContain("string");
    expect(types).toContain("punct");
  });

  it("classifies selector functions, predicates and axes", () => {
    const tokens = tokenize("let a = box() |> fillet(target = edges(convex && axis_max(+Z)));");
    const values = tokens.map((token) => token.value);
    const types = new Map(tokens.map((token) => [token.value, token.type]));
    expect(types.get("edges")).toBe("selectorFunc");
    expect(types.get("convex")).toBe("selector");
    expect(types.get("axis_max")).toBe("selector");
    expect(types.get("+Z")).toBe("axis");
    expect(values).toContain("&&");
    expect(tokens.some((token) => token.type === "logical")).toBe(true);
  });

  it("recognises the pipeline operator and every alias as an operator", () => {
    expect(tokenize("a |> b").filter((token) => token.type === "operator").map((t) => t.value)).toEqual(["|>"]);
    for (const alias of DSL_OPERATOR_ALIASES) {
      expect(tokenize(`x = ${alias}();`).some((token) => token.type === "operator" && token.value === alias)).toBe(
        true
      );
    }
  });

  it("covers all 30 canonical kernel operators (05 §3.3)", () => {
    expect(DSL_OPERATORS).toHaveLength(30);
    for (const operator of DSL_OPERATORS) {
      expect(tokenize(`x = ${operator}();`).some((token) => token.type === "operator")).toBe(true);
    }
    // Arbitrary alias collisions are operator-highlighted, not identifiers.
    expect(tokenize("frustum()").some((token) => token.type === "operator")).toBe(true);
  });

  it("keeps a style class for every token type", () => {
    expect(Object.keys(TOKEN_CLASSES).sort()).toEqual(
      [
        "annotation",
        "axis",
        "comment",
        "identifier",
        "invalid",
        "keyword",
        "logical",
        "number",
        "operator",
        "punct",
        "selector",
        "selectorFunc",
        "string",
        "unit",
        "whitespace",
      ].sort()
    );
  });
});

describe("syntax tokenizer · total input handling", () => {
  it("always covers the whole source exactly once", () => {
    const messy = 'let a = box(dx = "unterminated\n@@@ $ \u2192 10mm // c\n  || | >';
    const tokens = tokenize(messy);
    expect(tokensToText(tokens)).toBe(messy);
    expect(tokens.every((token) => token.value.length > 0)).toBe(true);
    expect(tokens.every((token) => token.end > token.start)).toBe(true);
  });

  it("does not throw on empty, garbage or unterminated input", () => {
    const inputs = ["", "   \n\t\n", "@@@", '"', "//", "let", "(((]]]", "\u0000\u0001", "→←"];
    for (const input of inputs) {
      expect(() => tokenize(input)).not.toThrow();
      expect(tokensToText(tokenize(input))).toBe(input);
    }
  });

  it("marks unterminated strings and unknown glyphs as invalid without stopping", () => {
    const tokens = tokenize('x = "abc\ny = $;');
    expect(tokens.some((token) => token.type === "invalid" && token.value === '"abc')).toBe(true);
    expect(tokens.some((token) => token.type === "invalid" && token.value === "$")).toBe(true);
    expect(tokens.some((token) => token.value === "y")).toBe(true);
  });

  it("treats units glued to a number as units, bare words as identifiers", () => {
    const tokens = tokenize("param x = 12.5mm; let m = m;");
    const values = tokens.map((token) => token.value);
    const mmIndex = values.indexOf("mm", values.indexOf("12.5"));
    expect(tokens[mmIndex]?.type).toBe("unit");
    const bareM = tokens.filter((token) => token.value === "m" && token.type === "identifier");
    expect(bareM).toHaveLength(2);
  });

  it("counts tokens of a type", () => {
    const tokens = tokenize("param a = 1mm; param b = 2mm;");
    expect(countTokens(tokens, "keyword")).toBe(2);
    expect(countTokens(tokens, "number")).toBe(2);
  });
});

describe("syntax tokenizer · line projection", () => {
  it("splits tokens per line and preserves each line's text", () => {
    const source = "let a = 1mm;\n\nlet b = 2mm;";
    const lines = tokenizeLines(source);
    expect(lines).toHaveLength(3);
    expect(lines.map((line) => line.line)).toEqual([1, 2, 3]);
    expect(lines[0]?.tokens.map((token) => token.value).join("")).toBe(lines[0]?.text);
    expect(lines[1]?.tokens).toHaveLength(0);
    expect(lines[2]?.tokens.map((token) => token.value).join("")).toBe("let b = 2mm;");
    // Token tier is preserved after splitting.
    expect(lines[2]?.tokens.some((token) => token.type === "operator")).toBe(false);
    expect(lines[2]?.tokens.some((token) => token.type === "keyword")).toBe(true);
  });
});
