/**
 * AETHER-CAD · Toast
 * ---------------------------------------------------------------------------
 * Transient notifications with `ToastProvider` + `useToast()` (§4.16):
 *  - stacks up to `maxVisible` (3) toasts, the rest queue,
 *  - auto-dismisses after `durationMs` (4s default), pauses on hover/focus,
 *  - errors are announced assertively (`role="alert"`), others politely,
 *  - supports one action button per toast (e.g. "查看日志").
 *
 * Toasts are NEVER the carrier of a required decision — that is a Dialog. They
 * report the outcome of a command after it already ran.
 */
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useId,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import type { LucideIcon } from "lucide-react";
import { CircleCheck, CircleX, Info, TriangleAlert, X } from "lucide-react";
import { useT } from "../../i18n";
import type { ToastKind } from "../../design/contracts";
import { Icon } from "./Icon";
import { IconButton } from "./IconButton";
import { Button } from "./Button";
import { cn } from "./cn";

/** Action shown inside a toast (single button). */
export interface ToastAction {
  readonly label: string;
  readonly onClick: () => void;
}

/** Options accepted by `toast()`. */
export interface ToastOptions {
  readonly kind?: ToastKind;
  readonly title: string;
  readonly description?: string;
  /** 0 / negative disables auto-dismiss (requires manual close). */
  readonly durationMs?: number;
  readonly action?: ToastAction;
}

/** Internal record of a live toast. */
export interface ToastRecord extends ToastOptions {
  readonly id: string;
  readonly kind: ToastKind;
  readonly durationMs: number;
}

/** API returned by {@link useToast}. */
export interface ToastApi {
  readonly toast: (options: ToastOptions) => string;
  readonly dismiss: (id: string) => void;
  readonly dismissAll: () => void;
  readonly toasts: readonly ToastRecord[];
}

const ToastContext = createContext<ToastApi | null>(null);

const KIND_ICON: Record<ToastKind, LucideIcon> = {
  info: Info,
  success: CircleCheck,
  warning: TriangleAlert,
  error: CircleX,
};

const KIND_CLASS: Record<ToastKind, string> = {
  info: "text-status-teal",
  success: "text-status-green",
  warning: "text-status-orange",
  error: "text-status-red",
};

/** Props for {@link ToastProvider}. */
export interface ToastProviderProps {
  readonly children: ReactNode;
  /** Auto-dismiss duration; defaults to 4000ms. */
  readonly defaultDurationMs?: number;
  /** How many toasts are visible at once; extras wait in the queue. */
  readonly maxVisible?: number;
}

/** Provides the toast queue and renders the viewport. */
export function ToastProvider({
  children,
  defaultDurationMs = 4000,
  maxVisible = 3,
}: ToastProviderProps) {
  const [toasts, setToasts] = useState<ToastRecord[]>([]);
  const counter = useId().replace(/:/g, "");

  const dismiss = useCallback((id: string) => {
    setToasts((current) => current.filter((toast) => toast.id !== id));
  }, []);

  const dismissAll = useCallback(() => setToasts([]), []);

  const push = useCallback(
    (options: ToastOptions): string => {
      const id = `toast-${counter}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
      const record: ToastRecord = {
        ...options,
        id,
        kind: options.kind ?? "info",
        durationMs: options.durationMs ?? defaultDurationMs,
      };
      setToasts((current) => [...current, record]);
      return id;
    },
    [counter, defaultDurationMs]
  );

  const api = useMemo<ToastApi>(
    () => ({ toast: push, dismiss, dismissAll, toasts }),
    [push, dismiss, dismissAll, toasts]
  );

  return (
    <ToastContext.Provider value={api}>
      {children}
      <ToastViewport toasts={toasts.slice(0, Math.max(1, maxVisible))} onDismiss={dismiss} />
    </ToastContext.Provider>
  );
}

/** Access the toast API. Throws outside a provider so the bug is visible. */
export function useToast(): ToastApi {
  const api = useContext(ToastContext);
  if (!api) throw new Error("useToast must be used inside <ToastProvider>");
  return api;
}

/** Props for {@link ToastViewport}. */
export interface ToastViewportProps {
  readonly toasts: readonly ToastRecord[];
  readonly onDismiss: (id: string) => void;
}

/** Bottom-right stack of live toasts (rendered by the provider). */
export function ToastViewport({ toasts, onDismiss }: ToastViewportProps) {
  const t = useT();

  if (toasts.length === 0) return null;

  return (
    <div
      role="region"
      aria-label={t("a11y.toastRegion")}
      aria-live="polite"
      data-testid="toast-viewport"
      className="pointer-events-none fixed bottom-6 right-4 z-toast flex w-80 flex-col gap-2"
    >
      {toasts.map((toast) => (
        <ToastItem key={toast.id} toast={toast} onDismiss={onDismiss} />
      ))}
    </div>
  );
}

interface ToastItemProps {
  readonly toast: ToastRecord;
  readonly onDismiss: (id: string) => void;
}

function ToastItem({ toast, onDismiss }: ToastItemProps) {
  const t = useT();
  const [paused, setPaused] = useState(false);

  useEffect(() => {
    if (paused || toast.durationMs <= 0) return;
    const timer = window.setTimeout(() => onDismiss(toast.id), toast.durationMs);
    return () => window.clearTimeout(timer);
  }, [paused, toast.durationMs, toast.id, onDismiss]);

  return (
    <div
      role={toast.kind === "error" ? "alert" : "status"}
      data-kind={toast.kind}
      data-testid="toast"
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
      onFocus={() => setPaused(true)}
      onBlur={() => setPaused(false)}
      className={cn(
        "pointer-events-auto flex items-start gap-2 rounded-card bg-surface-2 p-3",
        "shadow-popover ring-1 ring-inset ring-border anim-toast-in"
      )}
    >
      <Icon
        icon={KIND_ICON[toast.kind]}
        size={16}
        className={cn("mt-0.5", KIND_CLASS[toast.kind])}
      />
      <div className="min-w-0 flex-1">
        <p className="text-body-em text-ink">{toast.title}</p>
        {toast.description ? (
          <p className="mt-0.5 text-footnote text-ink-2">{toast.description}</p>
        ) : null}
        {toast.action ? (
          <Button
            variant="ghost"
            size="sm"
            className="mt-1 px-0 text-accent"
            onClick={toast.action.onClick}
          >
            {toast.action.label}
          </Button>
        ) : null}
      </div>
      <IconButton
        icon={X}
        label={t("a11y.dismissToast")}
        size="sm"
        variant="ghost"
        onClick={() => onDismiss(toast.id)}
      />
    </div>
  );
}
