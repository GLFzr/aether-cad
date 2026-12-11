/**
 * AETHER-CAD · ⌘K command palette (WP-G2)
 * ============================================================================
 * Implements 03 §2.4:
 *  - `Ctrl/⌘+K` opens it, focus lands in the search box,
 *  - ranking is exact alias > prefix > fuzzy (see `search.ts` for the tiers),
 *  - empty query shows the context group (preselection rewrites results), the
 *    "recent 5" group and then the full catalog grouped by display group,
 *  - ↑/↓ move, Enter runs, Tab shows the argument completion hint,
 *    Alt+Enter runs and keeps the palette open, Esc closes,
 *  - every row shows its icon, title, group, shortcut cap, and the honest
 *    pending/disabled reason (grey + explicit reason, never a fake success),
 *  - a11y: `role="dialog"` + combobox/listbox/option semantics with
 *    `aria-activedescendant`.
 */
import {
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
} from "react";
import { createPortal } from "react-dom";
import { Search } from "lucide-react";
import { useCadStore } from "../store/cadStore";
import { cn, Icon, Kbd, StatusPill } from "../components/primitives";
import { commandText, useCommandText } from "./messages";
import { closePalette, getOverlayState, useOverlayState } from "./overlays";
import { getContextCommands } from "./catalog";
import { commandRegistry, useCommandVersion } from "./registry";
import type { Command, CommandSearchHit } from "./types";
import { groupLabelKey } from "./types";
import { resolveCommandIcon } from "./icons";

/** One rendered group of the palette. */
interface PaletteSection {
  readonly key: string;
  readonly label: string;
  readonly hits: readonly CommandSearchHit[];
}

function toHit(command: Command, matchKind: CommandSearchHit["matchKind"], score: number): CommandSearchHit {
  return { command, score, matchKind };
}

/** Build the palette sections for the current query / selection / registry. */
function buildSections(
  query: string,
  options: { readonly selectedFaceIds: readonly number[]; readonly hoveredFaceId: number | null }
): readonly PaletteSection[] {
  const needle = query.trim().toLowerCase();
  const sections: PaletteSection[] = [];

  const contextCommands = getContextCommands({
    selectedFaceIds: options.selectedFaceIds,
    hoveredFaceId: options.hoveredFaceId,
  });
  const contextHits = contextCommands
    .filter((command) => needle.length === 0 || commandText(command.titleKey).toLowerCase().includes(needle))
    .map((command) => toHit(command, "catalog", 0));
  if (contextHits.length > 0) {
    sections.push({
      key: "context",
      label: commandText("cmd.palette.context"),
      hits: contextHits,
    });
  }

  if (needle.length === 0) {
    const ordered = commandRegistry.catalogOrder();
    const recent = ordered.filter((hit) => hit.matchKind === "recent").slice(0, 5);
    if (recent.length > 0) {
      sections.push({ key: "recent", label: commandText("cmd.palette.recent"), hits: recent });
    }
    for (const group of ["view", "panel", "model", "inspect", "deliver", "file", "edit", "help"] as const) {
      const hits = ordered.filter(
        (hit) => hit.matchKind === "catalog" && (hit.command.group ?? hit.command.category) === group
      );
      if (hits.length === 0) continue;
      sections.push({ key: `group-${group}`, label: commandText(groupLabelKey(group)), hits });
    }
    return sections;
  }

  const hits = commandRegistry.search(query);
  if (hits.length > 0) {
    sections.push({ key: "results", label: commandText("cmd.palette.results"), hits });
  }
  return sections;
}

/** The ⌘K palette. Rendered by `<CommandLayer/>` while `overlays.paletteOpen`. */
export function CommandPalette(): ReturnType<typeof createPortal> | null {
  const t = useCommandText();
  useCommandVersion();
  const overlays = useOverlayState();
  const selectedFaceIds = useCadStore((state) => state.selectedFaceIds);
  const hoveredFaceId = useCadStore((state) => state.hoveredFaceId);
  const [query, setQuery] = useState(overlays.paletteQuery);
  const [activeIndex, setActiveIndex] = useState(0);
  const [argumentHint, setArgumentHint] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const listboxId = useId();
  const optionIdBase = `${listboxId}-option`;

  const sections = useMemo(
    () => buildSections(query, { selectedFaceIds, hoveredFaceId }),
    [query, selectedFaceIds, hoveredFaceId]
  );
  const flatCommands = useMemo(
    () => sections.flatMap((section) => section.hits.map((hit) => hit.command)),
    [sections]
  );

  const clampedIndex = flatCommands.length === 0 ? -1 : Math.min(activeIndex, flatCommands.length - 1);
  const activeCommand = clampedIndex >= 0 ? flatCommands[clampedIndex] : null;

  useEffect(() => {
    const input = inputRef.current;
    if (!input) return;
    input.focus();
    const end = input.value.length;
    input.setSelectionRange(end, end);
  }, []);

  useEffect(() => {
    setActiveIndex(0);
    setArgumentHint(null);
  }, [query]);

  const close = useCallback(() => {
    closePalette();
  }, []);

  const run = useCallback(
    async (command: Command, keepOpen: boolean) => {
      // Context commands are synthesised per selection and are not part of the
      // static catalog, so register the current set before dispatching one.
      // Without this, clicking a context row dispatches an unknown id and (before
      // G2 review P0-1) silently did nothing.
      if (command.id.startsWith("context.")) {
        const state = useCadStore.getState();
        commandRegistry.register(
          getContextCommands({
            selectedFaceIds: state.selectedFaceIds,
            hoveredFaceId: state.hoveredFaceId,
          })
        );
      }
      const result = await commandRegistry.dispatch(command.id, { source: "palette" });
      if (keepOpen) return;
      /**
       * Some catalog entries intentionally *keep or re-target* the palette: the
       * 「布尔…（并/减/交）」 row only narrows it to its three variants. The old
       * code closed unconditionally afterwards, so that row silently vanished
       * without doing anything (W9 / A1-P2-2: enabled command, zero feedback).
       * Only close when the dispatch did not publish an open palette again.
       */
      const overlayState = getOverlayState();
      if (overlayState.paletteOpen) {
        setQuery(overlayState.paletteQuery);
        setActiveIndex(0);
        setArgumentHint(null);
        return;
      }
      if (result.outcome === "executed" || result.outcome === "failed") close();
    },
    [close]
  );

  const move = useCallback(
    (delta: 1 | -1) => {
      if (flatCommands.length === 0) return;
      setActiveIndex((current) => {
        const from = current < 0 ? 0 : current;
        return (from + delta + flatCommands.length) % flatCommands.length;
      });
    },
    [flatCommands.length]
  );

  const onKeyDown = (event: ReactKeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return;
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        move(1);
        return;
      case "ArrowUp":
        event.preventDefault();
        move(-1);
        return;
      case "Home":
        event.preventDefault();
        setActiveIndex(0);
        return;
      case "End":
        event.preventDefault();
        setActiveIndex(Math.max(0, flatCommands.length - 1));
        return;
      case "Tab": {
        event.preventDefault();
        if (!activeCommand) return;
        const args = activeCommand.arguments;
        if (args && args.length > 0) {
          setArgumentHint(t("cmd.palette.argumentHint", { names: args.map((arg) => arg.name).join(", ") }));
        } else {
          setArgumentHint(t("cmd.palette.argumentHint", { names: "—" }));
        }
        return;
      }
      case "Enter": {
        event.preventDefault();
        if (!activeCommand) return;
        void run(activeCommand, event.altKey);
        return;
      }
      case "Escape":
        event.preventDefault();
        event.stopPropagation();
        close();
        return;
      default:
    }
  };

  const dialog = (
    <div
      className="fixed inset-0 z-modal mat-scrim flex items-start justify-center pt-[10vh]"
      data-testid="command-palette-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) close();
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.stopPropagation();
          close();
        }
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={t("cmd.palette.title")}
        data-testid="command-palette"
        className={cn(
          "mat-thick flex w-[640px] max-w-[calc(100vw-32px)] flex-col overflow-hidden",
          "rounded-panel border border-separator shadow-popover"
        )}
      >
        <div className="flex h-control items-center gap-2 border-b border-separator px-5">
          <Icon icon={Search} size={16} className="text-ink-3" />
          <input
            ref={inputRef}
            value={query}
            role="combobox"
            aria-expanded="true"
            aria-controls={listboxId}
            aria-autocomplete="list"
            aria-activedescendant={
              clampedIndex >= 0 ? `${optionIdBase}-${clampedIndex}` : undefined
            }
            aria-label={t("cmd.palette.search")}
            placeholder={t("cmd.palette.search")}
            data-testid="command-palette-input"
            className="h-full min-w-0 flex-1 bg-transparent text-body text-ink outline-none placeholder:text-ink-4"
            autoComplete="off"
            spellCheck={false}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={onKeyDown}
          />
          <Kbd keys="Esc" />
        </div>

        <div
          id={listboxId}
          role="listbox"
          aria-label={t("cmd.palette.a11y")}
          className="max-h-[56vh] overflow-y-auto py-1"
          data-testid="command-palette-list"
        >
          {flatCommands.length === 0 ? (
            <div className="px-5 py-6 text-center text-footnote text-ink-3">
              <p className="text-body text-ink-2">{t("cmd.palette.empty")}</p>
              <p className="mt-1 text-caption">{t("cmd.palette.emptyHint")}</p>
            </div>
          ) : null}
          {sections.map((section) => (
            <div key={section.key} role="presentation">
              <div
                role="presentation"
                className="px-5 pb-0.5 pt-2 text-caption2 uppercase tracking-wide text-ink-3"
              >
                {section.label}
              </div>
              {section.hits.map((hit) => {
                const command = hit.command;
                const index = flatCommands.indexOf(command);
                const state = commandRegistry.resolveState(command);
                const isActive = index === clampedIndex;
                return (
                  <div
                    key={`${section.key}-${command.id}`}
                    id={`${optionIdBase}-${index}`}
                    role="option"
                    aria-selected={isActive}
                    aria-disabled={state.kind !== "live"}
                    data-testid="command-palette-option"
                    data-command-id={command.id}
                    data-state={state.kind}
                    onMouseMove={() => setActiveIndex(index)}
                    onClick={() => void run(command, false)}
                    className={cn(
                      "mx-1 flex cursor-default items-center gap-2 rounded-control px-2 py-1",
                      isActive ? "bg-selection" : "hover:bg-fill-hover"
                    )}
                  >
                    <Icon
                      icon={resolveCommandIcon(command.icon)}
                      size={16}
                      className={cn(state.kind === "live" ? "text-ink-2" : "text-ink-3")}
                    />
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <span
                          className={cn(
                            "truncate text-body",
                            state.kind === "live" ? "text-ink" : "text-ink-2"
                          )}
                        >
                          {t(command.titleKey)}
                        </span>
                        {state.shortcut ? <Kbd keys={state.shortcut} /> : null}
                        <span className="ml-auto shrink-0 text-caption2 text-ink-3">
                          {t(groupLabelKey(command.group ?? command.category))}
                        </span>
                      </div>
                      {state.kind !== "live" ? (
                        <div className="mt-0.5 flex min-w-0 items-center gap-1">
                          <StatusPill
                            status={state.statusKind}
                            text={t(
                              state.kind === "pending" ? "cmd.state.pending" : "cmd.state.disabled"
                            )}
                            compact
                          />
                          <span
                            className="truncate text-caption2 text-ink-3"
                            data-testid="command-palette-reason"
                          >
                            {state.reason}
                          </span>
                        </div>
                      ) : null}
                    </div>
                  </div>
                );
              })}
            </div>
          ))}
        </div>

        <div className="flex items-center gap-2 border-t border-separator px-5 py-1 text-caption2 text-ink-3">
          <span data-testid="command-palette-footer">{t("cmd.palette.footer")}</span>
          {argumentHint ? (
            <span data-testid="command-palette-argument-hint" className="ml-auto text-ink-2">
              {argumentHint}
            </span>
          ) : null}
        </div>
      </div>
    </div>
  );

  if (typeof document === "undefined") return null;
  return createPortal(dialog, document.body);
}
