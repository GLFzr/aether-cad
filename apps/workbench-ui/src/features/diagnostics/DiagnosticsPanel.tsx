/**
 * AETHER-CAD · DiagnosticsPanel (WP-G6)
 * ============================================================================
 * The single place where the workbench shows what failed and what was refused:
 *
 *  - aggregates `cadStore.lastError`, every API/MCP normalized error (recorded
 *    automatically by `api/errors.ts` → `diagnosticsStore`) and the export /
 *    import refusals + receipts recorded by the delivery/import panels;
 *  - each row carries the four-state badge (live/degraded/refused/unknown) and
 *    the raw payload (truncated) with copy + retry actions where a retry exists;
 *  - a visible honesty legend explains the four states (labels come from G0's
 *    `status.*` i18n keys via the frozen `STATUS_LABEL_KEYS`);
 *  - new entries are announced through G0 `useToast` — a `refused` entry is a
 *    warning, never an error toast.
 * ============================================================================
 */

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ChevronDown, ChevronRight, Copy, RefreshCw, Trash2 } from "lucide-react";
import {
  Badge,
  Button,
  EmptyState,
  Icon,
  IconButton,
  StatusPill,
  useToast,
} from "../../components/primitives";
import { cn } from "../../components/primitives/cn";
import { STATUS_KINDS, STATUS_LABEL_KEYS, type StatusKind } from "../../design/contracts";
import { useT } from "../../i18n";
import { copyTextToClipboard } from "../../lib/clipboard";
import { safeJsonStringify } from "../../api/errors";
import { useCadStore } from "../../store/cadStore";
import {
  clearDiagnostics,
  useDiagnosticsStore,
  type DiagnosticEntry,
  type DiagnosticSource,
} from "./diagnosticsStore";
import { useDiagnosticMessages, type DiagnosticsMessageKey } from "./messages";

/** Props of {@link DiagnosticsPanel}. */
export interface DiagnosticsPanelProps {
  readonly className?: string;
}

const SOURCE_LABEL_KEY: Readonly<Record<DiagnosticSource, DiagnosticsMessageKey>> = {
  api: "diagnostics.source.api",
  mcp: "diagnostics.source.mcp",
  export: "diagnostics.source.export",
  import: "diagnostics.source.import",
  capabilities: "diagnostics.source.capabilities",
  store: "diagnostics.source.store",
  feature: "diagnostics.source.feature",
};

const PAYLOAD_LIMIT = 4000;

function formatTime(timestamp: number): string {
  try {
    return new Date(timestamp).toLocaleTimeString();
  } catch {
    return "—";
  }
}

function truncate(text: string, limit: number): { text: string; truncated: boolean } {
  if (text.length <= limit) return { text, truncated: false };
  return { text: `${text.slice(0, limit)}…`, truncated: true };
}

function toastKindFor(entry: DiagnosticEntry): "error" | "warning" | "info" | "success" {
  if (entry.kind === "receipt") {
    return entry.status === "degraded" ? "warning" : "success";
  }
  if (entry.status === "refused" || entry.status === "degraded") return "warning";
  if (entry.severity === "error") return "error";
  return "info";
}

function toastTitleKey(entry: DiagnosticEntry): DiagnosticsMessageKey {
  if (entry.kind === "receipt") return "diagnostics.toast.newReceipt";
  if (entry.status === "refused") return "diagnostics.toast.newRefused";
  if (entry.status === "degraded") return "diagnostics.toast.newDegraded";
  if (entry.severity === "error") return "diagnostics.toast.newError";
  return "diagnostics.toast.newInfo";
}

/** Aggregated, honest diagnostics surface. */
export function DiagnosticsPanel({ className }: DiagnosticsPanelProps) {
  const t = useDiagnosticMessages();
  const globalT = useT();
  const { toast } = useToast();

  const storeEntries = useDiagnosticsStore((state) => state.entries);
  const lastError = useCadStore((state) => state.lastError);

  const [lastErrorAt, setLastErrorAt] = useState<number | null>(null);
  const [expandedId, setExpandedId] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  useEffect(() => {
    if (lastError === null) {
      setLastErrorAt(null);
      return;
    }
    setLastErrorAt(Date.now());
  }, [lastError]);

  const retryLabel = globalT("common.retry");

  const entries = useMemo<DiagnosticEntry[]>(() => {
    const merged: DiagnosticEntry[] = [...storeEntries];
    if (lastError !== null && lastErrorAt !== null) {
      merged.push({
        id: "store:lastError",
        at: lastErrorAt,
        source: "store",
        status: "unknown",
        severity: "error",
        summary: lastError,
        detail: lastError,
        kind: "state",
        retry: () => {
          void useCadStore.getState().syncWithBackend();
        },
        retryLabel,
      });
    }
    return merged.sort((left, right) => right.at - left.at);
  }, [storeEntries, lastError, lastErrorAt, retryLabel]);

  // New-entry toasts: the entries visible at mount are historical, not "new".
  const seenIds = useRef<Set<string>>(new Set());
  const initialised = useRef(false);
  useEffect(() => {
    if (!initialised.current) {
      initialised.current = true;
      for (const entry of entries) seenIds.current.add(entry.id);
      return;
    }
    const fresh = entries.filter((entry) => !seenIds.current.has(entry.id));
    for (const entry of fresh) {
      seenIds.current.add(entry.id);
      toast({
        kind: toastKindFor(entry),
        title: t(toastTitleKey(entry)),
        description: truncate(entry.summary, 160).text,
        durationMs: entry.severity === "error" ? 0 : 5200,
      });
    }
  }, [entries, t, toast]);

  const handleCopy = useCallback(
    async (entry: DiagnosticEntry) => {
      const payload = truncate(
        JSON.stringify(
          {
            summary: entry.summary,
            status: entry.status,
            severity: entry.severity,
            source: entry.source,
            kind: entry.kind ?? null,
            at: new Date(entry.at).toISOString(),
            detail: entry.detail ?? null,
            payload: entry.payload ?? null,
          },
          null,
          2
        ),
        PAYLOAD_LIMIT * 4
      );
      const ok = await copyTextToClipboard(payload.text);
      setCopiedId(ok ? entry.id : null);
      toast({
        kind: ok ? "success" : "error",
        title: ok ? t("diagnostics.copied") : t("diagnostics.copyFailed"),
        description: entry.summary,
      });
    },
    [t, toast]
  );

  const handleRetry = useCallback(
    (entry: DiagnosticEntry) => {
      if (!entry.retry) return;
      try {
        entry.retry();
        toast({
          kind: "info",
          title: t("diagnostics.retryTriggered"),
          description: entry.summary,
        });
      } catch (thrown) {
        toast({
          kind: "error",
          title: t("diagnostics.toast.newError"),
          description: thrown instanceof Error ? thrown.message : String(thrown),
        });
      }
    },
    [t, toast]
  );

  const statusLabel = (status: StatusKind): string => globalT(STATUS_LABEL_KEYS[status]);

  return (
    <div
      data-testid="diagnostics-panel"
      className={cn("flex h-full min-h-0 flex-col bg-surface-1", className)}
    >
      <div className="flex flex-col gap-1 px-5 py-2 hairline-b">
        <div className="flex items-center gap-2">
          <h2 className="text-headline text-ink">{t("diagnostics.title")}</h2>
          <span className="text-caption2 text-ink-3">
            {t("diagnostics.entries", { count: entries.length })}
          </span>
          <span className="flex-1" />
          <Button
            size="sm"
            variant="ghost"
            icon={Trash2}
            onClick={() => clearDiagnostics()}
            data-testid="diagnostics-clear"
          >
            {t("diagnostics.clear")}
          </Button>
        </div>

        <div className="mt-1 rounded-card bg-surface-2 p-2" data-testid="diagnostics-legend">
          <h3 className="mb-1 text-caption text-ink-2">{t("diagnostics.legend.title")}</h3>
          <ul className="grid grid-cols-2 gap-x-3 gap-y-1">
            {STATUS_KINDS.map((status) => (
              <li key={status} className="flex items-start gap-1.5">
                <StatusPill status={status} compact text={statusLabel(status)} />
                <span className="text-caption2 text-ink-3">
                  {t(`diagnostics.legend.${status}` as DiagnosticsMessageKey)}
                </span>
              </li>
            ))}
          </ul>
        </div>
      </div>

      <div className="min-h-0 flex-1 overflow-auto" data-testid="diagnostics-list">
        {entries.length === 0 ? (
          <EmptyState
            title={t("diagnostics.empty.title")}
            description={t("diagnostics.empty.description")}
            className="py-10"
          />
        ) : (
          <ul>
            {entries.map((entry) => {
              const expanded = expandedId === entry.id;
              const rawPayload =
                entry.payload === undefined
                  ? null
                  : truncate(safeJsonStringify(entry.payload), PAYLOAD_LIMIT);
              return (
                <li
                  key={entry.id}
                  className="hairline-b"
                  data-testid="diagnostic-entry"
                  data-status={entry.status}
                  data-source={entry.source}
                >
                  <div className="flex items-start gap-2 px-5 py-1.5">
                    <time className="w-16 shrink-0 pt-0.5 font-mono text-caption2 text-ink-3">
                      {formatTime(entry.at)}
                    </time>
                    <span className="pt-0.5">
                      <Badge variant="neutral" size="sm">
                        {t(SOURCE_LABEL_KEY[entry.source])}
                      </Badge>
                    </span>
                    <span className="pt-0.5">
                      <StatusPill
                        status={entry.status}
                        compact
                        text={statusLabel(entry.status)}
                      />
                    </span>
                    <button
                      type="button"
                      aria-expanded={expanded}
                      aria-label={expanded ? t("diagnostics.collapse") : t("diagnostics.expand")}
                      onClick={() => setExpandedId(expanded ? null : entry.id)}
                      className="flex min-w-0 flex-1 items-start gap-1 text-left"
                    >
                      <span className="mt-0.5 text-ink-4" aria-hidden="true">
                        <Icon icon={expanded ? ChevronDown : ChevronRight} size={16} />
                      </span>
                      <span className="min-w-0 flex-1 break-words text-caption text-ink">
                        {entry.summary}
                        {entry.kind ? (
                          <span className="ml-1 text-caption2 text-ink-4">{`[${entry.kind}]`}</span>
                        ) : null}
                      </span>
                    </button>
                  </div>

                  {expanded ? (
                    <div className="flex flex-col gap-1 px-5 pb-2" data-testid="diagnostic-detail">
                      <p className="text-caption text-ink-3">{t("diagnostics.detail.title")}</p>
                      <pre className="max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-control bg-surface-3 p-2 font-mono text-caption2 text-ink-2">
                        {entry.detail ?? entry.summary}
                      </pre>
                      {rawPayload ? (
                        <div>
                          <p className="text-caption text-ink-3">{t("diagnostics.detail.raw")}</p>
                          <pre
                            className="max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-control bg-surface-3 p-2 font-mono text-caption2 text-ink-2"
                            data-testid="diagnostic-payload"
                          >
                            {rawPayload.text}
                          </pre>
                          {rawPayload.truncated ? (
                            <p className="mt-0.5 text-caption2 text-ink-4">
                              {t("diagnostics.detail.truncated", { count: PAYLOAD_LIMIT })}
                            </p>
                          ) : null}
                        </div>
                      ) : null}
                      <div className="flex items-center gap-2">
                        <Button
                          size="sm"
                          variant="secondary"
                          icon={Copy}
                          onClick={() => void handleCopy(entry)}
                          data-testid="diagnostic-copy"
                        >
                          {t("diagnostics.copy")}
                        </Button>
                        {entry.retry ? (
                          <Button
                            size="sm"
                            variant="secondary"
                            icon={RefreshCw}
                            onClick={() => handleRetry(entry)}
                            data-testid="diagnostic-retry"
                          >
                            {entry.retryLabel ?? t("diagnostics.retry")}
                          </Button>
                        ) : null}
                        {copiedId === entry.id ? (
                          <span className="text-caption2 text-ink-3">{t("diagnostics.copied")}</span>
                        ) : null}
                      </div>
                    </div>
                  ) : null}
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </div>
  );
}

/** Re-exported helper for integration code that wants a header count badge. */
export function useDiagnosticsCount(): number {
  return useDiagnosticsStore((state) => state.entries.length);
}
