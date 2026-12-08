/**
 * AETHER-CAD · delivery capability store (WP-G6)
 * ============================================================================
 * Session memory of the export availability probe.
 *
 * Why a store and not component state: the honest rule "a format that refused
 * once stays disabled with its reason for the rest of the session" must survive
 * panel remounts, and the probe must not re-run when nothing changed. The key is
 * a signature of everything the probe depends on (geometry revision, mock mode,
 * part name, AP242 request), so:
 *   - geometry change (evaluate / STEP import) → automatic re-probe,
 *   - a refusal learned at export time (`markKind`) → disabled immediately,
 *   - remount within the same signature → reuse (no extra round trip).
 * ============================================================================
 */

import { create } from "zustand";
import type {
  AvailabilityEntry,
  DeliveryAvailability,
  DeliveryKind,
  ExportReceipt,
  ProbeBlocker,
  ProbeEvidence,
} from "./types";
import type { ProbeOutcome } from "./types";

/** How many receipts the panel keeps for the session. */
export const MAX_DELIVERY_RECEIPTS = 8;

/** Probe lifecycle of the panel. */
export type DeliveryProbeMode = "idle" | "probing" | "ready" | "error";

interface DeliveryProbeError {
  readonly message: string;
  readonly detail?: string;
}

/** Store shape. */
export interface DeliveryCapabilityState {
  readonly mode: DeliveryProbeMode;
  /** Signature of the inputs this probe result belongs to. */
  readonly signature: string | null;
  /** `cadStore.geometryRevision` the probe result belongs to. */
  readonly revision: number | null;
  readonly availability: DeliveryAvailability | null;
  readonly evidence: ProbeEvidence | null;
  readonly blocker: ProbeBlocker | null;
  readonly error: DeliveryProbeError | null;
  readonly receipts: readonly ExportReceipt[];
  readonly probedAt: number | null;

  begin: (signature: string, revision: number) => void;
  resolveProbe: (signature: string, revision: number, outcome: ProbeOutcome) => void;
  failProbe: (signature: string, revision: number, error: DeliveryProbeError) => void;
  /** Disable one kind for the session after a measured runtime refusal. */
  markKind: (kind: DeliveryKind, entry: AvailabilityEntry) => void;
  addReceipt: (receipt: ExportReceipt) => void;
  clearReceipts: () => void;
  reset: () => void;
}

const INITIAL = {
  mode: "idle" as const,
  signature: null,
  revision: null,
  availability: null,
  evidence: null,
  blocker: null,
  error: null,
  receipts: [] as readonly ExportReceipt[],
  probedAt: null,
};

/** Session memory of the probe + receipts. */
export const useDeliveryCapabilityStore = create<DeliveryCapabilityState>((set) => ({
  ...INITIAL,

  begin: (signature, revision) =>
    set({
      mode: "probing",
      signature,
      revision,
      error: null,
      blocker: null,
    }),

  resolveProbe: (signature, revision, outcome) => {
    const failed = !outcome.ok && outcome.error !== null;
    set({
      mode: failed ? "error" : "ready",
      signature,
      revision,
      availability: outcome.availability,
      evidence: outcome.evidence,
      blocker: outcome.blocker,
      error:
        failed && outcome.error
          ? { message: outcome.error.message, detail: outcome.error.detail ?? undefined }
          : null,
      probedAt: Date.now(),
    });
  },

  failProbe: (signature, revision, error) =>
    set({
      mode: "error",
      signature,
      revision,
      error,
      blocker: null,
    }),

  markKind: (kind, entry) =>
    set((state) => {
      if (!state.availability) return {};
      return { availability: { ...state.availability, [kind]: entry } };
    }),

  addReceipt: (receipt) =>
    set((state) => ({
      receipts: [receipt, ...state.receipts].slice(0, MAX_DELIVERY_RECEIPTS),
    })),

  clearReceipts: () => set({ receipts: [] }),

  reset: () => set({ ...INITIAL }),
}));

/** True when a probe result for `signature` can be reused without a round trip. */
export function canReuseProbe(
  state: DeliveryCapabilityState,
  signature: string
): boolean {
  if (state.signature !== signature) return false;
  return state.mode === "ready" || state.mode === "probing";
}
