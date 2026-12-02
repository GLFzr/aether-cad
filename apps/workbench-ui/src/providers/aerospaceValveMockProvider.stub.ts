/**
 * Production stub for the offline mock provider.
 *
 * `vite.config.ts` aliases `../providers/aerospaceValveMockProvider` to this
 * module for production builds, so none of the fabricated aerospace-valve
 * geometry, export generators or `MOCK_*` filenames are ever shipped to users.
 *
 * The dynamic import in `store/cadStore.ts` is only reached when the build-time
 * constant `VITE_USE_MOCK === "1"`, which a production build never sets. If it
 * is ever reached anyway (misconfigured build), fail loudly instead of silently
 * serving fabricated geometry.
 */

function mockProviderUnavailable(what: string): never {
  throw new Error(
    `The offline mock provider is not part of this production build (${what} requested). ` +
      "Build with VITE_USE_MOCK=1 for the deterministic offline scenario, or run the " +
      "live kernel (crates/aether-app) and leave VITE_USE_MOCK unset."
  );
}

export interface BinaryMeshHeader {
  magic: number;
  version: number;
  stepIndex: number;
  vertexCount: number;
  indexCount: number;
  triangleCount: number;
  edgePolylineFloatCount: number;
  hasGhostMesh: boolean;
  ghostVertexCount: number;
  ghostIndexCount: number;
  volumeAfterMm3: number;
  volumeDeltaMm3: number;
}

export const DEFAULT_SERVO_VALVE_AETHER = "";

export function parseMockParams(): never {
  return mockProviderUnavailable("parseMockParams");
}

export function buildMockSnapshots(): never {
  return mockProviderUnavailable("buildMockSnapshots");
}

export function createMockWorkbenchData(): never {
  return mockProviderUnavailable("createMockWorkbenchData");
}

export function generateMockStepAp242(): never {
  return mockProviderUnavailable("generateMockStepAp242");
}

export function generateMockIges53(): never {
  return mockProviderUnavailable("generateMockIges53");
}

export function generateMockLaserDxf(): never {
  return mockProviderUnavailable("generateMockLaserDxf");
}

export function createMockExport(): never {
  return mockProviderUnavailable("createMockExport");
}

export function createMockVlmReport(): never {
  return mockProviderUnavailable("createMockVlmReport");
}

export function parseBinaryMeshPacketHeader(): never {
  return mockProviderUnavailable("parseBinaryMeshPacketHeader");
}
