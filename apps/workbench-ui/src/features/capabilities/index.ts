/**
 * AETHER-CAD · capabilities feature barrel (WP-G6)
 *
 * Integration (WP-G7/G1): mount `<CapabilitiesPanel />` as the body of a dock
 * panel (plan §4 IA), e.g. a right/bottom "能力清单" panel registered through
 * G1's `panelApi.ts`. No props are required; pass `api`/`mcp` only to inject a
 * test or alternate transport.
 */
export { CapabilitiesPanel } from "./CapabilitiesPanel";
export type { CapabilitiesPanelProps } from "./CapabilitiesPanel";
export {
  CAPABILITY_CATEGORIES,
  categoryOfTool,
  groupTools,
  parameterRows,
  requiredParameters,
  summarizeDescription,
  toolSearchText,
} from "./grouping";
export type { CapabilityCategory, CapabilityGroup, ToolParameterRow } from "./grouping";
export type { CapabilitiesMessageKey } from "./messages";
