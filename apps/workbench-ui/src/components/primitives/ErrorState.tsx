/**
 * AETHER-CAD · ErrorState
 * ---------------------------------------------------------------------------
 * Shown when a surface cannot render (render error, failed request, unsupported
 * capability). It is also the ErrorBoundary fallback, so it must not depend on
 * any provider that could itself have failed — only i18n (provider-free) and
 * tokens.
 *
 * `role="alert"` so assistive tech announces it immediately; `details` accepts
 * the raw kernel/HTTP text, which the honest-UI rules require us to expose.
 */
import type { ReactNode } from "react";
import { CircleAlert, TriangleAlert } from "lucide-react";
import { useT } from "../../i18n";
import { Icon } from "./Icon";
import { Button } from "./Button";
import { cn } from "./cn";

/** Severity of the failure surface. */
export type ErrorStateTone = "error" | "warning";

/** Props for {@link ErrorState}. */
export interface ErrorStateProps {
  readonly title?: string;
  readonly description?: string;
  /** Raw technical detail (error message, HTTP status, kernel text). */
  readonly details?: string;
  readonly tone?: ErrorStateTone;
  readonly onRetry?: () => void;
  readonly retryLabel?: string;
  readonly className?: string;
  /** Extra actions, e.g. "open diagnostics". */
  readonly actions?: ReactNode;
}

/** Inline failure surface with retry + technical details. */
export function ErrorState({
  title,
  description,
  details,
  tone = "error",
  onRetry,
  retryLabel,
  className,
  actions,
}: ErrorStateProps) {
  const t = useT();
  const isError = tone === "error";

  return (
    <div
      role="alert"
      data-testid="error-state"
      data-tone={tone}
      className={cn(
        "flex flex-col items-center justify-center gap-2 rounded-panel px-4 py-6 text-center",
        isError ? "bg-status-red/10" : "bg-status-orange/10",
        className
      )}
    >
      <Icon
        icon={isError ? CircleAlert : TriangleAlert}
        size={24}
        className={isError ? "text-status-red" : "text-status-orange"}
      />
      <p className="text-body-em text-ink">{title ?? t("error.boundary.title")}</p>
      {description ? <p className="max-w-sm text-footnote text-ink-2">{description}</p> : null}
      {details ? (
        <pre className="hairline-t mt-1 max-h-32 w-full overflow-auto whitespace-pre-wrap break-words bg-surface-3 p-2 text-left font-mono text-caption text-ink-2">
          {details}
        </pre>
      ) : null}
      {(onRetry || actions) ? (
        <div className="mt-1 flex items-center gap-2">
          {onRetry ? (
            <Button variant="secondary" size="sm" onClick={onRetry}>
              {retryLabel ?? t("common.retry")}
            </Button>
          ) : null}
          {actions}
        </div>
      ) : null}
    </div>
  );
}
