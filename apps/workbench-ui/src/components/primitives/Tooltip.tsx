/**
 * AETHER-CAD · Tooltip
 * ---------------------------------------------------------------------------
 * Naming + shortcut hint for a control. §4.15 rules:
 *  - delay 400ms, disappear immediately on leave/press,
 *  - `aria-describedby` points at the tooltip node (so AT can read it),
 *  - shortcut is also exposed via `aria-keyshortcuts`,
 *  - never the only carrier of information, never contains buttons,
 *  - disabled triggers do not show a tooltip.
 *
 * Implemented by cloning the single child element: the accessible name/state
 * stays on the real control instead of an invisible wrapper.
 */
import {
  cloneElement,
  isValidElement,
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
  type FocusEvent as ReactFocusEvent,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactElement,
  type ReactNode,
} from "react";
import { Kbd } from "./Kbd";
import { cn } from "./cn";

/** Props for {@link Tooltip}. */
export interface TooltipProps {
  /** Short text (max ~1 line). Tooltips are not content carriers. */
  readonly content: string;
  /** Optional shortcut rendered as keyboard caps on the right. */
  readonly shortcut?: string;
  /** The single control the tooltip describes. */
  readonly children: ReactElement;
  readonly delayMs?: number;
  readonly placement?: "top" | "bottom";
  /** Keeps the element mounted but never shows the tooltip. */
  readonly disabled?: boolean;
  readonly className?: string;
}

type TriggerProps = Record<string, unknown>;

/** Hover/focus tooltip bound to one control. */
export function Tooltip({
  content,
  shortcut,
  children,
  delayMs = 400,
  placement = "bottom",
  disabled = false,
  className,
}: TooltipProps) {
  const tooltipId = useId();
  const [visible, setVisible] = useState(false);
  const timerRef = useRef<number | null>(null);

  const clearTimer = useCallback(() => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
  }, []);

  const hide = useCallback(() => {
    clearTimer();
    setVisible(false);
  }, [clearTimer]);

  const show = useCallback(() => {
    if (disabled) return;
    clearTimer();
    timerRef.current = window.setTimeout(() => setVisible(true), Math.max(0, delayMs));
  }, [clearTimer, delayMs, disabled]);

  useEffect(() => hide, [hide]);

  if (!isValidElement(children)) {
    return null;
  }

  const childProps = children.props as TriggerProps;
  const describedBy =
    typeof childProps["aria-describedby"] === "string"
      ? `${childProps["aria-describedby"]} ${tooltipId}`
      : tooltipId;

  const trigger = cloneElement(children as ReactElement<TriggerProps>, {
    "aria-describedby": describedBy,
    ...(shortcut ? { "aria-keyshortcuts": childProps["aria-keyshortcuts"] ?? shortcut } : {}),
    onMouseEnter: (event: ReactMouseEvent) => {
      (childProps.onMouseEnter as ((e: ReactMouseEvent) => void) | undefined)?.(event);
      show();
    },
    onMouseLeave: (event: ReactMouseEvent) => {
      (childProps.onMouseLeave as ((e: ReactMouseEvent) => void) | undefined)?.(event);
      hide();
    },
    onFocus: (event: ReactFocusEvent) => {
      (childProps.onFocus as ((e: ReactFocusEvent) => void) | undefined)?.(event);
      show();
    },
    onBlur: (event: ReactFocusEvent) => {
      (childProps.onBlur as ((e: ReactFocusEvent) => void) | undefined)?.(event);
      hide();
    },
    onPointerDown: (event: ReactPointerEvent) => {
      (childProps.onPointerDown as ((e: ReactPointerEvent) => void) | undefined)?.(event);
      hide();
    },
    onKeyDown: (event: ReactKeyboardEvent) => {
      (childProps.onKeyDown as ((e: ReactKeyboardEvent) => void) | undefined)?.(event);
      if (event.key === "Escape") hide();
    },
  });

  const tooltip: ReactNode = (
    <span
      id={tooltipId}
      role="tooltip"
      data-state={visible ? "open" : "closed"}
      hidden={!visible}
      className={cn(
        "pointer-events-none absolute left-1/2 z-tooltip max-w-60 -translate-x-1/2 whitespace-nowrap",
        "rounded-control px-1.5 py-1 mat-popover text-caption text-ink shadow-popover ring-1 ring-inset ring-border",
        placement === "bottom" ? "top-full mt-1" : "bottom-full mb-1",
        className
      )}
    >
      <span className="inline-flex items-center gap-2">
        <span>{content}</span>
        {shortcut ? <Kbd keys={shortcut} /> : null}
      </span>
    </span>
  );

  return (
    <span className="relative inline-flex">
      {trigger}
      {tooltip}
    </span>
  );
}
