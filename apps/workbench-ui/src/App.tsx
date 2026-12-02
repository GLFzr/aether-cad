import React, { useEffect } from "react";
import { Download, Eye, Layers } from "lucide-react";
import { AstCodeEditor } from "./components/AstCodeEditor";
import { AutoParamPanel } from "./components/AutoParamPanel";
import { ConstructiveTimeline } from "./components/ConstructiveTimeline";
import { Git3DDiffView } from "./components/Git3DDiffView";
import { MockDataBadge } from "./components/MockDataBadge";
import { SpatialChatBox } from "./components/SpatialChatBox";
import { Viewport3D } from "./components/Viewport3D";
import { useCadStore, type ManufacturingExportKind } from "./store/cadStore";

export const App: React.FC = () => {
  const {
    showGhostVolumes,
    showZebraStripes,
    sectionCutZ,
    backendStatus,
    backendUrl,
    mockMode,
    mockDataReady,
    lastError,
    sketchMode,
    toggleGhostVolumes,
    toggleZebraStripes,
    toggleSketchMode,
    syncWithBackend,
    connectBackend,
    ensureMockDataLoaded,
    setSectionCutZ,
    clearLastError,
    exportManufacturingFileAsync,
  } = useCadStore();

  // Live mode: probe the Rust kernel on startup. Mock mode never touches the
  // network: it lazily imports the fabricated scenario so production bundles
  // never contain it.
  useEffect(() => {
    if (mockMode) {
      void ensureMockDataLoaded();
    } else {
      void connectBackend();
    }
  }, [mockMode, ensureMockDataLoaded, connectBackend]);

  const triggerDownload = async (kind: ManufacturingExportKind) => {
    try {
      const { filename, content } = await exportManufacturingFileAsync(kind);
      const blob = new Blob([content], { type: "text/plain;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = filename;
      a.click();
      URL.revokeObjectURL(url);
    } catch {
      // The store already recorded `lastError`; the header banner shows it.
    }
  };

  const endpoint = backendUrl.replace(/^https?:\/\//, "");
  const backendButtonLabel = mockMode
    ? "MOCK MODE — LOCAL DATA"
    : backendStatus === "live"
    ? `LIVE KERNEL ${endpoint}`
    : backendStatus === "syncing"
    ? "SYNCING..."
    : "CONNECT BACKEND";
  const backendButtonClass = mockMode
    ? "bg-amber-600/80 text-white"
    : backendStatus === "live"
    ? "bg-emerald-600/80 text-white"
    : backendStatus === "syncing"
    ? "bg-amber-600/80 text-white"
    : "bg-slate-800 text-slate-300 hover:bg-slate-700";

  // The offline scenario is imported on demand (so it is never part of a
  // production bundle); show an explicit state instead of an empty workbench.
  if (mockMode && !mockDataReady) {
    return (
      <div className="flex h-screen w-screen items-center justify-center bg-slate-950 font-mono text-sm text-slate-300">
        <div className="flex flex-col items-center gap-2">
          <span className="text-base font-bold tracking-wider text-cyan-400">
            AETHER-CAD L6
          </span>
          <span data-testid="mock-data-loading">
            Loading offline mock workbench data…
          </span>
        </div>
      </div>
    );
  }

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-slate-950 text-slate-100">
      <header className="flex items-center justify-between border-b border-slate-800 bg-slate-900 px-4 py-2">
        <div className="flex items-center gap-3">
          <span className="font-mono text-sm font-bold tracking-wider text-cyan-400">
            AETHER-CAD L6
          </span>
          <MockDataBadge />
          <span className="rounded bg-slate-800 px-2 py-0.5 font-mono text-[11px] text-slate-300">
            ISO 10303-21 AP242 Exact B-Rep Kernel
          </span>
          <button
            onClick={() => void syncWithBackend()}
            className={`rounded px-2 py-0.5 font-mono text-[11px] font-semibold ${backendButtonClass}`}
          >
            {backendButtonLabel}
          </button>
          {lastError && (
            <button
              onClick={clearLastError}
              title={`${lastError} (click to dismiss)`}
              className="max-w-[360px] truncate rounded bg-rose-950/80 px-2 py-0.5 font-mono text-[11px] text-rose-300"
            >
              ⚠ {lastError}
            </button>
          )}
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={toggleSketchMode}
            className={`rounded px-2.5 py-1 text-xs font-medium ${
              sketchMode
                ? "bg-indigo-600 text-white"
                : "bg-slate-800 text-slate-300"
            }`}
          >
            2D Sketch
          </button>
          <button
            onClick={toggleGhostVolumes}
            className={`flex items-center gap-1 rounded px-2.5 py-1 text-xs font-medium ${
              showGhostVolumes
                ? "bg-rose-600/80 text-white"
                : "bg-slate-800 text-slate-300"
            }`}
          >
            <Eye className="h-3.5 w-3.5" />
            Ghost Booleans
          </button>
          <button
            onClick={toggleZebraStripes}
            className={`flex items-center gap-1 rounded px-2.5 py-1 text-xs font-medium ${
              showZebraStripes
                ? "bg-cyan-600 text-white"
                : "bg-slate-800 text-slate-300"
            }`}
          >
            <Layers className="h-3.5 w-3.5" />
            Class-A Zebra
          </button>
          <div className="flex items-center gap-1.5 rounded bg-slate-800 px-2 py-1 text-xs">
            <span className="text-slate-400">Cut Z</span>
            <input
              type="range"
              min={5}
              max={60}
              value={sectionCutZ}
              onChange={(e) => setSectionCutZ(parseFloat(e.target.value))}
              className="w-20 accent-cyan-400"
            />
          </div>
          <button
            onClick={() => void triggerDownload("stp")}
            className="flex items-center gap-1 rounded bg-emerald-600 px-2.5 py-1 text-xs font-semibold text-white hover:bg-emerald-500"
          >
            <Download className="h-3.5 w-3.5" />
            Export .STP (AP242)
          </button>
          <button
            onClick={() => void triggerDownload("igs")}
            className="rounded bg-slate-800 px-2.5 py-1 text-xs font-medium text-slate-200 hover:bg-slate-700"
          >
            .IGS
          </button>
          <button
            onClick={() => void triggerDownload("dxf")}
            className="rounded bg-slate-800 px-2.5 py-1 text-xs font-medium text-slate-200 hover:bg-slate-700"
          >
            .DXF
          </button>
          <button
            onClick={() => void triggerDownload("hlr_svg")}
            className="rounded bg-slate-800 px-2.5 py-1 text-xs font-medium text-slate-200 hover:bg-slate-700"
          >
            .SVG
          </button>
        </div>
      </header>

      <div className="grid flex-1 grid-cols-12 overflow-hidden">
        <div className="col-span-3 h-full overflow-hidden">
          <AstCodeEditor />
        </div>
        <div className="col-span-6 h-full overflow-hidden">
          <Viewport3D />
        </div>
        <div className="col-span-3 flex h-full flex-col overflow-y-auto border-l border-slate-800 bg-slate-950">
          <AutoParamPanel />
          <Git3DDiffView />
          <SpatialChatBox />
        </div>
      </div>

      <ConstructiveTimeline />
    </div>
  );
};

export default App;
