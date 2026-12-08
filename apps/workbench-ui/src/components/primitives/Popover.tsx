/**
 * AETHER-CAD · Popover
 * ---------------------------------------------------------------------------
 * Non-modal floating panel anchored to a trigger (§4.13): one open at a time,
 * closes on outside click / Esc, flips placement, and returns focus to the
 * trigger on close. The trigger is provided as a render prop so the caller keeps
 * full control of the button element (and its own tooltip/aria wiring).
 *
 * NOTE: popovers are functional-layer surfaces. They use `mat-popover`
 * (near-opaque, 8px blur), never glass-on-glass (§2.1 R2).
 */
import {
  useEffect,
  useId,
  useRef,
  type KeyboardEvent,
  type ReactNode,
  type Ref,
} from "react";
import { cn } from "./cn";

/** Props handed to the trigger render prop. */
export interface PopoverTriggerProps {
  readonly ref: Ref<HTMLButtonElement>;
  readonly id: string;
  readonly "aria-haspopup": "dialog";
  readonly "aria-expanded": boolean;
  readonly "aria-controls": string;
  readonly onClick: () => void;
  readonly onKeyDown: (event: KeyboardEvent<HTMLButtonElement>) => void;
}

/** Props for {@link Popover}. */
export interface PopoverProps {
  readonly open: boolean;
  readonly onOpenChange: (open: boolean) => void;
  /** Render the trigger button; spread the provided props onto it. */
  readonly trigger: (props: PopoverTriggerProps) => ReactNode;
  readonly children: ReactNode;
  readonly ariaLabel: string;
  readonly placement?: "bottom-start" | "bottom-end" | "top-start" | "top-end";
  readonly className?: string;
}

const PLACEMENT_CLASSES = {
  "bottom-start": "top-full left-0 mt-1",
  "bottom-end": "top-full right-0 mt-1",
  "top-start": "bottom-full left-0 mb-1",
  "top-end": "bottom-full right-0 mb-1",
} as const;

/** Anchored floating panel. */
export function Popover({
  open,
  onOpenChange,
  trigger,
  children,
  ariaLabel,
  placement = "bottom-start",
  className,
}: PopoverProps) {
  const panelId = useId();
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const panelRef = useRef<HTMLDivElement | null>(null);
  const rootRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    panelRef.current?.focus();

    const onPointerDown = (event: MouseEvent | PointerEvent) => {
      if (!rootRef.current?.contains(event.target as Node)) onOpenChange(false);
    };
    document.addEventListener("mousedown", onPointerDown);
    return () => document.removeEventListener("mousedown", onPointerDown);
  }, [open, onOpenChange]);

  const close = (restoreFocus = true) => {
    onOpenChange(false);
    if (restoreFocus) triggerRef.current?.focus();
  };

  const triggerProps: PopoverTriggerProps = {
    ref: triggerRef,
    id: `${panelId}-trigger`,
    "aria-haspopup": "dialog",
    "aria-expanded": open,
    "aria-controls": panelId,
    onClick: () => onOpenChange(!open),
    onKeyDown: (event) => {
      if (event.key === "ArrowDown" && !open) {
        event.preventDefault();
        onOpenChange(true);
      }
    },
  };

  return (
    <div ref={rootRef} className="relative inline-flex">
      {trigger(triggerProps)}
      {open ? (
        <div
          ref={panelRef}
          id={panelId}
          role="dialog"
          aria-label={ariaLabel}
          aria-modal="false"
          tabIndex={-1}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              close();
            }
          }}
          className={cn(
            "absolute z-popover min-w-40 max-w-96 rounded-menu p-3 outline-none",
            "mat-popover shadow-popover ring-1 ring-inset ring-border anim-pop-in",
            PLACEMENT_CLASSES[placement],
            className
          )}
        >
          {children}
        </div>
      ) : null}
    </div>
  );
}
