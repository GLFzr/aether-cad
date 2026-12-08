/**
 * AETHER-CAD · `/api/mcp` JSON-RPC client (WP-G6)
 * ============================================================================
 * The Rust kernel exposes ONE generic JSON-RPC channel on `POST /api/mcp`
 * which fronts all 29 MCP tools (`crates/aether-mcp/src/server.rs`). This is
 * the client that replaces "hardcoded tool lists" in the UI with what the
 * server actually advertises at runtime.
 *
 * Protocol facts this client is built on (docs/evidence/gui_research/05 §2.5):
 *  - `initialize` → `{protocolVersion, capabilities, serverInfo}`
 *  - `tools/list` → `{tools:[{name, description, inputSchema}]}`
 *  - `tools/call` → tool payload + `content:[{type:"text"|"image"}]`;
 *  - the kernel answers **HTTP 200 even when the JSON-RPC body is an error**
 *    (`code:-32000` tool failure, `-32601` unknown method), so the body — not
 *    the status code — decides success. `post()` parses the body always.
 *  - a tool that "cannot do that" answers with a *result* carrying
 *    `supported:false` + `reason` + `hint` (honesty envelope), NOT an error.
 *    That is a refusal, and callers render it as "unsupported (reason)".
 *
 * Client behavior:
 *  - one deadline per attempt (`AbortSignal.timeout`, with a controller
 *    fallback for older jsdom),
 *  - caller cancellation via an `AbortSignal`,
 *  - exactly one retry for network-shaped failures (never for timeouts, never
 *    for HTTP/JSON-RPC answers),
 *  - in-flight de-duplication: identical concurrent requests share one round
 *    trip (the kernel is single-request-per-connection).
 * ============================================================================
 */

import type { StatusKind } from "../design/contracts";
import type { FetchLike } from "./backendClient";
import {
  AetherError,
  aetherErrorFromJsonRpc,
  classifyMcpToolResult,
  fetchGuarded,
  parseJsonResponse,
  parseErrorBody,
  reportAetherError,
  toHttpAetherError,
  type AetherErrorSource,
  type JsonRpcErrorObject,
  type McpToolOutcome,
} from "./errors";

/** JSON-RPC version string every request carries. */
export const JSON_RPC_VERSION = "2.0";

/** Transport path of the kernel's MCP channel. */
export const MCP_PATH = "/api/mcp";

/** Protocol version the kernel currently reports (fallback for display only). */
export const MCP_PROTOCOL_FALLBACK = "2024-11-05";

/** Default per-request deadline. Export bundles carry large text payloads. */
export const MCP_DEFAULT_TIMEOUT_MS = 30_000;

/** One JSON-schema property of a tool input. */
export interface McpSchemaProperty {
  /** JSON-schema type, e.g. "string" / ["number","null"]. */
  readonly type?: string | readonly string[];
  readonly description?: string;
  readonly enum?: readonly unknown[];
  readonly items?: unknown;
  readonly minimum?: number;
  readonly maximum?: number;
  readonly default?: unknown;
}

/** `inputSchema` of an MCP tool (object with properties + required list). */
export interface McpInputSchema {
  readonly type?: string;
  readonly properties?: Readonly<Record<string, McpSchemaProperty>>;
  readonly required?: readonly string[];
  readonly [key: string]: unknown;
}

/** One tool as returned by `tools/list` (server is the authority, not the UI). */
export interface McpToolDescriptor {
  readonly name: string;
  readonly description: string;
  readonly inputSchema: McpInputSchema;
}

/** MCP content block (text or image). */
export interface McpContentBlock {
  readonly type: string;
  readonly text?: string;
  readonly mimeType?: string;
  readonly data?: string;
}

/** `initialize` result. */
export interface McpInitializeResult {
  readonly protocolVersion: string;
  readonly capabilities: Readonly<Record<string, unknown>>;
  readonly serverInfo: Readonly<{ name?: string; version?: string; [key: string]: unknown }>;
}

/** JSON-RPC 2.0 response envelope as returned by the kernel. */
export interface JsonRpcResponse {
  readonly jsonrpc?: string;
  readonly id?: string | number | null;
  readonly result?: unknown;
  readonly error?: JsonRpcErrorObject;
}

/** One JSON-RPC 2.0 request envelope. */
export interface JsonRpcRequest {
  readonly jsonrpc: typeof JSON_RPC_VERSION;
  readonly id: string | number;
  readonly method: string;
  readonly params?: unknown;
}

/**
 * Normalized outcome of `tools/call`.
 *
 * - `isError`  : the JSON-RPC exchange itself failed (tool dispatch error).
 * - `supported`: the tool ran (`true`) or explicitly refused (`false`).
 * - `statusKind`: live / degraded / refused / unknown for honest badges.
 * - `content` : MCP content blocks returned by the tool.
 * - `payload` : the tool payload (result object without `content`).
 */
export interface McpResult<T = Record<string, unknown>> {
  readonly isError: boolean;
  readonly content: readonly McpContentBlock[];
  readonly payload: T | null;
  readonly supported: boolean;
  readonly statusKind: StatusKind;
  readonly degraded: boolean;
  readonly reason?: string;
  readonly hint?: string;
  readonly tool?: string;
  readonly source?: string;
  /** Present when `isError` — the normalized JSON-RPC error. */
  readonly error?: AetherError;
  /** Refusal classification (only when `supported === false`). */
  readonly refusal?: AetherError;
  readonly raw: unknown;
}

/** Constructor options for {@link McpClient}. */
export interface McpClientOptions {
  readonly baseUrl?: string;
  readonly fetchImpl?: FetchLike;
  readonly timeoutMs?: number;
  /** Network-only retries after the first attempt (default 1). */
  readonly retries?: number;
  /** Injected for deterministic retry tests. */
  readonly sleep?: (ms: number) => Promise<void>;
  readonly source?: AetherErrorSource;
}

/** Per-call overrides. */
export interface McpCallOptions {
  readonly timeoutMs?: number;
  readonly signal?: AbortSignal;
}

function stableValue(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(stableValue);
  if (value !== null && typeof value === "object") {
    const source = value as Record<string, unknown>;
    const ordered: Record<string, unknown> = {};
    for (const key of Object.keys(source).sort()) ordered[key] = stableValue(source[key]);
    return ordered;
  }
  return value;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

interface InitializeResultShape {
  readonly protocolVersion: string;
  readonly capabilities?: unknown;
  readonly serverInfo?: unknown;
}

function isInitializeResult(value: unknown): value is InitializeResultShape {
  return (
    isRecord(value) &&
    typeof value.protocolVersion === "string" &&
    value.protocolVersion.length > 0
  );
}

function normalizeContent(value: unknown): McpContentBlock[] {
  if (!Array.isArray(value)) return [];
  const blocks: McpContentBlock[] = [];
  for (const item of value) {
    if (!isRecord(item) || typeof item.type !== "string") continue;
    blocks.push({
      type: item.type,
      ...(typeof item.text === "string" ? { text: item.text } : {}),
      ...(typeof item.mimeType === "string" ? { mimeType: item.mimeType } : {}),
      ...(typeof item.data === "string" ? { data: item.data } : {}),
    });
  }
  return blocks;
}

/**
 * Typed client for the kernel's `POST /api/mcp` JSON-RPC channel.
 *
 * All request methods use the same guarded transport; only `callTool` returns
 * tool-level refusals instead of throwing (a refusal is a valid answer).
 */
export class McpClient {
  readonly baseUrl: string;
  private readonly fetchImpl: FetchLike;
  private readonly timeoutMs: number;
  private readonly retries: number;
  private readonly sleep?: (ms: number) => Promise<void>;
  private readonly source: AetherErrorSource;
  private nextId = 1;
  private readonly inFlight = new Map<string, Promise<JsonRpcResponse>>();
  private initializePromise: Promise<McpInitializeResult> | null = null;

  constructor(options: McpClientOptions = {}) {
    this.baseUrl = (options.baseUrl ?? "").replace(/\/+$/, "");
    this.fetchImpl = options.fetchImpl ?? ((url, init) => fetch(url, init));
    this.timeoutMs = options.timeoutMs ?? MCP_DEFAULT_TIMEOUT_MS;
    this.retries = options.retries ?? 1;
    this.sleep = options.sleep;
    this.source = options.source ?? "mcp";
  }

  private endpoint(): string {
    return `${this.baseUrl}${MCP_PATH}`;
  }

  /**
   * POST one JSON-RPC envelope and return the parsed response envelope.
   * HTTP 200 + body `error` is NOT a transport failure here: `callTool` turns it
   * into an `isError` result; `initialize`/`toolsList` throw.
   */
  /** JSON-RPC methods that are pure reads (safe to retry after a network error). */
  private static readonly IDEMPOTENT_RPC_METHODS = new Set([
    "initialize",
    "tools/list",
    "resources/list",
    "prompts/list",
    "ping",
  ]);

  private async post(
    envelope: JsonRpcRequest,
    options?: McpCallOptions,
    dedupeKey?: string
  ): Promise<JsonRpcResponse> {
    // `tools/call` may mutate the kernel workspace (import/export/rollback), so a
    // network retry there could repeat a side effect; only reads retry (G6 P1-1).
    const idempotent = McpClient.IDEMPOTENT_RPC_METHODS.has(envelope.method);
    const run = async (): Promise<JsonRpcResponse> => {
      const path = MCP_PATH;
      const method = "POST";
      const response = await fetchGuarded({
        fetchImpl: this.fetchImpl,
        url: this.endpoint(),
        init: {
          method,
          headers: {
            "Content-Type": "application/json",
            Accept: "application/json",
          },
          body: JSON.stringify(envelope),
        },
        timeoutMs: options?.timeoutMs ?? this.timeoutMs,
        retries: idempotent ? this.retries : 0,
        idempotent,
        signal: options?.signal,
        source: this.source,
        path,
        method,
        ...(this.sleep ? { sleep: this.sleep } : {}),
      });
      if (!response.ok) {
        throw await toHttpAetherError(response, { path, method, source: this.source });
      }
      const body = await parseJsonResponse<JsonRpcResponse>(response, {
        path,
        method,
        source: this.source,
      });
      if (!isRecord(body)) {
        const error = new AetherError({
          kind: "transport",
          message: "JSON-RPC channel answered with a non-object body",
          path,
          method,
          source: this.source,
          retryable: false,
          userMessageKey: "error.parse",
        });
        reportAetherError(error);
        throw error;
      }
      return body;
    };

    // De-duplication only applies to identical default calls: a caller-supplied
    // signal or deadline must own its own socket.
    const canDedupe = dedupeKey !== undefined && options?.signal === undefined && options?.timeoutMs === undefined;
    if (!canDedupe) return run();
    const existing = this.inFlight.get(dedupeKey);
    if (existing) return existing;
    const promise = run().finally(() => {
      this.inFlight.delete(dedupeKey);
    });
    this.inFlight.set(dedupeKey, promise);
    return promise;
  }

  private requestId(): number {
    const id = this.nextId;
    this.nextId += 1;
    return id;
  }

  /**
   * MCP `initialize` handshake.
   *
   * Cached: the protocol handshake is idempotent, and re-running it for every
   * panel would hide the real request count. A failed handshake clears the
   * cache so the UI's retry actually retries.
   */
  initialize(): Promise<McpInitializeResult> {
    if (this.initializePromise) return this.initializePromise;
    const promise = (async (): Promise<McpInitializeResult> => {
      const response = await this.post({
        jsonrpc: JSON_RPC_VERSION,
        id: this.requestId(),
        method: "initialize",
        params: {},
      });
      if (response.error) {
        const error = aetherErrorFromJsonRpc(response.error, {
          path: MCP_PATH,
          method: "POST",
          source: this.source,
        });
        reportAetherError(error);
        throw error;
      }
      if (!isInitializeResult(response.result)) {
        const error = new AetherError({
          kind: "transport",
          message: "initialize answered without a protocolVersion; the MCP handshake is not usable",
          path: MCP_PATH,
          method: "POST",
          source: this.source,
          retryable: false,
          userMessageKey: "error.parse",
          payload: response.result,
        });
        reportAetherError(error);
        throw error;
      }
      const result = response.result;
      const capabilities = isRecord(result.capabilities) ? result.capabilities : {};
      const serverInfo = isRecord(result.serverInfo) ? result.serverInfo : {};
      return {
        protocolVersion: response.result.protocolVersion,
        capabilities,
        serverInfo: serverInfo as McpInitializeResult["serverInfo"],
      };
    })();
    this.initializePromise = promise;
    promise.catch(() => {
      if (this.initializePromise === promise) this.initializePromise = null;
    });
    return promise;
  }

  /**
   * `tools/list` — the runtime truth about which tools exist and what input
   * schema each one requires. The UI must render *this*, never a hardcoded list.
   */
  async toolsList(options?: McpCallOptions): Promise<McpToolDescriptor[]> {
    const response = await this.post(
      {
        jsonrpc: JSON_RPC_VERSION,
        id: this.requestId(),
        method: "tools/list",
        params: {},
      },
      options,
      "tools/list"
    );
    if (response.error) {
      const error = aetherErrorFromJsonRpc(response.error, {
        path: MCP_PATH,
        method: "POST",
        source: this.source,
      });
      reportAetherError(error);
      throw error;
    }
    const result = response.result;
    if (!isRecord(result) || !Array.isArray(result.tools)) {
      const error = new AetherError({
        kind: "transport",
        message: "tools/list answered without a tools array",
        path: MCP_PATH,
        method: "POST",
        source: this.source,
        retryable: false,
        userMessageKey: "error.parse",
        payload: result,
      });
      reportAetherError(error);
      throw error;
    }
    const tools: McpToolDescriptor[] = [];
    for (const item of result.tools) {
      if (
        !isRecord(item) ||
        typeof item.name !== "string" ||
        item.name.length === 0 ||
        typeof item.description !== "string" ||
        !isRecord(item.inputSchema)
      ) {
        const error = new AetherError({
          kind: "transport",
          message: "tools/list returned a tool descriptor without name/description/inputSchema",
          path: MCP_PATH,
          method: "POST",
          source: this.source,
          retryable: false,
          userMessageKey: "error.parse",
          payload: item,
        });
        reportAetherError(error);
        throw error;
      }
      tools.push({
        name: item.name,
        description: item.description,
        inputSchema: item.inputSchema as unknown as McpInputSchema,
      });
    }
    return tools;
  }

  /**
   * `tools/call`.
   *
   * Returns a normalized result for BOTH outcomes the kernel can answer:
   *  - success / degraded result (`isError:false`),
   *  - tool refusal (`supported:false` → `statusKind:"refused"`, with the
   *    kernel's reason + hint on `refusal`),
   *  - JSON-RPC dispatch failure (HTTP 200 + `error` → `isError:true`).
   * Only transport/HTTP/timeout failures throw.
   */
  async callTool<T = Record<string, unknown>>(
    name: string,
    args: Record<string, unknown> = {},
    options?: McpCallOptions
  ): Promise<McpResult<T>> {
    const response = await this.post(
      {
        jsonrpc: JSON_RPC_VERSION,
        id: this.requestId(),
        method: "tools/call",
        params: { name, arguments: args },
      },
      options,
      `tools/call:${name}:${JSON.stringify(stableValue(args))}`
    );

    if (response.error) {
      const error = aetherErrorFromJsonRpc(response.error, {
        path: MCP_PATH,
        method: "POST",
        source: this.source,
      });
      reportAetherError(error);
      return {
        isError: true,
        content: [],
        payload: null,
        supported: false,
        statusKind: "unknown",
        degraded: false,
        tool: name,
        error,
        raw: response,
      };
    }

    const rawResult = response.result;
    const record = isRecord(rawResult) ? rawResult : null;
    const outcome: McpToolOutcome = classifyMcpToolResult(rawResult, name);
    const content = normalizeContent(record?.content);

    let payload: T | null = null;
    if (record) {
      const withoutContent: Record<string, unknown> = { ...record };
      delete withoutContent.content;
      payload = withoutContent as T;
    }

    return {
      isError: false,
      content,
      payload,
      supported: outcome.supported,
      statusKind: outcome.statusKind,
      degraded: outcome.degraded,
      ...(outcome.reason !== null ? { reason: outcome.reason } : {}),
      ...(outcome.hint !== null ? { hint: outcome.hint } : {}),
      ...(outcome.refusal !== null ? { refusal: outcome.refusal } : {}),
      ...(typeof record?.tool === "string" ? { tool: record.tool } : { tool: name }),
      ...(typeof record?.source === "string" ? { source: record.source } : {}),
      raw: rawResult,
    };
  }

  /** Parse `{error,hint}` of a raw error body (exported for diagnostics reuse). */
  static parseErrorBody = parseErrorBody;
}

/** Convenience factory used by the panels and tests. */
export function createMcpClient(options: McpClientOptions = {}): McpClient {
  return new McpClient(options);
}
