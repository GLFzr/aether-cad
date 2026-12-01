import React from "react";
import { useCadStore } from "../store/cadStore";

/**
 * Prominent honesty marker: while the workbench runs on the deterministic
 * offline provider (`VITE_USE_MOCK=1`) every number on screen is fabricated.
 * The badge disappears as soon as the store leaves mock mode.
 */
export const MockDataBadge: React.FC = () => {
  const mockMode = useCadStore((state) => state.mockMode);
  if (!mockMode) return null;
  return (
    <span
      data-testid="mock-data-badge"
      title="Offline mock provider active: geometry, volumes and exports are fabricated placeholders, not kernel results."
      className="rounded border border-amber-500/60 bg-amber-500/20 px-2 py-0.5 font-mono text-[11px] font-bold tracking-wider text-amber-300"
    >
      MOCK DATA
    </span>
  );
};

export default MockDataBadge;
