/**
 * AETHER-CAD · WP-G7 integration · workbench runtime
 * ============================================================================
 * Mounts, exactly once, everything that has no place in the shell chrome:
 *
 *  1. **Panel registrations** — G4 tree / code editor on the left dock, G5
 *     inspector (with the parameter table as its second tab) on the right dock,
 *     G4 timeline + G6 diagnostics on the bottom drawer. The shell renders them
 *     through the frozen `panelApi` registry (G1).
 *  2. **Command host** — shell-level capabilities (panels/timeline/command bar/
 *     inspector/tree/delivery/diagnostics) registered for G2's command layer;
 *     unregistered capabilities stay `pending` with a visible reason.
 *  3. **Overlay surfaces** — delivery centre, import wizard, capability browser
 *     and diagnostics centre opened from the menu / command palette.
 *  4. **Command layer** — G2's `CommandLayer` (global shortcuts + ⌘K palette +
 *     F1 help + about) and the palette open-state bridge to `uiStore`.
 *
 * Owned by the Lead (integration wave). Feature waves must not add a second
 * mount of the same surface.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Dialog } from "../components/primitives";
import { registerPanel } from "../layout/panelApi";
import { useUiStore } from "../store/uiStore";
import { useToast } from "../components/primitives";
import { setCommandHost } from "../commands/host";
import { CommandLayer } from "../commands/CommandLayer";
import { useCadStore } from "../store/cadStore";

import { CodeEditorSlotPanel } from "../features/editor";
import { FeatureTreeSlotPanel } from "../features/tree";
import { TimelineSlotPanel } from "../features/timeline";
import { InspectorPanel } from "../features/inspector";
import { useInspectorTabStore } from "../features/inspector/store/tabStore";
import { ParamsPanel } from "../features/params";
import { CapabilitiesPanel } from "../features/capabilities";
import { DeliveryPanel } from "../features/delivery";
import { DiagnosticsPanel } from "../features/diagnostics";
import { ImportWizard } from "../features/import";
import type { ImportFormat } from "../features/import/detect";
import type { ImportDxfResult, ImportIgesResult, ImportStepResult } from "../api/endpoints";
import { useDeliveryCapabilityStore } from "../features/delivery";

/** The right dock shows the inspector; the parameter table is its second tab. */
function InspectorWithParams() {
  return <InspectorPanel embedded paramsSlot={<ParamsPanel embedded />} />;
}

type OverlayId = "delivery" | "import" | "capabilities" | "diagnostics" | null;

/**
 * Demo model used by `?sample=plate` (first-run tours, acceptance screenshots and
 * embedding hosts). It is a *real* DSL program evaluated by the kernel — not mock
 * geometry: a 120x80x12 plate with four M8 bores.
 */
export const SAMPLE_PLATE_SOURCE = [
  "let plate = box(dx = 120.0mm, dy = 80.0mm, dz = 12.0mm)",
  "    |> drill_hole(center = [20.0mm, 20.0mm, 0.0mm], diameter = 8.0mm, depth = 12.0mm)",
  "    |> drill_hole(center = [100.0mm, 20.0mm, 0.0mm], diameter = 8.0mm, depth = 12.0mm)",
  "    |> drill_hole(center = [100.0mm, 60.0mm, 0.0mm], diameter = 8.0mm, depth = 12.0mm)",
  "    |> drill_hole(center = [20.0mm, 60.0mm, 0.0mm], diameter = 8.0mm, depth = 12.0mm);",
].join("\n");

/**
 * Workspace effect of a successful import, derived from the kernel answer.
 *
 * Only a STEP import that the kernel actually *activated* replaces the workspace;
 * DXF/IGES answers are summaries (`workspace_effect: none`) and an inactive STEP
 * answer must not wipe the current document either (G6 review P1-2).
 */
export function importWorkspaceEffect(
  format: ImportFormat,
  result: ImportStepResult | ImportDxfResult | ImportIgesResult
): "activated" | "importedOnly" | "none" {
  if (format !== "step") return "none";
  const activated = (result as ImportStepResult).activated;
  return activated === false ? "importedOnly" : "activated";
}

/**
 * Runtime singleton. Renders the command layer + overlay dialogs and keeps the
 * panel registry / command host in sync with the shell.
 */
export function WorkbenchRuntime() {
  const [overlay, setOverlay] = useState<OverlayId>(null);
  const toast = useToast();
  const connectBackend = useCadStore((state) => state.connectBackend);

  // ---- 1. panels -----------------------------------------------------------
  useEffect(() => {
    const unregister = [
      registerPanel("left", {
        id: "feature-tree",
        title: "特征树",
        icon: "ListTree",
        component: FeatureTreeSlotPanel,
        order: 10,
      }),
      registerPanel("left", {
        id: "code-editor",
        title: "代码",
        icon: "FileText",
        component: CodeEditorSlotPanel,
        order: 20,
      }),
      registerPanel("right", {
        id: "inspector",
        title: "属性",
        icon: "SlidersHorizontal",
        component: InspectorWithParams,
        order: 10,
      }),
      registerPanel("bottom", {
        id: "timeline",
        title: "时间线",
        icon: "Activity",
        component: TimelineSlotPanel,
        order: 10,
      }),
    ];
    return () => {
      for (const dispose of unregister) dispose();
    };
  }, []);

  // ---- 2. command host -----------------------------------------------------
  const openOverlay = useCallback((id: Exclude<OverlayId, null>) => setOverlay(id), []);

  const host = useMemo(
    () => ({
      panels: {
        toggle: (slot: "left" | "right" | "bottom") => {
          const state = useUiStore.getState();
          if (slot === "bottom") {
            state.toggleTimeline();
          } else {
            state.toggleDock(slot);
          }
        },
        isVisible: (slot: "left" | "right" | "bottom") => {
          const state = useUiStore.getState();
          if (slot === "left") return !state.leftCollapsed;
          if (slot === "right") return !state.rightCollapsed;
          return !state.bottomCollapsed;
        },
      },
      timeline: { toggleDrawer: () => useUiStore.getState().toggleTimeline() },
      commandBar: { toggle: () => useUiStore.getState().toggleCommandBar() },
      inspector: {
        openParameterPanel: () => {
          const state = useUiStore.getState();
          if (state.rightCollapsed) state.setDockCollapsed("right", false);
          state.setActivePanelTab("right", "inspector");
          // The dock tab alone never opened the inspector's own 参数 page, so
          // 「检查 > 参数」 looked enabled but produced no visible result
          // (W9 / A2-D2). Ask the inspector to switch its sub-tab too.
          useInspectorTabStore.getState().requestTab("params");
        },
      },
      tree: {
        focus: () => {
          const state = useUiStore.getState();
          if (state.leftCollapsed) state.setDockCollapsed("left", false);
          state.setActivePanelTab("left", "feature-tree");
        },
      },
      delivery: {
        openExportPanel: () => openOverlay("delivery"),
        openDrawing: () => openOverlay("delivery"),
        openImportWizard: () => openOverlay("import"),
      },
      diagnostics: {
        open: () => openOverlay("diagnostics"),
        openCapabilities: () => openOverlay("capabilities"),
      },
    }),
    [openOverlay]
  );

  useEffect(() => {
    setCommandHost(host);
  }, [host]);

  // ---- 2b. demo deep link (real kernel evaluation) -----------------------
  // `?sample=plate` seeds the empty workspace with a real DSL program through the
  // normal evaluate path. No mock geometry, no hidden state: the source is visible
  // in the editor and the snapshots come from the kernel.
  const sampleLoaded = useRef(false);
  useEffect(() => {
    if (sampleLoaded.current) return;
    sampleLoaded.current = true;
    let requested = false;
    try {
      requested = new URLSearchParams(window.location.search).get("sample") === "plate";
    } catch {
      requested = false;
    }
    if (!requested) return;
    const state = useCadStore.getState();
    if (state.mockMode || state.sourceCode.trim().length > 0) return;
    state.setSourceCode(SAMPLE_PLATE_SOURCE);
    void state.syncWithBackend(SAMPLE_PLATE_SOURCE).then(() => {
      // A demo must show the finished part, not the first construction step: the
      // store preserves the previous index by design, so the deep link selects the
      // last snapshot explicitly (the user can still roll back in the tree).
      const after = useCadStore.getState();
      if (after.steps.length > 1) after.setActiveStepIndex(after.steps.length - 1);
    });
  }, []);

  // ---- 3. import refresh seam ---------------------------------------------
  // A successful STEP import replaces the kernel workspace, so the workbench
  // must re-probe rather than keep showing the previous model's snapshots.
  const handleImported = useCallback(
    (
      format: ImportFormat,
      result: ImportStepResult | ImportDxfResult | ImportIgesResult
    ) => {
      const effect = importWorkspaceEffect(format, result);
      if (effect !== "activated") {
        // Nothing was replaced in the kernel workspace, so the document must stay
        // untouched and the message must say that (no data loss, no fake refresh).
        toast.toast({
          kind: "info",
          title: "导入完成（工作区未替换）",
          description:
            effect === "importedOnly"
              ? "内核导入了文件但未将其激活为当前工作区，文档保持不变。"
              : "DXF/IGES 导入仅生成摘要，内核工作区未修改。",
        });
        return;
      }
      // A STEP import replaces the kernel workspace, so the old DSL / snapshots /
      // selection no longer describe anything. Clear the view, bump the monotonic
      // revision (export probes key off it) and drop cached capability probes.
      const previous = useCadStore.getState();
      useCadStore.setState({
        sourceCode: "",
        parameters: [],
        steps: [],
        activeStepIndex: 0,
        activeDecodedMesh: null,
        activeDecodedMeshStepIndex: null,
        selectedFaceIds: [],
        hoveredFaceId: null,
        lastError: null,
        geometryRevision: previous.geometryRevision + 1,
      });
      useDeliveryCapabilityStore.getState().reset();
      void connectBackend();
      toast.toast({
        kind: "success",
        title: "导入完成",
        description: "内核工作区已更新，旧文档视图已清空并重新连接…",
      });
    },
    [connectBackend, toast]
  );

  const close = useCallback(() => setOverlay(null), []);

  return (
    <>
      <CommandLayer host={host} />
      <Dialog open={overlay === "delivery"} onClose={close} title="交付中心" size="lg">
        <DeliveryPanel />
      </Dialog>
      <Dialog open={overlay === "capabilities"} onClose={close} title="能力清单" size="lg">
        <CapabilitiesPanel />
      </Dialog>
      <Dialog open={overlay === "diagnostics"} onClose={close} title="诊断中心" size="lg">
        <DiagnosticsPanel />
      </Dialog>
      <Dialog open={overlay === "import"} onClose={close} title="导入" size="lg">
        <ImportWizard onImported={handleImported} />
      </Dialog>
    </>
  );
}

export default WorkbenchRuntime;
