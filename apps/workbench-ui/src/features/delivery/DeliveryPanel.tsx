/**
 * AETHER-CAD · DeliveryPanel (WP-G6)
 * ============================================================================
 * The industrial export centre. Every enabled button is backed by a measured
 * probe; every disabled button shows the kernel's own reason (never a silent
 * 501 discovered after the click):
 *
 *  - availability matrix: probed on mount and on geometry change (STEP/STL are
 *    always deliverable; IGES/HLR/drawing channels are analytic-only → shown as
 *    "unsupported (reason)" for OCCT-owned handles),
 *  - a refusal learned at export time disables that format for the session,
 *  - receipts display filename, byte count, **measured** schema, channel and
 *    duration; a requested-AP242 vs measured-schema mismatch is labelled,
 *  - the AP242 switch is the real `use_ap242` request field; no precision
 *    control is offered because the tool's inputSchema declares none.
 * ============================================================================
 */

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Download, RefreshCw } from "lucide-react";
import {
  Badge,
  Button,
  Checkbox,
  ErrorState,
  Field,
  IconButton,
  SkeletonText,
  StatusPill,
  useToast,
} from "../../components/primitives";
import { cn } from "../../components/primitives/cn";
import {
  AetherError,
  describeAetherError,
  normalizeAetherError,
  statusKindForAetherError,
} from "../../api/errors";
import { createAetherApi, sanitizePartName, type AetherApi } from "../../api/endpoints";
import { createMcpClient, type McpClient, type McpToolDescriptor } from "../../api/mcpClient";
import { STATUS_LABEL_KEYS, type StatusKind } from "../../design/contracts";
import { useT } from "../../i18n";
import { copyTextToClipboard } from "../../lib/clipboard";
import { formatByteSize } from "../../lib/fileDownload";
import { useCadStore } from "../../store/cadStore";
import { recordDiagnostic } from "../diagnostics";
import { useDeliveryMessages, type DeliveryMessageKey } from "./messages";
import { executeDeliveryExport, isAp242Schema } from "./exportKind";
import { EXPORT_BUNDLE_TOOL, probeDelivery, type ExportBundlePayload } from "./probe";
import {
  canReuseProbe,
  MAX_DELIVERY_RECEIPTS,
  useDeliveryCapabilityStore,
} from "./deliveryCapabilityStore";
import {
  DELIVERY_KINDS,
  DELIVERY_META,
  type AvailabilityEntry,
  type DeliveryAvailability,
  type DeliveryKind,
  type ExportReceipt,
  type ProbeBlocker,
} from "./types";

/** Props of {@link DeliveryPanel}. */
/** Kinds whose payload is an SVG document the panel can preview directly. */
const PREVIEWABLE_KINDS: ReadonlySet<DeliveryKind> = new Set<DeliveryKind>(["hlr_svg", "drawing_svg"]);

export interface DeliveryPanelProps {
  /** Injected HTTP client (tests / embedders); defaults to the connected kernel. */
  readonly api?: AetherApi;
  /** Injected MCP client (tests / embedders); defaults to the connected kernel. */
  readonly mcp?: McpClient;
  readonly className?: string;
}

const KIND_LABEL_KEY: Readonly<Record<DeliveryKind, DeliveryMessageKey>> = {
  stp: "delivery.kind.stp",
  igs: "delivery.kind.igs",
  stl: "delivery.kind.stl",
  drawing_dxf: "delivery.kind.drawing_dxf",
  drawing_svg: "delivery.kind.drawing_svg",
  hlr_svg: "delivery.kind.hlr_svg",
  hlr_dxf: "delivery.kind.hlr_dxf",
  drawing_summary: "delivery.kind.drawing_summary",
};

const KIND_DESC_KEY: Readonly<Record<DeliveryKind, DeliveryMessageKey>> = {
  stp: "delivery.kindDesc.stp",
  igs: "delivery.kindDesc.igs",
  stl: "delivery.kindDesc.stl",
  drawing_dxf: "delivery.kindDesc.drawing_dxf",
  drawing_svg: "delivery.kindDesc.drawing_svg",
  hlr_svg: "delivery.kindDesc.hlr_svg",
  hlr_dxf: "delivery.kindDesc.hlr_dxf",
  drawing_summary: "delivery.kindDesc.drawing_summary",
};

function formatClock(timestamp: number | null): string {
  if (timestamp === null) return "—";
  try {
    return new Date(timestamp).toLocaleTimeString();
  } catch {
    return "—";
  }
}

function entryReason(
  t: ReturnType<typeof useDeliveryMessages>,
  entry: AvailabilityEntry | undefined
): { reason: string | null; hint: string | null; localKey: DeliveryMessageKey | null } {
  if (!entry) return { reason: null, hint: null, localKey: "delivery.unknown.channel" };
  if (entry.localReasonKey) return { reason: null, hint: null, localKey: entry.localReasonKey };
  return { reason: entry.kernelReason ?? null, hint: entry.hint ?? null, localKey: null };
}

function receiptPayload(receipt: ExportReceipt): Record<string, unknown> {
  return {
    kind: receipt.kind,
    filename: receipt.filename,
    bytes: receipt.bytes,
    schema: receipt.schema,
    schemaError: receipt.schemaError,
    channel: receipt.channel,
    durationMs: Number(receipt.durationMs.toFixed(1)),
    requestedAp242: receipt.requestedAp242,
    source: receipt.source,
    warning: receipt.warning,
    pmiEntityCount: receipt.pmiEntityCount,
    downloaded: receipt.downloaded,
  };
}

/** The export centre: measured availability + receipts + honest parameters. */
export function DeliveryPanel({ api, mcp, className }: DeliveryPanelProps) {
  const t = useDeliveryMessages();
  const globalT = useT();
  const { toast } = useToast();
  const backendUrl = useCadStore((state) => state.backendUrl);
  const mockMode = useCadStore((state) => state.mockMode);
  const geometryRevision = useCadStore((state) => state.geometryRevision);

  const apiClient = useMemo(() => api ?? createAetherApi({ baseUrl: backendUrl }), [api, backendUrl]);
  const mcpClient = useMemo(() => mcp ?? createMcpClient({ baseUrl: backendUrl }), [mcp, backendUrl]);

  const mode = useDeliveryCapabilityStore((state) => state.mode);
  const signature = useDeliveryCapabilityStore((state) => state.signature);
  const availability = useDeliveryCapabilityStore((state) => state.availability);
  const evidence = useDeliveryCapabilityStore((state) => state.evidence);
  const blocker = useDeliveryCapabilityStore((state) => state.blocker);
  const probeError = useDeliveryCapabilityStore((state) => state.error);
  const probedAt = useDeliveryCapabilityStore((state) => state.probedAt);
  const receipts = useDeliveryCapabilityStore((state) => state.receipts);

  const [partName, setPartName] = useState("AetherPart");
  const [ap242, setAp242] = useState(true);
  const [probeToken, setProbeToken] = useState(0);
  const [busyKind, setBusyKind] = useState<DeliveryKind | null>(null);
  const [exportError, setExportError] = useState<AetherError | null>(null);
  const [lastExportKind, setLastExportKind] = useState<DeliveryKind | null>(null);
  const [exportTool, setExportTool] = useState<McpToolDescriptor | null>(null);
  const [exportToolError, setExportToolError] = useState<string | null>(null);
  const [copyState, setCopyState] = useState<"idle" | "copied" | "failed">("idle");
  /** Drawing preview (G6 review P1-3): the kernel's own SVG bytes, rendered as an
   * image data-URI (never injected as HTML). */
  const [preview, setPreview] = useState<{
    readonly kind: DeliveryKind;
    readonly content: string | null;
    readonly error: string | null;
    readonly busy: boolean;
  } | null>(null);
  const mountedAt = useRef<number>(Date.now());

  const probeSignature = `${geometryRevision}|${mockMode ? 1 : 0}|${ap242 ? 1 : 0}`;

  useEffect(() => {
    let cancelled = false;
    const state = useDeliveryCapabilityStore.getState();
    if (canReuseProbe(state, probeSignature)) return;
    state.begin(probeSignature, geometryRevision);
    void (async () => {
      try {
        const outcome = await probeDelivery({
          mcp: mcpClient,
          api: apiClient,
          partName,
          ap242,
          mockMode,
        });
        if (cancelled) return;
        useDeliveryCapabilityStore.getState().resolveProbe(probeSignature, geometryRevision, outcome);
        const after = useDeliveryCapabilityStore.getState();
        if (after.mode === "error" && after.error) {
          toast({
            kind: "error",
            title: t("delivery.toast.probeFailed"),
            description: after.error.message,
          });
        } else if (
          after.blocker?.kernelReason &&
          after.blocker.localReasonKey === undefined
        ) {
          toast({
            kind: "warning",
            title: t("delivery.blocked.kernel"),
            description: after.blocker.kernelReason,
          });
        }
      } catch (thrown) {
        if (cancelled) return;
        const error = normalizeAetherError(thrown);
        useDeliveryCapabilityStore.getState().failProbe(probeSignature, geometryRevision, {
          message: error.message,
          detail: error.detail ?? undefined,
        });
        toast({ kind: "error", title: t("delivery.toast.probeFailed"), description: error.message });
      }
    })();
    return () => {
      cancelled = true;
    };
    // The probe reads these values; unrelated renders must not trigger a round trip.
  }, [
    probeSignature,
    probeToken,
    apiClient,
    mcpClient,
    geometryRevision,
    mockMode,
    partName,
    ap242,
    t,
    toast,
  ]);

  // Export tool schema (real `tools/list` entry) — drives the parameter block.
  useEffect(() => {
    let cancelled = false;
    setExportToolError(null);
    void (async () => {
      try {
        const tools = await mcpClient.toolsList();
        if (cancelled) return;
        const descriptor = tools.find((tool) => tool.name === EXPORT_BUNDLE_TOOL) ?? null;
        setExportTool(descriptor);
        if (!descriptor) setExportToolError(t("delivery.params.toolSchemaUnavailable"));
      } catch (thrown) {
        if (cancelled) return;
        setExportTool(null);
        setExportToolError(normalizeAetherError(thrown).message);
      }
    })();
    return () => {
      cancelled = true;
    };
    // Schema is static per server session; no need to re-fetch on geometry change.
  }, [mcpClient, t]);

  const requestProbe = useCallback(() => {
    useDeliveryCapabilityStore.setState({ signature: null, mode: "idle", error: null });
    setProbeToken((token) => token + 1);
  }, []);

  const handlePreview = useCallback(
    async (kind: DeliveryKind) => {
      if (!PREVIEWABLE_KINDS.has(kind)) return;
      setPreview({ kind, content: null, error: null, busy: true });
      try {
        // Ask the same export route the download uses; the returned bytes are the
        // kernel's SVG, so the preview cannot disagree with the file.
        const file = await apiClient.exportKind(kind as never);
        setPreview({ kind, content: file.content, error: null, busy: false });
      } catch (thrown) {
        const error = normalizeAetherError(thrown);
        setPreview({
          kind,
          content: null,
          error: describeAetherError(error),
          busy: false,
        });
      }
    },
    [apiClient]
  );

  const handleExport = useCallback(
    async (kind: DeliveryKind) => {
      setBusyKind(kind);
      setLastExportKind(kind);
      setExportError(null);
      setCopyState("idle");
      const label = t(KIND_LABEL_KEY[kind]);
      try {
        const receipt = await executeDeliveryExport(kind, {
          api: apiClient,
          mcp: mcpClient,
          partName,
          ap242,
        });
        useDeliveryCapabilityStore.getState().addReceipt(receipt);
        recordDiagnostic({
          source: "export",
          status: "live",
          severity: "info",
          kind: "receipt",
          summary: `${label} · ${receipt.filename} · ${formatByteSize(receipt.bytes)}`,
          detail: [
            `${t("delivery.receipt.schema")}: ${receipt.schema ?? t("delivery.receipt.schemaNone")}`,
            `${t("delivery.receipt.channel")}: ${receipt.channel}`,
            `${t("delivery.receipt.duration")}: ${receipt.durationMs.toFixed(0)} ms`,
          ].join("\n"),
          payload: receiptPayload(receipt),
        });
        const hasCaveat = receipt.warning !== null || receipt.schemaError !== null;
        toast({
          kind: hasCaveat ? "warning" : "success",
          title: t("delivery.toast.success"),
          description: receipt.filename,
        });
      } catch (thrown) {
        const error = normalizeAetherError(thrown);
        if (error.kind === "refused") {
          const entry: AvailabilityEntry = {
            status: "refused",
            kernelReason: error.reason ?? error.message,
            ...(error.hint ? { hint: error.hint } : {}),
          };
          useDeliveryCapabilityStore.getState().markKind(kind, entry);
          recordDiagnostic({
            source: "export",
            status: "refused",
            severity: "warning",
            kind: "refused",
            summary: `${label}: ${entry.kernelReason ?? error.message}`,
            detail: describeAetherError(error),
            payload: { kind, refused: true, reason: entry.kernelReason, hint: entry.hint ?? null },
            retry: () => {
              void handleExport(kind);
            },
          });
          toast({
            kind: "warning",
            title: t("delivery.toast.refused"),
            description: entry.kernelReason ?? error.message,
          });
        } else {
          setExportError(error);
          toast({ kind: "error", title: t("delivery.toast.error"), description: error.message });
        }
      } finally {
        setBusyKind(null);
      }
    },
    [apiClient, mcpClient, partName, ap242, t, toast]
  );

  const handleCopyReceipt = useCallback(
    async (receipt: ExportReceipt) => {
      const ok = await copyTextToClipboard(
        JSON.stringify(receiptPayload(receipt), null, 2)
      );
      setCopyState(ok ? "copied" : "failed");
      toast({
        kind: ok ? "success" : "error",
        title: ok ? t("delivery.receipt.copied") : t("delivery.receipt.copyFailed"),
        description: receipt.filename,
      });
    },
    [t, toast]
  );

  // Status words come from the frozen six-state contract (G0 `STATUS_LABEL_KEYS`),
  // not from a per-panel copy: library-only / absent must read exactly like the
  // rest of the workbench.
  const statusText = (entry: AvailabilityEntry | undefined): string =>
    globalT(STATUS_LABEL_KEYS[entry?.status ?? "unknown"]);

  const summarizedAvailability = (kind: DeliveryKind): AvailabilityEntry | undefined =>
    availability?.[kind];

  const isEnabled = (kind: DeliveryKind): boolean => {
    const entry = summarizedAvailability(kind);
    if (mode === "probing" || busyKind !== null) return false;
    if (!entry || entry.status !== "live") return false;
    return true;
  };

  const blockerText = (current: ProbeBlocker): string => {
    if (current.localReasonKey) return t(current.localReasonKey, current.kernelReason ? { message: current.kernelReason } : undefined);
    return current.kernelReason ?? t("delivery.blocked.kernel");
  };

  const blockedStatus: StatusKind = blocker?.kernelReason && !blocker.localReasonKey ? "refused" : "unknown";
  const cachedProbe = probedAt !== null && probedAt < mountedAt.current;
  const partNameProperty = exportTool?.inputSchema.properties?.part_name;
  const ap242Property = exportTool?.inputSchema.properties?.use_ap242;
  return (
    <div
      data-testid="delivery-panel"
      className={cn("flex h-full min-h-0 flex-col bg-surface-1", className)}
    >
      <div className="flex flex-col gap-1.5 px-5 py-2 hairline-b">
        <div className="flex flex-wrap items-center gap-2">
          <StatusPill
            status={mode === "ready" ? "live" : "unknown"}
            compact
            text={t("delivery.title")}
            detail={probedAt !== null ? t("delivery.probedAt", { time: formatClock(probedAt) }) : undefined}
          />
          <span className="text-caption2 text-ink-3">{`${t("delivery.source.bundle")} · ${t("delivery.source.drawing")}`}</span>
          <span className="flex-1" />
          <IconButton
            icon={RefreshCw}
            label={t("delivery.refresh")}
            size="sm"
            loading={mode === "probing"}
            onClick={requestProbe}
            data-testid="delivery-refresh"
          />
        </div>
        <p className="text-caption2 text-ink-3">
          {cachedProbe ? t("delivery.probe.cached") : t("delivery.sessionMemory")}
        </p>
        <p className="text-caption2 text-ink-3">{t("delivery.legend")}</p>
      </div>

      <div className="min-h-0 flex-1 overflow-auto">
        {mode === "probing" ? (
          <div className="flex flex-col gap-2 p-5" data-testid="delivery-probing">
            <SkeletonText lines={3} />
            <p className="text-footnote text-ink-3">{t("delivery.probing")}</p>
          </div>
        ) : null}

        {mode === "error" && probeError ? (
          <div className="p-5">
            <ErrorState
              title={t("delivery.probe.error.title")}
              description={t("delivery.probe.error.description")}
              details={probeError.detail ?? probeError.message}
              onRetry={requestProbe}
              retryLabel={t("delivery.probe.error.retry")}
            />
          </div>
        ) : null}

        {blocker && mode !== "error" ? (
          <div className="px-5 pt-2" data-testid="delivery-blocker">
            <StatusPill
              status={blockedStatus}
              text={t("delivery.blocked.kernel")}
              detail={blockerText(blocker)}
            />
          </div>
        ) : null}

        <section className="px-5 py-2" aria-label={t("delivery.params.title")}>
          <h3 className="mb-1 text-subhead text-ink">{t("delivery.params.title")}</h3>
          <p className="mb-2 text-caption2 text-ink-3">
            {exportTool ? t("delivery.params.source") : t("delivery.params.toolSchemaUnavailable")}
          </p>
          {exportToolError ? (
            <p className="mb-2 text-caption text-status-orange">{exportToolError}</p>
          ) : null}
          <div className="grid grid-cols-2 gap-2">
            <Field
              label={t("delivery.params.partName")}
              htmlFor="delivery-part-name-input"
              hint={partNameProperty?.description ?? t("delivery.params.partNameHint")}
            >
              <input
                id="delivery-part-name-input"
                type="text"
                value={partName}
                onChange={(event) => setPartName(event.target.value)}
                data-testid="delivery-part-name"
                className={cn(
                  "h-control w-full rounded-control bg-surface-3 px-2",
                  "text-body text-ink placeholder:text-ink-4",
                  "ring-1 ring-inset ring-border focus-visible:outline-2"
                )}
              />
            </Field>
            <div className="flex flex-col gap-1">
              <Checkbox
                checked={ap242}
                onCheckedChange={setAp242}
                label={t("delivery.params.ap242")}
                description={ap242Property?.description ?? t("delivery.params.ap242Hint")}
                data-testid="delivery-ap242"
              />
              <div className="flex flex-col gap-0.5">
                <span className="text-caption text-ink-3">{t("delivery.params.precision")}</span>
                <span className="text-caption2 text-ink-4">
                  {exportTool === null
                    ? t("delivery.params.toolSchemaUnavailable")
                    : exportTool.inputSchema.properties?.precision
                      ? t("delivery.params.precisionUnwired")
                      : t("delivery.params.precisionNotDeclared")}
                </span>
              </div>
            </div>
          </div>
          {evidence ? (
            <p className="mt-2 text-caption2 text-ink-3" data-testid="delivery-evidence">
              {`${t("delivery.receipt.schema")}: ${evidence.schema ?? evidence.schemaError ?? t("delivery.receipt.schemaNone")}`}
            </p>
          ) : null}
        </section>

        <section aria-label={t("delivery.title")} data-testid="delivery-items">
          <ul>
            {DELIVERY_KINDS.map((kind) => {
              const entry = summarizedAvailability(kind);
              const reason = entryReason(t, entry);
              const label = t(KIND_LABEL_KEY[kind]);
              const disabled = !isEnabled(kind);
              const visibleReason =
                reason.localKey !== null
                  ? t(reason.localKey)
                  : reason.reason !== null
                    ? t("delivery.reason.kernel", { reason: reason.reason })
                    : null;
              return (
                <li
                  key={kind}
                  className="flex items-start gap-2 px-5 py-2 hairline-b"
                  data-testid="delivery-item"
                  data-kind={kind}
                  data-status={entry?.status ?? "unknown"}
                  title={visibleReason ?? undefined}
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="text-body text-ink">{label}</span>
                      <StatusPill
                        status={entry?.status ?? "unknown"}
                        compact
                        text={statusText(entry)}
                        detail={visibleReason ?? undefined}
                      />
                      <Badge variant="neutral" size="sm">
                        {DELIVERY_META[kind].channel}
                      </Badge>
                    </div>
                    <p className="mt-0.5 text-caption2 text-ink-3">{t(KIND_DESC_KEY[kind])}</p>
                    {visibleReason ? (
                      <p className="mt-0.5 break-words text-caption text-status-orange">
                        {visibleReason}
                      </p>
                    ) : null}
                    {reason.hint ? (
                      <p className="mt-0.5 break-words text-caption2 text-ink-3">
                        {t("delivery.reason.hint", { hint: reason.hint })}
                      </p>
                    ) : null}
                  </div>
                  {PREVIEWABLE_KINDS.has(kind) ? (
                    <Button
                      size="sm"
                      variant="ghost"
                      disabled={disabled}
                      loading={preview?.kind === kind && preview.busy}
                      onClick={() => void handlePreview(kind)}
                      data-testid={`delivery-preview-${kind}`}
                      title={t("delivery.preview.aria")}
                    >
                      {t("delivery.preview.label")}
                    </Button>
                  ) : null}
                  <Button
                    size="sm"
                    variant={entry?.status === "live" ? "primary" : "secondary"}
                    icon={Download}
                    disabled={disabled}
                    loading={busyKind === kind}
                    onClick={() => void handleExport(kind)}
                    data-testid={`delivery-export-${kind}`}
                  >
                    {busyKind === kind ? t("delivery.item.exporting") : t("delivery.item.export")}
                  </Button>
                </li>
              );
            })}
          </ul>
        </section>

        {preview ? (
          <section className="px-5 py-2" aria-label={t("delivery.preview.label")} data-testid="delivery-preview">
            {preview.error !== null ? (
              <p className="text-caption text-status-orange" data-testid="delivery-preview-error">
                {preview.error}
              </p>
            ) : preview.content !== null ? (
              <>
                <p className="mb-1 text-caption2 text-ink-3">{t("delivery.preview.note")}</p>
                <img
                  data-testid="delivery-preview-image"
                  alt={t("delivery.preview.alt")}
                  className="max-h-[420px] w-full rounded-panel bg-surface-1 p-2 ring-1 ring-inset ring-separator"
                  src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(preview.content)}`}
                />
              </>
            ) : (
              <p className="text-caption text-ink-3" data-testid="delivery-preview-loading">
                {t("delivery.preview.loading")}
              </p>
            )}
          </section>
        ) : null}

        {exportError ? (
          <div className="p-5">
            <ErrorState
              title={t("delivery.error.title")}
              description={t("delivery.error.description")}
              details={describeAetherError(exportError)}
              onRetry={
                lastExportKind
                  ? () => {
                      setExportError(null);
                      void handleExport(lastExportKind);
                    }
                  : undefined
              }
              retryLabel={t("delivery.item.export")}
            />
          </div>
        ) : null}

        <section className="px-5 py-2" aria-label={t("delivery.receipt.title")} data-testid="delivery-receipts">
          <div className="mb-1 flex items-center gap-2">
            <h3 className="text-subhead text-ink">{t("delivery.receipt.title")}</h3>
            <span className="text-caption2 text-ink-3">
              {t("delivery.receipt.history", { count: receipts.length })}
            </span>
          </div>
          {receipts.length === 0 ? (
            <p className="text-caption text-ink-3">{t("delivery.receipt.empty")}</p>
          ) : (
            <ul className="flex flex-col gap-2">
              {receipts.slice(0, 3).map((receipt) => {
                const measuredSchema = receipt.schema;
                return (
                  <li
                    key={receipt.id}
                    className="rounded-card bg-surface-2 p-2 ring-1 ring-inset ring-separator"
                    data-testid="delivery-receipt"
                  >
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="font-mono text-caption text-ink">{receipt.filename}</span>
                      <StatusPill
                        status={receipt.warning ? "degraded" : "live"}
                        compact
                        text={
                          receipt.warning
                            ? t("delivery.receipt.mismatch")
                            : receipt.schemaError
                              ? t("delivery.receipt.schemaError")
                              : t("delivery.toast.success")
                        }
                        detail={
                          receipt.warning
                            ? t("delivery.receipt.mismatchDetail", {
                                schema: measuredSchema ?? "unknown",
                              })
                            : undefined
                        }
                      />
                      <Badge variant="accent" size="sm">
                        {receipt.source === "mcp"
                          ? t("delivery.receipt.source.mcp")
                          : t("delivery.receipt.source.http")}
                      </Badge>
                      <span className="flex-1" />
                      <IconButton
                        icon={Download}
                        label={t("delivery.receipt.copy")}
                        size="sm"
                        variant="ghost"
                        onClick={() => void handleCopyReceipt(receipt)}
                        data-testid="delivery-receipt-copy"
                      />
                    </div>
                    <dl className="mt-1 grid grid-cols-2 gap-x-3 gap-y-0.5 text-caption">
                      <div className="flex gap-1">
                        <dt className="text-ink-3">{t("delivery.receipt.bytes")}</dt>
                        <dd className="text-ink" data-testid="receipt-bytes">
                          {formatByteSize(receipt.bytes)}
                        </dd>
                      </div>
                      <div className="flex gap-1">
                        <dt className="text-ink-3">{t("delivery.receipt.duration")}</dt>
                        <dd className="text-ink">{`${receipt.durationMs.toFixed(0)} ms`}</dd>
                      </div>
                      <div className="col-span-2 flex gap-1">
                        <dt className="text-ink-3">{t("delivery.receipt.schema")}</dt>
                        <dd className="min-w-0 break-all font-mono text-ink" data-testid="receipt-schema">
                          {receipt.schemaError
                            ? `${t("delivery.receipt.schemaError")} — ${receipt.schemaError}`
                            : measuredSchema ?? t("delivery.receipt.schemaNone")}
                        </dd>
                      </div>
                      <div className="flex gap-1">
                        <dt className="text-ink-3">{t("delivery.receipt.channel")}</dt>
                        <dd className="text-ink">{receipt.channel}</dd>
                      </div>
                      <div className="flex gap-1">
                        <dt className="text-ink-3">{t("delivery.receipt.requested")}</dt>
                        <dd className="text-ink">
                          {receipt.requestedAp242 === null
                            ? t("delivery.receipt.requestedNotApplicable")
                            : receipt.requestedAp242
                              ? t("delivery.receipt.requestedAp242")
                              : "use_ap242=false"}
                        </dd>
                      </div>
                      {receipt.pmiEntityCount !== null ? (
                        <div className="flex gap-1">
                          <dt className="text-ink-3">{t("delivery.receipt.pmi")}</dt>
                          <dd className="text-ink">{receipt.pmiEntityCount}</dd>
                        </div>
                      ) : null}
                      <div className="flex gap-1">
                        <dt className="text-ink-3">{t("delivery.receipt.partName")}</dt>
                        <dd className="text-ink">{receipt.partName}</dd>
                      </div>
                    </dl>
                    {receipt.warning ? (
                      <p className="mt-1 text-caption text-status-orange">
                        {t("delivery.receipt.mismatchDetail", {
                          schema: receipt.schema ?? "unknown",
                        })}
                      </p>
                    ) : null}
                    <p className="mt-1 text-caption2 text-ink-4">
                      {receipt.downloaded
                        ? t("delivery.receipt.downloaded")
                        : t("delivery.receipt.downloadUnavailable")}
                    </p>
                  </li>
                );
              })}
            </ul>
          )}
          {copyState !== "idle" ? (
            <p className="mt-1 text-caption2 text-ink-3">
              {copyState === "copied"
                ? t("delivery.receipt.copied")
                : t("delivery.receipt.copyFailed")}
            </p>
          ) : null}
        </section>
      </div>
    </div>
  );
}

/** Number of receipts the panel keeps (re-exported for tests/integration). */
export { MAX_DELIVERY_RECEIPTS };

/** Convenience alias for the measured schema predicate. */
export { isAp242Schema };

/** Convert a refusal into the availability entry the panel stores. */
export function refusalEntry(error: AetherError): AvailabilityEntry {
  return {
    status: "refused",
    kernelReason: error.reason ?? error.message,
    ...(error.hint ? { hint: error.hint } : {}),
  };
}

/** Four-state mapping of an export/probe error (used by diagnostics & tests). */
export function deliveryErrorStatus(error: AetherError): StatusKind {
  return statusKindForAetherError(error);
}

/** Exported so tests can assert the probe payload shape without the component. */
export type { ExportBundlePayload, DeliveryAvailability, DeliveryKind, ExportReceipt };
