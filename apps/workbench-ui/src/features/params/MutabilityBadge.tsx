/**
 * AETHER-CAD · MutabilityBadge (WP-G5)
 * ============================================================================
 * The three-state `mutability_kind` badge from 03 §5.3. It is a *button* (not a
 * static chip) because clicking it must explain what editing this row does:
 *
 *   DirectLiteral      可编辑        — the value is a literal in the source
 *   SingleParamRef     引用（谨慎）   — the value comes from a reference; editing
 *                                      rewrites the referenced literal
 *   CompoundExpression 表达式（只读） — derived by an expression, cannot be
 *                                      round-tripped through one literal span
 *
 * The badge never decides editability on its own: `ParamRow` uses
 * `isParamEditable(kind)` from `lib/paramFormat.ts` so the rule lives in one
 * place. `data-mutability` is exposed for tests and the acceptance sheet.
 */
import { useId, useState } from "react";
import { Equal, Pencil, Sigma } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { ParamMutabilityKind } from "../../types/contracts";
import { Icon, cn } from "../../components/primitives";
import { useUiText } from "../../lib/uiText";

/** Copy + icon for one mutability state (zh-CN / en inline pairs). */
interface MutabilityMeta {
  readonly icon: LucideIcon;
  readonly labelZh: string;
  readonly labelEn: string;
  readonly explanationZh: string;
  readonly explanationEn: string;
}

const MUTABILITY_META: Readonly<Record<string, MutabilityMeta>> = {
  DirectLiteral: {
    icon: Pencil,
    labelZh: "可编辑",
    labelEn: "Editable",
    explanationZh:
      "当前值直接写在源码里；编辑会改写该处的数字字面量并触发一次重建。",
    explanationEn:
      "The value is a literal in the source; editing rewrites that literal and triggers one rebuild.",
  },
  SingleParamRef: {
    icon: Equal,
    labelZh: "引用（谨慎）",
    labelEn: "Reference (careful)",
    explanationZh:
      "契约报告该参数的值来自引用（SingleParamRef）。编辑会改写源码 literal_span 处的字面量；若该处实际是表达式引用，请改用代码编辑器修改。当前后端把部分参数统一标为引用，属已知契约限制。",
    explanationEn:
      "The contract reports this value as coming from a reference (SingleParamRef). Editing rewrites the literal at literal_span; if that span is really an expression reference, edit the code instead. The current backend labels some literals as references — a known contract limitation.",
  },
  CompoundExpression: {
    icon: Sigma,
    labelZh: "表达式（只读）",
    labelEn: "Expression (read-only)",
    explanationZh:
      "值由表达式派生，无法安全反解成单个数字；请修改源码或等设计表接线（G6）。",
    explanationEn:
      "The value is derived by an expression and cannot be safely collapsed into one number; edit the source or wait for the design table (G6).",
  },
};

const FALLBACK_META: MutabilityMeta = {
  icon: Sigma,
  labelZh: "未知可变性",
  labelEn: "Unknown mutability",
  explanationZh: "契约返回了未识别的 mutability_kind，已按只读处理。",
  explanationEn: "The contract reported an unknown mutability_kind; treated as read-only.",
};

/** Props for {@link MutabilityBadge}. */
export interface MutabilityBadgeProps {
  readonly kind: ParamMutabilityKind | string;
  readonly className?: string;
}

/** Click-to-explain mutability chip. */
export function MutabilityBadge({ kind, className }: MutabilityBadgeProps) {
  const text = useUiText();
  const [open, setOpen] = useState(false);
  const noteId = useId();
  const meta = MUTABILITY_META[kind] ?? FALLBACK_META;
  const label =
    MUTABILITY_META[kind] !== undefined
      ? text(meta.labelZh, meta.labelEn)
      : text(FALLBACK_META.labelZh, FALLBACK_META.labelEn);
  const explanation =
    MUTABILITY_META[kind] !== undefined
      ? text(meta.explanationZh, meta.explanationEn)
      : text(FALLBACK_META.explanationZh, FALLBACK_META.explanationEn);

  return (
    <span className={cn("inline-flex min-w-0 flex-col gap-1", className)}>
      <button
        type="button"
        data-mutability={kind}
        aria-expanded={open}
        aria-controls={open ? noteId : undefined}
        aria-label={text(
          `可变性：${label}，按下查看说明`,
          `Mutability: ${label}. Press for details.`
        )}
        title={explanation}
        onClick={() => setOpen((current) => !current)}
        className={cn(
          "inline-flex h-4 max-w-full items-center gap-1 self-start rounded-chip px-1",
          "text-caption2 text-ink-2 ring-1 ring-inset ring-separator",
          "hover:bg-fill-hover hover:text-ink",
          "focus-visible:outline-2 focus-visible:outline-offset-1"
        )}
      >
        <Icon icon={meta.icon} size={16} />
        <span className="truncate-line">{label}</span>
      </button>
      {open ? (
        <p
          id={noteId}
          role="note"
          className="rounded-control bg-surface-3 px-1.5 py-1 text-caption2 text-ink-2"
        >
          {explanation}
        </p>
      ) : null}
    </span>
  );
}
