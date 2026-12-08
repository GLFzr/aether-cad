/**
 * AETHER-CAD · Parameter panel barrel (WP-G5)
 * ============================================================================
 * Single import surface for the shell / integration work package:
 *
 *   import { ParamsPanel, paramControlTestId } from "../features/params";
 *
 * The legacy `AutoParamPanel` is intentionally NOT touched or deleted: the Lead
 * decides when the shell swaps it for `<ParamsPanel/>` (plan §6 "有意识改写").
 */
export { ParamsPanel } from "./ParamsPanel";
export type { ParamsPanelProps } from "./ParamsPanel";

export { ParamRow, paramControlTestId, paramPendingTestId } from "./ParamRow";
export type { ParamRowProps } from "./ParamRow";

export { ParamGroup } from "./ParamGroup";
export type { ParamGroupProps } from "./ParamGroup";

export { ParamToolbar } from "./ParamToolbar";
export type { ParamToolbarProps } from "./ParamToolbar";

export { MutabilityBadge } from "./MutabilityBadge";
export type { MutabilityBadgeProps } from "./MutabilityBadge";

export { useParamDraft, PARAM_SLIDER_DEBOUNCE_MS } from "./useParamDraft";
export type { ParamDraftApi, UseParamDraftOptions } from "./useParamDraft";

export {
  filterParameters,
  groupFilteredParameters,
  groupParameters,
  matchesParamQuery,
  summarizeParameters,
} from "./paramsSelectors";
export type { ParamGroupView, ParamSummary } from "./paramsSelectors";
