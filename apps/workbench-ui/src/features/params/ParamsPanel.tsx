/**
 * AETHER-CAD · ParamsPanel (WP-G5)
 * ============================================================================
 * Industrial parameter grid for the `@param` contract of the active program.
 * Drop-in replacement surface for the legacy `AutoParamPanel` (which stays in
 * the tree untouched — integration is the Lead's call, plan §6).
 *
 * Data flow (all read-only except the edit transaction):
 *
 *   cadStore.parameters ──► groupFilteredParameters ──► ParamGroup ──► ParamRow
 *   ParamRow edit ──► updateParameterValue(name, value)   (writes the source
 *                    span from `literal_span` and triggers exactly one rebuild)
 *   cadStore.pendingBackendSync ──► row + panel "重建中…" states
 *   cadStore.lastError         ──► inline ErrorState with retry
 *
 * The panel never synthesises a parameter, a range, a tolerance or a group:
 * every one of those comes from `UiParameterContract` produced by
 * `aether_inspect_ast_and_params`.
 */
import { useMemo, useState } from "react";
import { SlidersHorizontal } from "lucide-react";
import { useCadStore } from "../../store/cadStore";
import { useT } from "../../i18n";
import {
  EmptyState,
  ErrorState,
  Panel,
  Spinner,
  cn,
} from "../../components/primitives";
import { useUiText } from "../../lib/uiText";
import { ParamGroup } from "./ParamGroup";
import { ParamToolbar } from "./ParamToolbar";
import { groupFilteredParameters, summarizeParameters } from "./paramsSelectors";

/** Props for {@link ParamsPanel}. */
export interface ParamsPanelProps {
  /** Panel title; defaults to the i18n key `inspect.parameters`. */
  readonly title?: string;
  /** Render inside an existing dock panel (no `Panel` chrome of its own). */
  readonly embedded?: boolean;
  /**
   * Edit transaction override (integration seam for G7 history routing).
   * Defaults to `cadStore.updateParameterValue`.
   */
  readonly onCommitParameter?: (name: string, value: number) => void;
  /**
   * Retry override for a failed rebuild. Defaults to `cadStore.syncWithBackend`.
   */
  readonly onRetrySync?: () => void;
  /** Initial search string (tests / deep links). */
  readonly initialQuery?: string;
  readonly className?: string;
}

/**
 * Parameter panel: toolbar + collapsible contract groups + inline rebuild and
 * error states.
 */
export function ParamsPanel({
  title,
  embedded = false,
  onCommitParameter,
  onRetrySync,
  initialQuery = "",
  className,
}: ParamsPanelProps) {
  const t = useT();
  const text = useUiText();

  const parameters = useCadStore((state) => state.parameters);
  const pendingBackendSync = useCadStore((state) => state.pendingBackendSync);
  const lastError = useCadStore((state) => state.lastError);
  const updateParameterValue = useCadStore((state) => state.updateParameterValue);
  const syncWithBackend = useCadStore((state) => state.syncWithBackend);

  const [query, setQuery] = useState(initialQuery);
  const [collapsedGroups, setCollapsedGroups] = useState<ReadonlySet<string>>(() => new Set());

  const summary = useMemo(() => summarizeParameters(parameters), [parameters]);
  const groups = useMemo(
    () => groupFilteredParameters(parameters, query),
    [parameters, query]
  );
  const searching = query.trim().length > 0;

  const commitParameter = onCommitParameter ?? updateParameterValue;
  const retry = onRetrySync ?? (() => void syncWithBackend());

  const toggleGroup = (group: string) => {
    setCollapsedGroups((current) => {
      const next = new Set(current);
      if (next.has(group)) next.delete(group);
      else next.add(group);
      return next;
    });
  };

  const body =
    parameters.length === 0 ? (
      <EmptyState
        icon={SlidersHorizontal}
        title={text("当前程序没有参数", "This program has no parameters")}
        description={text(
          "在源码中用 @param 声明参数后，参数会自动出现在这里；面板不会虚构参数或范围。",
          "Declare parameters with @param in the source and they appear here. The panel never invents parameters or ranges."
        )}
      />
    ) : (
      <div className="flex min-h-0 flex-col gap-2">
        <ParamToolbar query={query} onQueryChange={setQuery} summary={summary} />

        {lastError ? (
          <ErrorState
            title={text("参数重建失败", "Parameter rebuild failed")}
            description={text(
              "参数已写入源码，但内核未确认；数值可能尚未生效。",
              "The parameter was written to the source but the kernel has not confirmed it; the value may not be in effect yet."
            )}
            details={lastError}
            onRetry={retry}
            retryLabel={t("common.retry")}
          />
        ) : null}

        {pendingBackendSync ? (
          <div
            data-testid="params-pending"
            role="status"
            aria-live="polite"
            className="flex items-center gap-1.5 rounded-control bg-status-orange/10 px-2 py-1 text-caption text-status-orange"
          >
            <Spinner size={16} label={text("重建中", "Rebuilding")} />
            {text("重建中…（等待内核确认参数）", "Rebuilding… (waiting for kernel confirmation)")}
          </div>
        ) : null}

        {groups.length === 0 ? (
          <EmptyState
            icon={SlidersHorizontal}
            title={text("无匹配参数", "No matching parameters")}
            description={text(
              `没有名称、标签或分组匹配 “${query.trim()}” 的参数。`,
              `No parameter name, label or group matches “${query.trim()}”.`
            )}
          />
        ) : (
          <div className="flex min-h-0 flex-col gap-2">
            {groups.map((group) => (
              <ParamGroup
                key={group.group}
                group={group}
                collapsed={!searching && collapsedGroups.has(group.group)}
                onToggle={() => toggleGroup(group.group)}
                pending={pendingBackendSync}
                commitParameter={commitParameter}
              />
            ))}
          </div>
        )}
      </div>
    );

  if (embedded) {
    return <div className={cn("flex min-h-0 flex-col", className)}>{body}</div>;
  }

  return (
    <Panel
      title={title ?? t("inspect.parameters")}
      icon={SlidersHorizontal}
      padded={false}
      className={cn("h-full", className)}
      bodyClassName="p-2"
    >
      {body}
    </Panel>
  );
}
