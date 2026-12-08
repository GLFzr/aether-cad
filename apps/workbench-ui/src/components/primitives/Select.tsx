/**
 * AETHER-CAD · Select (pop-up button)
 * ---------------------------------------------------------------------------
 * A select-only combobox with a custom popup (the design language forbids the
 * native <select> styling in a dense inspector, §4.4).
 *
 * Keyboard contract:
 *  - Enter / Space / ↓ / ↑ open the list,
 *  - ↑ / ↓ move the active option (with wrap), Home / End jump,
 *  - Enter selects, Esc closes and returns focus to the trigger,
 *  - Tab closes without stealing the next stop,
 *  - click outside closes.
 *
 * ARIA: trigger is `role="combobox"` with `aria-haspopup="listbox"`,
 * `aria-expanded`, `aria-controls` and `aria-activedescendant`; options are
 * `role="option"` with `aria-selected`.
 */
import {
  useEffect,
  useId,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import { Check, ChevronDown } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useT } from "../../i18n";
import { Field, describedBy } from "./Field";
import { Icon } from "./Icon";
import { cn } from "./cn";
import { OverlayPortal, useAnchoredPanel } from "./overlayLayer";

/** One option of a {@link Select}. */
export interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
  readonly description?: string;
  readonly icon?: LucideIcon;
  readonly disabled?: boolean;
}

/** Props for {@link Select}. */
export interface SelectProps<T extends string> {
  readonly value: T;
  readonly options: readonly SelectOption<T>[];
  readonly onChange: (value: T) => void;
  /** Visible label; omit only when `ariaLabel` is supplied. */
  readonly label?: string;
  readonly ariaLabel?: string;
  readonly hint?: string;
  readonly error?: string;
  readonly disabled?: boolean;
  readonly size?: "sm" | "md";
  readonly id?: string;
  readonly placeholder?: string;
  readonly className?: string;
}

/** Pop-up button for choosing one value from a finite set. */
export function Select<T extends string>({
  value,
  options,
  onChange,
  label,
  ariaLabel,
  hint,
  error,
  disabled = false,
  size = "md",
  id,
  placeholder,
  className,
}: SelectProps<T>) {
  const t = useT();
  const autoId = useId();
  const triggerId = id ?? `select-${autoId}`;
  const listId = `${triggerId}-listbox`;
  const hintId = hint ? `${triggerId}-hint` : undefined;
  const errorId = error ? `${triggerId}-error` : undefined;

  const [open, setOpen] = useState(false);
  const [activeIndex, setActiveIndex] = useState(-1);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const listRef = useRef<HTMLUListElement | null>(null);

  const selectedIndex = options.findIndex((option) => option.value === value);
  const selected = selectedIndex >= 0 ? options[selectedIndex] : undefined;
  const showPlaceholder = !selected;

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: MouseEvent | PointerEvent) => {
      const target = event.target as Node;
      // The listbox lives in the overlay layer (portaled), not inside rootRef.
      if (rootRef.current?.contains(target) || listRef.current?.contains(target)) return;
      setOpen(false);
    };
    document.addEventListener("mousedown", onPointerDown);
    return () => document.removeEventListener("mousedown", onPointerDown);
  }, [open]);

  const firstEnabled = (): number =>
    options.findIndex((option) => !option.disabled);
  const lastEnabled = (): number => {
    for (let index = options.length - 1; index >= 0; index -= 1) {
      if (!options[index]?.disabled) return index;
    }
    return -1;
  };

  const moveActive = (delta: 1 | -1) => {
    if (options.length === 0) return;
    let next = activeIndex;
    for (let step = 0; step < options.length; step += 1) {
      next = (next + delta + options.length) % options.length;
      if (!options[next]?.disabled) {
        setActiveIndex(next);
        return;
      }
    }
  };

  const openList = () => {
    if (disabled) return;
    setActiveIndex(selectedIndex >= 0 ? selectedIndex : firstEnabled());
    setOpen(true);
  };

  const closeList = (restoreFocus = true) => {
    setOpen(false);
    setActiveIndex(-1);
    if (restoreFocus) triggerRef.current?.focus();
  };

  const selectOption = (option: SelectOption<T> | undefined) => {
    if (!option || option.disabled) return;
    onChange(option.value);
    closeList();
  };

  const onTriggerKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        if (!open) openList();
        else moveActive(1);
        break;
      case "ArrowUp":
        event.preventDefault();
        if (!open) openList();
        else moveActive(-1);
        break;
      case "Home":
        if (!open) return;
        event.preventDefault();
        setActiveIndex(firstEnabled());
        break;
      case "End":
        if (!open) return;
        event.preventDefault();
        setActiveIndex(lastEnabled());
        break;
      case "Enter":
      case " ":
        event.preventDefault();
        if (!open) openList();
        else selectOption(options[activeIndex]);
        break;
      case "Escape":
        if (!open) return;
        event.preventDefault();
        closeList();
        break;
      case "Tab":
        if (open) closeList(false);
        break;
      default:
        break;
    }
  };

  const trigger = (
    <button
      ref={triggerRef}
      id={triggerId}
      type="button"
      role="combobox"
      aria-label={label ? undefined : ariaLabel}
      aria-haspopup="listbox"
      aria-expanded={open}
      aria-controls={listId}
      aria-activedescendant={
        open && activeIndex >= 0 ? `${listId}-option-${activeIndex}` : undefined
      }
      aria-disabled={disabled || undefined}
      aria-invalid={error ? true : undefined}
      aria-describedby={describedBy(hintId, errorId)}
      disabled={disabled}
      onClick={() => (open ? closeList() : openList())}
      onKeyDown={onTriggerKeyDown}
      className={cn(
        "flex w-full min-w-0 items-center gap-1.5 rounded-control bg-surface-2 px-2 text-left",
        "ring-1 ring-inset ring-border-strong transition-colors duration-fast ease-out-apple",
        "hover:bg-surface-2 active:bg-surface-2",
        "focus-visible:ring-accent disabled:pointer-events-none disabled:opacity-40",
        size === "sm" ? "h-control-sm text-caption" : "h-control text-body",
        showPlaceholder ? "text-ink-3" : "text-ink",
        error && "ring-status-red"
      )}
    >
      {selected?.icon ? <Icon icon={selected.icon} size={16} className="text-ink-3" /> : null}
      <span className="min-w-0 flex-1 truncate-line">
        {selected ? selected.label : (placeholder ?? "—")}
      </span>
      <Icon
        icon={ChevronDown}
        size={16}
        className={cn(
          "text-ink-3 transition-transform duration-fast ease-out-apple",
          open && "rotate-180"
        )}
      />
    </button>
  );

  // The listbox must escape the inspector's stacking context (W9 defect).
  const listStyle = useAnchoredPanel({
    open,
    triggerRef,
    panelRef: listRef,
    placement: "bottom-start",
    matchTriggerWidth: true,
    maxPanelHeight: 256,
  });

  const popup = open ? (
    <OverlayPortal>
      <ul
        ref={listRef}
        id={listId}
        role="listbox"
        aria-label={ariaLabel ?? label ?? t("a11y.selectOption")}
        style={listStyle}
        className={cn(
          "overflow-auto rounded-menu p-1",
          "mat-popover shadow-popover ring-1 ring-inset ring-border"
        )}
      >
      {options.map((option, index) => {
        const isSelected = option.value === value;
        const isActive = index === activeIndex;
        return (
          <li
            key={option.value}
            id={`${listId}-option-${index}`}
            role="option"
            aria-selected={isSelected}
            aria-disabled={option.disabled || undefined}
            data-active={isActive || undefined}
            onMouseDown={(event) => {
              event.preventDefault();
              selectOption(option);
            }}
            className={cn(
              "flex h-row cursor-pointer select-none items-center gap-1.5 rounded-control px-2 text-body",
              option.disabled && "pointer-events-none opacity-40",
              isActive ? "bg-accent text-accent-fg" : "text-ink hover:bg-fill-hover",
              isSelected && !isActive && "font-medium"
            )}
          >
            {option.icon ? <Icon icon={option.icon} size={16} /> : null}
            <span className="min-w-0 flex-1 truncate-line">{option.label}</span>
            {isSelected ? (
              <Icon
                icon={Check}
                size={16}
                className={isActive ? "text-accent-fg" : "text-accent"}
              />
            ) : null}
          </li>
        );
      })}
      </ul>
    </OverlayPortal>
  ) : null;

  const control = (
    <div ref={rootRef} className="relative min-w-0">
      {trigger}
      {popup}
    </div>
  );

  if (!label) {
    return (
      <div className={cn("flex min-w-0 flex-col gap-1", className)}>
        {control}
        {hint && !error ? (
          <p id={hintId} className="text-caption text-ink-3">
            {hint}
          </p>
        ) : null}
        {error ? (
          <p id={errorId} role="alert" className="text-caption text-status-red">
            {error}
          </p>
        ) : null}
      </div>
    );
  }

  return (
    <Field
      label={label}
      htmlFor={triggerId}
      hint={hint}
      error={error}
      hintId={hintId}
      errorId={errorId}
      className={className}
    >
      {control}
    </Field>
  );
}
