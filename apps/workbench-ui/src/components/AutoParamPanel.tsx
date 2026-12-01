import React from "react";
import { formatDimension, formatTolerance } from "../lib/format";
import { useCadStore } from "../store/cadStore";

export const AutoParamPanel: React.FC = () => {
  const { parameters, updateParameterValue } = useCadStore();

  const groups = Array.from(new Set(parameters.map((p) => p.group)));

  return (
    <div className="flex flex-col gap-3 border-b border-slate-800 p-3">
      <div className="flex items-center justify-between">
        <h2 className="font-mono text-xs font-semibold uppercase tracking-wider text-slate-300">
          @param Auto-UI & PMI Tolerances
        </h2>
        <span className="rounded bg-slate-800 px-2 py-0.5 font-mono text-[10px] text-slate-400">
          {parameters.length} params
        </span>
      </div>

      {groups.map((grp) => (
        <div key={grp} className="rounded border border-slate-800 bg-slate-900/70 p-2.5">
          <div className="mb-2 text-[11px] font-semibold uppercase tracking-wide text-cyan-400">
            {grp}
          </div>
          <div className="flex flex-col gap-2.5">
            {parameters
              .filter((p) => p.group === grp)
              .map((p) => {
                const tolerance = formatTolerance(p.tolerance_upper, p.tolerance_lower);
                return (
                  <div key={p.name} className="flex flex-col gap-1">
                    <div className="flex items-center justify-between text-xs">
                      <span className="font-mono text-slate-200">{p.label}</span>
                      <div className="flex items-center gap-1.5 font-mono">
                        <span className="text-cyan-300">
                          {formatDimension(p.value, p.unit)}
                        </span>
                        {tolerance.length > 0 && (
                          <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 text-[10px] text-emerald-300">
                            {tolerance}
                          </span>
                        )}
                      </div>
                    </div>
                    <input
                      type="range"
                      aria-label={`${p.label} parameter`}
                      data-testid={`param-slider-${p.name}`}
                      min={p.min}
                      max={p.max}
                      step={p.step}
                      value={p.value}
                      onChange={(e) =>
                        updateParameterValue(p.name, parseFloat(e.target.value))
                      }
                      className="h-1.5 w-full accent-cyan-400"
                    />
                  </div>
                );
              })}
          </div>
        </div>
      ))}
    </div>
  );
};
