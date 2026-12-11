/**
 * AETHER-CAD · CapabilitiesPanel (WP-G6)
 * ============================================================================
 * The honest "what can the kernel do" surface:
 *
 *  - the inventory is fetched at runtime (`initialize` + `tools/list`) from
 *    `/api/mcp`; there is NO hardcoded fallback list, and a failed fetch shows
 *    an ErrorState with retry;
 *  - build information comes from `/api/health` (`status` + `kernel` only). The
 *    static build-semantics note is labelled as static and never claims the
 *    running build — /api/health does not expose a build type;
 *  - every row shows the server's own name/description and the required
 *    parameters declared by its `inputSchema` (read-only parameter table);
 *  - each tool is `unknown` at runtime (declared by tools/list, not invoked),
 *    rendered as the grey four-state pill — never as green "live".
 *
 * Search + facet filtering operate on the live list; unknown future tools are
 * classified by keyword and stay visible (see grouping.ts).
 * ============================================================================
 */

import { useEffect, useMemo, useState } from "react";
import { ChevronDown, ChevronRight, RefreshCw, Search } from "lucide-react";
import {
  Badge,
  ErrorState,
  Icon,
  IconButton,
  SkeletonText,
  StatusPill,
  Table,
  ToggleButton,
  type TableColumn,
} from "../../components/primitives";
import { cn } from "../../components/primitives/cn";
import { normalizeAetherError } from "../../api/errors";
import { STATUS_LABEL_KEYS } from "../../design/contracts";
import { useT } from "../../i18n";
import { createMcpClient, type McpInitializeResult, type McpToolDescriptor } from "../../api/mcpClient";
import { createAetherApi } from "../../api/endpoints";
import { useCadStore } from "../../store/cadStore";
import {
  CAPABILITY_BOUNDARIES,
  CAPABILITY_CATEGORIES,
  categoryOfTool,
  groupTools,
  parameterRows,
  requiredParameters,
  summarizeDescription,
  toolSearchText,
  type CapabilityCategory,
  type ToolParameterRow,
} from "./grouping";
import { useCapabilityMessages } from "./messages";

/** Props of {@link CapabilitiesPanel}. */
export interface CapabilitiesPanelProps {
  /** Injected API client (tests / embedders); defaults to the connected kernel. */
  readonly api?: ReturnType<typeof createAetherApi>;
  readonly mcp?: ReturnType<typeof createMcpClient>;
  readonly className?: string;
}

type Phase = "loading" | "ready" | "error";
type CategoryFilter = CapabilityCategory | "all";

interface LoadError {
  readonly message: string;
  readonly detail?: string;
}

const COLUMN_WIDTHS: Record<string, number> = {
  param: 200,
  type: 96,
  required: 64,
};

/** Runtime capability inventory backed by `POST /api/mcp`. */
export function CapabilitiesPanel({ api, mcp, className }: CapabilitiesPanelProps) {
  const t = useCapabilityMessages();
  const globalT = useT();
  const backendUrl = useCadStore((state) => state.backendUrl);
  const apiClient = useMemo(() => api ?? createAetherApi({ baseUrl: backendUrl }), [api, backendUrl]);
  const mcpClient = useMemo(() => mcp ?? createMcpClient({ baseUrl: backendUrl }), [mcp, backendUrl]);

  const [phase, setPhase] = useState<Phase>("loading");
  const [loadError, setLoadError] = useState<LoadError | null>(null);
  const [handshake, setHandshake] = useState<McpInitializeResult | null>(null);
  const [handshakeError, setHandshakeError] = useState<string | null>(null);
  const [tools, setTools] = useState<readonly McpToolDescriptor[]>([]);
  const [health, setHealth] = useState<{ status: string; kernel: string } | null>(null);
  const [healthError, setHealthError] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState<CategoryFilter>("all");
  const [expandedTool, setExpandedTool] = useState<string | null>(null);
  const [reloadToken, setReloadToken] = useState(0);

  useEffect(() => {
    let cancelled = false;
    setPhase("loading");
    setLoadError(null);

    const load = async (): Promise<void> => {
      const [initResult, toolsResult, healthResult] = await Promise.allSettled([
        mcpClient.initialize(),
        mcpClient.toolsList(),
        apiClient.health(),
      ]);
      if (cancelled) return;

      if (healthResult.status === "fulfilled") {
        setHealth(healthResult.value);
        setHealthError(null);
      } else {
        setHealth(null);
        setHealthError(normalizeAetherError(healthResult.reason).message);
      }

      if (initResult.status === "fulfilled") {
        setHandshake(initResult.value);
        setHandshakeError(null);
      } else {
        setHandshake(null);
        setHandshakeError(normalizeAetherError(initResult.reason).message);
      }

      if (toolsResult.status === "rejected") {
        const error = normalizeAetherError(toolsResult.reason);
        setTools([]);
        setLoadError({ message: error.message, detail: error.detail ?? undefined });
        setPhase("error");
        return;
      }
      setTools(toolsResult.value);
      setPhase("ready");
    };

    void load();
    return () => {
      cancelled = true;
    };
  }, [apiClient, mcpClient, reloadToken]);

  const filteredTools = useMemo(() => {
    const needle = search.trim().toLowerCase();
    return tools.filter((tool) => {
      if (category !== "all" && categoryOfTool(tool.name) !== category) return false;
      if (needle.length === 0) return true;
      return toolSearchText(tool).includes(needle);
    });
  }, [tools, category, search]);

  const groups = useMemo(() => groupTools(filteredTools), [filteredTools]);

  const categoryLabel = (value: CategoryFilter): string =>
    value === "all"
      ? t("capabilities.category.all")
      : t(`capabilities.category.${value}` as Parameters<typeof t>[0]);
  const categoryCount = (value: CapabilityCategory): number =>
    tools.filter((tool) => categoryOfTool(tool.name) === value).length;

  const protocolDetail = handshake
    ? t("capabilities.source.detail", {
        protocol: handshake.protocolVersion,
        server: handshake.serverInfo?.name ?? "unknown",
      })
    : undefined;

  const columns: readonly TableColumn<ToolParameterRow>[] = [
    {
      id: "param",
      header: t("capabilities.column.param"),
      width: COLUMN_WIDTHS.param,
      render: (row) => <span className="font-mono text-caption text-ink">{row.name}</span>,
    },
    {
      id: "type",
      header: t("capabilities.column.type"),
      width: COLUMN_WIDTHS.type,
      render: (row) => <span className="text-caption text-ink-3">{row.type}</span>,
    },
    {
      id: "required",
      header: t("capabilities.column.required"),
      width: COLUMN_WIDTHS.required,
      render: (row) => (
        <span className={row.required ? "text-caption text-status-green" : "text-caption text-ink-4"}>
          {row.required ? t("capabilities.param.yes") : t("capabilities.param.no")}
        </span>
      ),
    },
    {
      id: "description",
      header: t("capabilities.column.description"),
      render: (row) => (
        <span className="text-caption text-ink-3">
          {row.description.length > 0 ? row.description : t("capabilities.param.noDescription")}
        </span>
      ),
    },
  ];

  return (
    <div
      data-testid="capabilities-panel"
      className={cn("flex h-full min-h-0 flex-col bg-surface-1", className)}
    >
      <div className="flex flex-col gap-1.5 px-5 py-2 hairline-b">
        <div className="flex flex-wrap items-center gap-2">
          {phase === "ready" ? (
            <StatusPill status="live" text={t("capabilities.source.live")} detail={protocolDetail} />
          ) : (
            <StatusPill status="unknown" text={t("capabilities.title")} />
          )}
          {phase === "ready" ? (
            <span className="text-caption text-ink-3">
              {t("capabilities.source.count", { count: tools.length })}
            </span>
          ) : null}
          <span className="flex-1" />
          <IconButton
            icon={RefreshCw}
            label={t("capabilities.refresh")}
            size="sm"
            onClick={() => setReloadToken((token) => token + 1)}
            loading={phase === "loading"}
            data-testid="capabilities-refresh"
          />
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <StatusPill
            status={health && health.status === "ok" ? "live" : "unknown"}
            compact
            text={t("capabilities.health.label")}
            detail={
              health
                ? t("capabilities.health.ok", { status: health.status, kernel: health.kernel })
                : healthError ?? t("capabilities.health.failed")
            }
          />
          {handshakeError ? (
            <StatusPill
              status="unknown"
              compact
              text="initialize"
              detail={handshakeError}
            />
          ) : null}
        </div>

        <p className="text-caption2 text-ink-3">{t("capabilities.legend")}</p>
        <p className="rounded-control bg-surface-3 px-2 py-1 text-caption2 text-ink-3">
          {t("capabilities.build.note")}
        </p>
      </div>

      <div className="flex flex-wrap items-center gap-2 px-5 py-2 hairline-b">
        <label className="relative min-w-40 flex-1">
          <span className="sr-only">{t("capabilities.search.label")}</span>
          <Icon
            icon={Search}
            size={16}
            className="pointer-events-none absolute left-2 top-1/2 -translate-y-1/2 text-ink-4"
          />
          <input
            type="search"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder={t("capabilities.search.placeholder")}
            aria-label={t("capabilities.search.label")}
            data-testid="capabilities-search"
            className={cn(
              "h-control w-full rounded-control bg-surface-3 pl-7 pr-2",
              "text-body text-ink placeholder:text-ink-4",
              "ring-1 ring-inset ring-border focus-visible:outline-2"
            )}
          />
        </label>
        <div className="flex flex-wrap items-center gap-0.5" role="group" aria-label={t("capabilities.category.all")}>
          <ToggleButton
            size="sm"
            pressed={category === "all"}
            onPressedChange={() => setCategory("all")}
            label={t("capabilities.category.all")}
          >
            {`${t("capabilities.category.all")} · ${tools.length}`}
          </ToggleButton>
          {CAPABILITY_CATEGORIES.map((value) => (
            <ToggleButton
              key={value}
              size="sm"
              pressed={category === value}
              onPressedChange={() => setCategory(value)}
              label={categoryLabel(value)}
            >
              {`${categoryLabel(value)} · ${categoryCount(value)}`}
            </ToggleButton>
          ))}
        </div>
      </div>

      {phase === "loading" ? (
        <div className="flex flex-col gap-2 p-5" data-testid="capabilities-loading">
          <SkeletonText lines={3} />
          <SkeletonText lines={4} />
          <p className="text-footnote text-ink-3">{t("capabilities.loading")}</p>
        </div>
      ) : null}

      {phase === "error" && loadError ? (
        <div className="p-5">
          <ErrorState
            title={t("capabilities.error.title")}
            description={t("capabilities.error.description")}
            details={loadError.detail ?? loadError.message}
            onRetry={() => setReloadToken((token) => token + 1)}
            retryLabel={t("capabilities.error.retry")}
          />
        </div>
      ) : null}

      {phase === "ready" ? (
        <div className="min-h-0 flex-1 overflow-auto" data-testid="capabilities-list">
          {groups.length === 0 ? (
            <p className="px-5 py-6 text-center text-footnote text-ink-3">
              {t("capabilities.empty.title")} — {t("capabilities.empty.description")}
            </p>
          ) : (
            groups.map((group) => (
              <section key={group.category} aria-label={categoryLabel(group.category)}>
                <header className="sticky top-0 z-chrome flex items-center gap-2 bg-surface-3/95 px-5 py-1 backdrop-blur-thin">
                  <h3 className="text-caption text-ink-2">{categoryLabel(group.category)}</h3>
                  <span className="text-caption2 text-ink-3">
                    {t("capabilities.group.count", { count: group.tools.length })}
                  </span>
                </header>
                <ul>
                  {group.tools.map((tool) => {
                    const required = requiredParameters(tool);
                    const expanded = expandedTool === tool.name;
                    const rows = expanded ? parameterRows(tool) : [];
                    return (
                      <li key={tool.name} className="hairline-b" data-testid="capability-tool" data-tool-name={tool.name}>
                        <div className="flex items-start gap-2 px-5 py-2">
                          <button
                            type="button"
                            aria-expanded={expanded}
                            aria-label={expanded ? t("capabilities.tool.collapse") : t("capabilities.tool.expand")}
                            onClick={() => setExpandedTool(expanded ? null : tool.name)}
                            className="flex min-w-0 flex-1 items-start gap-1 text-left"
                          >
                            <span className="mt-0.5 text-ink-4" aria-hidden="true">
                              <Icon icon={expanded ? ChevronDown : ChevronRight} size={16} />
                            </span>
                            <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                              <span className="break-all font-mono text-footnote text-ink">{tool.name}</span>
                              <span className="text-caption text-ink-3">{summarizeDescription(tool.description)}</span>
                              <span className="mt-0.5 flex flex-wrap items-center gap-1">
                                {required.length === 0 ? (
                                  <span className="text-caption2 text-ink-4">{t("capabilities.tool.noRequired")}</span>
                                ) : (
                                  required.map((name) => (
                                    <Badge key={name} variant="info" size="sm">
                                      {`${t("capabilities.tool.required")}: ${name}`}
                                    </Badge>
                                  ))
                                )}
                              </span>
                            </span>
                          </button>
                          <StatusPill
                            status="unknown"
                            compact
                            text={t("capabilities.declared")}
                            detail={t("capabilities.declared.detail")}
                          />
                        </div>
                        {expanded ? (
                          <div className="px-5 pb-2" data-testid="capability-params">
                            <p className="mb-1 text-caption text-ink-3">{t("capabilities.tool.paramsTitle")}</p>
                            <Table<ToolParameterRow>
                              columns={columns}
                              rows={rows}
                              getRowId={(row) => row.name}
                              ariaLabel={t("capabilities.tool.paramsTitle")}
                              maxHeight={220}
                            />
                            <p className="mt-1 text-caption2 text-ink-4">{t("capabilities.tool.schemaSource")}</p>
                          </div>
                        ) : null}
                      </li>
                    );
                  })}
                </ul>
              </section>
            ))
          )}
          <section
            className="hairline-t px-5 py-2"
            data-testid="capability-boundaries"
            aria-label={t("capabilities.boundary.title")}
          >
            <h3 className="text-caption text-ink-2">{t("capabilities.boundary.title")}</h3>
            <p className="mt-0.5 text-caption2 text-ink-3">{t("capabilities.boundary.note")}</p>
            <ul className="mt-1">
              {CAPABILITY_BOUNDARIES.map((boundary) => (
                <li
                  key={boundary.id}
                  className="hairline-b py-1"
                  data-testid="capability-boundary"
                  data-layer={boundary.layer}
                >
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="break-all font-mono text-caption text-ink">{boundary.name}</span>
                    <StatusPill
                      status={boundary.layer}
                      compact
                      text={globalT(STATUS_LABEL_KEYS[boundary.layer])}
                      detail={t(boundary.detailKey)}
                    />
                  </div>
                  <p className="mt-0.5 break-words text-caption2 text-ink-3">{t(boundary.detailKey)}</p>
                  <p className="text-caption2 text-ink-4">
                    {t("capabilities.boundary.evidence", { evidence: boundary.evidence })}
                  </p>
                </li>
              ))}
            </ul>
          </section>
        </div>
      ) : null}
    </div>
  );
}
