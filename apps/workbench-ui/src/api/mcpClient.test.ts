import { describe, expect, it } from "vitest";

import type { FetchLike } from "./backendClient";
import { createMcpClient, MCP_PATH } from "./mcpClient";

const BASE = "http://kernel.test";

interface Call {
  readonly url: string;
  readonly init: RequestInit | undefined;
}

type Handler = (call: Call) => Response | Promise<Response>;

function jsonResponse(payload: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    headers: { get: () => "application/json" },
    json: async () => payload,
    text: async () => JSON.stringify(payload),
    arrayBuffer: async () => new ArrayBuffer(0),
  } as unknown as Response;
}

function rpcResult(result: unknown, id: number | string = 1): Response {
  return jsonResponse({ jsonrpc: "2.0", id, result });
}

function clientWith(handler: Handler, options?: { timeoutMs?: number; retries?: number }) {
  const calls: Call[] = [];
  const fetchImpl: FetchLike = (url, init) => {
    const call: Call = { url, init };
    calls.push(call);
    return Promise.resolve(handler(call));
  };
  const client = createMcpClient({
    baseUrl: BASE,
    fetchImpl,
    timeoutMs: options?.timeoutMs ?? 50,
    retries: options?.retries ?? 0,
    sleep: async () => undefined,
  });
  return { client, calls };
}

function requestBody(call: Call): Record<string, unknown> {
  return JSON.parse(String(call.init?.body ?? "{}")) as Record<string, unknown>;
}

function methodOf(call: Call): string {
  const body = requestBody(call);
  return typeof body.method === "string" ? body.method : "";
}

describe("mcpClient · request envelopes", () => {
  it("initialize posts a JSON-RPC 2.0 initialize request to /api/mcp", async () => {
    const { client, calls } = clientWith(() =>
      rpcResult({
        protocolVersion: "2024-11-05",
        capabilities: { tools: { listChanged: false } },
        serverInfo: { name: "aether-cad-mcp", version: "1.0.0" },
      })
    );

    const info = await client.initialize();

    expect(calls).toHaveLength(1);
    expect(calls[0].url).toBe(`${BASE}${MCP_PATH}`);
    expect(calls[0].init?.method).toBe("POST");
    const body = requestBody(calls[0]);
    expect(body.jsonrpc).toBe("2.0");
    expect(body.method).toBe("initialize");
    expect(typeof body.id).toBe("number");
    expect(body.params).toEqual({});
    expect(info.protocolVersion).toBe("2024-11-05");
    expect(info.serverInfo.name).toBe("aether-cad-mcp");
  });

  it("tools/list returns the server descriptors verbatim", async () => {
    const { client } = clientWith(() =>
      rpcResult({
        tools: [
          {
            name: "aether_apply_code_patch",
            description: "Compile and evaluate .aether source.",
            inputSchema: {
              type: "object",
              properties: { source_code: { type: "string" } },
              required: ["source_code"],
            },
          },
          {
            name: "aether_mass_properties",
            description: "Mass properties of the active solid.",
            inputSchema: { type: "object", properties: {} },
          },
        ],
      })
    );

    const tools = await client.toolsList();
    expect(tools.map((tool) => tool.name)).toEqual([
      "aether_apply_code_patch",
      "aether_mass_properties",
    ]);
    expect(tools[0].inputSchema.required).toEqual(["source_code"]);
    expect(tools[1].inputSchema.type).toBe("object");
  });

  it("callTool posts name/arguments and normalizes content + payload", async () => {
    const toolResult = {
      tool: "aether_measure_spatial_distance",
      supported: true,
      status: "ok",
      source: "kernel",
      distance_mm: 5,
      content: [{ type: "text", text: "distance 5 mm" }],
    };
    const { client, calls } = clientWith(() => rpcResult(toolResult));

    const result = await client.callTool("aether_measure_spatial_distance", {
      point_a: [0, 0, 0],
      point_b: [0, 5, 0],
    });

    const body = requestBody(calls[0]);
    expect(body.method).toBe("tools/call");
    expect(body.params).toEqual({
      name: "aether_measure_spatial_distance",
      arguments: { point_a: [0, 0, 0], point_b: [0, 5, 0] },
    });
    expect(result.isError).toBe(false);
    expect(result.supported).toBe(true);
    expect(result.statusKind).toBe("live");
    expect(result.content).toEqual([{ type: "text", text: "distance 5 mm" }]);
    expect((result.payload as Record<string, unknown>).distance_mm).toBe(5);
    expect((result.payload as Record<string, unknown>).content).toBeUndefined();
  });
});

describe("mcpClient · honest error parsing", () => {
  it("parses a JSON-RPC error delivered inside HTTP 200 (not as a transport failure)", async () => {
    const { client } = clientWith(() =>
      jsonResponse({
        jsonrpc: "2.0",
        id: 3,
        error: { code: -32000, message: "fillet radius cannot be built", data: { detail: "x" } },
      })
    );

    const result = await client.callTool("aether_apply_code_patch", { source_code: "let x" });

    expect(result.isError).toBe(true);
    expect(result.error?.kind).toBe("jsonrpc");
    expect(result.error?.code).toBe(-32000);
    expect(result.content).toEqual([]);
    expect(result.payload).toBeNull();
  });

  it("returns supported:false as a refusal result, not an exception", async () => {
    const { client } = clientWith(() =>
      rpcResult({
        tool: "aether_export_manufacturing_bundle",
        supported: false,
        status: "unsupported",
        reason: "no evaluated solid is available to export",
        hint: "call aether_apply_code_patch first",
        content: [{ type: "text", text: "unsupported" }],
      })
    );

    const result = await client.callTool("aether_export_manufacturing_bundle", {});

    expect(result.isError).toBe(false);
    expect(result.supported).toBe(false);
    expect(result.statusKind).toBe("refused");
    expect(result.refusal?.reason).toBe("no evaluated solid is available to export");
    expect(result.refusal?.hint).toBe("call aether_apply_code_patch first");
  });

  it("maps HTTP 501 to a refused AetherError", async () => {
    const { client } = clientWith(() =>
      jsonResponse({ error: "the kernel produced no bytes for this export channel" }, 501)
    );

    await expect(client.toolsList()).rejects.toMatchObject({
      kind: "refused",
      status: 501,
      retryable: false,
    });
  });

  it("times out with kind 'timeout' and never retries a deadline", async () => {
    let attempts = 0;
    const { client } = clientWith(() => {
      attempts += 1;
      return new Promise<Response>((_resolve, reject) => {
        const timer = setTimeout(() => {
          const error = new Error("too slow");
          error.name = "AbortError";
          reject(error);
        }, 1);
        void timer;
      });
    }, { timeoutMs: 5, retries: 0 });

    await expect(client.toolsList()).rejects.toMatchObject({
      kind: "timeout",
      retryable: false,
    });
    expect(attempts).toBe(1);
  });

  it("honours a caller AbortSignal and marks the error as aborted", async () => {
    const { client } = clientWith(() => {
      return new Promise<Response>((_resolve, reject) => {
        const fail = (): void => {
          const error = new Error("aborted");
          error.name = "AbortError";
          reject(error);
        };
        fail();
      });
    });

    const controller = new AbortController();
    const promise = client.toolsList({ signal: controller.signal });
    controller.abort();
    await expect(promise).rejects.toMatchObject({ kind: "timeout", aborted: true });
  });

  it("retries a network failure once when retries are allowed", async () => {
    let attempts = 0;
    const { client } = clientWith(
      () => {
        attempts += 1;
        if (attempts === 1) throw new TypeError("fetch failed");
        return rpcResult({ tools: [] });
      },
      { retries: 1 }
    );

    const tools = await client.toolsList();
    expect(tools).toEqual([]);
    expect(attempts).toBe(2);
  });

  it("de-duplicates identical in-flight requests", async () => {
    let calls = 0;
    const client = createMcpClient({
      baseUrl: BASE,
      fetchImpl: async () => {
        calls += 1;
        await new Promise((resolve) => setTimeout(resolve, 5));
        return rpcResult({
          tools: [
            {
              name: "aether_mass_properties",
              description: "Mass properties.",
              inputSchema: { type: "object", properties: {} },
            },
          ],
        });
      },
      timeoutMs: 100,
      retries: 0,
    });

    const [first, second] = await Promise.all([client.toolsList(), client.toolsList()]);
    expect(calls).toBe(1);
    expect(first.map((tool) => tool.name)).toEqual(second.map((tool) => tool.name));
  });
});

describe("mcpClient · retry policy (G6 review P1-1)", () => {
  it("does not retry tools/call after a network failure (side effects)", async () => {
    let calls = 0;
    const client = createMcpClient({
      baseUrl: "http://kernel.test",
      fetchImpl: (async () => {
        calls += 1;
        throw new TypeError("fetch failed");
      }) as unknown as FetchLike,
      timeoutMs: 40,
      retries: 2,
      sleep: async () => undefined,
    });
    await expect(client.callTool("aether_apply_code_patch", { source_code: "let x" })).rejects.toThrow();
    expect(calls).toBe(1);
  });

  it("retries tools/list (a pure read) once after a network failure", async () => {
    let calls = 0;
    const client = createMcpClient({
      baseUrl: "http://kernel.test",
      fetchImpl: (async () => {
        calls += 1;
        if (calls === 1) throw new TypeError("fetch failed");
        return rpcResult({ tools: [] });
      }) as unknown as FetchLike,
      timeoutMs: 40,
      retries: 1,
      sleep: async () => undefined,
    });
    const tools = await client.toolsList();
    expect(tools).toEqual([]);
    expect(calls).toBe(2);
  });
});
