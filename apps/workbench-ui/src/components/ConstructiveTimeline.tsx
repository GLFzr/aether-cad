import React, { useEffect } from "react";
import { Pause, Play, SkipBack, SkipForward } from "lucide-react";
import { useCadStore } from "../store/cadStore";

export const ConstructiveTimeline: React.FC = () => {
  const {
    steps,
    activeStepIndex,
    growthProgress,
    isPlaying,
    playbackSpeed,
    setActiveStepIndex,
    setGrowthProgress,
    togglePlayback,
    setPlaybackSpeed,
  } = useCadStore();

  useEffect(() => {
    if (!isPlaying) return;
    const id = window.setInterval(() => {
      const st = useCadStore.getState();
      if (st.growthProgress < 1.0) {
        st.setGrowthProgress(Math.min(1.0, st.growthProgress + 0.05 * st.playbackSpeed));
      } else if (st.activeStepIndex + 1 < st.steps.length) {
        st.setActiveStepIndex(st.activeStepIndex + 1);
        st.setGrowthProgress(0.05);
      } else {
        st.togglePlayback();
      }
    }, 40);
    return () => window.clearInterval(id);
  }, [isPlaying]);

  return (
    <div className="flex flex-col gap-2 border-t border-slate-800 bg-slate-900/95 px-4 py-2.5">
      <div className="flex items-center justify-between gap-4">
        <div className="flex items-center gap-2">
          <button
            onClick={() => setActiveStepIndex(activeStepIndex - 1)}
            className="rounded bg-slate-800 p-1.5 text-slate-200 hover:bg-slate-700"
            title="Previous Feature"
          >
            <SkipBack className="h-4 w-4" />
          </button>
          <button
            onClick={togglePlayback}
            className="flex items-center gap-1 rounded bg-cyan-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-cyan-500"
          >
            {isPlaying ? <Pause className="h-3.5 w-3.5" /> : <Play className="h-3.5 w-3.5" />}
            {isPlaying ? "Pause" : "4D Replay"}
          </button>
          <button
            onClick={() => setActiveStepIndex(activeStepIndex + 1)}
            className="rounded bg-slate-800 p-1.5 text-slate-200 hover:bg-slate-700"
            title="Next Feature"
          >
            <SkipForward className="h-4 w-4" />
          </button>
          <select
            value={playbackSpeed}
            onChange={(e) => setPlaybackSpeed(parseFloat(e.target.value))}
            className="rounded border border-slate-700 bg-slate-800 px-2 py-1 text-xs text-slate-200"
          >
            <option value={0.5}>0.5x</option>
            <option value={1.0}>1.0x</option>
            <option value={2.0}>2.0x</option>
          </select>
        </div>

        <div className="flex flex-1 items-center gap-3">
          <span className="font-mono text-xs text-slate-400">Growth</span>
          <input
            type="range"
            min={0.05}
            max={1.0}
            step={0.01}
            value={growthProgress}
            onChange={(e) => setGrowthProgress(parseFloat(e.target.value))}
            className="h-1.5 flex-1 accent-cyan-400"
          />
          <span className="w-12 text-right font-mono text-xs text-cyan-300">
            {Math.round(growthProgress * 100)}%
          </span>
        </div>
      </div>

      <div className="flex gap-2 overflow-x-auto pb-1">
        {steps.map((s) => {
          const active = s.step_index === activeStepIndex;
          return (
            <button
              key={s.step_index}
              onClick={() => setActiveStepIndex(s.step_index)}
              className={`flex min-w-[180px] flex-col rounded border px-3 py-1.5 text-left transition ${
                active
                  ? "border-cyan-400 bg-cyan-950/50"
                  : "border-slate-700/80 bg-slate-800/60 hover:border-slate-600"
              }`}
            >
              <div className="flex items-center justify-between text-xs font-semibold text-slate-100">
                <span className="truncate">{s.feature_name}</span>
                <span className="font-mono text-[10px] text-slate-400">
                  L{s.source_span.start_line}
                </span>
              </div>
              <div className="mt-0.5 flex items-center justify-between font-mono text-[11px] text-slate-400">
                <span>{s.op_kind}</span>
                <span className={s.volume_delta_mm3 < 0 ? "text-rose-400" : "text-emerald-400"}>
                  {s.volume_delta_mm3 >= 0 ? "+" : ""}
                  {s.volume_delta_mm3.toFixed(0)} mm³
                </span>
              </div>
              {s.healing_warning && (
                <span className="mt-1 inline-block rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-medium text-amber-300">
                  Self-Healed
                </span>
              )}
            </button>
          );
        })}
      </div>
    </div>
  );
};
