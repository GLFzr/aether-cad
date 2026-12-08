/**
 * AETHER-CAD · unified error normalization (WP-G6)
 * ============================================================================
 * Every transport/HTTP/JSON-RPC failure in the workbench is normalized into one
 * `AetherError` so the UI can render ONE honest vocabulary instead of raw
 * `fetch`/HTTP errors:
 *
 *   kind        | produced by                                   | UI treatment
 *   ------------|-----------------------------------------------|----------------------------
 *   http        | non-2xx HTTP (400/404/413/422/431/502/...)    | error (never "success")
 *   jsonrpc     | `/api/mcp` HTTP 200 body with `error{code}`   | error + code/data detail
 *   transport   | fetch threw (network down, invalid JSON body) | error, retryable for network
 *   timeout     | request deadline hit / caller aborted         | error, retryable=false
 *   refused     | HTTP 501/409/422-refusal, MCP supported:false | **NOT an error** —
 *               |                                               | "unsupported, with the
 *               |                                               |  kernel's own reason"
 *   degraded    | MCP result `status:"degraded"`                | warning (fallback value)
 *
 * The two rules that matter for G-7 (honesty):
 *  1. A refusal (501 / `supported:false`) must never be rendered as a crash.
 *     It carries the server's `reason` + actionable `hint`; the UI shows
 *     "unsupported (reason)".
 *  2. Nothing here invents a status: HTTP 200 + JSON-RPC `error` is an error
 *     (the kernel answers 200 even for tool failures — `server.rs:529-539`).
 *
 * The module also owns the shared guarded-fetch (deadline + single retry for
 * network errors only) and a tiny observer that lets the diagnostics centre
 * aggregate API/MCP failures without every call site remembering to report.
 * ============================================================================
 */

import type { StatusKind } from "../design/contracts";
import type { FetchLike } from "./backendClient";

/* ==========================================================================
 * Error model
 * ========================================================================== */

/** Discriminator of the honest error vocabulary (see the table above). */
export type AetherErrorKind =
  | "http"
  | "jsonrpc"
  | "transport"
  | "timeout"
  | "refused"
  | "degraded";

/** Which layer produced the error (`mcp` = `/api/mcp` JSON-RPC client). */
export type AetherErrorSource = "api" | "mcp" | "feature" | "store";

/** Initialization data accepted by the {@link AetherError} constructor. */
export interface AetherErrorInit {
  readonly kind: AetherErrorKind;
  readonly message: string;
  /** HTTP status, when the failure came from an HTTP response. */
  readonly status?: number | null;
  /** Request path (e.g. `/api/export/stp`), for the diagnostics detail. */
  readonly path?: string | null;
  /** HTTP method (`GET`, `POST`, ...). */
  readonly method?: string | null;
  readonly source?: AetherErrorSource;
  /** Safe to retry (network failures only — never a refusal). */
  readonly retryable?: boolean;
  /** Existing i18n key used by the shell when it needs a short user message. */
  readonly userMessageKey?: string;
  /** Raw response / payload excerpt (shown verbatim, truncated). */
  readonly detail?: string | null;
  /** The kernel's own refusal reason (never paraphrased away). */
  readonly reason?: string | null;
  /** The kernel's actionable hint that accompanies a refusal. */
  readonly hint?: string | null;
  /** JSON-RPC error code (`-32000` tool failure, `-32601` unknown method). */
  readonly code?: number | null;
  /** Structured payload (JSON-RPC `data`, tool result, ...). */
  readonly payload?: unknown;
  /** True when the caller aborted the request rather than the deadline firing. */
  readonly aborted?: boolean;
}

/**
 * One normalized AETHER error.
 *
 * `reason` is deliberately separate from `message`: a refusal's *reason* is the
 * kernel's own sentence and the UI must display it verbatim, while `message`
 * is a diagnostic summary that may add request context.
 */
export class AetherError extends Error {
  readonly kind: AetherErrorKind;
  readonly status: number | null;
  readonly path: string | null;
  readonly method: string | null;
  readonly source: AetherErrorSource;
  readonly retryable: boolean;
  readonly userMessageKey: string;
  readonly detail: string | null;
  readonly reason: string | null;
  readonly hint: string | null;
  readonly code: number | null;
  readonly payload: unknown;
  readonly aborted: boolean;

  constructor(init: AetherErrorInit) {
    super(init.message);
    this.name = "AetherError";
    this.kind = init.kind;
    this.status = init.status ?? null;
    this.path = init.path ?? null;
    this.method = init.method ?? null;
    this.source = init.source ?? "feature";
    this.retryable = init.retryable ?? false;
    this.userMessageKey = init.userMessageKey ?? DEFAULT_USER_MESSAGE_KEY;
    this.detail = init.detail ?? null;
    this.reason = init.reason ?? null;
    this.hint = init.hint ?? null;
    this.code = init.code ?? null;
    this.payload = init.payload;
    this.aborted = init.aborted ?? false;
  }

  /** Honest four-state classification for badges (refused is NOT an error). */
  get statusKind(): StatusKind {
    return statusKindForAetherError(this);
  }

  /** True for "unsupported (reason)" outcomes — never treated as a crash. */
  get isRefusal(): boolean {
    return this.kind === "refused";
  }
}

const DEFAULT_USER_MESSAGE_KEY = "error.unknown";

/** Narrowing helper that survives bundler/prototype boundaries. */
export function isAetherError(value: unknown): value is AetherError {
  return (
    value instanceof AetherError ||
    (typeof value === "object" &&
      value !== null &&
      (value as { name?: unknown }).name === "AetherError" &&
      typeof (value as { kind?: unknown }).kind === "string")
  );
}

/**
 * Four-state mapping of an error.
 *
 * - `refused` → refused (explicit "cannot do it", with reason);
 * - `degraded` → degraded (worked with a disclosed fallback);
 * - everything else (timeout/transport/http/jsonrpc) → **unknown**:
 *   the operation did not settle, so it must be grey, never green and never
 *   silently labelled as a capability refusal.
 */
export function statusKindForAetherError(error: AetherError): StatusKind {
  switch (error.kind) {
    case "refused":
      return "refused";
    case "degraded":
      return "degraded";
    default:
      return "unknown";
  }
}

/**
 * Diagnostic severity per six-state honesty status.
 *
 * `refused` / `degraded` are warnings (explicitly explained, not crashes);
 * `library-only` / `absent` are informational boundaries (they are stable
 * facts about the product, not failures of this run); `unknown` is the only
 * state that reads as an error.
 */
export function severityForStatus(status: StatusKind): "error" | "warning" | "info" {
  switch (status) {
    case "refused":
    case "degraded":
      return "warning";
    case "unknown":
      return "error";
    case "live":
    case "library-only":
    case "absent":
      return "info";
  }
}

/** One-line technical description used by ErrorState / diagnostics rows. */
export function describeAetherError(error: unknown): string {
  const normalized = normalizeAetherError(error);
  const parts: string[] = [];
  parts.push(normalized.message);
  if (normalized.status !== null) parts.push(`HTTP ${normalized.status}`);
  if (normalized.code !== null) parts.push(`JSON-RPC ${normalized.code}`);
  if (normalized.path) parts.push(`${normalized.method ?? ""} ${normalized.path}`.trim());
  if (normalized.reason && normalized.reason !== normalized.message) {
    parts.push(`reason: ${normalized.reason}`);
  }
  if (normalized.hint) parts.push(`hint: ${normalized.hint}`);
  if (normalized.detail && normalized.detail.trim().length > 0) parts.push(normalized.detail);
  return parts.join("\n");
}

/** Normalize any thrown value into an {@link AetherError}. */
export function normalizeAetherError(error: unknown): AetherError {
  if (isAetherError(error)) return error;
  const message = error instanceof Error ? error.message : String(error);
  const name = error instanceof Error ? error.name : "";
  if (name === "AbortError" || name === "TimeoutError") {
    return new AetherError({
      kind: "timeout",
      message,
      retryable: false,
      userMessageKey: "error.network",
      aborted: name === "AbortError",
    });
  }
  /**
   * `BackendError` (api/backendClient.ts) carries the HTTP status of a non-2xx
   * response. Without this branch it fell through to `transport`, which made the
   * shell report a *kernel refusal* (HTTP 4xx, the kernel answered!) as an
   * unreachable backend — the AppBar/status pill claimed "连接失败" after every
   * refused model edit (W9 / A3-D2, real window). Any thrown error that carries
   * a numeric `status` came from an HTTP response: classify it as `http`.
   */
  const carriedStatus = (error as { status?: unknown } | null)?.status;
  if (typeof carriedStatus === "number") {
    return new AetherError({
      kind: "http",
      status: carriedStatus,
      message,
      userMessageKey: "error.unknown",
      retryable: carriedStatus >= 500,
    });
  }
  // Unknown throwables have no domain classification. They are reported as a
  // non-retryable transport-shaped failure so nothing silently claims success.
  return new AetherError({
    kind: "transport",
    message,
    retryable: false,
    userMessageKey: "error.unknown",
  });
}

/* ==========================================================================
 * HTTP normalization
 * ========================================================================== */

/** Context shared by HTTP/JSON-RPC error builders. */
export interface AetherRequestContext {
  readonly path: string;
  readonly method: string;
  readonly source?: AetherErrorSource;
}

/** The kernel's error body shape (`{"error": "...", "hint": "..."?}`). */
export interface ParsedErrorBody {
  readonly reason: string | null;
  readonly hint: string | null;
  readonly parsed: unknown;
}

/** Parse an HTTP error body without throwing (plain text is still usable). */
export function parseErrorBody(bodyText: string): ParsedErrorBody {
  const trimmed = bodyText.trim();
  if (trimmed.length === 0) return { reason: null, hint: null, parsed: null };
  try {
    const parsed = JSON.parse(trimmed) as unknown;
    if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
      const record = parsed as Record<string, unknown>;
      const reason = typeof record.error === "string" ? record.error : null;
      const hint = typeof record.hint === "string" ? record.hint : null;
      return { reason, hint, parsed };
    }
    return { reason: null, hint: null, parsed };
  } catch {
    return { reason: trimmed.slice(0, 2000), hint: null, parsed: null };
  }
}

const REFUSAL_STATUSES = new Set([409, 501]);

/**
 * Turn an HTTP failure into an {@link AetherError}.
 *
 * Mapping (documented in the WP-G6 report):
 * - 501 → refused (a channel produced no bytes; the body carries the reason)
 * - 409 → refused (explicit state conflict / "cannot do that here")
 * - 422 → refused when the body carries the kernel's `hint` AND the path is an
 *         import entry (that is exactly the `supported:false` branch of
 *         `server.rs:493-511`); otherwise an `http` domain failure
 * - 502 → http (the export/drawing tool itself failed)
 * - 400/404/413/431 → http (request error)
 * - other 5xx → http, retryable
 */
export function aetherErrorFromHttp(
  status: number,
  bodyText: string,
  context: AetherRequestContext
): AetherError {
  const { reason, hint, parsed } = parseErrorBody(bodyText);
  const isImportPath = context.path.startsWith("/api/import/");
  const isRefusal =
    REFUSAL_STATUSES.has(status) || (status === 422 && isImportPath && hint !== null);

  const summaryParts = [`HTTP ${status}`, `${context.method} ${context.path}`];
  if (reason) summaryParts.push(reason);
  else if (status === 501) summaryParts.push("the kernel produced no bytes for this export channel");

  const kind: AetherErrorKind = isRefusal ? "refused" : "http";
  return new AetherError({
    kind,
    status,
    message: summaryParts.join(" · "),
    path: context.path,
    method: context.method,
    source: context.source ?? "api",
    // A refusal is deterministic: asking again changes nothing until the model
    // state changes. Retry is only offered for transient gateway failures.
    retryable: !isRefusal && status >= 500 && status !== 501 && status !== 502,
    userMessageKey: isRefusal ? "status.refused" : "error.unknown",
    detail: bodyText.slice(0, 4000) || null,
    reason,
    hint,
    payload: parsed,
  });
}

/** Turn one unreadable/invalid JSON success body into a normalized error. */
export function aetherErrorFromInvalidBody(
  bodyText: string,
  context: AetherRequestContext
): AetherError {
  return new AetherError({
    kind: "transport",
    message: `Response of ${context.method} ${context.path} is not valid JSON`,
    path: context.path,
    method: context.method,
    source: context.source ?? "api",
    retryable: false,
    userMessageKey: "error.parse",
    detail: bodyText.slice(0, 4000) || null,
  });
}

/* ==========================================================================
 * JSON-RPC normalization
 * ========================================================================== */

/** JSON-RPC 2.0 error object. */
export interface JsonRpcErrorObject {
  readonly code: number;
  readonly message: string;
  readonly data?: unknown;
}

const JSON_RPC_INVALID_REQUEST = -32600;
const JSON_RPC_METHOD_NOT_FOUND = -32601;

/**
 * Turn a JSON-RPC `error` (delivered inside an HTTP 200 body) into an error.
 * `-32601` (unknown method) is still a JSON-RPC error, but it is a *refusal to
 * serve the method*, so it is reported with `kind:"jsonrpc"` and flagged in the
 * hint text; callers that care can inspect `code`.
 */
export function aetherErrorFromJsonRpc(
  rpcError: JsonRpcErrorObject,
  context: AetherRequestContext
): AetherError {
  const methodNote =
    rpcError.code === JSON_RPC_METHOD_NOT_FOUND
      ? "the kernel does not implement this JSON-RPC method"
      : rpcError.code === JSON_RPC_INVALID_REQUEST
        ? "the kernel rejected the JSON-RPC request envelope"
        : null;
  const message = `JSON-RPC ${rpcError.code}: ${rpcError.message}`;
  return new AetherError({
    kind: "jsonrpc",
    message,
    path: context.path,
    method: context.method,
    source: context.source ?? "mcp",
    retryable: false,
    userMessageKey: "error.unknown",
    detail: rpcError.data === undefined ? null : safeJsonStringify(rpcError.data),
    hint: methodNote,
    code: rpcError.code,
    payload: rpcError.data,
  });
}

/* ==========================================================================
 * MCP tools/call result classification (Honesty envelope)
 * ========================================================================== */

/**
 * Classification of one `tools/call` result.
 *
 * The kernel's honesty envelope (`aether-mcp/src/honesty.rs`) always answers a
 * *result* for a tool it knows — including "cannot do that" — and uses a
 * JSON-RPC error only for a dispatch failure. So `supported:false` is a
 * refusal, not a crash.
 */
export interface McpToolOutcome {
  readonly supported: boolean;
  readonly statusKind: StatusKind;
  readonly degraded: boolean;
  /** The kernel's own reason for `supported:false` / degraded results. */
  readonly reason: string | null;
  readonly hint: string | null;
  /** Present only when the tool explicitly refused (`supported:false`). */
  readonly refusal: AetherError | null;
}

/** Classify an MCP tool result object (works on raw JSON). */
export function classifyMcpToolResult(result: unknown, tool: string): McpToolOutcome {
  const record =
    result !== null && typeof result === "object" && !Array.isArray(result)
      ? (result as Record<string, unknown>)
      : null;
  const supported = record?.supported !== false;
  const status = typeof record?.status === "string" ? record.status : supported ? "ok" : "unsupported";
  const degraded = supported && (status === "degraded" || record?.degraded === true);
  const reason = typeof record?.reason === "string" ? record.reason : null;
  const hint = typeof record?.hint === "string" ? record.hint : null;

  if (!supported) {
    return {
      supported: false,
      statusKind: "refused",
      degraded: false,
      reason,
      hint,
      refusal: new AetherError({
        kind: "refused",
        message: `${tool} is unsupported here${reason ? `: ${reason}` : ""}`,
        reason: reason ?? `the kernel did not explain why ${tool} is unsupported`,
        hint,
        source: "mcp",
        retryable: false,
        userMessageKey: "status.refused",
        payload: result,
      }),
    };
  }

  return {
    supported: true,
    statusKind: degraded ? "degraded" : "live",
    degraded,
    reason,
    hint,
    refusal: null,
  };
}

/* ==========================================================================
 * Guarded fetch (deadline + single retry for network errors only)
 * ========================================================================== */

/** Options of {@link fetchGuarded}. */
export interface GuardedFetchOptions {
  readonly fetchImpl: FetchLike;
  readonly url: string;
  readonly init: RequestInit;
  /** Per-attempt deadline in milliseconds. */
  readonly timeoutMs: number;
  /** Extra attempts after the first network failure (default 0). */
  readonly retries?: number;
  /**
   * Opt-in for non-idempotent HTTP methods (POST/PUT/PATCH/DELETE).
   *
   * Only request shapes that are safe to repeat may set this: the JSON-RPC
   * read methods (`initialize`, `tools/list`, ...) and read-only POST queries.
   * `tools/call`, import and export must leave it false — retrying them after a
   * network error could repeat a side effect (G6 review P1-1).
   */
  readonly idempotent?: boolean;
  /** Caller cancellation signal (`AbortController`). */
  readonly signal?: AbortSignal;
  readonly source: AetherErrorSource;
  readonly path: string;
  readonly method: string;
  /** Injected for tests; defaults to a real timer. */
  readonly sleep?: (ms: number) => Promise<void>;
}

const RETRY_DELAY_MS = 250;

/** True when the thrown value is an abort/timeout DOMException. */
function isAbortLike(error: unknown): boolean {
  return (
    (error instanceof Error && (error.name === "AbortError" || error.name === "TimeoutError")) ||
    (typeof error === "object" &&
      error !== null &&
      typeof (error as { name?: unknown }).name === "string" &&
      ((error as { name: string }).name === "AbortError" ||
        (error as { name: string }).name === "TimeoutError"))
  );
}

function makeAbortError(name: "AbortError" | "TimeoutError", message: string): Error {
  if (typeof DOMException === "function") return new DOMException(message, name);
  const error = new Error(message);
  error.name = name;
  return error;
}

interface Deadline {
  readonly signal: AbortSignal;
  readonly timedOut: () => boolean;
  readonly callerAborted: () => boolean;
  readonly dispose: () => void;
}

/**
 * Build a deadline signal.
 *
 * Prefers `AbortSignal.timeout()` (the platform primitive); falls back to an
 * `AbortController` + timer when the runtime lacks it (older jsdom).
 */
function createDeadline(timeoutMs: number, callerSignal?: AbortSignal): Deadline {
  const safeTimeout = Math.max(1, timeoutMs);
  const controller = new AbortController();
  let timedOut = false;
  let callerAborted = false;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let timeoutSignal: AbortSignal | null = null;

  const hasNativeTimeout =
    typeof AbortSignal !== "undefined" && typeof AbortSignal.timeout === "function";
  if (hasNativeTimeout) {
    timeoutSignal = AbortSignal.timeout(safeTimeout);
    timeoutSignal.addEventListener(
      "abort",
      () => {
        timedOut = true;
        controller.abort();
      },
      { once: true }
    );
  } else {
    timer = setTimeout(() => {
      timedOut = true;
      controller.abort();
    }, safeTimeout);
  }

  const onCallerAbort = (): void => {
    callerAborted = true;
    controller.abort();
  };
  if (callerSignal) {
    if (callerSignal.aborted) onCallerAbort();
    else callerSignal.addEventListener("abort", onCallerAbort, { once: true });
  }

  return {
    signal: controller.signal,
    timedOut: () => timedOut,
    callerAborted: () => callerAborted,
    dispose: () => {
      if (timer !== null) clearTimeout(timer);
      if (callerSignal) callerSignal.removeEventListener("abort", onCallerAbort);
    },
  };
}

/**
 * Execute `fetch` with a deadline, caller cancellation and one network retry.
 *
 * Retries happen ONLY for network-shaped failures (the request never reached
 * the kernel). A timeout or explicit cancellation is final, and HTTP/JSON-RPC
 * failures are normalized by the callers (never retried here).
 */
/** HTTP methods that may be repeated safely by definition. */
export function isIdempotentHttpMethod(method: string | undefined): boolean {
  const normalized = (method ?? "GET").toUpperCase();
  return normalized === "GET" || normalized === "HEAD" || normalized === "OPTIONS";
}

export async function fetchGuarded(options: GuardedFetchOptions): Promise<Response> {
  const requestedRetries = Math.max(0, options.retries ?? 0);
  const retries =
    isIdempotentHttpMethod(options.method) || options.idempotent === true ? requestedRetries : 0;
  const sleep = options.sleep ?? ((ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms)));
  let attempt = 0;

  for (;;) {
    const deadline = createDeadline(options.timeoutMs, options.signal);
    try {
      return await options.fetchImpl(options.url, { ...options.init, signal: deadline.signal });
    } catch (raw) {
      deadline.dispose();
      if (deadline.callerAborted()) {
        const error = new AetherError({
          kind: "timeout",
          message: `Request aborted: ${options.method} ${options.path}`,
          path: options.path,
          method: options.method,
          source: options.source,
          retryable: false,
          userMessageKey: "error.network",
          detail: safeErrorMessage(raw),
          aborted: true,
        });
        reportAetherError(error);
        throw error;
      }
      if (deadline.timedOut() || isAbortLike(raw)) {
        const error = new AetherError({
          kind: "timeout",
          message: `Request timed out after ${options.timeoutMs} ms: ${options.method} ${options.path}`,
          path: options.path,
          method: options.method,
          source: options.source,
          retryable: false,
          userMessageKey: "error.network",
          detail: safeErrorMessage(raw),
        });
        reportAetherError(error);
        throw error;
      }
      if (attempt < retries) {
        attempt += 1;
        await sleep(RETRY_DELAY_MS);
        continue;
      }
      const error = new AetherError({
        kind: "transport",
        message: `Cannot reach the AETHER kernel (${options.method} ${options.path}): ${safeErrorMessage(raw)}`,
        path: options.path,
        method: options.method,
        source: options.source,
        retryable: true,
        userMessageKey: "error.network",
        detail: safeErrorMessage(raw),
      });
      reportAetherError(error);
      throw error;
    } finally {
      deadline.dispose();
    }
  }
}

/** Read a response body as text without throwing on a consumed/absent body. */
export async function safeResponseText(response: Response): Promise<string> {
  try {
    return await response.text();
  } catch {
    return "";
  }
}

/**
 * Convert a non-2xx response into an error (reads the body, reports it once).
 * Call sites do `throw await toHttpAetherError(response, ctx)`.
 */
export async function toHttpAetherError(
  response: Response,
  context: AetherRequestContext
): Promise<AetherError> {
  const bodyText = await safeResponseText(response);
  const error = aetherErrorFromHttp(response.status, bodyText, context);
  reportAetherError(error);
  return error;
}

/** Parse a 2xx JSON body; invalid bodies become normalized errors. */
export async function parseJsonResponse<T>(
  response: Response,
  context: AetherRequestContext
): Promise<T> {
  let bodyText = "";
  try {
    bodyText = await response.text();
  } catch {
    const error = aetherErrorFromInvalidBody("", context);
    reportAetherError(error);
    throw error;
  }
  try {
    return JSON.parse(bodyText) as T;
  } catch {
    const error = aetherErrorFromInvalidBody(bodyText, context);
    reportAetherError(error);
    throw error;
  }
}

/* ==========================================================================
 * Diagnostics observer
 * ========================================================================== */

/** Listener receiving every normalized error produced by the API/MCP layers. */
export type AetherErrorListener = (error: AetherError) => void;

const errorListeners = new Set<AetherErrorListener>();

/** Subscribe to normalized errors; returns the unsubscribe function. */
export function subscribeAetherErrors(listener: AetherErrorListener): () => void {
  errorListeners.add(listener);
  return () => {
    errorListeners.delete(listener);
  };
}

/**
 * Notify diagnostics observers. Listener failures are swallowed: an observer
 * must never turn a real error into a second exception.
 */
export function reportAetherError(error: AetherError): void {
  for (const listener of errorListeners) {
    try {
      listener(error);
    } catch {
      // Observers are non-critical; never mask the original failure.
    }
  }
}

/* ==========================================================================
 * Small helpers
 * ========================================================================== */

/** Deterministic JSON used for request dedupe keys and diagnostic payloads. */
export function safeJsonStringify(value: unknown): string {
  try {
    const seen = new WeakSet<object>();
    return JSON.stringify(value, (_key, candidate) => {
      if (candidate !== null && typeof candidate === "object") {
        if (seen.has(candidate as object)) return "[circular]";
        seen.add(candidate as object);
      }
      return candidate;
    });
  } catch {
    return String(value);
  }
}

function safeErrorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}
