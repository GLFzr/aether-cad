/**
 * AETHER-CAD · Honest command catalog (WP-G2)
 * ============================================================================
 * Every command the workbench can offer, in six display groups (视图 / 面板 /
 * 文档与交付 / 检查 / 建模 / 帮助) mapped onto the seven frozen menu categories.
 *
 * HONESTY CONTRACT (plan §5.1 #5, 05 §6.2):
 *  1. A modeling command's *only* product is a real `let …;` DSL statement
 *     appended to `cadStore.sourceCode`, followed by a rebuild. Templates use
 *     the real operator signatures (05 §3.3, verified against
 *     `crates/aether-lang/src/evaluator.rs`).
 *  2. Commands that need another work package carry `requires` + `pendingReason`.
 *     They resolve to `pending` until that host registers the capability, and
 *     dispatch only explains the missing wiring.
 *  3. Capabilities the kernel explicitly refuses (assembly DSL, library-only
 *     interference, analytic-only IGES) are `enabled: false` with the documented
 *     reason — they never appear as working buttons.
 *  4. Live commands report real data only: export uses the real
 *     `/api/export/*` response (or the offline provider), metrics come from the
 *     current evaluation snapshot, save/open move the real source text.
 */
import type { CommandCategory } from "../design/contracts";
import type {
  Command,
  CommandArgument,
  CommandGroupId,
  CommandRequirement,
  CommandTextKey,
} from "./types";
import { getCommandHost } from "./host";
import type { DisplayStyle, StandardView, ViewportCommandApi } from "./host";
import { commandText } from "./messages";
import { notifyCommand } from "./feedback";
import { openPalette, openHelp, openAbout } from "./overlays";
import { insertOperatorStatement } from "./apply";
import { byteSize, copyText, downloadText } from "./transfer";
import { formatNumber } from "../components/primitives";
import { useCadStore } from "../store/cadStore";
import type { FaceMetadataContract } from "../types/contracts";
import { findLastHandleName, lookupOperator } from "./dsl";

/* ==========================================================================
 * Small helpers
 * ========================================================================== */

/** Localized message shortcut (non-React: current locale at call time). */
function text(key: CommandTextKey, vars?: Record<string, string | number>): string {
  return commandText(key, vars);
}

function missingHost(capability: string): Error {
  return new Error(text("cmd.host.missing", { capability }));
}

/** A requirement whose availability is "the host registered this function". */
function hostRequirement(
  wp: CommandRequirement["wp"],
  capability: string,
  isAvailable: () => boolean
): CommandRequirement {
  return { wp, capability, isAvailable };
}

/** Argument tuple of one viewport method (optional methods included). */
type ViewportMethodArgs<K extends keyof ViewportCommandApi> = ViewportCommandApi[K] extends
  | ((...args: infer A) => unknown)
  | undefined
  ? A
  : never;

/** Keys of `ViewportCommandApi` that are callable (excludes `getState`). */
type ViewportMethod = {
  [K in keyof ViewportCommandApi]-?: ViewportCommandApi[K] extends
    | ((...args: never[]) => unknown)
    | undefined
    ? K
    : never;
}[keyof ViewportCommandApi];

/** Availability of one viewport method. */
function viewportAvailable(method: ViewportMethod): () => boolean {
  return () => typeof getCommandHost().viewport?.[method] === "function";
}

/** Invoke a viewport host method, refusing loudly when it disappeared. */
function invokeViewport<K extends ViewportMethod>(
  method: K,
  ...args: ViewportMethodArgs<K>
): void {
  const api = getCommandHost().viewport;
  const fn = api?.[method];
  if (typeof fn !== "function") throw missingHost(`viewport.${String(method)}`);
  (fn as (...fnArgs: ViewportMethodArgs<K>) => void)(...args);
}

interface HostCommandSpec {
  readonly id: string;
  readonly titleKey: CommandTextKey;
  readonly category: CommandCategory;
  readonly group?: CommandGroupId;
  readonly icon?: string;
  readonly aliases?: readonly string[];
  readonly keywords?: readonly string[];
  readonly hidden?: boolean;
  readonly dangerous?: boolean;
  readonly requires: readonly CommandRequirement[];
  readonly pendingReason: CommandTextKey;
  readonly available?: () => boolean;
  readonly unavailableReason?: CommandTextKey;
  readonly execute: () => void | Promise<void>;
}

/** Build a command that depends on a registered host capability. */
function hostCommand(spec: HostCommandSpec): Command {
  return {
    id: spec.id,
    titleKey: spec.titleKey,
    category: spec.category,
    ...(spec.group ? { group: spec.group } : {}),
    ...(spec.icon ? { icon: spec.icon } : {}),
    ...(spec.aliases ? { aliases: spec.aliases } : {}),
    ...(spec.keywords ? { keywords: spec.keywords } : {}),
    ...(spec.hidden ? { hidden: true } : {}),
    ...(spec.dangerous ? { dangerous: true } : {}),
    requires: spec.requires,
    pendingReason: spec.pendingReason,
    ...(spec.available ? { available: spec.available } : {}),
    ...(spec.unavailableReason ? { unavailableReason: spec.unavailableReason } : {}),
    execute: spec.execute,
  };
}

/** Shortcut for "needs the G3 viewport": one requirement + the honest reason. */
function viewportCommand(
  spec: Omit<HostCommandSpec, "category" | "requires" | "pendingReason" | "execute"> & {
    readonly method: ViewportMethod;
    readonly pendingReason?: CommandTextKey;
    readonly run: () => void;
  }
): Command {
  return hostCommand({
    id: spec.id,
    titleKey: spec.titleKey,
    category: "view",
    group: spec.group ?? "view",
    ...(spec.icon ? { icon: spec.icon } : {}),
    ...(spec.aliases ? { aliases: spec.aliases } : {}),
    ...(spec.keywords ? { keywords: spec.keywords } : {}),
    ...(spec.hidden ? { hidden: spec.hidden } : {}),
    requires: [hostRequirement("G3", `viewport.${String(spec.method)}`, viewportAvailable(spec.method))],
    pendingReason: spec.pendingReason ?? "cmd.pending.viewport",
    execute: spec.run,
  });
}

/* ==========================================================================
 * 视图 / 面板
 * ========================================================================== */

const STANDARD_VIEWS: readonly {
  readonly id: string;
  readonly titleKey: CommandTextKey;
  readonly view: StandardView;
  readonly aliases: readonly string[];
}[] = [
  { id: "view.front", titleKey: "view.front", view: "front", aliases: ["front", "前视"] },
  { id: "view.top", titleKey: "view.top", view: "top", aliases: ["top", "俯视"] },
  { id: "view.right", titleKey: "view.right", view: "right", aliases: ["right", "右视"] },
  { id: "view.iso", titleKey: "view.isometric", view: "iso", aliases: ["iso", "isometric", "等轴测"] },
  { id: "view.back", titleKey: "view.back", view: "back", aliases: ["back", "后视"] },
  { id: "view.left", titleKey: "view.left", view: "left", aliases: ["left", "左视"] },
  { id: "view.bottom", titleKey: "view.bottom", view: "bottom", aliases: ["bottom", "底视"] },
] as const;

const VIEW_COMMANDS: readonly Command[] = [
  viewportCommand({
    id: "view.fit",
    titleKey: "view.fit",
    icon: "Maximize",
    aliases: ["fit", "zoomfit", "适配"],
    keywords: ["zoom", "extents"],
    method: "fit",
    run: () => invokeViewport("fit"),
  }),
  viewportCommand({
    id: "view.reset",
    titleKey: "view.reset",
    icon: "RotateCcw",
    aliases: ["reset"],
    method: "resetView",
    run: () => invokeViewport("resetView"),
  }),
  viewportCommand({
    id: "view.zoomIn",
    titleKey: "cmd.view.zoomIn",
    icon: "ZoomIn",
    aliases: ["zoomin", "放大"],
    method: "zoomIn",
    run: () => invokeViewport("zoomIn"),
  }),
  viewportCommand({
    id: "view.zoomOut",
    titleKey: "cmd.view.zoomOut",
    icon: "ZoomOut",
    aliases: ["zoomout", "缩小"],
    method: "zoomOut",
    run: () => invokeViewport("zoomOut"),
  }),
  ...STANDARD_VIEWS.map((entry) =>
    viewportCommand({
      id: entry.id,
      titleKey: entry.titleKey,
      icon: "Cube",
      aliases: entry.aliases,
      method: "setStandardView",
      run: () => invokeViewport("setStandardView", entry.view),
    })
  ),
  /* display styles: cycle (W) + the four explicit styles from 03 §2.3 */
  hostCommand({
    id: "view.display.cycle",
    titleKey: "cmd.view.display.cycle",
    category: "view",
    group: "view",
    icon: "Layers",
    aliases: ["display", "style", "displaymode"],
    keywords: ["shaded", "wireframe", "transparent"],
    requires: [hostRequirement("G3", "viewport.setDisplayStyle", viewportAvailable("setDisplayStyle"))],
    pendingReason: "cmd.pending.viewport",
    execute: () => {
      const api = getCommandHost().viewport;
      if (!api?.setDisplayStyle) throw missingHost("viewport.setDisplayStyle");
      const order: readonly DisplayStyle[] = ["shaded", "edges", "wire", "transparent"];
      const current = api.getState?.().displayStyle ?? "shaded";
      const index = order.indexOf(current);
      invokeViewport("setDisplayStyle", order[(index + 1) % order.length]);
    },
  }),
  ...(
    [
      { id: "view.display.shaded", titleKey: "cmd.view.display.shaded", style: "shaded", aliases: ["shaded"] },
      { id: "view.display.edges", titleKey: "cmd.view.display.edges", style: "edges", aliases: ["edges"] },
      { id: "view.display.wire", titleKey: "cmd.view.display.wire", style: "wire", aliases: ["wire", "wireframe"] },
      {
        id: "view.display.transparent",
        titleKey: "cmd.view.display.transparent",
        style: "transparent",
        aliases: ["transparent", "ghost"],
      },
    ] as const
  ).map((entry) =>
    viewportCommand({
      id: entry.id,
      titleKey: entry.titleKey,
      icon: "Layers",
      aliases: entry.aliases,
      method: "setDisplayStyle",
      run: () => invokeViewport("setDisplayStyle", entry.style),
    })
  ),
  viewportCommand({
    id: "view.section.toggle",
    titleKey: "cmd.view.section.toggle",
    icon: "Scissors",
    aliases: ["section", "剖切"],
    keywords: ["clip", "cut"],
    method: "toggleSection",
    run: () => invokeViewport("toggleSection"),
  }),
  viewportCommand({
    id: "view.section.flip",
    titleKey: "cmd.view.section.flip",
    icon: "FlipHorizontal",
    aliases: ["flip", "sectionflip"],
    method: "flipSection",
    run: () => invokeViewport("flipSection"),
  }),
  hostCommand({
    id: "view.section.on",
    titleKey: "cmd.view.section.on",
    category: "view",
    group: "view",
    icon: "Scissors",
    aliases: ["sectionon"],
    keywords: ["剖切 开"],
    requires: [hostRequirement("G3", "viewport.setSection", viewportAvailable("setSection"))],
    pendingReason: "cmd.pending.viewport",
    execute: () => invokeViewport("setSection", true),
  }),
  hostCommand({
    id: "view.section.off",
    titleKey: "cmd.view.section.off",
    category: "view",
    group: "view",
    icon: "Scissors",
    aliases: ["sectionoff"],
    keywords: ["剖切 关"],
    requires: [hostRequirement("G3", "viewport.setSection", viewportAvailable("setSection"))],
    pendingReason: "cmd.pending.viewport",
    execute: () => invokeViewport("setSection", false),
  }),
  hostCommand({
    id: "view.viewcube.toggle",
    titleKey: "cmd.view.viewcube.toggle",
    category: "view",
    group: "view",
    icon: "Box",
    aliases: ["viewcube", "cube"],
    requires: [
      hostRequirement("G3", "viewport.setViewCubeVisible", viewportAvailable("setViewCubeVisible")),
    ],
    pendingReason: "cmd.pending.viewport",
    execute: () => {
      const api = getCommandHost().viewport;
      if (!api?.setViewCubeVisible) throw missingHost("viewport.setViewCubeVisible");
      const visible = api.getState?.().viewCubeVisible ?? true;
      invokeViewport("setViewCubeVisible", !visible);
    },
  }),
  hostCommand({
    id: "view.units.mm",
    titleKey: "cmd.view.units.mm",
    category: "view",
    group: "view",
    icon: "Ruler",
    aliases: ["mm", "unitsmm"],
    requires: [hostRequirement("G1", "units.setDisplayUnit", () => typeof getCommandHost().units?.setDisplayUnit === "function")],
    pendingReason: "cmd.pending.units",
    execute: () => {
      const api = getCommandHost().units;
      if (!api?.setDisplayUnit) throw missingHost("units.setDisplayUnit");
      api.setDisplayUnit("mm");
    },
  }),
  hostCommand({
    id: "view.units.in",
    titleKey: "cmd.view.units.in",
    category: "view",
    group: "view",
    icon: "Ruler",
    aliases: ["inch", "in", "unitsin"],
    requires: [hostRequirement("G1", "units.setDisplayUnit", () => typeof getCommandHost().units?.setDisplayUnit === "function")],
    pendingReason: "cmd.pending.units",
    execute: () => {
      const api = getCommandHost().units;
      if (!api?.setDisplayUnit) throw missingHost("units.setDisplayUnit");
      api.setDisplayUnit("in");
    },
  }),
  hostCommand({
    id: "view.filter.face",
    titleKey: "cmd.view.filter.face",
    category: "view",
    group: "view",
    icon: "MousePointer2",
    aliases: ["filterface"],
    requires: [
      hostRequirement("G3", "filter.setPickingFilter", () => typeof getCommandHost().filter?.setPickingFilter === "function"),
    ],
    pendingReason: "cmd.pending.filter",
    execute: () => {
      const api = getCommandHost().filter;
      if (!api?.setPickingFilter) throw missingHost("filter.setPickingFilter");
      api.setPickingFilter("face");
    },
  }),
  hostCommand({
    id: "view.filter.edge",
    titleKey: "cmd.view.filter.edge",
    category: "view",
    group: "view",
    icon: "MousePointer2",
    aliases: ["filteredge"],
    requires: [
      hostRequirement("G3", "filter.setPickingFilter", () => typeof getCommandHost().filter?.setPickingFilter === "function"),
    ],
    pendingReason: "cmd.pending.filter",
    execute: () => {
      const api = getCommandHost().filter;
      if (!api?.setPickingFilter) throw missingHost("filter.setPickingFilter");
      api.setPickingFilter("edge");
    },
  }),
  {
    id: "view.fullscreen",
    titleKey: "cmd.view.fullscreen",
    category: "view",
    group: "view",
    icon: "Maximize2",
    aliases: ["fullscreen"],
    keywords: ["全屏"],
    execute: async () => {
      const element = typeof document === "undefined" ? null : document.documentElement;
      if (!element) throw new Error(text("cmd.toast.fullscreen.unavailable"));
      if (document.fullscreenElement) {
        await document.exitFullscreen?.();
        notifyCommand({ kind: "info", title: text("cmd.toast.fullscreen.title"), description: text("cmd.toast.fullscreen.off") });
        return;
      }
      if (typeof element.requestFullscreen !== "function") {
        notifyCommand({
          kind: "warning",
          title: text("cmd.toast.fullscreen.title"),
          description: text("cmd.toast.fullscreen.unavailable"),
        });
        return;
      }
      await element.requestFullscreen();
      notifyCommand({ kind: "info", title: text("cmd.toast.fullscreen.title"), description: text("cmd.toast.fullscreen.description") });
    },
  },
] as const;

const PANEL_COMMANDS: readonly Command[] = [
  hostCommand({
    id: "panel.left.toggle",
    titleKey: "cmd.panel.left",
    category: "view",
    group: "panel",
    icon: "PanelLeft",
    aliases: ["panel left", "设计历史"],
    requires: [hostRequirement("G1", "panels.toggle", () => typeof getCommandHost().panels?.toggle === "function")],
    pendingReason: "cmd.pending.panels",
    execute: () => {
      const api = getCommandHost().panels;
      if (!api?.toggle) throw missingHost("panels.toggle");
      api.toggle("left");
    },
  }),
  hostCommand({
    id: "panel.right.toggle",
    titleKey: "cmd.panel.right",
    category: "view",
    group: "panel",
    icon: "PanelRight",
    aliases: ["panel right", "属性检查器"],
    requires: [hostRequirement("G1", "panels.toggle", () => typeof getCommandHost().panels?.toggle === "function")],
    pendingReason: "cmd.pending.panels",
    execute: () => {
      const api = getCommandHost().panels;
      if (!api?.toggle) throw missingHost("panels.toggle");
      api.toggle("right");
    },
  }),
  hostCommand({
    id: "panel.timeline.toggle",
    titleKey: "cmd.panel.timeline",
    category: "view",
    group: "panel",
    icon: "PanelBottom",
    aliases: ["timeline", "时间线"],
    requires: [
      hostRequirement("G4", "timeline.toggleDrawer", () => typeof getCommandHost().timeline?.toggleDrawer === "function"),
    ],
    pendingReason: "cmd.pending.timeline",
    execute: () => {
      const api = getCommandHost().timeline;
      if (!api?.toggleDrawer) throw missingHost("timeline.toggleDrawer");
      api.toggleDrawer();
    },
  }),
  hostCommand({
    id: "panel.commandbar.toggle",
    titleKey: "cmd.panel.commandbar",
    category: "view",
    group: "panel",
    icon: "PanelTop",
    aliases: ["commandbar", "命令区"],
    requires: [hostRequirement("G1", "commandBar.toggle", () => typeof getCommandHost().commandBar?.toggle === "function")],
    pendingReason: "cmd.pending.panels",
    execute: () => {
      const api = getCommandHost().commandBar;
      if (!api?.toggle) throw missingHost("commandBar.toggle");
      api.toggle();
    },
  }),
] as const;

/* ==========================================================================
 * 文件 / 编辑
 * ========================================================================== */

const FILE_COMMANDS: readonly Command[] = [
  {
    id: "file.open",
    titleKey: "cmd.file.open",
    category: "file",
    group: "file",
    icon: "FolderOpen",
    aliases: ["open", "打开"],
    keywords: ["aether"],
    execute: () => {
      if (typeof document === "undefined") {
        throw new Error(text("cmd.toast.openFailed", { reason: "document unavailable" }));
      }
      const input = document.createElement("input");
      input.type = "file";
      input.accept = ".aether,.txt,text/plain";
      input.style.display = "none";
      input.onchange = () => {
        const file = input.files?.[0];
        if (!file) return;
        void (async () => {
          try {
            const source = typeof file.text === "function" ? await file.text() : await readFileText(file);
            const { applySourceEdit } = await import("./apply");
            const applied = await applySourceEdit(source);
            notifyCommand({
              kind: applied.error ? "warning" : "success",
              title: text("cmd.toast.opened.title"),
              description: text("cmd.toast.opened.description", { name: file.name, bytes: byteSize(source) }),
            });
          } catch (error) {
            notifyCommand({
              kind: "error",
              title: text("cmd.toast.openFailed", {
                reason: error instanceof Error ? error.message : String(error),
              }),
            });
          } finally {
            input.remove();
          }
        })();
      };
      document.body.appendChild(input);
      input.click();
    },
  },
  {
    id: "file.saveCopy",
    titleKey: "cmd.file.saveCopy",
    category: "file",
    group: "file",
    icon: "FileDown",
    aliases: ["save", "savecopy", "保存"],
    keywords: ["aether", "download"],
    execute: () => {
      const source = useCadStore.getState().sourceCode;
      if (source.trim().length === 0) {
        notifyCommand({
          kind: "warning",
          title: text("cmd.toast.saved.title"),
          description: text("cmd.toast.saveEmpty"),
        });
        return;
      }
      const bytes = downloadText("AetherPart.aether", source);
      notifyCommand({
        kind: "success",
        title: text("cmd.toast.saved.title"),
        description: text("cmd.toast.saved.description", { filename: "AetherPart.aether", bytes }),
      });
    },
  },
  hostCommand({
    id: "settings.preferences",
    titleKey: "cmd.settings.preferences",
    category: "file",
    group: "file",
    icon: "Settings2",
    aliases: ["preferences", "settings", "设置"],
    requires: [
      hostRequirement("G1", "settings.openPreferences", () =>
        typeof getCommandHost().settings?.openPreferences === "function"
      ),
    ],
    pendingReason: "cmd.pending.preferences",
    execute: () => {
      const api = getCommandHost().settings;
      if (!api?.openPreferences) throw missingHost("settings.openPreferences");
      api.openPreferences();
    },
  }),
] as const;

/** Read a File without the modern `File.text()` helper (older webviews). */
function readFileText(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(typeof reader.result === "string" ? reader.result : "");
    reader.onerror = () => reject(reader.error ?? new Error("FileReader failed"));
    reader.readAsText(file);
  });
}

const EDIT_COMMANDS: readonly Command[] = [
  hostCommand({
    id: "edit.undo",
    titleKey: "menu.undo",
    category: "edit",
    group: "edit",
    icon: "Undo2",
    aliases: ["undo"],
    requires: [hostRequirement("G4", "history.undo", () => typeof getCommandHost().history?.undo === "function")],
    pendingReason: "cmd.pending.history",
    available: () => getCommandHost().history?.canUndo?.() ?? true,
    unavailableReason: "cmd.disabled.noUndo",
    execute: () => {
      const api = getCommandHost().history;
      if (!api?.undo) throw missingHost("history.undo");
      api.undo();
    },
  }),
  hostCommand({
    id: "edit.redo",
    titleKey: "menu.redo",
    category: "edit",
    group: "edit",
    icon: "Redo2",
    aliases: ["redo"],
    requires: [hostRequirement("G4", "history.redo", () => typeof getCommandHost().history?.redo === "function")],
    pendingReason: "cmd.pending.history",
    available: () => getCommandHost().history?.canRedo?.() ?? true,
    unavailableReason: "cmd.disabled.noRedo",
    execute: () => {
      const api = getCommandHost().history;
      if (!api?.redo) throw missingHost("history.redo");
      api.redo();
    },
  }),
  hostCommand({
    id: "edit.deleteFeature",
    titleKey: "cmd.edit.deleteFeature",
    category: "edit",
    group: "edit",
    icon: "Trash2",
    aliases: ["delete", "removefeature"],
    dangerous: true,
    requires: [
      hostRequirement("G4", "selection.deleteSelectedFeature", () =>
        typeof getCommandHost().selection?.deleteSelectedFeature === "function"
      ),
    ],
    pendingReason: "cmd.pending.tree",
    available: () => getCommandHost().selection?.canDelete?.() ?? true,
    unavailableReason: "cmd.disabled.noDelete",
    execute: () => {
      const api = getCommandHost().selection;
      if (!api?.deleteSelectedFeature) throw missingHost("selection.deleteSelectedFeature");
      api.deleteSelectedFeature();
    },
  }),
  hostCommand({
    id: "edit.rollback",
    titleKey: "cmd.edit.rollback",
    category: "edit",
    group: "edit",
    icon: "History",
    aliases: ["rollback"],
    requires: [
      hostRequirement("G4", "selection.rollbackToSelectedStep", () =>
        typeof getCommandHost().selection?.rollbackToSelectedStep === "function"
      ),
    ],
    pendingReason: "cmd.pending.tree",
    available: () => getCommandHost().selection?.canRollback?.() ?? true,
    unavailableReason: "cmd.disabled.noRollback",
    execute: () => {
      const api = getCommandHost().selection;
      if (!api?.rollbackToSelectedStep) throw missingHost("selection.rollbackToSelectedStep");
      api.rollbackToSelectedStep();
    },
  }),
] as const;

/* ==========================================================================
 * 建模 — product = a real DSL statement appended to the source
 * ========================================================================== */

interface ModelCommandSpec {
  readonly id: string;
  readonly titleKey: CommandTextKey;
  readonly operator: string;
  readonly aliases: readonly string[];
  readonly keywords?: readonly string[];
  readonly icon?: string;
  readonly noteKey?: CommandTextKey;
  /** Parameter hints for Tab completion / the parameter follow-up prompt. */
  readonly arguments?: readonly CommandArgument[];
}

/** True when the source has a named handle a feature operator can pipe from. */
function hasUpstreamHandle(): boolean {
  return findLastHandleName(useCadStore.getState().sourceCode) !== null;
}

function modelCommand(spec: ModelCommandSpec): Command {
  const operator = lookupOperator(spec.operator);
  const needsUpstream = operator?.needsUpstream ?? false;
  return {
    id: spec.id,
    titleKey: spec.titleKey,
    category: "model",
    group: "model",
    ...(spec.icon ? { icon: spec.icon } : {}),
    aliases: spec.aliases,
    ...(spec.keywords ? { keywords: spec.keywords } : {}),
    ...(spec.arguments ? { arguments: spec.arguments } : {}),
    ...(needsUpstream
      ? {
          available: hasUpstreamHandle,
          unavailableReason: "cmd.line.noUpstream" as CommandTextKey,
        }
      : {}),
    execute: async () => {
      const outcome = await insertOperatorStatement(spec.operator);
      if (!outcome.ok && outcome.applied?.error) {
        // apply.ts already reported the backend refusal; nothing else to do.
        return;
      }
    },
  };
}

const MODEL_COMMANDS: readonly Command[] = [
  {
    id: "model.boolean",
    titleKey: "cmd.model.boolean",
    category: "model",
    group: "model",
    icon: "Boxes",
    aliases: ["boolean", "bool", "布尔"],
    keywords: ["union", "subtract", "intersect"],
    execute: () => openPalette("bool"),
  },
  modelCommand({
    id: "model.boolean.union",
    titleKey: "model.union",
    operator: "boolean_union",
    aliases: ["union", "bool-union"],
    keywords: ["并集", "boolean_union"],
  }),
  modelCommand({
    id: "model.boolean.subtract",
    titleKey: "model.subtract",
    operator: "boolean_subtract",
    aliases: ["subtract", "difference", "bool-subtract"],
    keywords: ["差集", "boolean_subtract"],
  }),
  modelCommand({
    id: "model.boolean.intersect",
    titleKey: "model.intersect",
    operator: "boolean_intersect",
    aliases: ["intersect", "bool-intersect"],
    keywords: ["交集", "boolean_intersect"],
  }),
  modelCommand({
    id: "model.hole",
    titleKey: "model.hole",
    operator: "drill_hole",
    aliases: ["hole", "drill", "drill_hole"],
    keywords: ["孔", "打孔"],
    icon: "Cylinder",
    arguments: [
      { name: "diameter", hint: "mm" },
      { name: "depth", hint: "mm" },
      { name: "center", hint: "[x, y, z] mm" },
    ],
  }),
  modelCommand({
    id: "model.counterbore",
    titleKey: "cmd.model.counterbore",
    operator: "counterbore",
    aliases: ["counterbore", "cbore"],
    keywords: ["沉头"],
    arguments: [
      { name: "cbore_diam", hint: "mm" },
      { name: "cbore_depth", hint: "mm" },
      { name: "bore_diam", hint: "mm" },
    ],
  }),
  modelCommand({
    id: "model.shell",
    titleKey: "model.shell",
    operator: "shell",
    aliases: ["shell", "抽壳"],
    icon: "Box",
    arguments: [
      { name: "thickness", hint: "mm" },
      { name: "open_faces", hint: "selector" },
    ],
  }),
  modelCommand({
    id: "model.fillet",
    titleKey: "model.fillet",
    operator: "fillet",
    aliases: ["fillet", "radius", "r"],
    keywords: ["圆角"],
    icon: "Spline",
    arguments: [
      { name: "radius", hint: "mm" },
      { name: "target", hint: "selector" },
    ],
  }),
  modelCommand({
    id: "model.chamfer",
    titleKey: "model.chamfer",
    operator: "chamfer",
    aliases: ["chamfer", "bevel"],
    keywords: ["倒角"],
    arguments: [
      { name: "distance", hint: "mm" },
      { name: "target", hint: "selector" },
    ],
  }),
  {
    id: "model.pattern",
    titleKey: "cmd.model.pattern.choose",
    category: "model",
    group: "model",
    icon: "Grid3x3",
    aliases: ["pattern", "array", "阵列"],
    keywords: ["linear", "circular"],
    execute: () => openPalette("pattern"),
  },
  modelCommand({
    id: "model.pattern.linear",
    titleKey: "cmd.model.pattern.linear",
    operator: "linear_pattern",
    aliases: ["pattern-linear", "array-linear"],
    keywords: ["线性阵列"],
    arguments: [
      { name: "count_x", hint: "≤16" },
      { name: "count_y", hint: "≤16" },
      { name: "spacing_x", hint: "mm" },
      { name: "hole_diam", hint: "mm" },
    ],
  }),
  modelCommand({
    id: "model.pattern.circular",
    titleKey: "cmd.model.pattern.circular",
    operator: "pattern_circular",
    aliases: ["pattern-circular", "array-circular"],
    keywords: ["圆周阵列"],
    arguments: [
      { name: "count", hint: "≤32" },
      { name: "pcd", hint: "mm" },
      { name: "hole_diam", hint: "mm" },
    ],
  }),
  modelCommand({
    id: "model.mirror",
    titleKey: "model.mirror",
    operator: "mirror",
    aliases: ["mirror", "镜像"],
    icon: "FlipHorizontal",
  }),
  modelCommand({
    id: "model.nurbs",
    titleKey: "cmd.model.nurbs",
    operator: "nurbs_patch",
    aliases: ["nurbs", "surface", "patch"],
    keywords: ["NURBS 曲面"],
    icon: "Spline",
  }),
  modelCommand({
    id: "model.gear",
    titleKey: "cmd.model.gear",
    operator: "gear",
    aliases: ["gear", "involute"],
    keywords: ["齿轮"],
    icon: "Cog",
  }),
  modelCommand({
    id: "model.thread",
    titleKey: "cmd.model.thread",
    operator: "thread",
    aliases: ["thread", "metric-thread"],
    keywords: ["螺纹"],
    icon: "CircleDot",
  }),
  modelCommand({
    id: "model.helix",
    titleKey: "cmd.model.helix",
    operator: "helix",
    aliases: ["helix", "spring"],
    keywords: ["螺旋"],
  }),
  modelCommand({
    id: "model.box",
    titleKey: "cmd.model.box",
    operator: "box",
    aliases: ["box", "cube", "立方体"],
    keywords: ["长方体"],
    icon: "Box",
  }),
  modelCommand({
    id: "model.cylinder",
    titleKey: "cmd.model.cylinder",
    operator: "cylinder",
    aliases: ["cylinder", "cyl"],
    keywords: ["圆柱"],
    icon: "Cylinder",
  }),
  modelCommand({
    id: "model.sphere",
    titleKey: "cmd.model.sphere",
    operator: "sphere",
    aliases: ["sphere", "ball"],
    keywords: ["球"],
    icon: "Circle",
  }),
  modelCommand({
    id: "model.extrude",
    titleKey: "model.extrude",
    operator: "extrude",
    aliases: ["extrude", "拉伸"],
  }),
  modelCommand({
    id: "model.revolve",
    titleKey: "model.revolve",
    operator: "revolve",
    aliases: ["revolve", "旋转"],
  }),
  modelCommand({
    id: "model.sweep",
    titleKey: "cmd.model.sweep",
    operator: "sweep",
    aliases: ["sweep", "扫掠"],
  }),
  modelCommand({
    id: "model.loft",
    titleKey: "cmd.model.loft",
    operator: "loft_g3",
    aliases: ["loft", "blend", "放样"],
  }),
  modelCommand({
    id: "model.rib",
    titleKey: "cmd.model.rib",
    operator: "rib",
    aliases: ["rib", "筋板"],
  }),
  {
    id: "model.rebuild",
    titleKey: "cmd.model.rebuild",
    category: "model",
    group: "model",
    icon: "RefreshCw",
    aliases: ["rebuild", "evaluate", "重建"],
    keywords: ["sync", "evaluate"],
    execute: async () => {
      const store = useCadStore.getState();
      await store.syncWithBackend();
    },
  },
  {
    id: "model.mate",
    titleKey: "cmd.model.mate",
    category: "model",
    group: "model",
    icon: "Workflow",
    aliases: ["mate", "constraint", "装配约束"],
    enabled: false,
    disabledReasonKey: "cmd.disabled.assemblyRefused",
    statusKind: "library-only",
  },
  {
    id: "model.insertComponent",
    titleKey: "cmd.model.insertComponent",
    category: "model",
    group: "model",
    icon: "PackagePlus",
    aliases: ["insert", "component", "插入组件"],
    enabled: false,
    disabledReasonKey: "cmd.disabled.assemblyRefused",
    statusKind: "library-only",
  },
] as const;

/* ==========================================================================
 * 检查
 * ========================================================================== */

/** Current evaluation snapshot (null before the first successful evaluate). */
function activeSnapshot() {
  const state = useCadStore.getState();
  return state.steps[state.activeStepIndex] ?? null;
}

function hasSnapshot(): boolean {
  return activeSnapshot() !== null;
}

function formatPlain(value: number): string {
  return formatNumber(value, { unit: "", precision: 2, trimTrailingZeros: true });
}

/** Find a face's metadata in the current snapshot. */
function findFace(faceId: number | undefined): FaceMetadataContract | null {
  if (faceId === undefined) return null;
  const step = activeSnapshot();
  return step?.faces.find((face) => face.face_id === faceId) ?? null;
}

const INSPECT_COMMANDS: readonly Command[] = [
  hostCommand({
    id: "inspect.measure",
    titleKey: "inspect.measure",
    category: "inspect",
    group: "inspect",
    icon: "Ruler",
    aliases: ["measure", "距离"],
    requires: [hostRequirement("G3", "viewport.startMeasure", viewportAvailable("startMeasure"))],
    pendingReason: "cmd.pending.measure",
    execute: () => invokeViewport("startMeasure"),
  }),
  hostCommand({
    id: "inspect.dfm",
    titleKey: "cmd.inspect.dfm",
    category: "inspect",
    group: "inspect",
    icon: "ShieldCheck",
    aliases: ["dfm", "manufacturability"],
    requires: [hostRequirement("G6", "mcp.runDfm", () => typeof getCommandHost().mcp?.runDfm === "function")],
    pendingReason: "cmd.pending.mcp",
    execute: async () => {
      const api = getCommandHost().mcp;
      if (!api?.runDfm) throw missingHost("mcp.runDfm");
      await api.runDfm();
    },
  }),
  {
    id: "inspect.massProperties",
    titleKey: "cmd.inspect.massProperties",
    category: "inspect",
    group: "inspect",
    icon: "Gauge",
    aliases: ["mass", "volume", "area", "质量属性"],
    keywords: ["centroid", "mass-properties"],
    available: hasSnapshot,
    unavailableReason: "cmd.disabled.noSteps",
    execute: () => {
      const step = activeSnapshot();
      if (!step) throw new Error(text("cmd.disabled.noSteps"));
      const description = text("cmd.toast.mass.description", {
        step: step.step_index,
        volume: formatPlain(step.volume_after_mm3),
        area: formatPlain(step.surface_area_mm2),
        x: formatPlain(step.center_of_mass_mm[0]),
        y: formatPlain(step.center_of_mass_mm[1]),
        z: formatPlain(step.center_of_mass_mm[2]),
      });
      notifyCommand({
        kind: "info",
        title: text("cmd.toast.mass.title", { step: step.step_index }),
        description: `${description} · ${text("cmd.toast.mass.caveat")}`,
        durationMs: 8000,
      });
    },
  },
  {
    id: "inspect.watertight",
    titleKey: "cmd.inspect.watertight",
    category: "inspect",
    group: "inspect",
    icon: "CircleCheck",
    aliases: ["watertight", "水密"],
    available: hasSnapshot,
    unavailableReason: "cmd.disabled.noSteps",
    execute: () => {
      const step = activeSnapshot();
      if (!step) throw new Error(text("cmd.disabled.noSteps"));
      notifyCommand({
        kind: step.is_watertight ? "info" : "warning",
        title: text("cmd.toast.watertight.title"),
        description: text("cmd.toast.watertight.description", {
          step: step.step_index,
          feature: step.feature_name,
          state: step.is_watertight
            ? text("cmd.toast.watertight.yes")
            : text("cmd.toast.watertight.no"),
        }),
      });
    },
  },
  hostCommand({
    id: "inspect.parameters",
    titleKey: "inspect.parameters",
    category: "inspect",
    group: "inspect",
    icon: "SlidersHorizontal",
    aliases: ["parameters", "params", "参数"],
    requires: [
      hostRequirement("G5", "inspector.openParameterPanel", () =>
        typeof getCommandHost().inspector?.openParameterPanel === "function"
      ),
    ],
    pendingReason: "cmd.pending.params",
    execute: () => {
      const api = getCommandHost().inspector;
      if (!api?.openParameterPanel) throw missingHost("inspector.openParameterPanel");
      api.openParameterPanel();
    },
  }),
  hostCommand({
    id: "inspect.material",
    titleKey: "cmd.inspect.material",
    category: "inspect",
    group: "inspect",
    icon: "Package",
    aliases: ["material", "density", "材料"],
    requires: [
      hostRequirement("G5", "inspector.focusSection", () =>
        typeof getCommandHost().inspector?.focusSection === "function"
      ),
    ],
    pendingReason: "cmd.pending.inspector",
    execute: () => {
      const api = getCommandHost().inspector;
      if (!api?.focusSection) throw missingHost("inspector.focusSection");
      api.focusSection("material");
    },
  }),
  hostCommand({
    id: "inspect.tolerance",
    titleKey: "cmd.inspect.tolerance",
    category: "inspect",
    group: "inspect",
    icon: "Ruler",
    aliases: ["tolerance", "gdt", "公差"],
    requires: [
      hostRequirement("G5", "inspector.focusSection", () =>
        typeof getCommandHost().inspector?.focusSection === "function"
      ),
    ],
    pendingReason: "cmd.pending.inspector",
    execute: () => {
      const api = getCommandHost().inspector;
      if (!api?.focusSection) throw missingHost("inspector.focusSection");
      api.focusSection("tolerance");
    },
  }),
  hostCommand({
    id: "inspect.tree",
    titleKey: "inspect.tree",
    category: "inspect",
    group: "inspect",
    icon: "ListTree",
    aliases: ["tree", "history", "设计历史"],
    requires: [hostRequirement("G4", "tree.focus", () => typeof getCommandHost().tree?.focus === "function")],
    pendingReason: "cmd.pending.tree",
    execute: () => {
      const api = getCommandHost().tree;
      if (!api?.focus) throw missingHost("tree.focus");
      api.focus();
    },
  }),
  hostCommand({
    id: "inspect.designTable",
    titleKey: "cmd.inspect.designTable",
    category: "inspect",
    group: "inspect",
    icon: "Table2",
    aliases: ["designtable", "sweep", "参数扫描"],
    requires: [
      hostRequirement("G6", "mcp.runDesignTable", () => typeof getCommandHost().mcp?.runDesignTable === "function"),
    ],
    pendingReason: "cmd.pending.designTable",
    execute: async () => {
      const api = getCommandHost().mcp;
      if (!api?.runDesignTable) throw missingHost("mcp.runDesignTable");
      await api.runDesignTable();
    },
  }),
  {
    id: "inspect.interference",
    titleKey: "cmd.inspect.interference",
    category: "inspect",
    group: "inspect",
    icon: "AlertTriangle",
    aliases: ["interference", "clash", "干涉"],
    enabled: false,
    disabledReasonKey: "cmd.disabled.interferenceLibraryOnly",
    statusKind: "library-only",
  },
] as const;

/* ==========================================================================
 * 交付
 * ========================================================================== */

/** Real manufacturing export through the store + a real download. */
async function exportManufacturingFile(kind: "stp" | "stl"): Promise<void> {
  const { filename, content } = await useCadStore.getState().exportManufacturingFileAsync(kind);
  try {
    const bytes = downloadText(filename, content);
    notifyCommand({
      kind: "success",
      title: text("cmd.toast.exported.title"),
      description: text("cmd.toast.exported.description", { filename, bytes }),
    });
  } catch (error) {
    notifyCommand({
      kind: "error",
      title: text("cmd.toast.exportFailed.title"),
      description: text("cmd.toast.exportFailed.description", {
        reason: error instanceof Error ? error.message : String(error),
      }),
    });
  }
}

function hasSource(): boolean {
  return useCadStore.getState().sourceCode.trim().length > 0;
}

const DELIVER_COMMANDS: readonly Command[] = [
  {
    id: "deliver.export.stp",
    titleKey: "cmd.deliver.export.stp",
    category: "deliver",
    group: "deliver",
    icon: "FileDown",
    aliases: ["export", "stp", "step", "导出"],
    keywords: ["ap242"],
    available: hasSource,
    unavailableReason: "cmd.disabled.emptySource",
    execute: () => exportManufacturingFile("stp"),
  },
  {
    id: "deliver.export.stl",
    titleKey: "cmd.deliver.export.stl",
    category: "deliver",
    group: "deliver",
    icon: "FileDown",
    aliases: ["stl", "导出stl"],
    available: hasSource,
    unavailableReason: "cmd.disabled.emptySource",
    execute: () => exportManufacturingFile("stl"),
  },
  {
    id: "deliver.export.igs",
    titleKey: "cmd.deliver.export.igs",
    category: "deliver",
    group: "deliver",
    icon: "FileDown",
    aliases: ["igs", "iges"],
    enabled: false,
    disabledReasonKey: "cmd.disabled.igesAnalyticOnly",
  },
  hostCommand({
    id: "deliver.export.panel",
    titleKey: "cmd.deliver.export.panel",
    category: "deliver",
    group: "deliver",
    icon: "Package",
    aliases: ["exportpanel", "导出面板"],
    requires: [
      hostRequirement("G6", "delivery.openExportPanel", () =>
        typeof getCommandHost().delivery?.openExportPanel === "function"
      ),
    ],
    pendingReason: "cmd.pending.mcp",
    execute: () => {
      const api = getCommandHost().delivery;
      if (!api?.openExportPanel) throw missingHost("delivery.openExportPanel");
      api.openExportPanel();
    },
  }),
  hostCommand({
    id: "deliver.drawing",
    titleKey: "cmd.deliver.export.drawing",
    category: "deliver",
    group: "deliver",
    icon: "FileText",
    aliases: ["drawing", "图纸", "dxf", "svg"],
    requires: [
      hostRequirement("G6", "delivery.openDrawing", () => typeof getCommandHost().delivery?.openDrawing === "function"),
    ],
    pendingReason: "cmd.pending.drawing",
    execute: () => {
      const api = getCommandHost().delivery;
      if (!api?.openDrawing) throw missingHost("delivery.openDrawing");
      api.openDrawing();
    },
  }),
  hostCommand({
    id: "deliver.import",
    titleKey: "cmd.deliver.import",
    category: "deliver",
    group: "deliver",
    icon: "FileUp",
    aliases: ["import", "导入"],
    requires: [
      hostRequirement("G6", "delivery.openImportWizard", () =>
        typeof getCommandHost().delivery?.openImportWizard === "function"
      ),
    ],
    pendingReason: "cmd.pending.import",
    execute: () => {
      const api = getCommandHost().delivery;
      if (!api?.openImportWizard) throw missingHost("delivery.openImportWizard");
      api.openImportWizard();
    },
  }),
  hostCommand({
    id: "deliver.diagnostics",
    titleKey: "cmd.deliver.diagnostics",
    category: "deliver",
    group: "deliver",
    icon: "LifeBuoy",
    aliases: ["diagnostics", "errors", "诊断"],
    requires: [hostRequirement("G6", "diagnostics.open", () => typeof getCommandHost().diagnostics?.open === "function")],
    pendingReason: "cmd.pending.diagnostics",
    execute: () => {
      const api = getCommandHost().diagnostics;
      if (!api?.open) throw missingHost("diagnostics.open");
      api.open();
    },
  }),
  hostCommand({
    id: "deliver.capabilities",
    titleKey: "cmd.deliver.capabilities",
    category: "deliver",
    group: "deliver",
    icon: "Layers",
    aliases: ["capabilities", "tools", "能力"],
    requires: [
      hostRequirement("G6", "diagnostics.openCapabilities", () =>
        typeof getCommandHost().diagnostics?.openCapabilities === "function"
      ),
    ],
    pendingReason: "cmd.pending.diagnostics",
    execute: () => {
      const api = getCommandHost().diagnostics;
      if (!api?.openCapabilities) throw missingHost("diagnostics.openCapabilities");
      api.openCapabilities();
    },
  }),
] as const;

/* ==========================================================================
 * 帮助
 * ========================================================================== */

const HELP_COMMANDS: readonly Command[] = [
  {
    id: "help.palette",
    titleKey: "menu.commandPalette",
    category: "help",
    group: "help",
    icon: "Command",
    aliases: ["palette", "命令面板", "搜索命令"],
    keywords: ["command", "search"],
    execute: () => openPalette(),
  },
  {
    id: "help.shortcuts",
    titleKey: "menu.shortcuts",
    category: "help",
    group: "help",
    icon: "Keyboard",
    aliases: ["shortcuts", "keys", "快捷键"],
    keywords: ["help", "keymap"],
    execute: () => openHelp(),
  },
  {
    id: "help.about",
    titleKey: "menu.about",
    category: "help",
    group: "help",
    icon: "Info",
    aliases: ["about", "关于"],
    execute: () => openAbout(),
  },
] as const;

/* ==========================================================================
 * 上下文命令 (selection-driven, generated on demand)
 * ========================================================================== */

/** Selection context the palette passes in (live store state). */
export interface CommandContextInput {
  readonly selectedFaceIds: readonly number[];
  readonly hoveredFaceId: number | null;
}

function describeFace(face: FaceMetadataContract): string {
  return text("cmd.toast.facetMetrics", {
    face: face.face_id,
    kind: face.surface_kind,
    area: formatPlain(face.area_mm2),
    center: face.centroid_mm.map(formatPlain).join(", "),
    normal: face.normal.map(formatPlain).join(", "),
  });
}

/**
 * Commands that only make sense with a selection. The palette shows them in a
 * "上下文" group above the recent list (03 §2.4 "预选对象会改写结果").
 *
 * Honesty split, deliberately visible:
 *  - face metrics + centroid distance are computed from REAL snapshot data and
 *    labelled as such (centroid distance is explicitly "approximate"),
 *  - the true minimum distance needs the G3 measurement tool → pending.
 */
export function getContextCommands(context: CommandContextInput): readonly Command[] {
  const commands: Command[] = [];
  const selected = context.selectedFaceIds;

  if (selected.length >= 1) {
    commands.push({
      id: "context.face.metrics",
      titleKey: "cmd.context.faceMetrics",
      category: "inspect",
      group: "context",
      icon: "Ruler",
      aliases: ["facemetrics", "面度量"],
      available: () => findFace(useCadStore.getState().selectedFaceIds[0]) !== null,
      unavailableReason: "cmd.disabled.noFaceMetadata",
      execute: async () => {
        const state = useCadStore.getState();
        const face = findFace(state.selectedFaceIds[0]);
        if (!face) throw new Error(text("cmd.disabled.noFaceMetadata"));
        const description = describeFace(face);
        const result = await copyText(description);
        if (result.copied) {
          notifyCommand({ kind: "success", title: text("cmd.toast.copied.title"), description });
        } else {
          notifyCommand({
            kind: "info",
            title: text("cmd.toast.clipboardUnavailable.title"),
            description,
            durationMs: 10000,
          });
        }
      },
    });
  }

  if (selected.length >= 2) {
    commands.push({
      id: "context.faces.centroidDistance",
      titleKey: "cmd.context.faces.centroidDistance",
      category: "inspect",
      group: "context",
      icon: "MoveHorizontal",
      aliases: ["distance", "centroid-distance", "间距"],
      available: () => {
        const state = useCadStore.getState();
        return findFace(state.selectedFaceIds[0]) !== null && findFace(state.selectedFaceIds[1]) !== null;
      },
      unavailableReason: "cmd.disabled.noFaceMetadata",
      execute: () => {
        const state = useCadStore.getState();
        const first = findFace(state.selectedFaceIds[0]);
        const second = findFace(state.selectedFaceIds[1]);
        if (!first || !second) throw new Error(text("cmd.disabled.noFaceMetadata"));
        const dx = first.centroid_mm[0] - second.centroid_mm[0];
        const dy = first.centroid_mm[1] - second.centroid_mm[1];
        const dz = first.centroid_mm[2] - second.centroid_mm[2];
        const distance = Math.sqrt(dx * dx + dy * dy + dz * dz);
        notifyCommand({
          kind: "info",
          title: text("cmd.context.faces.centroidDistance"),
          description: text("cmd.toast.centroidDistance", { distance: formatPlain(distance) }),
          durationMs: 8000,
        });
      },
    });
    commands.push(
      hostCommand({
        id: "context.faces.minDistance",
        titleKey: "cmd.context.faces.minDistance",
        category: "inspect",
        group: "context",
        icon: "Ruler",
        aliases: ["min-distance", "最近距离"],
        requires: [hostRequirement("G3", "viewport.startMeasure", viewportAvailable("startMeasure"))],
        pendingReason: "cmd.pending.measure",
        execute: () => invokeViewport("startMeasure"),
      })
    );
  }

  if (context.hoveredFaceId !== null && selected.length === 0) {
    commands.push(
      hostCommand({
        id: "context.face.inspect",
        titleKey: "cmd.context.face.inspect",
        category: "inspect",
        group: "context",
        icon: "Search",
        aliases: ["inspect-face"],
        requires: [
          hostRequirement("G5", "inspector.focusFace", () => typeof getCommandHost().inspector?.focusFace === "function"),
        ],
        pendingReason: "cmd.pending.inspector",
        execute: () => {
          const api = getCommandHost().inspector;
          if (!api?.focusFace) throw missingHost("inspector.focusFace");
          api.focusFace(useCadStore.getState().hoveredFaceId ?? 0);
        },
      })
    );
  }

  return commands;
}

/* ==========================================================================
 * Catalog
 * ========================================================================== */

/** The complete honest catalog, in menu/palette order. */
export const CATALOG_COMMANDS: readonly Command[] = [
  ...VIEW_COMMANDS,
  ...PANEL_COMMANDS,
  ...FILE_COMMANDS,
  ...EDIT_COMMANDS,
  ...MODEL_COMMANDS,
  ...INSPECT_COMMANDS,
  ...DELIVER_COMMANDS,
  ...HELP_COMMANDS,
] as const;

/**
 * High-frequency commands for the 44px command bar (03 §1.2: 12–16 icons).
 * The shell renders these with `IconButton` + `Tooltip` and updates their
 * disabled state through `registry.resolveState()`.
 */
export const COMMAND_BAR_IDS: readonly string[] = [
  "model.boolean",
  "model.hole",
  "model.shell",
  "model.fillet",
  "model.chamfer",
  "model.pattern",
  "model.mirror",
  "model.nurbs",
  "model.gear",
  "model.thread",
  "inspect.measure",
  "inspect.dfm",
  "view.fit",
  "view.display.cycle",
] as const;

/** Resolve the command-bar ids against the catalog (missing ids are skipped). */
export function getCommandBarCommands(): readonly Command[] {
  const byId = new Map(CATALOG_COMMANDS.map((command) => [command.id, command] as const));
  return COMMAND_BAR_IDS.map((id) => byId.get(id)).filter(
    (command): command is Command => command !== undefined
  );
}

/** Counts used by the WP report / tests (never shown as capability claims). */
export function catalogStatistics(): {
  readonly total: number;
  readonly byCategory: Readonly<Record<string, number>>;
  readonly byGroup: Readonly<Record<string, number>>;
} {
  const byCategory: Record<string, number> = {};
  const byGroup: Record<string, number> = {};
  for (const command of CATALOG_COMMANDS) {
    byCategory[command.category] = (byCategory[command.category] ?? 0) + 1;
    const group = command.group ?? command.category;
    byGroup[group] = (byGroup[group] ?? 0) + 1;
  }
  return { total: CATALOG_COMMANDS.length, byCategory, byGroup };
}

/** Category of the palette's "context" group (kept for the help sheet). */
export const CONTEXT_CATEGORY: CommandCategory = "inspect";

/** Display-group label keys, re-exported for the palette/help sheet. */
export { groupLabelKey, categoryLabelKey } from "./types";
