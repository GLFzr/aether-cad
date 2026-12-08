/**
 * AETHER-CAD · Application providers
 * ============================================================================
 * The single place where global UI infrastructure is mounted around the app:
 *
 *   ErrorBoundary  → never a white screen: renders ErrorState with a retry
 *   ThemeProvider  → light/dark/system, persisted, writes data-theme
 *   ToastProvider  → toast queue + viewport (useToast)
 *   i18n           → zh-CN default, en fallback, <html lang> sync
 *
 * `main.tsx` wraps `<App/>` with this component; `App.tsx` itself stays
 * untouched during WP-G0 so the legacy shell keeps compiling.
 */
import { Component, useEffect, type ErrorInfo, type ReactNode } from "react";
import { ThemeProvider } from "../design/theme";
import { initI18n } from "../i18n";
import { ErrorState } from "./primitives/ErrorState";
import { ToastProvider } from "./primitives/Toast";

/** Props for {@link ErrorBoundary}. */
export interface ErrorBoundaryProps {
  readonly children: ReactNode;
  /** Custom fallback; receives the error and a reset callback. */
  readonly fallback?: (error: Error, reset: () => void) => ReactNode;
  /** Observability hook (error centre / logging). */
  readonly onError?: (error: Error, info: ErrorInfo) => void;
}

interface ErrorBoundaryState {
  error: Error | null;
}

/**
 * Catches render/lifecycle errors in the subtree and shows a recoverable
 * ErrorState instead of an empty document.
 *
 * Note: React still logs the error to the console in development; that is
 * expected and the boundary does not swallow it.
 */
export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  state: ErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo): void {
    this.props.onError?.(error, info);
    // Keep one line in the console for triage; the UI side is handled below.
    console.error("[ErrorBoundary]", error, info.componentStack);
  }

  private reset = (): void => {
    this.setState({ error: null });
  };

  render(): ReactNode {
    const { error } = this.state;
    if (!error) return this.props.children;
    if (this.props.fallback) return this.props.fallback(error, this.reset);

    return (
      <div data-testid="error-boundary-fallback" className="flex h-full items-center justify-center bg-canvas p-6">
        <ErrorState
          details={error.message}
          onRetry={this.reset}
          className="w-full max-w-md"
        />
      </div>
    );
  }
}

/** Props for {@link AppProviders}. */
export interface AppProvidersProps {
  readonly children: ReactNode;
}

/**
 * Global provider stack. `initI18n()` runs synchronously on first render so the
 * stored language is applied to `<html lang>` before the first paint; it is
 * idempotent and safe under StrictMode double-render.
 */
export function AppProviders({ children }: AppProvidersProps) {
  initI18n();

  useEffect(() => {
    // Re-apply after mount (covers the case where storage changed while the
    // document was being created, e.g. a second window in the future).
    initI18n();
  }, []);

  return (
    <ErrorBoundary>
      <ThemeProvider>
        <ToastProvider>{children}</ToastProvider>
      </ThemeProvider>
    </ErrorBoundary>
  );
}
