/**
 * AETHER-CAD · diagnostics store (WP-G6)
 * ============================================================================
 * One session-wide log of everything that failed or delivered:
 *
 *  - every `AetherError` produced by the API / MCP layers is recorded here
 *    automatically (the normalizer emits to `subscribeAetherErrors`), so a
 *    failure cannot disappear just because one panel forgot to catch it;
 *  - the export / import features record their refusals and receipts with an
 *    optional **retry action**;
 *  - panels never fabricate entries: a row exists only if a real response or a
 *    real normalized error produced it.
 *
 * Four-state honesty: every entry carries a `StatusKind` (refused/degraded are
 * NOT errors) plus a separate `severity` used for toasts and log filters.
 * ============================================================================
 */

import { create } from "zustand";
import type { StatusKind } from "../../design/contracts";
import {
  describeAetherError,
  normalizeAetherError,
  severityForStatus,
  statusKindForAetherError,
  subscribeAetherErrors,
  type AetherError,
  type AetherErrorKind,
  type AetherErrorSource,
} from "../../api/errors";

/** Where a diagnostic came from. */
export type DiagnosticSource =
  | "api"
  | "mcp"
  | "export"
  | "import"
  | "capabilities"
  | "store"
  | "feature";

/** Toast/filter severity (independent of the four-state badge). */
export type DiagnosticSeverity = "error" | "warning" | "info";

/** What kind of event the entry describes. */
export type DiagnosticEntryKind = AetherErrorKind | "receipt" | "state";

/** Input accepted by {@link useDiagnosticsStore}`.record`. */
export interface DiagnosticEntryInput {
  readonly source: DiagnosticSource;
  readonly status: StatusKind;
  readonly severity: DiagnosticSeverity;
  readonly summary: string;
  readonly detail?: string;
  readonly payload?: unknown;
  readonly kind?: DiagnosticEntryKind;
  /** Optional retry action surfaced in the diagnostics list. */
  readonly retry?: () => void;
  /** Already-localized retry label. */
  readonly retryLabel?: string;
}

/** One recorded diagnostic. */
export interface DiagnosticEntry extends DiagnosticEntryInput {
  readonly id: string;
  /** Epoch milliseconds. */
  readonly at: number;
}

/** Upper bound of retained entries (oldest are dropped first). */
export const MAX_DIAGNOSTIC_ENTRIES = 200;

/** Store shape: append + clear only (entries are immutable records). */
export interface DiagnosticsState {
  readonly entries: readonly DiagnosticEntry[];
  readonly record: (input: DiagnosticEntryInput) => string;
  readonly clear: () => void;
}

let entryCounter = 0;

function nextEntryId(): string {
  entryCounter += 1;
  return `diag-${Date.now().toString(36)}-${entryCounter.toString(36)}`;
}

/** Session-wide diagnostics log. */
export const useDiagnosticsStore = create<DiagnosticsState>((set) => ({
  entries: [],

  record: (input) => {
    const entry: DiagnosticEntry = {
      ...input,
      id: nextEntryId(),
      at: Date.now(),
    };
    set((state) => ({
      entries: [entry, ...state.entries].slice(0, MAX_DIAGNOSTIC_ENTRIES),
    }));
    return entry.id;
  },

  clear: () => set({ entries: [] }),
}));

/** Record one diagnostic entry (callable outside React). */
export function recordDiagnostic(input: DiagnosticEntryInput): string {
  return useDiagnosticsStore.getState().record(input);
}

/** Drop every recorded entry (diagnostics panel "clear"). */
export function clearDiagnostics(): void {
  useDiagnosticsStore.getState().clear();
}

/** Map an {@link AetherErrorSource} onto the diagnostics source family. */
function sourceOfError(error: AetherError): DiagnosticSource {
  const source: AetherErrorSource = error.source;
  if (source === "mcp") return "mcp";
  if (source === "api") return "api";
  return "feature";
}

/** Build the diagnostic input for one normalized error. */
export function diagnosticFromAetherError(error: AetherError): DiagnosticEntryInput {
  const status = statusKindForAetherError(error);
  const isRefusal = status === "refused";
  return {
    source: sourceOfError(error),
    status,
    severity: severityForStatus(status),
    summary: isRefusal && error.reason ? error.reason : error.message,
    detail: describeAetherError(error),
    payload: {
      kind: error.kind,
      status: error.status,
      code: error.code,
      path: error.path,
      method: error.method,
      retryable: error.retryable,
      reason: error.reason,
      hint: error.hint,
      data: error.payload,
      aborted: error.aborted,
    },
    kind: error.kind,
  };
}

/**
 * Auto-capture HTTP/MCP failures.
 *
 * Registered at module load: any panel that imports the diagnostics feature gets
 * the aggregation, and panels that only call the clients still produce a row.
 */
subscribeAetherErrors((error) => {
  recordDiagnostic(diagnosticFromAetherError(error));
});

/** Normalize + record a thrown value (for feature code with its own source). */
export function recordAetherErrorAs(
  thrown: unknown,
  source: DiagnosticSource,
  summary?: string
): AetherError {
  const error = normalizeAetherError(thrown);
  const base = diagnosticFromAetherError(error);
  recordDiagnostic({
    ...base,
    source,
    ...(summary ? { summary } : {}),
  });
  return error;
}
