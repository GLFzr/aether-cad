import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import type { FetchLike } from "../../api/backendClient";
import { createAetherApi } from "../../api/endpoints";
import { createMcpClient } from "../../api/mcpClient";
import { ToastProvider } from "../../components/primitives";
import { formatByteSize, utf8ByteLength } from "../../lib/fileDownload";
import { useCadStore } from "../../store/cadStore";
import { clearDiagnostics } from "../diagnostics";
import { DeliveryPanel } from "./DeliveryPanel";
import { useDeliveryCapabilityStore } from "./deliveryCapabilityStore";
import { EXPORT_BUNDLE_TOOL } from "./probe";
import type { ExportBundlePayload } from "./probe";

const BASE = "http://kernel.test";

const STEP_TEXT =
  "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF'));\n" +
  "ENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n";

const EXPORT_TOOL = {
  name: EXPORT_BUNDLE_TOOL,
  description:
    "Export the active solid to STEP AP242 (.stp), HLR 3-view SVG/DXF, top-view DXF, STL and 3MF.",
  inputSchema: {
    type: "object",
    properties: {
      part_name: { type: "string", description: "Exported part name." },
      use_ap242: { type: "boolean", description: "Request AP242." },
    },
  },
};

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

interface DeliveryKernelOptions {
  /** First tools/call answer (the availability probe). */
  readonly probe: ExportBundlePayload;
  /** Later tools/call answers (export attempts), consumed in order. */
  readonly exports?: readonly ExportBundlePayload[];
  readonly drawingSummary?: () => Response;
  /** Response of POST /api/export/drawing_dxf (when the drawing route is probed live). */
  readonly drawingExport?: () => Response;
}

function createDeliveryKernel(options: DeliveryKernelOptions) {
  const exportQueue = [...(options.exports ?? [])];
  let toolCalls = 0;
  const fetchImpl: FetchLike = async (url, init) => {
    if (url.endsWith("/api/mcp")) {
      const body = JSON.parse(String(init?.body ?? "{}")) as {
        method?: string;
        params?: { name?: string };
      };
      if (body.method === "tools/list") {
        return rpcResult({ tools: [EXPORT_TOOL] });
      }
      if (body.method === "tools/call" && body.params?.name === EXPORT_BUNDLE_TOOL) {
        toolCalls += 1;
        if (toolCalls === 1) return rpcResult(options.probe);
        const next = exportQueue.shift();
        return rpcResult(next ?? options.probe);
      }
      throw new Error(`Unexpected MCP method: ${String(body.method)}`);
    }
    if (url.endsWith("/api/drawing/summary")) {
      return options.drawingSummary
        ? options.drawingSummary()
        : jsonResponse({
            error:
              "the 2D drawing needs the analytic B-Rep, and the active handle is owned by the OCCT backend",
          }, 409);
    }
    if (url.endsWith("/api/export/drawing_dxf")) {
      return options.drawingExport
        ? options.drawingExport()
        : jsonResponse({ error: "no drawing export was expected in this test" }, 500);
    }
    throw new Error(`Unexpected request: ${url}`);
  };
  return {
    api: createAetherApi({ baseUrl: BASE, fetchImpl, timeoutMs: 100, retries: 0 }),
    mcp: createMcpClient({ baseUrl: BASE, fetchImpl, timeoutMs: 100, retries: 0 }),
  };
}

function baseProbe(overrides: Partial<ExportBundlePayload> = {}): ExportBundlePayload {
  return {
    tool: EXPORT_BUNDLE_TOOL,
    part_name: "AetherPart",
    supported: true,
    status: "ok",
    source: "kernel",
    ap242: true,
    schema: "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF",
    schema_error: null,
    solid: "box",
    bundle: { stp: STEP_TEXT, igs: null, stl: "solid probe", hlr_svg: null, hlr_dxf: null },
    bundle_info: { stp_bytes: utf8ByteLength(STEP_TEXT) },
    unavailable: {
      igs: "IGES export requires the analytic B-Rep, and the active handle is owned by the OCCT backend",
      hlr_svg:
        "the analytical HLR SVG requires the analytic B-Rep, and the active handle is owned by the OCCT backend",
      hlr_dxf:
        "the analytical HLR DXF requires the analytic B-Rep, and the active handle is owned by the OCCT backend",
      sheetmetal_dxf:
        "the active solid carries no sheet-metal thickness / bend attributes, so a true flat pattern cannot be derived",
    },
    drawing: { available: false, reason: "the parametric DXF drawing requires the analytic B-Rep" },
    ...overrides,
  };
}

function renderPanel(kernel: ReturnType<typeof createDeliveryKernel>) {
  return render(
    <ToastProvider>
      <DeliveryPanel api={kernel.api} mcp={kernel.mcp} />
    </ToastProvider>
  );
}

function itemFor(kind: string): HTMLElement {
  const button = screen.getByTestId(`delivery-export-${kind}`);
  const item = button.closest('[data-testid="delivery-item"]');
  if (!(item instanceof HTMLElement)) throw new Error(`no row for ${kind}`);
  return item;
}

beforeEach(() => {
  useDeliveryCapabilityStore.getState().reset();
  clearDiagnostics();
  useCadStore.setState({
    backendUrl: BASE,
    mockMode: false,
    geometryRevision: 0,
    lastError: null,
  });
});

describe("DeliveryPanel", () => {
  it("probes the real channels: STEP available, IGES/HLR refused with the kernel reason", async () => {
    renderPanel(createDeliveryKernel({ probe: baseProbe() }));

    await waitFor(() => expect(itemFor("stp").dataset.status).toBe("live"));
    expect(itemFor("stl").dataset.status).toBe("live");
    expect(itemFor("igs").dataset.status).toBe("refused");
    expect(itemFor("hlr_svg").dataset.status).toBe("refused");
    expect(itemFor("drawing_dxf").dataset.status).toBe("refused");

    const igsButton = screen.getByTestId("delivery-export-igs") as HTMLButtonElement;
    expect(igsButton.disabled).toBe(true);
    expect(itemFor("igs").textContent).toContain("IGES export requires the analytic B-Rep");
    expect(itemFor("drawing_dxf").textContent).toContain("analytic B-Rep");

    const stpButton = screen.getByTestId("delivery-export-stp") as HTMLButtonElement;
    expect(stpButton.disabled).toBe(false);
  });

  it("executes STEP through the MCP receipt and shows the measured schema/bytes/channel", async () => {
    const exportPayload = baseProbe({
      schema: "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF",
      bundle: { stp: STEP_TEXT, igs: null, stl: "solid probe", hlr_svg: null, hlr_dxf: null },
    });
    renderPanel(createDeliveryKernel({ probe: baseProbe(), exports: [exportPayload] }));

    await waitFor(() => expect(itemFor("stp").dataset.status).toBe("live"));
    fireEvent.click(screen.getByTestId("delivery-export-stp"));

    const receipt = await screen.findByTestId("delivery-receipt");
    const schema = receipt.querySelector('[data-testid="receipt-schema"]');
    expect(schema?.textContent).toContain("AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF");
    const bytes = receipt.querySelector('[data-testid="receipt-bytes"]');
    expect(bytes?.textContent).toBe(formatByteSize(utf8ByteLength(STEP_TEXT)));
    expect(receipt.textContent).toContain("stp");
    // jsdom has no object-URL downloads: the receipt must say so instead of
    // pretending the file was saved.
    expect(receipt.textContent).toContain("当前环境不支持浏览器下载");
  });

  it("labels a requested-vs-measured schema mismatch instead of claiming AP242", async () => {
    const measuredAp214 = "AP214_IS_2010_MASTER_DESIGN_MODEL";
    const probe = baseProbe({ schema: measuredAp214 });
    const exported = baseProbe({
      schema: measuredAp214,
      bundle: { stp: STEP_TEXT, igs: null, stl: "solid probe", hlr_svg: null, hlr_dxf: null },
    });
    renderPanel(createDeliveryKernel({ probe, exports: [exported] }));

    await waitFor(() => expect(itemFor("stp").dataset.status).toBe("live"));
    fireEvent.click(screen.getByTestId("delivery-export-stp"));

    const receipt = await screen.findByTestId("delivery-receipt");
    expect(receipt.textContent).toContain("请求的 schema ≠ 文件实测 schema");
    expect(receipt.textContent).toContain(measuredAp214);
  });

  it("maps a real HTTP 501 on the drawing route to refused and disables the button", async () => {
    const drawingLive = () =>
      jsonResponse({
        supported: true,
        part_name: "AetherPart",
        dimension_count: 2,
        dimensions: [],
        unmatched_seeds: [],
      });
    renderPanel(
      createDeliveryKernel({
        // Both sources must agree: a live summary + a bundle that reports the
        // drawing channel available. (A conflict is deliberately reported as
        // unknown by the probe, covered by the probe matrix above.)
        probe: baseProbe({ drawing: { available: true } }),
        drawingSummary: drawingLive,
        drawingExport: () =>
          jsonResponse(
            {
              error:
                "the analytical HLR SVG requires the analytic B-Rep, and the active handle is owned by the OCCT backend",
              export: "drawing_dxf",
            },
            501
          ),
      })
    );

    await waitFor(() => expect(itemFor("drawing_dxf").dataset.status).toBe("live"));
    const button = screen.getByTestId("delivery-export-drawing_dxf") as HTMLButtonElement;
    expect(button.disabled).toBe(false);
    fireEvent.click(button);

    await waitFor(() => expect(itemFor("drawing_dxf").dataset.status).toBe("refused"));
    const disabled = screen.getByTestId("delivery-export-drawing_dxf") as HTMLButtonElement;
    expect(disabled.disabled).toBe(true);
    expect(itemFor("drawing_dxf").textContent).toContain("requires the analytic B-Rep");
    expect(screen.queryByTestId("delivery-receipt")).toBeNull();
  });

  it("disables a format for the session after a measured channel refusal", async () => {
    const refusedChannel = baseProbe({
      schema: null,
      schema_error: null,
      bundle: { stp: "", igs: null, stl: "solid probe", hlr_svg: null, hlr_dxf: null },
      unavailable: {
        ...baseProbe().unavailable,
        stp: "the STEP bridge produced no bytes for this handle",
      },
    });
    renderPanel(createDeliveryKernel({ probe: baseProbe(), exports: [refusedChannel] }));

    await waitFor(() => expect(itemFor("stp").dataset.status).toBe("live"));
    fireEvent.click(screen.getByTestId("delivery-export-stp"));

    await waitFor(() => expect(itemFor("stp").dataset.status).toBe("refused"));
    const stpButton = screen.getByTestId("delivery-export-stp") as HTMLButtonElement;
    expect(stpButton.disabled).toBe(true);
    expect(itemFor("stp").textContent).toContain("the STEP bridge produced no bytes for this handle");
    expect(screen.queryByTestId("delivery-receipt")).toBeNull();
  });
});

function textResponse(text: string, contentType = "image/svg+xml"): Response {
  return {
    ok: true,
    status: 200,
    headers: { get: (name: string) => (name.toLowerCase() === "content-type" ? contentType : null) },
    json: async () => ({}),
    text: async () => text,
    arrayBuffer: async () => new TextEncoder().encode(text).buffer,
  } as unknown as Response;
}

describe("DeliveryPanel · SVG drawing preview (G6 review P1-3)", () => {
  it("previews the kernel's own SVG bytes as a data-URI image, not as HTML", async () => {
    const probe = baseProbe({ drawing: { available: true } });
    const mcp = createMcpClient({
      baseUrl: BASE,
      fetchImpl: (async (_url: string, init: RequestInit | undefined) => {
        const body = JSON.parse(String(init?.body ?? "{}"));
        if (body.method === "tools/list") return rpcResult({ tools: [EXPORT_TOOL] });
        return rpcResult(probe);
      }) as unknown as FetchLike,
    });
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="#ccc"/></svg>';
    const api = createAetherApi({
      baseUrl: BASE,
      fetchImpl: (async (url: string) => {
        const target = String(url);
        if (target.includes("/api/export/drawing_svg")) return textResponse(svg);
        return jsonResponse({});
      }) as unknown as FetchLike,
    });
    render(
      <ToastProvider>
        <DeliveryPanel api={api} mcp={mcp} />
      </ToastProvider>
    );
    await waitFor(() => expect(itemFor("drawing_svg").dataset.status).toBe("live"));
    fireEvent.click(screen.getByTestId("delivery-preview-drawing_svg"));
    const img = await screen.findByTestId("delivery-preview-image");
    const src = img.getAttribute("src") ?? "";
    expect(src.startsWith("data:image/svg+xml;charset=utf-8,")).toBe(true);
    expect(decodeURIComponent(src)).toContain("<svg");
  });
});
