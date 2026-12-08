/**
 * AETHER-CAD · InspectorSection (WP-G5)
 * ============================================================================
 * One collapsed-free section of the inspector: `<h3>` heading with an optional
 * count badge, then the body. Used by every inspector block so the three-part
 * reading order (①selection ②geometry ③provenance) and the mass-property block
 * share one heading level and one hairline rhythm (03 §5.1).
 */
import type { ReactNode } from "react";
import { Badge, cn } from "../../components/primitives";

/** Props for {@link InspectorSection}. */
export interface InspectorSectionProps {
  readonly title: string;
  /** Optional count chip next to the title (e.g. number of selected faces). */
  readonly count?: number;
  readonly countTitle?: string;
  readonly hint?: string;
  readonly children: ReactNode;
  readonly testId?: string;
  readonly className?: string;
}

/** Titled inspector section. */
export function InspectorSection({
  title,
  count,
  countTitle,
  hint,
  children,
  testId,
  className,
}: InspectorSectionProps) {
  const headingId = `inspector-section-${title.replace(/\s+/g, "-").toLowerCase()}`;
  return (
    <section
      data-testid={testId}
      aria-labelledby={headingId}
      className={cn("flex min-w-0 flex-col gap-1.5", className)}
    >
      <header className="flex min-w-0 items-center gap-1.5 border-b border-separator/60 pb-1">
        <h3 id={headingId} className="min-w-0 flex-1 truncate-line text-subhead text-ink">
          {title}
        </h3>
        {typeof count === "number" ? (
          <Badge variant="neutral" title={countTitle}>
            {count}
          </Badge>
        ) : null}
      </header>
      {hint ? <p className="text-caption2 text-ink-3">{hint}</p> : null}
      <div className="flex min-w-0 flex-col gap-1.5">{children}</div>
    </section>
  );
}
