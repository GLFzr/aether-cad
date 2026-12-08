import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import type { FetchLike } from "../../api/backendClient";
import { createAetherApi } from "../../api/endpoints";
import { createMcpClient } from "../../api/mcpClient";
import { useCadStore } from "../../store/cadStore";
import { CapabilitiesPanel } from "./CapabilitiesPanel";

const BASE = "http://kernel.test";

interface KernelOptions {
  readonly tools?: () => Response;
  readonly initialize?: () => Response;
  readonly health?: () => Response;
}

const DEFAULT_TOOLS = [
  {
    name: "aether_apply_code_patch",
    description: "Compile and evaluate .aether parametric CAD source code.",
    inputSchema: {
      type: "object",
      properties: { source_code: { type: "string", description: "The model source." } },
      required: ["source_code"],
    },
  },
  {
    name: "aether_export_manufacturing_bundle",
    description: "Export the active solid to STEP AP242, HLR views, STL and 3MF.",
    inputSchema: {
      type: "object",
      properties: { part_name: { type: "string" } },
    },
  },
];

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

function rpcResult(result: unknown): Response {
  return jsonResponse({ jsonrpc: "2.0", id: 1, result });
}

function rpcError(code: number, message: string): Response {
  return jsonResponse({ jsonrpc: "2.0", id: 1, error: { code, message } });
}

function createKernel(options: KernelOptions = {}) {
  const methods: string[] = [];
  const fetchImpl: FetchLike = async (url, init) => {
    if (url.endsWith("/api/health")) {
      return options.health ? options.health() : jsonResponse({ status: "ok", kernel: "AETHER-KERNEL-L6" });
    }
    if (url.endsWith("/api/mcp")) {
      const body = JSON.parse(String(init?.body ?? "{}")) as { method?: string };
      const method = body.method ?? "";
      methods.push(method);
      if (method === "initialize") {
        return options.initialize
          ? options.initialize()
          : rpcResult({
              protocolVersion: "2024-11-05",
              capabilities: { tools: { listChanged: false } },
              serverInfo: { name: "aether-cad-mcp", version: "1.0.0" },
            });
      }
      if (method === "tools/list") {
        return options.tools ? options.tools() : rpcResult({ tools: DEFAULT_TOOLS });
      }
    }
    throw new Error(`Unexpected request: ${url}`);
  };
  return {
    methods,
    api: createAetherApi({ baseUrl: BASE, fetchImpl, timeoutMs: 100, retries: 0 }),
    mcp: createMcpClient({ baseUrl: BASE, fetchImpl, timeoutMs: 100, retries: 0 }),
  };
}

beforeEach(() => {
  useCadStore.setState({ backendUrl: BASE, mockMode: false });
});

describe("CapabilitiesPanel", () => {
  it("renders the live tools/list inventory, grouped by facet, with kernel health", async () => {
    const kernel = createKernel();
    render(<CapabilitiesPanel api={kernel.api} mcp={kernel.mcp} />);

    await screen.findByText("服务端实时 tools/list");
    expect(screen.getAllByTestId("capability-tool")).toHaveLength(2);
    expect(screen.getByText("建模", { selector: "h3" })).toBeTruthy();
    expect(screen.getByText("交付", { selector: "h3" })).toBeTruthy();
    // Data source is annotated as the live server response, and the tool is
    // marked "declared only" (unknown runtime state) — never green.
    const applied = screen.getAllByTestId("capability-tool")[0];
    expect(applied.getAttribute("data-tool-name")).toBe("aether_apply_code_patch");
    expect(screen.getByText("内核健康")).toBeTruthy();
    expect(kernel.methods).toContain("initialize");
    expect(kernel.methods).toContain("tools/list");
  });

  it("filters by search text and reports the empty state honestly", async () => {
    const kernel = createKernel();
    render(<CapabilitiesPanel api={kernel.api} mcp={kernel.mcp} />);
    await screen.findByText("服务端实时 tools/list");

    const search = screen.getByTestId("capabilities-search");
    fireEvent.change(search, { target: { value: "export" } });
    expect(screen.getAllByTestId("capability-tool")).toHaveLength(1);

    fireEvent.change(search, { target: { value: "no-such-tool" } });
    await waitFor(() => expect(screen.queryAllByTestId("capability-tool")).toHaveLength(0));
    expect(screen.getByText(/没有匹配的工具/)).toBeTruthy();
  });

  it("expands a tool into a read-only parameter table from inputSchema", async () => {
    const kernel = createKernel();
    render(<CapabilitiesPanel api={kernel.api} mcp={kernel.mcp} />);
    await screen.findByText("服务端实时 tools/list");

    fireEvent.click(screen.getAllByRole("button", { name: "展开参数表" })[0]);
    const params = await screen.findByTestId("capability-params");
    expect(params.textContent).toContain("source_code");
    expect(params.textContent).toContain("string");
    expect(params.textContent).toContain("是");
    // The required-parameter chip lives on the tool row, not inside the table.
    expect(screen.getByText("必填: source_code")).toBeTruthy();
  });

  it("marks the static capability boundaries as library-only / absent, never as refused", async () => {
    const kernel = createKernel();
    render(<CapabilitiesPanel api={kernel.api} mcp={kernel.mcp} />);
    await screen.findByTestId("capability-boundaries");

    const boundaries = screen.getAllByTestId("capability-boundary");
    expect(boundaries).toHaveLength(7);
    const layers = boundaries.map((row) => row.getAttribute("data-layer"));
    expect(layers).toContain("library-only");
    expect(layers).toContain("absent");
    expect(layers).not.toContain("refused");
    expect(layers).not.toContain("unknown");

    const fea = boundaries.find((row) => row.textContent?.includes("aether-fea"));
    expect(fea?.querySelector('[data-testid="status-pill"]')?.getAttribute("data-status")).toBe(
      "library-only"
    );
    const threeDxml = boundaries.find((row) => row.textContent?.includes("3DXML"));
    expect(threeDxml?.querySelector('[data-testid="status-pill"]')?.getAttribute("data-status")).toBe(
      "absent"
    );
    // Non-tool rows must not be counted as the live inventory.
    expect(screen.getAllByTestId("capability-tool")).toHaveLength(2);
  });

  it("shows an ErrorState and retries when tools/list fails (no hardcoded fallback)", async () => {
    let calls = 0;
    const kernel = createKernel({
      tools: () => {
        calls += 1;
        return calls === 1 ? rpcError(-32000, "tool registry unavailable") : rpcResult({ tools: DEFAULT_TOOLS });
      },
    });
    render(<CapabilitiesPanel api={kernel.api} mcp={kernel.mcp} />);

    const errorState = await screen.findByTestId("error-state");
    expect(errorState.textContent).toContain("tool registry unavailable");
    expect(screen.queryAllByTestId("capability-tool")).toHaveLength(0);

    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    await waitFor(() => expect(screen.getAllByTestId("capability-tool")).toHaveLength(2));
    expect(calls).toBe(2);
  });
});
