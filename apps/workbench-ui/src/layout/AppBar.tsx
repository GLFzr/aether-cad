/**
 * AETHER-CAD · AppBar (28px) — WP-G1
 * ============================================================================
 * Window top bar per plan §4 / 03 §1.3–1.4:
 *
 *   left   : ◆ AETHER-CAD · <DocumentName> (reserved dirty dot) · MOCK badge
 *   centre : backend status pill (four honest states) + latency placeholder
 *   right  : ⌘K palette, application info, more menu (theme / density /
 *            panels / language / about)
 *
 * Honesty rules:
 *   - `live` shows the real endpoint and a "延迟 —" placeholder (the health
 *     response carries no latency; nothing is invented),
 *   - MOCK DATA stays visible whenever the offline provider is active (it is
 *     rendered by the untouched G0-era `MockDataBadge` component so its
 *     `data-testid` and text never drift),
 *   - every command routed through the not-yet-injected bus explains
 *     "命令层将由 G2 接入".
 * ============================================================================
 */
import { useState } from "react";
import {
  AlignJustify,
  Command,
  Info,
  ListTree,
  Monitor,
  Moon,
  MoreHorizontal,
  SlidersHorizontal,
  Sun,
} from "lucide-react";
import {
  Button,
  Icon,
  Menu,
  Popover,
  StatusPill,
  cn,
  useToast,
  type MenuItemDescriptor,
  type MenuTriggerProps,
  type PopoverTriggerProps,
} from "../components/primitives";
import { MockDataBadge } from "../components/MockDataBadge";
import { useTheme } from "../design/theme";
import { useLocale, setLocale, useT } from "../i18n";
import { useUiStore } from "../store/uiStore";
import { COMMAND_PALETTE_OPEN, useShellCommands, type CommandBus } from "./commandBus";
import { SHELL_METRICS } from "./shellMetrics";
import { useShellText } from "./shellStrings";
import { useStatusDigest } from "./useStatusDigest";

/** Props for {@link AppBar}. */
export interface AppBarProps {
  /** Command layer (WP-G2). Absent ⇒ commands stay disabled with a reason. */
  readonly commandBus?: CommandBus;
}

/** Props for {@link DocumentName}. */
export interface DocumentNameProps {
  /** Document display name; the store has no document name yet (G4). */
  readonly name?: string;
  /** Reserved dirty marker; stays hidden until G4 wires the document state. */
  readonly dirty?: boolean;
}

/** Shared classes for native icon triggers (they must forward a DOM ref). */
const TRIGGER_ICON_CLASSES = cn(
  "hit-area inline-flex h-control w-control items-center justify-center rounded-control",
  "text-ink-2 transition-colors duration-fast ease-out-apple",
  "hover:bg-fill-hover hover:text-ink active:bg-fill-press"
);

/**
 * Document identity in the AppBar.
 * The unsaved dot is deliberately present-but-hidden API surface: WP-G4 passes
 * `dirty` once the text transaction owns a dirty flag.
 */
export function DocumentName({ name, dirty = false }: DocumentNameProps) {
  const text = useShellText();
  return (
    <span
      data-testid="document-name"
      data-dirty={dirty ? "true" : "false"}
      className="flex min-w-0 items-center gap-1"
    >
      <span className="max-w-40 truncate-line text-caption text-ink-2">
        {name ?? text("document.untitled")}
      </span>
      <span
        data-testid="document-unsaved-dot"
        aria-hidden={dirty ? undefined : true}
        title={dirty ? text("document.unsaved") : undefined}
        hidden={!dirty}
        className="h-1.5 w-1.5 shrink-0 rounded-full bg-status-orange"
      />
      {dirty ? <span className="sr-only">{text("document.unsaved")}</span> : null}
    </span>
  );
}

/**
 * 28px application bar.
 * `data-testid="appbar"`; the backend pill carries `data-status` from G0, and
 * the latency placeholder is a separate node so `compact` pills stay narrow.
 */
export function AppBar({ commandBus }: AppBarProps) {
  const t = useT();
  const text = useShellText();
  const { toast } = useToast();
  const theme = useTheme();
  const locale = useLocale();
  const digest = useStatusDigest();
  const commands = useShellCommands(commandBus);
  const density = useUiStore((state) => state.density);
  const setDensity = useUiStore((state) => state.setDensity);
  const toggleDock = useUiStore((state) => state.toggleDock);
  const toggleTimeline = useUiStore((state) => state.toggleTimeline);
  const leftCollapsed = useUiStore((state) => state.leftCollapsed);
  const rightCollapsed = useUiStore((state) => state.rightCollapsed);
  const bottomCollapsed = useUiStore((state) => state.bottomCollapsed);

  const [moreOpen, setMoreOpen] = useState(false);
  const [infoOpen, setInfoOpen] = useState(false);

  const moreItems: MenuItemDescriptor[] = [
    {
      id: "theme.light",
      label: text("theme.light"),
      icon: Sun,
      checked: theme.mode === "light",
      onSelect: () => theme.setMode("light"),
    },
    {
      id: "theme.dark",
      label: text("theme.dark"),
      icon: Moon,
      checked: theme.mode === "dark",
      onSelect: () => theme.setMode("dark"),
    },
    {
      id: "theme.system",
      label: text("theme.system"),
      icon: Monitor,
      checked: theme.mode === "system",
      onSelect: () => theme.setMode("system"),
    },
    {
      id: "density.compact",
      label: text("density.compact"),
      icon: AlignJustify,
      checked: density === "compact",
      separatorBefore: true,
      onSelect: () => setDensity("compact"),
    },
    {
      id: "density.regular",
      label: text("density.regular"),
      icon: AlignJustify,
      checked: density === "regular",
      onSelect: () => setDensity("regular"),
    },
    {
      id: "panel.left",
      label: text("menu.panelLeft"),
      icon: ListTree,
      checked: !leftCollapsed,
      separatorBefore: true,
      onSelect: () => toggleDock("left"),
    },
    {
      id: "panel.right",
      label: text("menu.panelRight"),
      icon: SlidersHorizontal,
      checked: !rightCollapsed,
      onSelect: () => toggleDock("right"),
    },
    {
      id: "panel.timeline",
      label: text("menu.panelTimeline"),
      icon: AlignJustify,
      checked: !bottomCollapsed,
      onSelect: () => toggleTimeline(),
    },
    {
      id: "language.zh",
      label: text("language.zh"),
      checked: locale === "zh-CN",
      separatorBefore: true,
      onSelect: () => setLocale("zh-CN"),
    },
    {
      id: "language.en",
      label: text("language.en"),
      checked: locale === "en",
      onSelect: () => setLocale("en"),
    },
    {
      id: "about",
      label: t("menu.about"),
      icon: Info,
      separatorBefore: true,
      onSelect: () =>
        toast({
          kind: "info",
          title: t("menu.about"),
          description: text("about.body"),
        }),
    },
  ];

  return (
    <header
      data-testid="appbar"
      role="banner"
      data-density={density}
      style={{ height: SHELL_METRICS.appBarHeight }}
      className="mat-chrome relative z-chrome flex shrink-0 items-center gap-2 border-b border-separator px-5 text-caption"
    >
      {/* ── left: brand · document · mock marker ───────────────────────── */}
      <div className="flex min-w-0 items-center gap-2">
        <span
          data-testid="app-brand"
          className="shrink-0 font-mono text-caption2 font-bold text-accent"
        >
          ◆ AETHER-CAD
        </span>
        <span aria-hidden="true" className="h-3.5 w-px shrink-0 bg-separator" />
        <DocumentName />
        <MockDataBadge />
      </div>

      <span className="min-w-0 flex-1" />

      {/* ── centre-right: kernel state + latency placeholder ───────────── */}
      <div data-testid="appbar-backend" className="flex shrink-0 items-center gap-1.5">
        <StatusPill
          status={digest.backend.status}
          text={digest.backend.text}
          detail={digest.backend.detail}
          compact
        />
        {digest.backend.raw === "live" ? (
          <span
            data-testid="appbar-latency"
            title={`${text("status.latency")} —`}
            className="tnum text-caption2 text-ink-3"
          >
            {digest.backend.latencyText}
          </span>
        ) : null}
      </div>

      <span aria-hidden="true" className="h-3.5 w-px shrink-0 bg-separator" />

      {/* ── right: palette · info · more ───────────────────────────────── */}
      <div className="flex shrink-0 items-center gap-0.5">
        <Button
          data-testid="command-palette-button"
          variant="ghost"
          size="sm"
          className="gap-1 px-1.5 text-ink-2"
          onClick={() => commands.execute(COMMAND_PALETTE_OPEN)}
          aria-keyshortcuts="⌘K"
          title={text("appbar.palette")}
        >
          <Icon icon={Command} size={16} />
          <span className="text-caption2 text-ink-3">⌘K</span>
          <span className="sr-only">{text("appbar.palette")}</span>
        </Button>

        <Popover
          open={infoOpen}
          onOpenChange={setInfoOpen}
          ariaLabel={text("appbar.info")}
          placement="bottom-end"
          trigger={(props: PopoverTriggerProps) => (
            <button
              {...props}
              type="button"
              data-testid="appbar-info"
              aria-label={text("appbar.info")}
              title={text("appbar.info")}
              className={TRIGGER_ICON_CLASSES}
            >
              <Icon icon={Info} size={16} />
            </button>
          )}
        >
          <div data-testid="appbar-info-panel" className="w-64 space-y-1 text-footnote">
            <p className="text-body-em text-ink">{t("menu.about")}</p>
            <p className="text-ink-2">{text("about.body")}</p>
            <dl className="mt-2 grid grid-cols-[auto_1fr] gap-x-2 gap-y-1 text-caption text-ink-3">
              <dt>{text("about.mode")}</dt>
              <dd data-testid="appbar-info-mode" className="tnum text-ink-2">
                {digest.backend.raw}
              </dd>
              <dt>{text("about.endpoint")}</dt>
              <dd className="truncate-line text-ink-2">{digest.backend.endpoint}</dd>
              <dt>{text("about.locale")}</dt>
              <dd className="text-ink-2">{locale}</dd>
            </dl>
            <p className="pt-1 text-caption text-ink-3">{text("about.wave")}</p>
          </div>
        </Popover>

        <Menu
          items={moreItems}
          open={moreOpen}
          onOpenChange={setMoreOpen}
          ariaLabel={text("appbar.more")}
          align="end"
          trigger={(props: MenuTriggerProps) => (
            <button
              {...props}
              type="button"
              data-testid="appbar-more"
              aria-label={text("appbar.more")}
              title={text("appbar.more")}
              className={TRIGGER_ICON_CLASSES}
            >
              <Icon icon={MoreHorizontal} size={16} />
            </button>
          )}
        />
      </div>
    </header>
  );
}
