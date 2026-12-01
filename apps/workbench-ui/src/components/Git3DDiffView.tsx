import React from "react";
import { useCadStore } from "../store/cadStore";

export const Git3DDiffView: React.FC = () => {
  const { gitDiffMode, steps, activeStepIndex } = useCadStore();
  if (!gitDiffMode) return null;
  const active = steps[activeStepIndex];

  return (
    <div className="mx-3 mb-3 rounded border border-slate-700 bg-slate-900 p-2.5 text-xs">
      <div className="font-mono font-semibold text-slate-200">
        3D Git Volumetric Diff (main ↔ feature/lightweight)
      </div>
      <div className="mt-1.5 flex items-center justify-between font-mono text-[11px]">
        <span className="text-emerald-400">+ Added Rib: +4,200 mm³</span>
        <span className="text-rose-400">
          - Removed Bore: {active ? Math.abs(active.volume_delta_mm3).toFixed(0) : 0} mm³
        </span>
      </div>
    </div>
  );
};
