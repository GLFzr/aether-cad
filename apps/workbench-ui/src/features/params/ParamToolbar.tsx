/**
 * AETHER-CAD · ParamToolbar (WP-G5)
 * ============================================================================
 * Search, read-only unit display, and the two deliberately PENDING actions
 * (design table / reset). Pending is shown, never faked:
 *
 *  - "设计表" is disabled with the visible reason "G6/设计表接线后可用"
 *    (plan §5 G5: the design-table HTTP/MCP path is G6's),
 *  - "重置" is disabled because the source's *initial* parameter values are not
 *    available in any contract: rewriting spans with guessed values would be a
 *    lie. Reason visible: "源码初值不可得".
 *
 * The unit display is read-only for the same reason: the global display-unit
 * switch belongs to the shell (G1/G7); this panel must not invent a second
 * unit state.
 */
import { Lock, RotateCcw, Search, Table2 } from "lucide-react";
import { Button, Icon } from "../../components/primitives";
import { useUiText } from "../../lib/uiText";
import type { ParamSummary } from "./paramsSelectors";

/** Props for {@link ParamToolbar}. */
export interface ParamToolbarProps {
  readonly query: string;
  readonly onQueryChange: (query: string) => void;
  readonly summary: ParamSummary;
  readonly className?: string;
}

/** Search / unit / design-table / reset strip above the parameter groups. */
export function ParamToolbar({ query, onQueryChange, summary, className }: ParamToolbarProps) {
  const text = useUiText();
  const units = summary.units.filter((unit) => unit.length > 0);

  return (
    <div className={className}>
      <div className="flex items-center gap-1.5">
        <div className="flex h-control min-w-0 flex-1 items-center gap-1 rounded-control bg-surface-2 px-1.5 ring-1 ring-inset ring-border-strong focus-within:ring-accent">
          <Icon icon={Search} size={16} className="shrink-0 text-ink-3" />
          <input
            type="search"
            data-testid="params-search"
            value={query}
            aria-label={text("搜索参数", "Search parameters")}
            placeholder={text(
              "搜索参数（名称 / 标签 / 分组）",
              "Search parameters (name / label / group)"
            )}
            onChange={(event) => onQueryChange(event.target.value)}
            className="min-w-0 flex-1 bg-transparent text-body text-ink outline-none placeholder:text-ink-3"
          />
        </div>
      </div>

      <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
        <span
          data-testid="params-unit-display"
          title={text(
            "单位切换：只读展示；全局显示单位由 G7 接入后可用",
            "Unit switch: read-only display; the global display unit is wired in G7"
          )}
          className="inline-flex items-center gap-1 rounded-chip bg-fill px-1 text-caption2 text-ink-3 ring-1 ring-inset ring-separator"
        >
          <Icon icon={Lock} size={16} />
          {text("显示单位", "Display unit")}
          <span className="font-mono text-ink-2">{units.length > 0 ? units.join(" · ") : "—"}</span>
        </span>

        <Button
          type="button"
          variant="secondary"
          size="sm"
          icon={Table2}
          disabled
          data-testid="params-design-table"
          aria-label={text(
            "设计表（G6 接线后可用）",
            "Design table (available after G6 wiring)"
          )}
          title={text(
            "设计表：G6 设计表接线后可用",
            "Design table: available after the G6 design-table wiring"
          )}
        >
          {text("设计表", "Design table")}
        </Button>

        <Button
          type="button"
          variant="ghost"
          size="sm"
          icon={RotateCcw}
          disabled
          data-testid="params-reset"
          aria-label={text(
            "重置（源码初值不可得，暂不可用）",
            "Reset (source initial values unavailable; pending)"
          )}
          title={text(
            "重置：源码初值不可得（会误改源码），暂不可用",
            "Reset: source initial values are unavailable (rewriting would corrupt the source); pending"
          )}
        >
          {text("重置", "Reset")}
        </Button>

        <span className="ml-auto font-mono text-caption2 text-ink-3" data-testid="params-summary">
          {text(
            "{n} 项 · {g} 组 · {r} 只读",
            "{n} params · {g} groups · {r} read-only",
            { n: summary.total, g: summary.groupCount, r: summary.readOnlyCount }
          )}
        </span>
      </div>
    </div>
  );
}
