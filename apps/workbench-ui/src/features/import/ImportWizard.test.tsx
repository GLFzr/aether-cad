import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import type { FetchLike } from "../../api/backendClient";
import { createAetherApi } from "../../api/endpoints";
import { ToastProvider } from "../../components/primitives";
import { useCadStore } from "../../store/cadStore";
import { clearDiagnostics } from "../diagnostics";
import { ImportWizard } from "./ImportWizard";

const BASE = "http://kernel.test";

interface Call {
  readonly url: string;
  readonly init: RequestInit | undefined;
}

type Handler = (call: Call) => Response;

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

function apiWith(handler: Handler) {
  const calls: Call[] = [];
  const fetchImpl: FetchLike = (url, init) => {
    const call: Call = { url, init };
    calls.push(call);
    return Promise.resolve(handler(call));
  };
  return {
    calls,
    api: createAetherApi({ baseUrl: BASE, fetchImpl, timeoutMs: 100, retries: 0 }),
  };
}

const STEP_RESULT = {
  tool: "aether_import_step",
  supported: true,
  status: "ok",
  source: "kernel",
  handle: 42,
  payload_origin: "http-body",
  payload_bytes: 2048,
  representation: "BREP_SOLID",
  degraded: true,
  degraded_reason:
    "the file declares AP203: the imported B-Rep is a real solid but the schema is older than AP242",
  accuracy: { kind: "EXACT" },
  schema: "AP203",
  schema_declaration: "FILE_SCHEMA(('AP203'))",
  volume_mm3: 1000,
  surface_area_mm2: 600,
  centroid_mm: [5, 5, 5],
  bbox_min_mm: [0, 0, 0],
  bbox_max_mm: [10, 10, 10],
  is_watertight: true,
  face_count: 6,
  edge_count: 12,
  activated: true,
};

function uploadFile(fileName: string): void {
  const input = screen.getByTestId("import-file-input") as HTMLInputElement;
  const file = new File([new Uint8Array([73, 83, 79])], fileName, {
    type: "application/octet-stream",
  });
  fireEvent.change(input, { target: { files: [file] } });
}

beforeEach(() => {
  clearDiagnostics();
  useCadStore.setState({ backendUrl: BASE, mockMode: false, lastError: null });
});

describe("ImportWizard", () => {
  it("STEP import shows the degraded reason verbatim and the workspace effect", async () => {
    const { api, calls } = apiWith(() => jsonResponse(STEP_RESULT));
    render(
      <ToastProvider>
        <ImportWizard
          api={api}
          readFile={async () => new TextEncoder().encode("ISO-10303-21;\nDATA;\n")}
        />
      </ToastProvider>
    );

    uploadFile("bracket.stp");

    const result = await screen.findByTestId("import-result");
    expect(calls[0].url).toBe(`${BASE}/api/import/stp`);
    expect(result.textContent).toContain("the file declares AP203");
    expect(screen.getByTestId("import-degraded-reason").textContent).toContain(
      "the schema is older than AP242"
    );
    expect(screen.getByTestId("import-field-handle").textContent).toBe("42");
    expect(screen.getByTestId("import-field-schema").textContent).toBe("AP203");
    expect(screen.getByTestId("import-workspace-effect").textContent).toContain("已激活");
    const statuses = result.querySelectorAll('[data-testid="status-pill"]');
    expect(statuses[0]?.getAttribute("data-status")).toBe("degraded");
  });

  it("shows a kernel refusal as 'unsupported (reason)', not as a crash", async () => {
    const { api } = apiWith(() =>
      jsonResponse(
        {
          error:
            "third-party STEP import requires the OCCT build: this build has no OCCT backend, and the analytic STEP parser is not an import authority for third-party files",
          hint: 'run the product with its default features (aether-app default = ["occt"])',
        },
        422
      )
    );
    render(
      <ToastProvider>
        <ImportWizard api={api} readFile={async () => new TextEncoder().encode("ISO-10303-21;\n")} />
      </ToastProvider>
    );

    uploadFile("bracket.stp");

    const refused = await screen.findByTestId("import-refused");
    expect(refused.textContent).toContain("requires the OCCT build");
    expect(refused.textContent).toContain("工作区未被修改");
    expect(refused.textContent).toContain("default features");
    const pill = refused.querySelector('[data-testid="status-pill"]');
    expect(pill?.getAttribute("data-status")).toBe("refused");
    expect(screen.queryByTestId("import-result")).toBeNull();
  });

  it("shows an unreadable file as an error with copyable details", async () => {
    const { api } = apiWith(() =>
      jsonResponse(
        { error: "STEP import failed: the payload carries no readable FILE_SCHEMA declaration" },
        422
      )
    );
    render(
      <ToastProvider>
        <ImportWizard api={api} readFile={async () => new TextEncoder().encode("garbage")} />
      </ToastProvider>
    );

    uploadFile("broken.stp");

    const errorState = await screen.findByTestId("error-state");
    expect(errorState.textContent).toContain("no readable FILE_SCHEMA");
    expect(screen.getByTestId("import-copy")).toBeTruthy();
  });

  it("DXF import reports profile fields, the degraded reason and workspaces untouched", async () => {
    const dxfResult = {
      tool: "aether_import_dxf",
      supported: true,
      status: "ok",
      source: "kernel",
      format: "DXF",
      payload_bytes: 512,
      profile_representation: "EXACT_LINE_AND_ARC_PROFILE",
      degraded: true,
      degraded_reason:
        "2 entity/entities carried a non-zero Z coordinate and were projected onto Z = 0; the profile is the drawing's projection, not its 3D geometry",
      accuracy: { kind: "EXACT" },
      profile_count: 2,
      region_count: 1,
      hole_count: 1,
      area_mm2: 1234.5,
      bbox_min_mm: [0, 0],
      bbox_max_mm: [50, 40],
      perimeter_mm: 180,
      extrusion_profile_count: 2,
      entity_counts: { LINE: 4, ARC: 2 },
      layer_counts: { OUTLINE: 6 },
      skipped_layer_entity_count: 0,
      skipped_non_geometric_count: 0,
      acad_version: "AC1027",
      source_units: "mm",
      length_scale_to_mm: 1,
      workspace_effect: "none",
    };
    const { api, calls } = apiWith(() => jsonResponse(dxfResult));
    render(
      <ToastProvider>
        <ImportWizard api={api} readFile={async () => new TextEncoder().encode("0\nSECTION\n")} />
      </ToastProvider>
    );

    uploadFile("outline.dxf");

    const result = await screen.findByTestId("import-result");
    expect(calls[0].url).toBe(`${BASE}/api/import/dxf`);
    expect(screen.getByTestId("import-degraded-reason").textContent).toContain("projected onto Z = 0");
    expect(screen.getByTestId("import-field-area").textContent).toContain("1,234.50");
    expect(screen.getByTestId("import-workspace-effect").textContent).toContain("工作区未修改");
    expect(result.textContent).toContain("DXF");
  });
});
