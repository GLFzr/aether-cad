import React from "react";
import { useCadStore } from "../store/cadStore";

export const AstCodeEditor: React.FC = () => {
  const { sourceCode, steps, activeStepIndex, setSourceCode } = useCadStore();
  const activeStep = steps[activeStepIndex];
  const highlightLine = activeStep?.source_span.start_line ?? -1;

  return (
    <div className="flex h-full flex-col border-r border-slate-800 bg-slate-950">
      <div className="flex items-center justify-between border-b border-slate-800 bg-slate-900 px-3 py-2">
        <span className="font-mono text-xs font-semibold uppercase tracking-wider text-slate-300">
          AetherScript AST Editor
        </span>
        {highlightLine > 0 && (
          <span className="rounded bg-cyan-500/20 px-2 py-0.5 font-mono text-[11px] text-cyan-300">
            Active Line L{highlightLine}
          </span>
        )}
      </div>
      <textarea
        value={sourceCode}
        onChange={(e) => setSourceCode(e.target.value)}
        spellCheck={false}
        className="flex-1 resize-none bg-slate-950 p-3 font-mono text-xs leading-6 text-slate-200 focus:outline-none"
      />
    </div>
  );
};
