/**
 * AETHER-CAD · SegmentedControl
 * ---------------------------------------------------------------------------
 * 2–5 mutually exclusive modes (view / display / datum plane). Implemented as a
 * `radiogroup` of `radio` buttons: arrow keys move and select (roving tabindex),
 * Home/End jump, and the whole group keeps a single tab stop.
 *
 * Visual: 24px track, 2px inner padding, 5px inner segments (concentric), the
 * selected segment is a "slider" with the control shadow, matching §4.3.
 */
import { useRef, type KeyboardEvent } from "react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "./Icon";
import { cn } from "./cn";

/** One selectable mode. */
export interface SegmentedOption<T extends string> {
  readonly value: T;
  readonly label: string;
  readonly icon?: LucideIcon;
  readonly disabled?: boolean;
  readonly title?: string;
}

/** Props for {@link SegmentedControl}. */
export interface SegmentedControlProps<T extends string> {
  readonly options: readonly SegmentedOption<T>[];
  readonly value: T;
  readonly onChange: (value: T) => void;
  /** Accessible group name (required: the visible labels are option names). */
  readonly ariaLabel: string;
  readonly size?: "sm" | "md";
  readonly fullWidth?: boolean;
  readonly disabled?: boolean;
  readonly className?: string;
}

/** Radio-group style segmented control. */
export function SegmentedControl<T extends string>({
  options,
  value,
  onChange,
  ariaLabel,
  size = "md",
  fullWidth = false,
  disabled = false,
  className,
}: SegmentedControlProps<T>) {
  const refs = useRef<Array<HTMLButtonElement | null>>([]);

  const enabledIndexes = options
    .map((option, index) => (option.disabled ? -1 : index))
    .filter((index) => index >= 0);

  const focusAndSelect = (index: number) => {
    const option = options[index];
    if (!option || option.disabled) return;
    onChange(option.value);
    refs.current[index]?.focus();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    const currentIndex = options.findIndex((option) => option.value === value);
    const positionInEnabled = enabledIndexes.indexOf(currentIndex);

    let nextIndex: number | null = null;
    switch (event.key) {
      case "ArrowRight":
      case "ArrowDown":
        nextIndex = enabledIndexes[(positionInEnabled + 1 + enabledIndexes.length) % enabledIndexes.length] ?? null;
        break;
      case "ArrowLeft":
      case "ArrowUp":
        nextIndex =
          enabledIndexes[(positionInEnabled - 1 + enabledIndexes.length) % enabledIndexes.length] ?? null;
        break;
      case "Home":
        nextIndex = enabledIndexes[0] ?? null;
        break;
      case "End":
        nextIndex = enabledIndexes[enabledIndexes.length - 1] ?? null;
        break;
      default:
        return;
    }

    if (nextIndex === null) return;
    event.preventDefault();
    focusAndSelect(nextIndex);
  };

  return (
    <div
      role="radiogroup"
      aria-label={ariaLabel}
      aria-disabled={disabled || undefined}
      onKeyDown={onKeyDown}
      className={cn(
        "inline-flex items-center rounded-control bg-fill p-[2px] shadow-[inset_0_0_0_0.5px_var(--separator)]",
        size === "sm" ? "h-control-sm" : "h-control",
        fullWidth ? "w-full" : "",
        disabled && "pointer-events-none opacity-40",
        className
      )}
    >
      {options.map((option, index) => {
        const selected = option.value === value;
        return (
          <button
            key={option.value}
            ref={(node) => {
              refs.current[index] = node;
            }}
            type="button"
            role="radio"
            aria-checked={selected}
            aria-disabled={option.disabled || undefined}
            title={option.title ?? option.label}
            tabIndex={selected ? 0 : -1}
            disabled={option.disabled || disabled}
            onClick={() => onChange(option.value)}
            className={cn(
              "inline-flex h-full min-w-0 items-center justify-center gap-1 rounded-control-sm px-2",
              "text-body transition-colors duration-fast ease-out-apple",
              "hover:bg-fill-hover disabled:pointer-events-none",
              fullWidth && "flex-1",
              selected
                ? "bg-surface-2 text-ink shadow-control"
                : "bg-transparent text-ink-2"
            )}
          >
            {option.icon ? <Icon icon={option.icon} size={16} /> : null}
            <span className="truncate-line">{option.label}</span>
          </button>
        );
      })}
    </div>
  );
}
