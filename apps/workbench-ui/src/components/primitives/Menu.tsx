/**
 * AETHER-CAD · Menu / MenuItem
 * ---------------------------------------------------------------------------
 * Menu surface for the menu bar, context menus, ⌘K palette groups and
 * tool-with-menu dropdowns (§4.4 + §4.14):
 *  - `role="menu"` / `role="menuitem"`, real buttons with roving `tabIndex`,
 *  - ↑/↓ move over enabled items, Home/End jump, Enter/Space run,
 *    Esc closes and returns focus to the trigger,
 *  - disabled items carry `aria-disabled` AND a visible reason via `title`,
 *  - the check mark sits on the RIGHT (macOS convention — not the web default),
 *  - shortcut caps are rendered with `<Kbd>`, never as text glyphs.
 *
 * The command layer (G2) owns command execution; this primitive only renders
 * descriptors and calls `onSelect`.
 */
import {
  useEffect,
  useId,
  useRef,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
  type Ref,
} from "react";
import { Check } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "./Icon";
import { Kbd } from "./Kbd";
import { cn } from "./cn";
import { OverlayPortal, useAnchoredPanel } from "./overlayLayer";

/** One row of a menu. */
export interface MenuItemDescriptor {
  readonly id: string;
  readonly label: string;
  readonly icon?: LucideIcon;
  /** Shortcut caps, e.g. "⌘K" or "⇧⌘Z". */
  readonly shortcut?: string;
  readonly disabled?: boolean;
  /** Why the item is disabled (shown as title + read by AT). */
  readonly disabledReason?: string;
  /** Destructive action: red label. */
  readonly danger?: boolean;
  /** Radio/check item: shows a check mark on the right. */
  readonly checked?: boolean;
  /** Draws a separator above this item (semantic group change only). */
  readonly separatorBefore?: boolean;
  readonly onSelect?: () => void;
}

/** Props handed to the trigger render prop. */
export interface MenuTriggerProps {
  readonly ref: Ref<HTMLButtonElement>;
  readonly id: string;
  readonly "aria-haspopup": "menu";
  readonly "aria-expanded": boolean;
  readonly "aria-controls": string;
  readonly onClick: () => void;
  readonly onKeyDown: (event: ReactKeyboardEvent<HTMLButtonElement>) => void;
}

/** Props for {@link Menu}. */
export interface MenuProps {
  readonly items: readonly MenuItemDescriptor[];
  readonly open: boolean;
  readonly onOpenChange: (open: boolean) => void;
  /** Render the trigger button and spread these props onto it. */
  readonly trigger: (props: MenuTriggerProps) => ReactNode;
  readonly ariaLabel: string;
  readonly align?: "start" | "end";
  readonly className?: string;
}

/** Menu popup anchored to a caller-rendered trigger. */
export function Menu({
  items,
  open,
  onOpenChange,
  trigger,
  ariaLabel,
  align = "start",
  className,
}: MenuProps) {
  const menuId = useId();
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const activeIndexRef = useRef(-1);

  const firstEnabled = (): number => items.findIndex((item) => !item.disabled);

  const close = (restoreFocus = true) => {
    onOpenChange(false);
    if (restoreFocus) triggerRef.current?.focus();
  };

  const focusItem = (index: number) => {
    activeIndexRef.current = index;
    itemRefs.current[index]?.focus();
  };

  const move = (delta: 1 | -1, from: number) => {
    if (items.length === 0) return;
    let index = from;
    for (let step = 0; step < items.length; step += 1) {
      index = (index + delta + items.length) % items.length;
      if (!items[index]?.disabled) {
        focusItem(index);
        return;
      }
    }
  };

  useEffect(() => {
    if (!open) return;
    const initial = firstEnabled();
    if (initial >= 0) focusItem(initial);
    else menuRef.current?.focus();

    const onPointerDown = (event: MouseEvent | PointerEvent) => {
      if (!menuRef.current?.contains(event.target as Node) && !triggerRef.current?.contains(event.target as Node)) {
        onOpenChange(false);
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    return () => document.removeEventListener("mousedown", onPointerDown);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const onMenuKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    const current = activeIndexRef.current;
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        move(1, current);
        break;
      case "ArrowUp":
        event.preventDefault();
        move(-1, current);
        break;
      case "Home":
        event.preventDefault();
        focusItem(firstEnabled());
        break;
      case "End": {
        event.preventDefault();
        const last = [...items].reverse().findIndex((item) => !item.disabled);
        focusItem(last < 0 ? -1 : items.length - 1 - last);
        break;
      }
      case "Escape":
        event.preventDefault();
        event.stopPropagation();
        close();
        break;
      case "Tab":
        close(false);
        break;
      default:
        break;
    }
  };

  const select = (item: MenuItemDescriptor) => {
    if (item.disabled) return;
    item.onSelect?.();
    close();
  };

  const triggerProps: MenuTriggerProps = {
    ref: triggerRef,
    id: `${menuId}-trigger`,
    "aria-haspopup": "menu",
    "aria-expanded": open,
    "aria-controls": menuId,
    onClick: () => onOpenChange(!open),
    onKeyDown: (event) => {
      if (event.key === "ArrowDown" || event.key === "Enter" || event.key === " ") {
        if (!open) {
          event.preventDefault();
          onOpenChange(true);
        }
      }
    },
  };

  // A menu opened from a chrome bar must escape that bar's stacking context
  // (W9 defect: the panel was painted under the docks). Position is fixed and
  // recomputed from the trigger's live rect by the overlay layer.
  const panelStyle = useAnchoredPanel({
    open,
    triggerRef,
    panelRef: menuRef,
    placement: align === "end" ? "bottom-end" : "bottom-start",
  });

  return (
    <div className="relative inline-flex">
      {trigger(triggerProps)}
      <OverlayPortal>
        {open ? (
          <div
            ref={menuRef}
            id={menuId}
            role="menu"
            aria-label={ariaLabel}
            tabIndex={-1}
            style={panelStyle}
            onKeyDown={onMenuKeyDown}
            className={cn(
              "min-w-44 max-w-80 rounded-menu p-1",
              "mat-popover shadow-popover ring-1 ring-inset ring-border anim-pop-in outline-none",
              className
            )}
          >
            {items.map((item, index) => (
              <MenuItem
                key={item.id}
                item={item}
                ref={(node) => {
                  itemRefs.current[index] = node;
                }}
                onSelect={() => select(item)}
                onHover={() => {
                  activeIndexRef.current = index;
                }}
              />
            ))}
          </div>
        ) : null}
      </OverlayPortal>
    </div>
  );
}

/** Props for {@link MenuItem}. */
export interface MenuItemProps {
  readonly item: MenuItemDescriptor;
  readonly onSelect?: () => void;
  readonly onHover?: () => void;
  readonly ref?: Ref<HTMLButtonElement>;
}

/**
 * One menu row. Exported for custom menu surfaces that cannot use `Menu`
 * (e.g. a menu embedded in a dialog). Prefer `Menu` — it owns the keyboard.
 */
export function MenuItem({ item, onSelect, onHover, ref }: MenuItemProps) {
  return (
    <>
      {item.separatorBefore ? (
        <div role="separator" className="my-1 h-px bg-separator" />
      ) : null}
      <button
        ref={ref}
        type="button"
        role={item.checked === undefined ? "menuitem" : "menuitemradio"}
        tabIndex={-1}
        aria-disabled={item.disabled || undefined}
        aria-checked={item.checked}
        title={item.disabled ? item.disabledReason : undefined}
        disabled={item.disabled}
        onClick={onSelect}
        onMouseEnter={onHover}
        onFocus={onHover}
        className={cn(
          "flex h-row w-full items-center gap-1.5 rounded-control px-2 text-left text-body",
          "hover:bg-fill-hover focus:bg-accent focus:text-accent-fg focus:outline-none",
          // A disabled row must still be hoverable so its `title` reason is
          // readable (W9 / A2: disabled items showed only the control name).
          "disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent",
          item.danger ? "text-status-red" : "text-ink"
        )}
      >
        {item.icon ? <Icon icon={item.icon} size={16} className="text-ink-3" /> : null}
        <span className="min-w-0 flex-1 truncate-line">{item.label}</span>
        {item.checked ? <Icon icon={Check} size={16} className="text-accent" /> : null}
        {item.shortcut ? <Kbd keys={item.shortcut} /> : null}
      </button>
    </>
  );
}
