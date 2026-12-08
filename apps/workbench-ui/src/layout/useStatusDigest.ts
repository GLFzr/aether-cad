/**
 * AETHER-CAD · Status-bar digest (WP-G1)
 * ============================================================================
 * The 8 status-bar zones (03 §6.1) derived ONLY from real store state:
 *
 *   S1 backend  ← cadStore.backendStatus / mockMode / backendUrl / lastError
 *   S2 steps    ← cadStore.steps.length + activeStepIndex
 *   S3 unit     ← the UI display unit (mm; no unit setting exists yet)
 *   S4 coords   ← NO SOURCE YET ⇒ "X — Y — Z —" (never a fabricated cursor)
 *   S5 selection← cadStore.selectedFaceIds (faces only; edge selection is not
 *                  wired yet ⇒ "—" for edges, never a made-up 0)
 *   S6 watertight← active step `is_watertight`; no step ⇒ "未知"
 *   S7 warnings ← steps[].healing_warning count; no steps ⇒ "—"
 *   S8 message  ← lastError / meshLoadError / anchorsSyncError / vlmReportMessage
 *                  / mock-loading. Absent ⇒ "—". No "all good" fabrication.
 *
 * Honesty rules (C12, 05 report §0.1): `refused` is never used for shell
 * availability, `unknown` is grey and never green, every zone can render an
 * unknown marker instead of a zero.
 *
 * `deriveStatusDigest` is pure (translator injected) so it is directly unit
 * testable; `useStatusDigest` binds store selectors + i18n.
 * ============================================================================
 */
import { useCadStore, type BackendStatus } from "../store/cadStore";
import { useT } from "../i18n";
import type { StatusKind } from "../design/contracts";
import type { ConstructiveStepSnapshot } from "../types/contracts";
import { useShellText, type ShellTextKey } from "./shellStrings";

/** Translator signatures (injected so the derivation stays pure). */
export type MessageTranslate = (key: string) => string;
export type ShellTranslate = (key: ShellTextKey) => string;

/** Backend pill data (S1 + AppBar). */
export interface BackendDigest {
  /** Four-state honesty vocabulary. */
  readonly status: StatusKind;
  /** Human-readable text; `live` includes the endpoint. */
  readonly text: string;
  /** Optional honest detail (reason / fallback / note). */
  readonly detail?: string;
  /** Raw store value, for `data-*` assertions. */
  readonly raw: BackendStatus;
  /** Endpoint without scheme ("127.0.0.1:7878"). */
  readonly endpoint: string;
  /** No latency measurement exists on the health path ⇒ always "—". */
  readonly latencyText: string;
}

/** Watertightness of the active step. */
export type WatertightState = "true" | "false" | "unknown";

/** One derived status-bar snapshot. */
export interface StatusDigest {
  readonly backend: BackendDigest;
  readonly stepsKnown: boolean;
  readonly stepsText: string;
  readonly unitText: string;
  readonly coordinatesKnown: boolean;
  readonly coordinatesText: string;
  readonly facesCount: number;
  /** Null until edge selection is wired (G3/G5); never fabricated as 0. */
  readonly edgesCount: number | null;
  readonly selectionText: string;
  readonly selectionTitle: string;
  readonly watertight: WatertightState;
  readonly watertightText: string;
  readonly warningsKnown: boolean;
  readonly warningsCount: number | null;
  readonly warningsText: string;
  readonly messageText: string;
  readonly hasMessage: boolean;
  readonly messageIsError: boolean;
}

/** Inputs of {@link deriveStatusDigest} — exactly the store fields it reads. */
export interface StatusDigestInput {
  readonly backendStatus: BackendStatus;
  readonly backendUrl: string;
  readonly mockMode: boolean;
  readonly mockDataReady: boolean;
  readonly steps: readonly ConstructiveStepSnapshot[];
  readonly activeStepIndex: number;
  readonly selectedFaceIds: readonly number[];
  readonly lastError: string | null;
  readonly meshLoadError: string | null;
  readonly anchorsSyncError: string | null;
  readonly vlmReportMessage: string | null;
}

/** Strip the scheme so the 26px bar only shows host:port. */
export function displayEndpoint(backendUrl: string): string {
  return backendUrl.replace(/^https?:\/\//i, "").replace(/\/+$/, "");
}

/** Clamp an index into `[0, length - 1]`, tolerant of empty lists. */
function clampIndex(index: number, length: number): number {
  if (length <= 0) return 0;
  if (!Number.isFinite(index)) return 0;
  return Math.min(length - 1, Math.max(0, Math.trunc(index)));
}

/** Keep long error strings from blowing up the 24px bar (full text in `title`). */
export function summarizeMessage(text: string, max = 64): string {
  const singleLine = text.replace(/\s+/g, " ").trim();
  return singleLine.length > max ? `${singleLine.slice(0, max - 1)}…` : singleLine;
}

/** Map the five raw backend states onto the four honest states. */
function deriveBackend(
  input: StatusDigestInput,
  t: MessageTranslate,
  s: ShellTranslate
): BackendDigest {
  const endpoint = displayEndpoint(input.backendUrl);
  const latencyText = `${s("status.latency")} —`;

  // Mock mode is fabricated data: never green, even though the provider is
  // "working". `unknown` is the grey, non-success state.
  if (input.mockMode) {
    return {
      status: "unknown",
      text: t("status.mock"),
      detail: s("status.mockDetail"),
      raw: input.backendStatus,
      endpoint,
      latencyText,
    };
  }

  switch (input.backendStatus) {
    case "live":
      return {
        status: "live",
        text: `LIVE ${endpoint}`,
        detail: latencyText,
        raw: input.backendStatus,
        endpoint,
        latencyText,
      };
    case "syncing":
      return {
        status: "unknown",
        text: t("status.syncing"),
        raw: input.backendStatus,
        endpoint,
        latencyText,
      };
    case "error":
      return {
        status: "degraded",
        text: s("status.backendError"),
        detail: input.lastError ? summarizeMessage(input.lastError, 48) : undefined,
        raw: input.backendStatus,
        endpoint,
        latencyText,
      };
    case "mock":
      return {
        status: "unknown",
        text: t("status.mock"),
        detail: s("status.mockDetail"),
        raw: input.backendStatus,
        endpoint,
        latencyText,
      };
    case "offline":
    default:
      return {
        status: "unknown",
        text: t("status.offline"),
        raw: input.backendStatus,
        endpoint,
        latencyText,
      };
  }
}

/** Derive the whole status bar from store-shaped input (pure). */
export function deriveStatusDigest(
  input: StatusDigestInput,
  t: MessageTranslate,
  s: ShellTranslate
): StatusDigest {
  const stepCount = input.steps.length;
  const stepsKnown = stepCount > 0;
  const activeIndex = clampIndex(input.activeStepIndex, stepCount);
  const activeStep = stepCount > 0 ? input.steps[activeIndex] : undefined;

  const stepsText = stepsKnown
    ? `${activeIndex + 1}/${stepCount} ${s("status.stepsUnit")}`
    : s("status.stepsUnknown");

  const facesCount = input.selectedFaceIds.length;
  const selectionText = `${facesCount}${s("status.facesUnit")} —${s("status.edgesUnit")}`;

  // Mock data is fabricated: never let it surface as a green "watertight" success.
  const watertight: WatertightState =
    activeStep === undefined || input.mockMode
      ? "unknown"
      : activeStep.is_watertight
        ? "true"
        : "false";
  const watertightText =
    watertight === "unknown"
      ? t("common.unknown")
      : watertight === "true"
        ? t("status.watertight")
        : t("status.notWatertight");

  const warningsCount = stepsKnown
    ? input.steps.filter((step) => step.healing_warning != null).length
    : null;

  // Message priority: fatal/store errors first, then transport fallbacks, then
  // informational output. `null` means genuinely nothing to report.
  const messageSource =
    input.lastError ??
    input.meshLoadError ??
    input.anchorsSyncError ??
    input.vlmReportMessage ??
    (input.mockMode && !input.mockDataReady ? s("status.loadingMock") : null);
  const messageText = messageSource ? summarizeMessage(messageSource) : s("status.noMessage");
  const messageIsError = messageSource === input.lastError && input.lastError != null;

  return {
    backend: deriveBackend(input, t, s),
    stepsKnown,
    stepsText,
    // The global display unit is mm today; there is no unit setting yet, so we
    // report the actual token rather than a configurable-looking value.
    unitText: t("unit.mm"),
    coordinatesKnown: false,
    coordinatesText: "X — Y — Z —",
    facesCount,
    edgesCount: null,
    selectionText,
    selectionTitle: s("status.selectionTitle"),
    watertight,
    watertightText,
    warningsKnown: warningsCount !== null,
    warningsCount,
    warningsText: warningsCount !== null ? String(warningsCount) : "—",
    messageText,
    hasMessage: messageSource !== null,
    messageIsError,
  };
}

/** Live status digest bound to `cadStore` + i18n. */
export function useStatusDigest(): StatusDigest {
  const t = useT();
  const s = useShellText();

  const backendStatus = useCadStore((state) => state.backendStatus);
  const backendUrl = useCadStore((state) => state.backendUrl);
  const mockMode = useCadStore((state) => state.mockMode);
  const mockDataReady = useCadStore((state) => state.mockDataReady);
  const steps = useCadStore((state) => state.steps);
  const activeStepIndex = useCadStore((state) => state.activeStepIndex);
  const selectedFaceIds = useCadStore((state) => state.selectedFaceIds);
  const lastError = useCadStore((state) => state.lastError);
  const meshLoadError = useCadStore((state) => state.meshLoadError);
  const anchorsSyncError = useCadStore((state) => state.anchorsSyncError);
  const vlmReportMessage = useCadStore((state) => state.vlmReportMessage);

  return deriveStatusDigest(
    {
      backendStatus,
      backendUrl,
      mockMode,
      mockDataReady,
      steps,
      activeStepIndex,
      selectedFaceIds,
      lastError,
      meshLoadError,
      anchorsSyncError,
      vlmReportMessage,
    },
    t,
    s
  );
}
