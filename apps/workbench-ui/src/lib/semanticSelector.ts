/**
 * Semantic selector synthesis for spatial anchors.
 *
 * This is real (non-mock) workbench logic: it turns a picked face's normal and
 * owning feature into the `faces(normal ~ +Z && from_feature("..."))` selector
 * stored on a `SpatialAnchorContract`. It used to live in the offline mock
 * provider, which made the production bundle depend on that module.
 */

export function synthesizeSemanticSelector(
  _faceId: number,
  normal: [number, number, number],
  provenanceFeature: string
): string {
  const [nx, ny, nz] = normal;
  let axisStr = "+Z";
  if (Math.abs(nx) >= Math.abs(ny) && Math.abs(nx) >= Math.abs(nz)) {
    axisStr = nx >= 0 ? "+X" : "-X";
  } else if (Math.abs(ny) >= Math.abs(nx) && Math.abs(ny) >= Math.abs(nz)) {
    axisStr = ny >= 0 ? "+Y" : "-Y";
  } else {
    axisStr = nz >= 0 ? "+Z" : "-Z";
  }
  return `faces(normal ~ ${axisStr} && from_feature("${provenanceFeature}"))`;
}
