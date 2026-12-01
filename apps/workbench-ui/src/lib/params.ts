import type { PhysicalUnit, UiParameterContract } from "../types/contracts";
import { unitSuffix } from "./format";

/** Number of decimals AetherScript literals use (`120.000mm`). */
export const PARAMETER_LITERAL_DECIMALS = 3;

/** Clamp a value to the contract's [min, max] range. */
export function clampParameterValue(param: UiParameterContract, value: number): number {
  return Math.max(param.min, Math.min(param.max, value));
}

/**
 * Render an AetherScript literal for a parameter (`155.000mm`).
 * Only single-literal parameters are supported — the same restriction the
 * mock regex parser applies — which is enforced through the contract's
 * `mutability_kind` and `literal_span`.
 */
export function formatParameterLiteral(value: number, unit: PhysicalUnit): string {
  return `${value.toFixed(PARAMETER_LITERAL_DECIMALS)}${unitSuffix(unit)}`;
}

/**
 * Rewrite the literal value of one parameter inside the AetherScript source
 * using the byte span supplied by the parameter contract (mock regex parser or
 * the Rust `aether_inspect_ast_and_params` tool). The value is clamped to the
 * declared range first so the UI can never emit an out-of-spec literal.
 */
export function rewriteParamInSource(
  source: string,
  param: UiParameterContract,
  newValue: number
): string {
  const { start_byte: startByte, end_byte: endByte } = param.literal_span;
  if (!Number.isInteger(startByte) || !Number.isInteger(endByte)) {
    throw new Error(`Parameter '${param.name}' has a non-integer literal span.`);
  }
  if (startByte < 0 || endByte > source.length || endByte <= startByte) {
    throw new Error(
      `Parameter '${param.name}' literal span [${startByte}, ${endByte}) is outside the source (${source.length} bytes).`
    );
  }
  const clamped = clampParameterValue(param, newValue);
  const replacement = formatParameterLiteral(clamped, param.unit);
  return source.slice(0, startByte) + replacement + source.slice(endByte);
}
