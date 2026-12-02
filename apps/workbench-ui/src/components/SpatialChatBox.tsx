import React, { useState } from "react";
import { useCadStore } from "../store/cadStore";

export const SpatialChatBox: React.FC = () => {
  const {
    spatialAnchors,
    anchorsSyncError,
    anchorsSyncing,
    vlmReportMessage,
    triggerVlmAudit,
    refreshSpatialAnchors,
    removeSpatialAnchor,
    toggleGitDiffMode,
    gitDiffMode,
  } = useCadStore();
  const [prompt, setPrompt] = useState("");

  return (
    <div className="flex flex-1 flex-col gap-2 p-3">
      <div className="flex items-center justify-between">
        <span className="font-mono text-xs font-semibold uppercase tracking-wider text-slate-300">
          AI Spatial Co-Pilot
        </span>
        <div className="flex gap-1.5">
          <button
            onClick={() => void refreshSpatialAnchors()}
            title="Reload @SpatialAnchor registrations from the kernel workspace"
            className="rounded bg-slate-800 px-2 py-1 text-[11px] font-medium text-slate-300 hover:bg-slate-700"
          >
            {anchorsSyncing ? "Syncing…" : "↻ Anchors"}
          </button>
          <button
            onClick={triggerVlmAudit}
            className="rounded bg-indigo-600 px-2 py-1 text-[11px] font-medium text-white hover:bg-indigo-500"
          >
            4-View VLM Audit
          </button>
          <button
            onClick={toggleGitDiffMode}
            className={`rounded px-2 py-1 text-[11px] font-medium ${
              gitDiffMode
                ? "bg-emerald-600 text-white"
                : "bg-slate-800 text-slate-300 hover:bg-slate-700"
            }`}
          >
            3D Git Diff
          </button>
        </div>
      </div>

      {anchorsSyncError && (
        <div
          data-testid="anchors-sync-error"
          className="rounded border border-rose-500/40 bg-rose-950/40 p-2 font-mono text-[11px] text-rose-200"
        >
          Anchor sync failed: {anchorsSyncError}
        </div>
      )}

      {spatialAnchors.length > 0 && (
        <div className="flex flex-wrap gap-1">
          {spatialAnchors.map((a) => (
            <span
              key={a.anchor_id}
              className="flex items-center gap-1 rounded border border-cyan-500/40 bg-cyan-950/60 px-2 py-0.5 font-mono text-[11px] text-cyan-300 hover:bg-cyan-900/60"
            >
              <button
                onClick={() =>
                  setPrompt((prev) => `${prev} ${a.anchor_id} [${a.inferred_semantic_selector}]`.trim())
                }
              >
                {a.anchor_id}
              </button>
              <button
                onClick={() => void removeSpatialAnchor(a.anchor_id)}
                title={`Remove ${a.anchor_id} from the kernel workspace`}
                className="text-rose-300 hover:text-rose-200"
              >
                ×
              </button>
            </span>
          ))}
        </div>
      )}

      {vlmReportMessage && (
        <div className="rounded border border-indigo-500/40 bg-indigo-950/40 p-2 font-mono text-[11px] text-indigo-200">
          {vlmReportMessage}
        </div>
      )}

      <textarea
        value={prompt}
        onChange={(e) => setPrompt(e.target.value)}
        placeholder="Click @SpatialAnchor tags or describe parametric modification..."
        className="h-24 resize-none rounded border border-slate-700 bg-slate-900 p-2 text-xs text-slate-200 placeholder-slate-500 focus:border-cyan-500 focus:outline-none"
      />
    </div>
  );
};
