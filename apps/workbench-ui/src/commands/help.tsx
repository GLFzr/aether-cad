/**
 * AETHER-CAD · Shortcut help sheet + About dialog (WP-G2)
 * ============================================================================
 * 03 §2.3 requires a teachable keymap, and plan §5.1 #5 requires every advertised
 * capability to be honest. The help sheet therefore lists **all real commands**
 * grouped by category, with three columns:
 *
 *   命令 (title) | 快捷键 (Kbd caps, "—" when unbound) | 状态 (live / pending /
 *   disabled, pending & disabled carry the reason)
 *
 * Search filters titles, caps and category labels. Esc closes (Dialog primitive)
 * and the shortcut-conflict decisions are documented at the bottom so nobody
 * "fixes" F back to Fillet.
 */
import { useMemo, useState } from "react";
import { Dialog, Icon, Kbd, StatusPill, cn } from "../components/primitives";
import { commandText, useCommandText } from "./messages";
import { useCommandVersion, commandRegistry } from "./registry";
import { resolveCommandIcon } from "./icons";
import { commandShortcutCaps } from "../shortcuts/keys";
import { COMMAND_CATEGORIES } from "../design/contracts";
import { groupLabelKey } from "./types";
import type { Command } from "./types";

/** One filterable row of the help table. */
interface HelpRow {
  readonly command: Command;
  readonly title: string;
  readonly caps: readonly string[];
  readonly searchText: string;
}

/** Group commands by their frozen menu category for the help table. */
function groupByCategory(rows: readonly HelpRow[]): readonly { key: string; label: string; rows: readonly HelpRow[] }[] {
  return COMMAND_CATEGORIES.map((category) => ({
    key: category,
    label: commandText(`menu.${category}`),
    rows: rows.filter((row) => row.command.category === category),
  })).filter((group) => group.rows.length > 0);
}

/** Props for {@link ShortcutHelpDialog}. */
export interface ShortcutHelpDialogProps {
  readonly open: boolean;
  readonly onClose: () => void;
}

/** Keyboard shortcut reference sheet (F1 / `?` / Help menu). */
export function ShortcutHelpDialog({ open, onClose }: ShortcutHelpDialogProps) {
  const t = useCommandText();
  const version = useCommandVersion();
  const [query, setQuery] = useState("");

  const rows = useMemo<readonly HelpRow[]>(() => {
    return commandRegistry
      .list()
      .map((command) => {
        const title = commandText(command.titleKey);
        const caps = commandShortcutCaps(command.id);
        const searchText = [title, command.id, ...(command.aliases ?? []), ...(command.keywords ?? []), ...caps]
          .join(" ")
          .toLowerCase();
        return { command, title, caps, searchText };
      })
      .sort((left, right) => left.title.localeCompare(right.title));
  }, [open, version]);

  const needle = query.trim().toLowerCase();
  const visibleRows = needle.length === 0 ? rows : rows.filter((row) => row.searchText.includes(needle));
  const groups = groupByCategory(visibleRows);

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={t("cmd.help.title")}
      description={t("cmd.help.description")}
      size="lg"
    >
      <div className="flex flex-col gap-2">
        <input
          value={query}
          aria-label={t("cmd.help.search")}
          placeholder={t("cmd.help.search")}
          data-testid="shortcut-help-search"
          autoComplete="off"
          spellCheck={false}
          onChange={(event) => setQuery(event.target.value)}
          className={cn(
            "h-control-sm w-full rounded-control border border-border-strong bg-surface-2 px-2",
            "text-body text-ink outline-none placeholder:text-ink-4"
          )}
        />
        <div className="max-h-[52vh] overflow-y-auto" data-testid="shortcut-help-table">
          {groups.length === 0 ? (
            <p className="px-2 py-4 text-center text-footnote text-ink-3">{t("cmd.help.empty")}</p>
          ) : null}
          {groups.map((group) => (
            <section key={group.key} className="mb-2">
              <h3 className="px-1 pb-1 text-caption2 uppercase tracking-wide text-ink-3">
                {group.label} · {group.rows.length}
              </h3>
              <table className="w-full border-collapse text-body">
                <thead>
                  <tr className="text-left text-caption2 text-ink-3">
                    <th scope="col" className="w-[55%] px-1 py-0.5 font-normal">
                      {t("cmd.help.col.command")}
                    </th>
                    <th scope="col" className="w-[22%] px-1 py-0.5 font-normal">
                      {t("cmd.help.col.shortcut")}
                    </th>
                    <th scope="col" className="px-1 py-0.5 font-normal">
                      {t("cmd.help.col.status")}
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {group.rows.map((row) => {
                    const state = commandRegistry.resolveState(row.command);
                    return (
                      <tr
                        key={row.command.id}
                        data-testid="shortcut-help-row"
                        data-command-id={row.command.id}
                        data-state={state.kind}
                        className="border-t border-separator"
                      >
                        <td className="px-1 py-0.5">
                          <span className="flex min-w-0 items-center gap-1.5">
                            <Icon
                              icon={resolveCommandIcon(row.command.icon)}
                              size={16}
                              className="text-ink-3"
                            />
                            <span className="truncate text-ink">{row.title}</span>
                            <span className="shrink-0 text-caption2 text-ink-4">
                              {t(groupLabelKey(row.command.group ?? row.command.category))}
                            </span>
                          </span>
                        </td>
                        <td className="px-1 py-0.5">
                          {row.caps.length > 0 ? (
                            <Kbd keys={row.caps} />
                          ) : (
                            <span className="text-ink-4">—</span>
                          )}
                        </td>
                        <td className="px-1 py-0.5">
                          {state.kind === "live" ? (
                            <span className="text-caption text-status-green">{t("cmd.state.live")}</span>
                          ) : (
                            <span className="flex min-w-0 items-center gap-1">
                              <StatusPill
                                status={state.statusKind}
                                text={t(
                                  state.kind === "pending" ? "cmd.state.pending" : "cmd.state.disabled"
                                )}
                                compact
                              />
                              <span
                                title={state.reason}
                                className="truncate text-caption2 text-ink-3"
                                data-testid="shortcut-help-reason"
                              >
                                {state.reason}
                              </span>
                            </span>
                          )}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </section>
          ))}
        </div>
        <section className="border-t border-separator pt-2" data-testid="shortcut-help-conflicts">
          <h3 className="text-caption2 uppercase tracking-wide text-ink-3">
            {t("cmd.help.conflicts.title")}
          </h3>
          <ul className="mt-1 space-y-0.5 text-caption text-ink-2">
            <li>· {t("cmd.help.conflicts.f")}</li>
            <li>· {t("cmd.help.conflicts.s")}</li>
            <li>· {t("cmd.help.conflicts.x")}</li>
            <li>· {t("cmd.help.conflicts.reserved")}</li>
            <li>· {t("cmd.help.conflicts.noModOnly")}</li>
          </ul>
        </section>
      </div>
    </Dialog>
  );
}

/** Props for {@link AboutDialog}. */
export interface AboutDialogProps {
  readonly open: boolean;
  readonly onClose: () => void;
}

/**
 * About dialog with the honest build/capability statements from 05 §6.1.
 * No version number is invented: the copy cites the documents that own them.
 */
export function AboutDialog({ open, onClose }: AboutDialogProps) {
  const t = useCommandText();
  return (
    <Dialog open={open} onClose={onClose} title={t("cmd.about.title")} size="md">
      <div className="flex flex-col gap-2 text-body text-ink-2" data-testid="about-dialog">
        <p className="text-ink">{t("cmd.about.version")}</p>
        <p>{t("cmd.about.build")}</p>
        <p>{t("cmd.about.honesty")}</p>
        <p>{t("cmd.about.scope")}</p>
      </div>
    </Dialog>
  );
}
