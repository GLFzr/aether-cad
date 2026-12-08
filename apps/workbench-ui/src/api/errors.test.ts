import { afterEach, describe, expect, it, vi } from "vitest";

import {
  AetherError,
  aetherErrorFromHttp,
  fetchGuarded,
  isIdempotentHttpMethod,
  aetherErrorFromJsonRpc,
  classifyMcpToolResult,
  normalizeAetherError,
  reportAetherError,
  severityForStatus,
  statusKindForAetherError,
  subscribeAetherErrors,
} from "./errors";

function body(payload: Record<string, unknown>): string {
  return JSON.stringify(payload);
}

const CTX = { path: "/api/export/hlr_svg", method: "POST" } as const;

afterEach(() => {
  vi.restoreAllMocks();
});

describe("errors · HTTP normalization", () => {
  it("turns HTTP 501 into refused (not a crash) and keeps the kernel reason", () => {
    const error = aetherErrorFromHttp(
      501,
      body({
        error:
          "the analytical HLR SVG requires the analytic B-Rep, and the active handle is owned by the OCCT backend",
        export: "hlr_svg",
      }),
      CTX
    );

    expect(error.kind).toBe("refused");
    expect(error.status).toBe(501);
    expect(error.reason).toContain("analytic B-Rep");
    expect(error.retryable).toBe(false);
    expect(statusKindForAetherError(error)).toBe("refused");
    expect(severityForStatus(error.statusKind)).toBe("warning");
  });

  it("turns HTTP 409 into a refusal while HTTP 502 stays an http failure", () => {
    const conflict = aetherErrorFromHttp(409, body({ error: "no evaluated solid is available" }), {
      path: "/api/drawing/summary",
      method: "POST",
    });
    expect(conflict.kind).toBe("refused");
    expect(conflict.reason).toBe("no evaluated solid is available");

    const gateway = aetherErrorFromHttp(502, body({ error: "Export failed: tool exploded" }), CTX);
    expect(gateway.kind).toBe("http");
    expect(gateway.retryable).toBe(false);
    expect(statusKindForAetherError(gateway)).toBe("unknown");
  });

  it("only treats a 422 import hint-carrier as refused; a plain 422 stays an http error", () => {
    const refusal = aetherErrorFromHttp(
      422,
      body({
        error: "third-party STEP import requires the OCCT build",
        hint: "run the product with its default features",
      }),
      { path: "/api/import/stp", method: "POST" }
    );
    expect(refusal.kind).toBe("refused");
    expect(refusal.hint).toContain("default features");

    const badFile = aetherErrorFromHttp(
      422,
      body({ error: "STEP import failed: the payload carries no readable FILE_SCHEMA" }),
      { path: "/api/import/stp", method: "POST" }
    );
    expect(badFile.kind).toBe("http");
    expect(badFile.status).toBe(422);
  });
});

describe("errors · JSON-RPC / MCP honesty envelope", () => {
  it("maps a JSON-RPC error object delivered inside HTTP 200", () => {
    const error = aetherErrorFromJsonRpc(
      { code: -32000, message: "fillet radius 12 mm cannot be built", data: { feature: "fillet" } },
      { path: "/api/mcp", method: "POST" }
    );
    expect(error.kind).toBe("jsonrpc");
    expect(error.code).toBe(-32000);
    expect(error.message).toContain("fillet radius");
    expect(error.detail).toContain("feature");
    expect(error.statusKind).toBe("unknown");
  });

  it("classifies MCP supported:false as refused with the kernel's reason + hint", () => {
    const outcome = classifyMcpToolResult(
      {
        tool: "aether_export_manufacturing_bundle",
        supported: false,
        status: "unsupported",
        reason: "IGES export requires the analytic B-Rep",
        hint: "evaluate an analytic-owned handle",
      },
      "aether_export_manufacturing_bundle"
    );

    expect(outcome.supported).toBe(false);
    expect(outcome.statusKind).toBe("refused");
    expect(outcome.refusal).not.toBeNull();
    expect(outcome.refusal?.kind).toBe("refused");
    expect(outcome.refusal?.reason).toBe("IGES export requires the analytic B-Rep");
    expect(outcome.refusal?.hint).toBe("evaluate an analytic-owned handle");
  });

  it("classifies a degraded MCP result as degraded and keeps the reason", () => {
    const outcome = classifyMcpToolResult(
      {
        supported: true,
        status: "degraded",
        degraded: true,
        reason: "1 b-spline (type 126) curve was counted but not converted",
      },
      "aether_import_iges"
    );
    expect(outcome.supported).toBe(true);
    expect(outcome.statusKind).toBe("degraded");
    expect(outcome.degraded).toBe(true);
    expect(outcome.reason).toContain("type 126");
  });

  it("normalizes abort/timeout throwables and reports errors to subscribers once", () => {
    const aborted = new Error("aborted");
    aborted.name = "AbortError";
    const normalized = normalizeAetherError(aborted);
    expect(normalized.kind).toBe("timeout");
    expect(normalized.retryable).toBe(false);

    const listener = vi.fn();
    const unsubscribe = subscribeAetherErrors(listener);
    reportAetherError(new AetherError({ kind: "transport", message: "kernel unreachable" }));
    unsubscribe();
    reportAetherError(new AetherError({ kind: "transport", message: "after unsubscribe" }));
    expect(listener).toHaveBeenCalledTimes(1);
  });
});

describe("errors · retry policy is method-aware (G6 review P1-1)", () => {
  function networkFailure() {
    const fetchImpl = vi.fn<() => Promise<Response>>(async () => {
      throw new TypeError("fetch failed");
    });
    return fetchImpl;
  }

  it("never repeats a POST unless it is explicitly declared idempotent", async () => {
    const fetchImpl = networkFailure();
    await expect(
      fetchGuarded({
        fetchImpl: fetchImpl as never,
        url: "http://kernel.test/api/export/stp",
        init: { method: "POST" },
        timeoutMs: 50,
        retries: 2,
        source: "api",
        path: "/api/export/stp",
        method: "POST",
        sleep: async () => undefined,
      })
    ).rejects.toThrow();
    expect(fetchImpl).toHaveBeenCalledTimes(1);
  });

  it("may repeat an opt-in idempotent POST (JSON-RPC read methods)", async () => {
    const fetchImpl = networkFailure();
    await expect(
      fetchGuarded({
        fetchImpl: fetchImpl as never,
        url: "http://kernel.test/api/mcp",
        init: { method: "POST" },
        timeoutMs: 50,
        retries: 1,
        idempotent: true,
        source: "mcp",
        path: "/api/mcp",
        method: "POST",
        sleep: async () => undefined,
      })
    ).rejects.toThrow();
    expect(fetchImpl).toHaveBeenCalledTimes(2);
  });

  it("classifies HTTP methods by repeat-safety", () => {
    expect(isIdempotentHttpMethod("GET")).toBe(true);
    expect(isIdempotentHttpMethod("head")).toBe(true);
    expect(isIdempotentHttpMethod(undefined)).toBe(true);
    expect(isIdempotentHttpMethod("POST")).toBe(false);
    expect(isIdempotentHttpMethod("DELETE")).toBe(false);
  });
});
