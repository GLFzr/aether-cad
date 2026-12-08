/**
 * AETHER-CAD · SplitPane / ResizablePanel
 * ---------------------------------------------------------------------------
 * Docked-panel resizing (§1.4 of the CAD UX report):
 *  - pointer drag on a hairline handle (6px visual, 8px hit area),
 *  - keyboard adjustable: ←/→ (horizontal) or ↑/↓ (vertical) by 10px,
 *    Shift ×5, Home/End jump to min/max, double click resets to `defaultSize`,
 *  - fully controlled: the persisted size lives OUTSIDE (uiStore/localStorage);
 *    these primitives never write storage,
 *  - the handle is a real `role="separator"` with `aria-valuenow/min/max`.
 */
import {
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import { useT } from "../../i18n";
import { cn } from "./cn";

/** Axis of a two-pane split. */
export type SplitOrientation = "horizontal" | "vertical";

const clamp = (value: number, min: number, max: number): number =>
  Math.min(max, Math.max(min, value));

/** Props for the resize handle (exported for custom layouts). */
export interface ResizeHandleProps {
  /** Split axis: horizontal = panes side by side. */
  readonly orientation: SplitOrientation;
  /** Current size of the resized pane, in px. */
  readonly value: number;
  readonly min: number;
  readonly max: number;
  /**
   * +1 when dragging toward positive axis grows the pane (pane on the
   * left/top), −1 when the pane is on the right/bottom.
   */
  readonly sign: 1 | -1;
  readonly onChange: (next: number) => void;
  readonly onChangeEnd?: (next: number) => void;
  /** Double-click target; omit to disable the reset gesture. */
  readonly defaultSize?: number;
  readonly ariaLabel?: string;
  readonly disabled?: boolean;
  readonly className?: string;
}

const KEY_STEP = 10;

/** Draggable, keyboard-operable separator. */
export function ResizeHandle({
  orientation,
  value,
  min,
  max,
  sign,
  onChange,
  onChangeEnd,
  defaultSize,
  ariaLabel,
  disabled = false,
  className,
}: ResizeHandleProps) {
  const t = useT();
  const [dragging, setDragging] = useState(false);
  const dragRef = useRef<{ start: number; startValue: number } | null>(null);

  const horizontal = orientation === "horizontal";
  const label =
    ariaLabel ?? (horizontal ? t("a11y.resizePanel") : t("a11y.resizePanelVertical"));

  const pointerPosition = (event: ReactPointerEvent<HTMLDivElement>): number =>
    horizontal ? event.clientX : event.clientY;

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (disabled) return;
    event.preventDefault();
    dragRef.current = { start: pointerPosition(event), startValue: value };
    setDragging(true);
    event.currentTarget.setPointerCapture?.(event.pointerId);
  };

  const onPointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!dragRef.current) return;
    const delta = pointerPosition(event) - dragRef.current.start;
    const next = clamp(dragRef.current.startValue + sign * delta, min, max);
    onChange(next);
  };

  const endDrag = () => {
    if (!dragRef.current) return;
    dragRef.current = null;
    setDragging(false);
    onChangeEnd?.(value);
  };

  const onKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    const step = event.shiftKey ? KEY_STEP / 2 : KEY_STEP;
    let next: number | null = null;

    if (horizontal) {
      if (event.key === "ArrowRight") next = value + sign * step;
      if (event.key === "ArrowLeft") next = value - sign * step;
    } else {
      if (event.key === "ArrowDown") next = value + sign * step;
      if (event.key === "ArrowUp") next = value - sign * step;
    }
    if (event.key === "Home") next = min;
    if (event.key === "End") next = max;

    if (next === null) return;
    event.preventDefault();
    const clamped = clamp(next, min, max);
    onChange(clamped);
    onChangeEnd?.(clamped);
  };

  return (
    <div
      role="separator"
      aria-orientation={horizontal ? "vertical" : "horizontal"}
      aria-valuenow={Math.round(value)}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-label={label}
      aria-disabled={disabled || undefined}
      data-testid="resize-handle"
      data-orientation={orientation}
      tabIndex={disabled ? -1 : 0}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
      onDoubleClick={() => {
        if (disabled || defaultSize === undefined) return;
        const next = clamp(defaultSize, min, max);
        onChange(next);
        onChangeEnd?.(next);
      }}
      onKeyDown={onKeyDown}
      className={cn(
        "group relative shrink-0 touch-none outline-offset-0",
        horizontal ? "w-1.5 cursor-col-resize" : "h-1.5 cursor-row-resize",
        disabled && "cursor-default",
        className
      )}
    >
      <span
        aria-hidden="true"
        className={cn(
          "absolute bg-separator transition-colors duration-fast ease-out-apple",
          horizontal ? "inset-y-0 left-1/2 w-px -translate-x-1/2" : "inset-x-0 top-1/2 h-px -translate-y-1/2",
          !disabled && (dragging ? "bg-accent" : "group-hover:bg-accent")
        )}
      />
    </div>
  );
}

/** Props for {@link SplitPane}. */
export interface SplitPaneProps {
  /** Split axis; horizontal puts the panes side by side. */
  readonly orientation?: SplitOrientation;
  /** Size of the secondary (sized) pane, in px — controlled by the caller. */
  readonly size: number;
  readonly min: number;
  readonly max: number;
  readonly onResize: (next: number) => void;
  readonly onResizeEnd?: (next: number) => void;
  readonly defaultSize?: number;
  /** Put the sized pane first (left/top) instead of last (right/bottom). */
  readonly secondaryFirst?: boolean;
  readonly primary: ReactNode;
  readonly secondary: ReactNode;
  readonly ariaLabel?: string;
  readonly disabled?: boolean;
  readonly className?: string;
}

/** Two-pane split with one resizable pane. */
export function SplitPane({
  orientation = "horizontal",
  size,
  min,
  max,
  onResize,
  onResizeEnd,
  defaultSize,
  secondaryFirst = false,
  primary,
  secondary,
  ariaLabel,
  disabled = false,
  className,
}: SplitPaneProps) {
  const horizontal = orientation === "horizontal";
  const sign: 1 | -1 = secondaryFirst ? 1 : -1;
  const secondaryStyle = horizontal ? { width: size } : { height: size };

  return (
    <div
      data-testid="split-pane"
      data-orientation={orientation}
      className={cn("flex min-h-0 min-w-0", horizontal ? "flex-row" : "flex-col", className)}
    >
      {secondaryFirst ? (
        <>
          <div className="min-h-0 min-w-0 shrink-0 overflow-hidden" style={secondaryStyle}>
            {secondary}
          </div>
          <ResizeHandle
            orientation={orientation}
            value={size}
            min={min}
            max={max}
            sign={sign}
            onChange={onResize}
            onChangeEnd={onResizeEnd}
            defaultSize={defaultSize}
            ariaLabel={ariaLabel}
            disabled={disabled}
          />
          <div className="min-h-0 min-w-0 flex-1 overflow-hidden">{primary}</div>
        </>
      ) : (
        <>
          <div className="min-h-0 min-w-0 flex-1 overflow-hidden">{primary}</div>
          <ResizeHandle
            orientation={orientation}
            value={size}
            min={min}
            max={max}
            sign={sign}
            onChange={onResize}
            onChangeEnd={onResizeEnd}
            defaultSize={defaultSize}
            ariaLabel={ariaLabel}
            disabled={disabled}
          />
          <div className="min-h-0 min-w-0 shrink-0 overflow-hidden" style={secondaryStyle}>
            {secondary}
          </div>
        </>
      )}
    </div>
  );
}

/** Which edge a {@link ResizablePanel} is docked to. */
export type PanelSide = "left" | "right" | "top" | "bottom";

/** Props for {@link ResizablePanel}. */
export interface ResizablePanelProps {
  readonly side: PanelSide;
  readonly size: number;
  readonly min: number;
  readonly max: number;
  readonly onResize: (next: number) => void;
  readonly onResizeEnd?: (next: number) => void;
  readonly defaultSize?: number;
  readonly ariaLabel?: string;
  readonly disabled?: boolean;
  readonly children: ReactNode;
  readonly className?: string;
}

/**
 * Single docked panel with its own resize handle (used by the shell's side
 * docks). Size is controlled; persistence is the caller's concern.
 */
export function ResizablePanel({
  side,
  size,
  min,
  max,
  onResize,
  onResizeEnd,
  defaultSize,
  ariaLabel,
  disabled = false,
  children,
  className,
}: ResizablePanelProps) {
  const vertical = side === "top" || side === "bottom";
  const atStart = side === "left" || side === "top";
  const sign: 1 | -1 = atStart ? 1 : -1;
  const handle = (
    <ResizeHandle
      orientation={vertical ? "vertical" : "horizontal"}
      value={size}
      min={min}
      max={max}
      sign={sign}
      onChange={onResize}
      onChangeEnd={onResizeEnd}
      defaultSize={defaultSize}
      ariaLabel={ariaLabel}
      disabled={disabled}
    />
  );

  return (
    <div
      data-testid="resizable-panel"
      data-side={side}
      className={cn("flex min-h-0 min-w-0", vertical ? "flex-col" : "flex-row", className)}
      style={vertical ? { height: size } : { width: size }}
    >
      {atStart ? (
        <>
          <div className="min-h-0 min-w-0 flex-1 overflow-hidden">{children}</div>
          {handle}
        </>
      ) : (
        <>
          {handle}
          <div className="min-h-0 min-w-0 flex-1 overflow-hidden">{children}</div>
        </>
      )}
    </div>
  );
}
