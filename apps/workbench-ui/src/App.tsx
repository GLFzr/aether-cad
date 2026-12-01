import React from "react";
import { Download, Eye, Layers } from "lucide-react";
import { AstCodeEditor } from "./components/AstCodeEditor";
import { AutoParamPanel } from "./components/AutoParamPanel";
import { ConstructiveTimeline } from "./components/ConstructiveTimeline";
import { Git3DDiffView } from "./components/Git3DDiffView";
import { SpatialChatBox } from "./components/SpatialChatBox";
import { Viewport3D } from "./components/Viewport3D";
import { useCadStore } from "./store/cadStore";

export const App: React.FC = () => {
  const {
    showGhostVolumes,
    showZebraStripes,
    sectionCutZ,
    backendStatus,
    sketchMode,
    toggleGhostVolumes,
    toggleZebraStripes,
    toggleSketchMode,
    syncWithBackend,
    setSectionCutZ,
    exportManufacturingFileAsync,
  } = useCadStore();

  const triggerDownload = async (
    kind: "stp" | "igs" | "dxf" | "hlr_svg"
  ) => {
    const { filename, content } = await exportManufacturingFileAsync(kind);
    const blob = new Blob([content], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = filename;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-slate-950 text-slate-100">
      <header className="flex items-center justify-between border-b border-slate-800 bg-slate-900 px-4 py-2">
        <div className="flex items-center gap-3">
          <span className="font-mono text-sm font-bold tracking-wider text-cyan-400">
            AETHER-CAD L6
          </span>
          <span className="rounded bg-slate-800 px-2 py-0.5 font-mono text-[11px] text-slate-300">
            ISO 10303-21 AP242 Exact B-Rep Kernel
          </span>
          <button
            onClick={() => void syncWithBackend()}
            className={`rounded px-2 py-0.5 font-mono text-[11px] font-semibold ${
              backendStatus === "live"
                ? "bg-emerald-600/80 text-white"
                : backendStatus === "syncing"
                ? "bg-amber-600/80 text-white"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            {backendStatus === "live"
              ? "LIVE KERNEL :7878"
              : backendStatus === "syncing"
              ? "SYNCING..."
              : "CONNECT :7878 (MOCK FALLBACK)"}
          </button>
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
            onClick={() => triggerDownload("stp")}
            className="flex items-center gap-1 rounded bg-emerald-600 px-2.5 py-1 text-xs font-semibold text-white hover:bg-emerald-500"
          >
            <Download className="h-3.5 w-3.5" />
            Export .STP (AP242)
          </button>
          <button
            onClick={() => triggerDownload("igs")}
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
