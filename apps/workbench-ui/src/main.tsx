import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";
import { AppProviders } from "./components/AppProviders";
import { commandBus } from "./commands/shellBus";
import { WorkbenchRuntime } from "./integration/WorkbenchRuntime";
import "./index.css";

// Composition root (Phase-17 integration):
//   AppProviders  - ErrorBoundary / theme / toast / i18n
//   App           - the G1 shell (AppBar, menus, docks, status bar)
//   WorkbenchRuntime - once-only wiring: panel registration, command host,
//                     command layer (shortcuts + ⌘K), overlay dialogs
// The command bus is G2's registry seam; passing it here flips every menu /
// command-bar entry from "not wired" to live.
ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <AppProviders>
      <App commandBus={commandBus} />
      <WorkbenchRuntime />
    </AppProviders>
  </React.StrictMode>
);
