/**
 * AETHER-CAD · ParamGroup (WP-G5)
 * ============================================================================
 * One collapsible contract group (`UiParameterContract.group`). The header is
 * the disclosure button (`aria-expanded` / `aria-controls`), the body is a
 * labelled group of rows. Group order is the contract's first-seen order — the
 * panel never re-sorts groups by name or size.
 */
import { useId } from "react";
import { ChevronDown, ChevronRight } from "lucide-react";
import { Badge, Icon } from "../../components/primitives";
import { useUiText } from "../../lib/uiText";
import type { ParamGroupView } from "./paramsSelectors";
import { ParamRow } from "./ParamRow";

/** Props for {@link ParamGroup}. */
export interface ParamGroupProps {
  readonly group: ParamGroupView;
  readonly collapsed: boolean;
  readonly onToggle: () => void;
  readonly pending: boolean;
  readonly commitParameter: (name: string, value: number) => void;
}

/** Collapsible parameter group. */
export function ParamGroup({
  group,
  collapsed,
  onToggle,
  pending,
  commitParameter,
}: ParamGroupProps) {
  const text = useUiText();
  const bodyId = useId();
  const count = group.parameters.length;

  return (
    <section className="min-w-0">
      <h3 className="m-0">
        <button
          type="button"
          aria-expanded={!collapsed}
          aria-controls={bodyId}
          onClick={onToggle}
          className="flex min-h-row w-full items-center gap-1.5 rounded-control px-2 text-left hover:bg-fill-hover focus-visible:outline-2 focus-visible:outline-offset-1"
        >
          <Icon
            icon={collapsed ? ChevronRight : ChevronDown}
            size={16}
            className="shrink-0 text-ink-3"
          />
          <span className="min-w-0 flex-1 truncate-line text-subhead text-ink">{group.group}</span>
          <Badge variant="neutral" title={text(`${count} 项参数`, `${count} parameters`)}>
            {count}
          </Badge>
          {group.readOnlyCount > 0 ? (
            <Badge
              variant="info"
              title={text(
                `${group.readOnlyCount} 项由表达式派生（只读）`,
                `${group.readOnlyCount} expression-derived (read-only)`
              )}
            >
              {text(`${group.readOnlyCount} 只读`, `${group.readOnlyCount} read-only`)}
            </Badge>
          ) : null}
          {group.tolerancedCount > 0 ? (
            <Badge
              variant="accent"
              title={text(
                `${group.tolerancedCount} 项声明 PMI 公差`,
                `${group.tolerancedCount} parameters declare a PMI tolerance`
              )}
            >
              {text(`${group.tolerancedCount} 公差`, `${group.tolerancedCount} toleranced`)}
            </Badge>
          ) : null}
        </button>
      </h3>

      {!collapsed ? (
        <div
          id={bodyId}
          role="group"
          aria-label={group.group}
          className="mt-1 overflow-hidden rounded-panel bg-surface-2/40 ring-1 ring-inset ring-separator/60"
        >
          {group.parameters.map((parameter) => (
            <ParamRow
              key={parameter.name}
              parameter={parameter}
              pending={pending}
              commitParameter={commitParameter}
            />
          ))}
        </div>
      ) : null}
    </section>
  );
}
