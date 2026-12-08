/**
 * AETHER-CAD · delivery feature barrel (WP-G6)
 *
 * Integration (WP-G7/G1): mount `<DeliveryPanel />` as the body of the "交付 /
 * 导出" dock panel (right inspector slot or bottom drawer per plan §4). It
 * requires the shell's G0 `ToastProvider`. No props are required; pass
 * `api`/`mcp` only to inject a test or alternate transport.
 *
 * The panel uses the connected endpoint from `cadStore.backendUrl` and
 * re-probes automatically when `cadStore.geometryRevision` changes (evaluate /
 * STEP import), so it always reflects the current handle's real capability.
 */
export { DeliveryPanel, deliveryErrorStatus, refusalEntry } from "./DeliveryPanel";
export type { DeliveryPanelProps } from "./DeliveryPanel";
export { executeDeliveryExport, isAp242Schema } from "./exportKind";
export {
  bundleChannelEntry,
  availabilityFromBundle,
  EXPORT_BUNDLE_TOOL,
  probeDelivery,
  probeDrawingChannels,
} from "./probe";
export type {
  DrawingProbeResult,
  ExportBundlePayload,
  ProbeDeliveryOptions,
} from "./probe";
export {
  canReuseProbe,
  MAX_DELIVERY_RECEIPTS,
  useDeliveryCapabilityStore,
} from "./deliveryCapabilityStore";
export type { DeliveryCapabilityState, DeliveryProbeMode } from "./deliveryCapabilityStore";
export {
  DELIVERY_KINDS,
  DELIVERY_META,
  idleAvailability,
} from "./types";
export type {
  AvailabilityEntry,
  DeliveryAvailability,
  DeliveryKind,
  DeliveryKindMeta,
  DeliverySource,
  ExportReceipt,
  ProbeBlocker,
  ProbeEvidence,
  ProbeOutcome,
} from "./types";
export type { DeliveryMessageKey } from "./messages";
