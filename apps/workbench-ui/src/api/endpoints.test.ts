import { describe, expect, it } from "vitest";

import type { FetchLike } from "./backendClient";
import { createAetherApi } from "./endpoints";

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

function textResponse(content: string, contentType = "text/plain"): Response {
  return {
    ok: true,
    status: 200,
    headers: { get: () => contentType },
    json: async () => JSON.parse(content),
    text: async () => content,
    arrayBuffer: async () => new TextEncoder().encode(content).buffer,
  } as unknown as Response;
}

function apiWith(handler: Handler) {
  const calls: Call[] = [];
  const fetchImpl: FetchLike = (url, init) => {
    const call: Call = { url, init };
    calls.push(call);
    return Promise.resolve(handler(call));
  };
  const api = createAetherApi({
    baseUrl: BASE,
    fetchImpl,
    timeoutMs: 100,
    retries: 0,
    sleep: async () => undefined,
  });
  return { api, calls };
}

function jsonBody(call: Call): Record<string, unknown> {
  try {
    return JSON.parse(String(call.init?.body ?? "{}")) as Record<string, unknown>;
  } catch {
    return {};
  }
}

const STEP_TEXT_AP242 =
  "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('x'),'2;1');\n" +
  "FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF'));\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n";

const STEP_TEXT_NO_SCHEMA =
  "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('x'),'2;1');\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n";

describe("endpoints · health + export receipts", () => {
  it("health reads status and kernel without inventing fields", async () => {
    const { api, calls } = apiWith(() =>
      jsonResponse({ status: "ok", kernel: "AETHER-KERNEL-L6" })
    );

    const health = await api.health();

    expect(calls[0].url).toBe(`${BASE}/api/health`);
    expect(calls[0].init?.method).toBe("GET");
    expect(health).toEqual({ status: "ok", kernel: "AETHER-KERNEL-L6" });
  });

  it("exportKind returns a measured STEP receipt (schema, bytes, channel)", async () => {
    const { api, calls } = apiWith(() => textResponse(STEP_TEXT_AP242));

    const file = await api.exportKind("stp", { partName: "Bracket" });

    expect(calls[0].url).toBe(`${BASE}/api/export/stp`);
    expect(calls[0].init?.method).toBe("POST");
    expect(jsonBody(calls[0])).toEqual({ part_name: "Bracket" });
    expect(file.schema).toBe("AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF");
    expect(file.schemaError).toBeNull();
    expect(file.schemaSource).toContain("FILE_SCHEMA");
    expect(file.bytes).toBe(new TextEncoder().encode(STEP_TEXT_AP242).byteLength);
    expect(file.channel).toBe("stp");
    expect(file.filename).toBe("Bracket.stp");
    expect(file.contentType).toBe("text/plain");
    expect(file.routeNote).toContain("use_ap242");
  });

  it("exportKind reports schema:null + schemaError instead of guessing", async () => {
    const { api } = apiWith(() => textResponse(STEP_TEXT_NO_SCHEMA));
    const file = await api.exportKind("stp", { partName: "AetherPart" });
    expect(file.schema).toBeNull();
    expect(file.schemaError).toContain("no readable FILE_SCHEMA");
    expect(file.schemaSource).toBeNull();
  });

  it("exportKind maps HTTP 501 to a refused error with the kernel reason", async () => {
    const { api } = apiWith(() =>
      jsonResponse(
        { error: "the analytical HLR SVG requires the analytic B-Rep", export: "hlr_svg" },
        501
      )
    );

    await expect(api.exportKind("hlr_svg")).rejects.toMatchObject({
      kind: "refused",
      status: 501,
      path: "/api/export/hlr_svg",
    });
    try {
      await api.exportKind("hlr_svg");
    } catch (error) {
      expect((error as { reason?: string }).reason).toContain("analytic B-Rep");
    }
  });
});

describe("endpoints · import + drawing routes", () => {
  it("importStep posts the raw file bytes to /api/import/stp", async () => {
    const stepPayload = {
      tool: "aether_import_step",
      supported: true,
      status: "ok",
      handle: 7,
      payload_bytes: 57,
      representation: "BREP_SOLID",
      degraded: false,
      degraded_reason: null,
      schema: "AP203",
      schema_declaration: "FILE_SCHEMA(('AP203'))",
      volume_mm3: 1000,
      surface_area_mm2: 600,
      bbox_min_mm: [0, 0, 0],
      bbox_max_mm: [10, 10, 10],
      is_watertight: true,
      face_count: 6,
      edge_count: 12,
      activated: true,
    };
    const { api, calls } = apiWith(() => jsonResponse(stepPayload));

    const result = await api.importStep("ISO-10303-21;\nDATA;\n");

    expect(calls[0].url).toBe(`${BASE}/api/import/stp`);
    expect(calls[0].init?.method).toBe("POST");
    const headers = calls[0].init?.headers as Record<string, string>;
    expect(headers["Content-Type"]).toBe("application/octet-stream");
    const sentBody = calls[0].init?.body as Uint8Array;
    // `instanceof` is realm-sensitive under jsdom; a byte view is what matters.
    expect(ArrayBuffer.isView(sentBody)).toBe(true);
    expect(new TextDecoder().decode(sentBody)).toContain("ISO-10303-21");
    expect(result.handle).toBe(7);
    expect(result.schema).toBe("AP203");
    expect(result.activated).toBe(true);
  });

  it("importDxf uses the JSON body form when tolerances are requested (raw form would ignore them)", async () => {
    const { api, calls } = apiWith(() =>
      jsonResponse({
        tool: "aether_import_dxf",
        supported: true,
        status: "ok",
        format: "DXF",
        degraded: false,
        profile_count: 1,
        area_mm2: 100,
      })
    );

    await api.importDxf("0\nSECTION\n", {
      endpointToleranceMm: 0.01,
      chordToleranceMm: 0.001,
      layers: ["OUTLINE"],
    });

    expect(calls[0].url).toBe(`${BASE}/api/import/dxf`);
    const body = jsonBody(calls[0]);
    expect(typeof body.dxf_base64).toBe("string");
    expect(body.endpoint_tolerance_mm).toBe(0.01);
    expect(body.chord_tolerance_mm).toBe(0.001);
    expect(body.layers).toEqual(["OUTLINE"]);
  });

  it("drawingSummary preserves a 409 refusal reason", async () => {
    const { api } = apiWith(() =>
      jsonResponse(
        {
          error:
            "the 2D drawing needs the analytic B-Rep, and the active handle is owned by the OCCT backend",
        },
        409
      )
    );

    await expect(api.drawingSummary({ partName: "Bracket" })).rejects.toMatchObject({
      kind: "refused",
      status: 409,
      path: "/api/drawing/summary",
    });
  });
});
