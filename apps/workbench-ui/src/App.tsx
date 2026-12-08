/**
 * AETHER-CAD · Application entry (WP-G1) — pure orchestration
 * ============================================================================
 * The 212-line legacy shell used to render the code editor, parameter sliders,
 * fake git-diff panel, chat box and timeline directly. Since WP-G1 the window
 * is `AppShell` (AppBar / MenuBar / CommandBar / docks / timeline / status bar),
 * and all of those legacy surfaces return through the frozen panel registry
 * (`src/layout/panelApi.ts`) in WP-G4/G5.
 *
 * What remains here is exactly two things:
 *   1. startup wiring — mock mode loads the offline scenario locally and NEVER
 *      touches the network; live mode probes `/api/health` exactly once,
 *   2. passing the optional `commandBus` (WP-G2) into the shell.
 *
 * Providers (`AppProviders`: ErrorBoundary / ThemeProvider / ToastProvider /
 * i18n) live in `main.tsx`, so tests must render this component inside them.
 * ============================================================================
 */
import { useEffect, type FC } from "react";
import { AppShell } from "./layout/AppShell";
import type { CommandBus } from "./layout/commandBus";
import { useCadStore } from "./store/cadStore";

/** Props accepted by {@link App}. */
export interface AppProps {
  /**
   * Command layer injected by WP-G2. Absent during the G1→G2 gap: every command
   * renders disabled with the reason "命令层将由 G2 接入" and ⌘K raises an
   * honest info toast instead of silently doing nothing.
   */
  readonly commandBus?: CommandBus;
}

/**
 * Workbench root.
 * Keeps the two startup semantics of the legacy shell (asserted by
 * `App.test.tsx`): mock mode makes zero network calls, live mode probes the
 * kernel health endpoint once.
 */
export const App: FC<AppProps> = ({ commandBus }) => {
  const mockMode = useCadStore((state) => state.mockMode);
  const ensureMockDataLoaded = useCadStore((state) => state.ensureMockDataLoaded);
  const connectBackend = useCadStore((state) => state.connectBackend);

  useEffect(() => {
    if (mockMode) {
      void ensureMockDataLoaded();
    } else {
      void connectBackend();
    }
  }, [mockMode, ensureMockDataLoaded, connectBackend]);

  return <AppShell commandBus={commandBus} />;
};

export default App;
