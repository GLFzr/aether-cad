/**
 * AETHER-CAD · Dialog / Sheet
 * ---------------------------------------------------------------------------
 * Two presentations of the same modal primitive:
 *  - `variant="modal"` — centred dialog for destructive confirmations and
 *    blocking messages (§4.12),
 *  - `variant="sheet"` — right-side sheet for parameter editing, so the viewport
 *    stays visible while values change (the CAD-specific deviation, §4.12).
 *
 * Accessibility: portalled to <body>, `role="dialog"` + `aria-modal`, labelled
 * by the title, focus moved inside on open, Tab cycled inside, Esc closes,
 * focus restored to the invoking element on close.
 */
import {
  useEffect,
  useId,
  useRef,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";
import { useT } from "../../i18n";
import { IconButton } from "./IconButton";
import { cn } from "./cn";

/** Presentation of a modal surface. */
export type DialogVariant = "modal" | "sheet";

/** Width presets for the modal variant. */
export type DialogSize = "sm" | "md" | "lg";

/** Props for {@link Dialog}. */
export interface DialogProps {
  readonly open: boolean;
  readonly onClose: () => void;
  readonly title: string;
  readonly description?: string;
  readonly children?: ReactNode;
  readonly footer?: ReactNode;
  readonly variant?: DialogVariant;
  readonly size?: DialogSize;
  /** Modal only: click on the scrim closes (default true). */
  readonly closeOnBackdrop?: boolean;
  /** Hides the corner close button (rare; Esc still works). */
  readonly hideCloseButton?: boolean;
  readonly className?: string;
}

const SIZE_CLASSES: Record<DialogSize, string> = {
  sm: "w-96",
  md: "w-[480px]",
  lg: "w-[560px]",
};

const FOCUSABLE_SELECTOR = [
  "a[href]",
  "button:not([disabled])",
  "input:not([disabled])",
  "select:not([disabled])",
  "textarea:not([disabled])",
  '[tabindex]:not([tabindex="-1"])',
].join(",");

function focusableIn(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
    (element) => element.offsetParent !== null || element === document.activeElement
  );
}

/** Modal dialog / right-side sheet. */
export function Dialog({
  open,
  onClose,
  title,
  description,
  children,
  footer,
  variant = "modal",
  size = "md",
  closeOnBackdrop = true,
  hideCloseButton = false,
  className,
}: DialogProps) {
  const t = useT();
  const autoId = useId();
  const titleId = `dialog-title-${autoId}`;
  const descriptionId = description ? `dialog-description-${autoId}` : undefined;
  const panelRef = useRef<HTMLDivElement | null>(null);
  const restoreFocusRef = useRef<HTMLElement | null>(null);
  /**
   * Latest `onClose` without putting it in the effect dependencies.
   * Callers pass inline callbacks (`onClose={() => setOpen(false)}`), so a
   * dependency on the prop made the focus effect re-run on *every* parent
   * render: cleanup restored focus to the trigger, setup then yanked it back to
   * the first focusable element — one lost keystroke per typed character in any
   * controlled input inside the dialog (review P1-3).
   */
  const onCloseRef = useRef(onClose);
  useEffect(() => {
    onCloseRef.current = onClose;
  });

  useEffect(() => {
    if (!open) return;
    restoreFocusRef.current = (document.activeElement as HTMLElement | null) ?? null;
    const panel = panelRef.current;
    if (panel) {
      const target = focusableIn(panel)[0] ?? panel;
      target.focus();
    }

    const onDocumentKeyDown = (event: KeyboardEvent) => {
      if (!panel) return;
      if (event.key === "Escape") {
        event.preventDefault();
        onCloseRef.current();
        return;
      }
      if (event.key !== "Tab") return;
      const focusable = focusableIn(panel);
      if (focusable.length === 0) {
        event.preventDefault();
        panel.focus();
        return;
      }
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      const active = document.activeElement;
      if (event.shiftKey && (active === first || !panel.contains(active))) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && (active === last || !panel.contains(active))) {
        event.preventDefault();
        first.focus();
      }
    };

    document.addEventListener("keydown", onDocumentKeyDown);
    return () => {
      document.removeEventListener("keydown", onDocumentKeyDown);
      restoreFocusRef.current?.focus?.();
    };
    // Intentionally `[open]` only: callbacks are read through refs so a parent
    // re-render cannot tear down / re-run the focus trap (review P1-3).
  }, [open]);

  if (!open || typeof document === "undefined") return null;

  const onPanelKeyDown = (_event: ReactKeyboardEvent<HTMLDivElement>) => {
    // Key handling lives on the document listener so focus cannot escape the trap.
  };

  const content = (
    <div
      data-testid="dialog"
      data-variant={variant}
      className={cn(
        "fixed inset-0 z-modal flex",
        variant === "modal" ? "items-center justify-center p-6" : "justify-end"
      )}
    >
      <div
        aria-hidden="true"
        className="mat-scrim absolute inset-0 anim-fade-in"
        onClick={() => {
          if (closeOnBackdrop) onClose();
        }}
      />

      <div
        ref={panelRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={descriptionId}
        tabIndex={-1}
        onKeyDown={onPanelKeyDown}
        className={cn(
          "relative flex min-h-0 flex-col bg-surface-1 shadow-panel outline-none",
          variant === "modal"
            ? cn("max-h-[85vh] rounded-panel p-5 anim-pop-in", SIZE_CLASSES[size])
            : "h-full w-[min(560px,92vw)] border-l border-separator p-5 anim-sheet-in",
          className
        )}
      >
        <header className="mb-2 flex items-start gap-3">
          <div className="min-w-0 flex-1">
            <h2 id={titleId} className="text-title3 text-ink">
              {title}
            </h2>
            {description ? (
              <p id={descriptionId} className="mt-1 text-footnote text-ink-2">
                {description}
              </p>
            ) : null}
          </div>
          {hideCloseButton ? null : (
            <IconButton
              icon={X}
              label={t("a11y.closeDialog")}
              size="sm"
              variant="ghost"
              onClick={onClose}
            />
          )}
        </header>

        <div className="min-h-0 flex-1 overflow-auto">{children}</div>

        {footer ? (
          <footer className="hairline-t mt-3 flex shrink-0 items-center justify-end gap-2 pt-3">
            {footer}
          </footer>
        ) : null}
      </div>
    </div>
  );

  return createPortal(content, document.body);
}
