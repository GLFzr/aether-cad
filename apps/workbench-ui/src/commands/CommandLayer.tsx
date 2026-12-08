/**
 * AETHER-CAD · Command layer mount point (WP-G2)
 * ============================================================================
 * The Lead mounts this once inside the new shell (G1):
 *
 *   <AppShell>
 *     …
 *     <CommandLayer host={commandHost} />
 *     <LineEditor />          ← inside the viewport container (bottom-left)
 *   </AppShell>
 *
 * It owns exactly three global concerns:
 *  1. **shortcut listener** — `useShortcuts()` routes chords to the registry,
 *  2. **overlays** — the ⌘K palette, the F1/`?` help sheet and the About dialog,
 *  3. **host + feedback wiring** — binds `useToast()` to `setCommandNotifier()`
 *     and registers the optional `host` capability object so pending commands
 *     can flip to live the moment the owning WP mounts.
 *
 * `host` must be a stable object (memoised by the shell); passing `undefined`
 * leaves any previously registered host untouched, passing `null` clears it.
 */
import { useEffect } from "react";
import { useToast } from "../components/primitives";
import { setCommandHost, type CommandHost } from "./host";
import { setCommandNotifier } from "./feedback";
import { closeAbout, closeHelp, useOverlayState } from "./overlays";
import { CommandPalette } from "./CommandPalette";
import { AboutDialog, ShortcutHelpDialog } from "./help";
import { useShortcutScope, useShortcuts } from "../shortcuts/useShortcuts";

/** Props for {@link CommandLayer}. */
export interface CommandLayerProps {
  /**
   * Capability object registered by the shell/feature work packages. Stable
   * identity required; `undefined` = don't touch the current host.
   */
  readonly host?: CommandHost | null;
  /** Disable the global key listener (default true). */
  readonly shortcutsEnabled?: boolean;
}

/** Mount point for the command layer (shortcuts + palette + help + about). */
export function CommandLayer({ host, shortcutsEnabled = true }: CommandLayerProps) {
  const toastApi = useToast();
  const overlays = useOverlayState();

  // Commands are plain functions; route their notices into the toast system.
  useEffect(() => {
    const previous = setCommandNotifier((notice) => {
      toastApi.toast({
        kind: notice.kind,
        title: notice.title,
        description: notice.description,
        durationMs: notice.durationMs ?? (notice.kind === "error" ? 8000 : 4500),
      });
    });
    return () => {
      setCommandNotifier(previous);
    };
  }, [toastApi]);

  // Register/clear the capability host. Teardown clears so a stale host can
  // never make a pending command look live after the feature unmounted.
  useEffect(() => {
    if (host === undefined) return;
    setCommandHost(host);
    return () => {
      setCommandHost(null);
    };
  }, [host]);

  useShortcuts({ enabled: shortcutsEnabled });
  // Any overlay suppresses plain global shortcuts; ⌘K/F1 remain allowed.
  useShortcutScope("modal", overlays.paletteOpen || overlays.helpOpen || overlays.aboutOpen);

  return (
    <>
      {overlays.paletteOpen ? <CommandPalette /> : null}
      <ShortcutHelpDialog open={overlays.helpOpen} onClose={closeHelp} />
      <AboutDialog open={overlays.aboutOpen} onClose={closeAbout} />
    </>
  );
}
