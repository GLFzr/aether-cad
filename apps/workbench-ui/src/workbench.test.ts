import {
  buildMockSnapshots,
  DEFAULT_BACKEND_URL,
  DEFAULT_SERVO_VALVE_AETHER,
  generateMockLaserDxf,
  generateMockStepAp242,
  parseBinaryMeshPacketHeader,
  parseMockParams,
  rewriteParamInSource,
  synthesizeSemanticSelector,
} from "./providers/aerospaceValveMockProvider";

export function runWorkbenchUnitAssertions(): void {
  const params = parseMockParams(DEFAULT_SERVO_VALVE_AETHER);
  if (params.length !== 5) {
    throw new Error(`Expected 5 params, got ${params.length}`);
  }
  const lenParam = params[0];
  const updated = rewriteParamInSource(DEFAULT_SERVO_VALVE_AETHER, lenParam, 155.0);
  if (!updated.includes("155.000mm") || !updated.includes("// AETHER-CAD Aerospace")) {
    throw new Error("Bidirectional slider rewrite failed or lost comment");
  }
  const snaps = buildMockSnapshots(parseMockParams(updated));
  if (snaps.length !== 4 || !snaps[1].ghost_tool_mesh) {
    throw new Error("Timeline snapshots or ghost mesh missing");
  }
  const sel = synthesizeSemanticSelector(7, [0, 0, 1], "main_servo_bore");
  if (sel !== 'faces(normal ~ +Z && from_feature("main_servo_bore"))') {
    throw new Error(`Unexpected selector: ${sel}`);
  }
  const stp = generateMockStepAp242("Valve", params);
  if (!stp.includes("AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF")) {
    throw new Error("Mock STEP AP242 missing schema");
  }
  const dxf = generateMockLaserDxf(params);
  if (!dxf.includes("CUT_OUTER") || !dxf.includes("CUT_INNER")) {
    throw new Error("Mock DXF missing laser layers");
  }
  if (!DEFAULT_BACKEND_URL.startsWith("http://127.0.0.1:")) {
    throw new Error("Unexpected default backend URL");
  }
  const pkt = new ArrayBuffer(64);
  const dv = new DataView(pkt);
  dv.setUint32(0, 0x41455448, true);
  dv.setUint32(4, 1, true);
  dv.setUint32(12, 48, true);
  dv.setUint32(16, 96, true);
  dv.setUint32(28, 1, true);
  dv.setFloat64(40, 12345.5, true);
  const hdr = parseBinaryMeshPacketHeader(pkt);
  if (!hdr || hdr.vertexCount !== 48 || hdr.indexCount !== 96 || !hdr.hasGhostMesh || Math.abs(hdr.volumeAfterMm3 - 12345.5) > 1e-9) {
    throw new Error("Binary mesh packet header parse failed");
  }
}

runWorkbenchUnitAssertions();
console.log("workbench-ui unit assertions passed!");
