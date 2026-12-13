//! Solid metrics for OCCT handles (contract D16 #16).
//!
//! Implemented once by T1 so that T2/T3/T4/T2m can call it directly from their own gates instead
//! of re-deriving mass properties.

use aether_contracts::SolidMetricsContract;
use cadrum::{DMat3, DVec3, Solid};

use crate::OcctKernel;

/// Volume, area, centroid, bounding box, inertia and the watertight proxy of `handle`.
///
/// * `inertia_world_origin_unit_density` comes from `Solid::inertia()`, which integrates about the
///   **world origin** at **unit density** (`mass = volume`) and already includes the
///   parallel-axis term (contract D5).
/// * `is_watertight` is `Solid::sew(iter_face(), 1e-6).is_ok()` — a single closed-shell proxy.
///   A body with an inner cavity sews into two shells, so it reports `false` even though it is
///   watertight: a known false negative, not a bug to "fix" here (contract D6).
pub(crate) fn solid_metrics(kernel: &OcctKernel, handle: u64) -> Result<SolidMetricsContract, String> {
    kernel.with_solid(handle, |solid| {
        let bbox = solid.bounding_box();
        SolidMetricsContract {
            volume_mm3: solid.volume(),
            surface_area_mm2: solid.area(),
            centroid_mm: to_array(solid.center()),
            bbox_min_mm: to_array(bbox[0]),
            bbox_max_mm: to_array(bbox[1]),
            inertia_world_origin_unit_density: Some(inertia_row_major(solid.inertia())),
            is_watertight: Solid::sew(solid.iter_face(), 1e-6).is_ok(),
        }
    })
}

fn to_array(v: DVec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// Converts glam's column-major `DMat3` into the contract's row-major `[[f64; 3]; 3]`.
///
/// The inertia tensor is symmetric, so the transpose is numerically identical; building the rows
/// explicitly keeps the documented `[row][col]` convention honest instead of relying on symmetry.
fn inertia_row_major(m: DMat3) -> [[f64; 3]; 3] {
    let cols = m.to_cols_array_2d(); // glam: first index is the column
    let mut rows = [[0.0_f64; 3]; 3];
    for (row, out_row) in rows.iter_mut().enumerate() {
        for (col, value) in out_row.iter_mut().enumerate() {
            *value = cols[col][row];
        }
    }
    rows
}

// ============================================================================
// T2m: face / edge metadata -> contract (contracts D9.2 and D7.3)
// ============================================================================
//
// The two conversions below are the OCCT answer to `FaceMetadataContract` /
// `EdgeMetadataContract`. They are kept in this module (next to `solid_metrics`, which already owns
// the OCCT mass properties) so `mesh.rs` only deals with `Solid::mesh` and the snapshot.
//
// # What cadrum cannot express (contract D9.2, written as explicit placeholders here)
//
// * `FaceMetadataContract.provenance_feature` is always `""`: cadrum records a face-level
//   `[post, src]` history for one operation, not the feature that produced a face.
// * `FaceMetadataContract.is_inner_cavity` is **measured** (WP-18.3), not a placeholder: cadrum
//   exposes no shell ownership, so the flag is decided by a ray-parity probe against the solid's
//   own tessellation ([`CavityProbe`]). Definition used here — and stated in
//   [`FaceMetadataContract::is_inner_cavity`] consumers: *going outwards along the face's own
//   outward normal, does the body meet itself again?* If yes, the void on that side is bounded by
//   material (a bore wall, a pocket wall, a sealed cavity wall) and the face is flagged; if the
//   body is never met again the face looks at open space (an outer skin, the bottom of an open
//   recess). A probe whose three jittered rays disagree is an explicit `Err`: a cavity flag is
//   never guessed `false`.
// * `FaceMetadataContract.normal` is the **sampled** outward normal
//   `Face::project(Face::center()).1`; on a curved face that is the normal at one point, not a
//   single face normal.
// * `FaceMetadataContract.bbox_min_mm` / `bbox_max_mm`: cadrum has no per-face bbox, so the bounds
//   are aggregated from the triangles of one `Solid::mesh` call by cadrum face id (contract D9.2).
//   If a face produced no triangle at all (should not happen for a valid solid), the fallback is a
//   degenerate box at the face centroid; that case is deliberately documented instead of invented.
// * `EdgeMetadataContract.length_mm`: `Edge` has no `length()`, so the length is the summed
//   `Edge::approximation_segments` chord length (a polyline estimate, contract D9.2).
// * `EdgeMetadataContract.midpoint_mm`: the arc-length midpoint of the same polyline, **snapped onto
//   the true curve with `Edge::project`** (the same fix T4 documented in `T4.log` §13.5: on a curved
//   edge the chord midpoint can sit ~0.1 mm inside the solid).
// * **A degenerate edge is reported, not rejected** (T3b / T5.5-review P2). A legal topological edge
//   whose two endpoints coincide — OCCT leaves such zero-length edges where two fillet faces meet —
//   has a sampled length of exactly `0.0`: a **measured zero**, not a failed measurement. Its
//   `length_mm` is `0.0`, its `midpoint_mm` the (coincident) start point, its `tangent` the zero
//   vector (the same honest answer `edge_tangent` already gives for an edge with no direction) and
//   its `dihedral_angle_deg`/`convexity` the tangent-smooth `180.0`/`SmoothTangent` pair the analytic
//   backend also reports for an edge it cannot classify (`brep.rs`, one-adjacent-face edges). Failing
//   the whole channel on one such edge used to abort `export_snapshot` and `/api/evaluate`.
// * `EdgeMetadataContract.dihedral_angle_deg` / `convexity`: cadrum has no dihedral query. The
//   verdict comes from T4's public two-sided `contains` probe
//   ([`crate::selector::probe_edge_convexity`]); the angle is reported in the **exterior** convention
//   of the analytic backend (`brep.rs`: `Convex` = material angle < 180° ⇒ exterior angle > 180°,
//   `Concave` = exterior angle < 180°). A box edge is therefore `270°`, and
//   `|dihedral - 180°| = 90°` is the angle between the two face normals.

use std::collections::HashMap;

use aether_contracts::{EdgeConvexityTag, EdgeMetadataContract, FaceMetadataContract, SurfaceTypeTag};
use cadrum::{Edge, Mesh, SurfaceKind, Tessellation};

use crate::selector::probe_edge_convexity;
use crate::topology::{EdgeIndex, FaceIndex};

/// Absolute tolerance, in mm, for "these two points are the same point" (10x `Precision::Confusion()`).
const POINT_MERGE_TOL_MM: f64 = 1e-6;
/// Below this exterior-angle deviation from 180° an edge counts as tangent, matching the analytic
/// backend's `179.5..=180.5` band (`brep.rs`, the same band T4 documents in `T4.log` §13.3).
const DIHEDRAL_SMOOTH_TOL_DEG: f64 = 0.5;
/// Non-zero length for a direction vector to count as usable.
const MIN_DIRECTION_LENGTH: f64 = 1e-12;
/// Ray origin offset of the cavity probe, as a fraction of the body's bbox diagonal.
///
/// It has to clear the tessellation's own chord error (a mesh triangle can sit up to one linear
/// deflection *inside* the true surface) and stay far below the smallest feature a part is expected
/// to carry, so `0.2 %` of the diagonal — 0.25 mm on a 100 x 80 x 50 plate — with a 1 µm floor and
/// a 0.5 mm ceiling.
const CAVITY_PROBE_OFFSET_FRACTION: f64 = 2e-3;
const CAVITY_PROBE_OFFSET_MIN_MM: f64 = 1e-3;
const CAVITY_PROBE_OFFSET_MAX_MM: f64 = 0.5;
/// Tilt of the two jitter rays of the cavity probe, in radians (~1.15°). They exist so a ray that
/// grazes a tessellation triangle edge cannot decide the answer alone: all three rays must agree.
const CAVITY_PROBE_JITTER_RAD: f64 = 0.02;

/// Axis-aligned bounds of one face: `(min, max)`, in mm.
pub(crate) type FaceBBox = ([f64; 3], [f64; 3]);

/// Aggregates one `Solid::mesh` result into per-face bounding boxes, keyed by cadrum face id.
///
/// This is the "no per-face bbox API" workaround of contract D9.2: every triangle carries its
/// owning face's `u64` id, and its three vertices are real points on that face's surface, so the
/// min/max over those vertices is the tightest box the mesh can give. A planar face's bbox is exact
/// (its triangulation contains the corners); a curved face's is a chord-approximation box whose
/// error is bounded by the tessellation deflection.
pub(crate) fn face_bboxes(mesh: &Mesh) -> Result<HashMap<u64, FaceBBox>, String> {
    if !mesh.indices.len().is_multiple_of(3) {
        return Err(format!(
            "face_metadata: Solid::mesh returned {} indices, which is not a triangle buffer",
            mesh.indices.len()
        ));
    }
    let triangle_count = mesh.indices.len() / 3;
    if mesh.face_ids.len() != triangle_count {
        return Err(format!(
            "face_metadata: Solid::mesh returned {} face ids for {triangle_count} triangles",
            mesh.face_ids.len()
        ));
    }
    let mut bboxes: HashMap<u64, FaceBBox> = HashMap::new();
    for (triangle, &face_id) in mesh.face_ids.iter().enumerate() {
        for &index in &mesh.indices[triangle * 3..triangle * 3 + 3] {
            let vertex = *mesh.vertices.get(index).ok_or_else(|| {
                format!(
                    "face_metadata: triangle {triangle} references vertex {index}, but the mesh has {} vertices",
                    mesh.vertices.len()
                )
            })?;
            let point = vertex.to_array();
            let entry = bboxes.entry(face_id).or_insert((point, point));
            for (axis, &coordinate) in point.iter().enumerate() {
                entry.0[axis] = entry.0[axis].min(coordinate);
                entry.1[axis] = entry.1[axis].max(coordinate);
            }
        }
    }
    Ok(bboxes)
}

// ============================================================================
// WP-18.3: inner-cavity probe (ray parity against the solid's own tessellation)
// ============================================================================
//
// cadrum exposes no shell ownership, and `[post, src]` history cannot distinguish a cavity wall
// from an outer skin, so `is_inner_cavity` is **measured**. The rule is stated once, here and in
// [`FaceMetadataContract::is_inner_cavity`]'s consumers:
//
// > Start just outside the face, on the side its outward normal points to, and look further that
// > way. If the body is never met again, the face looks at open space (`false`). If the body *is*
// > met again, the void on that side is bounded by material — a bore wall, a pocket wall, a sealed
// > cavity wall — and the face is flagged `true`.
//
// This includes the walls of a through bore (the ray crosses the opposite wall) and the interior
// walls of a shell with an open top, which is exactly what the DFM channel asks the flag for. It
// does *not* flag a face whose normal points away from the body into free space even when that face
// sits in a concave notch whose normal ray happens to cross another boss — the three-ray unanimity
// check turns that case into an explicit `Err` rather than a guess.
//
// The probe tests the real tessellation (Möller–Trumbore), so it needs one mesh of the body; that
// mesh is built here instead of being threaded through `mesh.rs` so the metadata channel keeps its
// signature (and the snapshot path still tessellates once for its own contract).

/// One triangle of the probe's triangle soup, tagged with its cadrum face id.
#[derive(Debug, Clone, Copy)]
struct CavityTriangle {
    face_id: u64,
    a: DVec3,
    b: DVec3,
    c: DVec3,
}

/// The measured inner-cavity classifier of one body (see the block comment above).
#[derive(Debug, Clone)]
struct CavityProbe {
    triangles: Vec<CavityTriangle>,
    /// How far outside the face the probe rays start, in mm.
    offset_mm: f64,
}

impl CavityProbe {
    /// Tessellates `solid` and prepares the triangle soup.
    ///
    /// The triangle build is strict: a mesh whose index buffer is not a triangle list, or whose
    /// face-id buffer does not match one id per triangle, is an `Err` (the probe would otherwise
    /// answer from a partial body).
    fn build(solid: &Solid) -> Result<Self, String> {
        let mesh = Solid::mesh(std::iter::once(solid), crate::mesh::occt_default_tessellation()).map_err(|error| {
            format!("face_metadata: OCCT failed to tessellate this solid for the cavity probe: {error}")
        })?;
        if !mesh.indices.len().is_multiple_of(3) {
            return Err(format!(
                "face_metadata: the cavity probe mesh has {} indices, which is not a triangle buffer",
                mesh.indices.len()
            ));
        }
        let triangle_count = mesh.indices.len() / 3;
        if mesh.face_ids.len() != triangle_count {
            return Err(format!(
                "face_metadata: the cavity probe mesh has {} face ids for {triangle_count} triangles",
                mesh.face_ids.len()
            ));
        }
        let bbox = solid.bounding_box();
        let diagonal = (bbox[1] - bbox[0]).length();
        if !diagonal.is_finite() || diagonal <= 0.0 {
            return Err(format!(
                "face_metadata: the cavity probe needs a finite, positive body diagonal, got {diagonal}"
            ));
        }
        let offset_mm =
            (diagonal * CAVITY_PROBE_OFFSET_FRACTION).clamp(CAVITY_PROBE_OFFSET_MIN_MM, CAVITY_PROBE_OFFSET_MAX_MM);
        let mut triangles = Vec::with_capacity(triangle_count);
        for (triangle, &face_id) in mesh.face_ids.iter().enumerate() {
            let mut corner = [DVec3::ZERO; 3];
            for (slot, &index) in mesh.indices[triangle * 3..triangle * 3 + 3].iter().enumerate() {
                corner[slot] = *mesh.vertices.get(index).ok_or_else(|| {
                    format!(
                        "face_metadata: cavity probe triangle {triangle} references vertex {index}, but the mesh has {} vertices",
                        mesh.vertices.len()
                    )
                })?;
            }
            triangles.push(CavityTriangle {
                face_id,
                a: corner[0],
                b: corner[1],
                c: corner[2],
            });
        }
        if triangles.is_empty() {
            return Err("face_metadata: the cavity probe received an empty tessellation".into());
        }
        Ok(Self { triangles, offset_mm })
    }

    /// `true` when the face looks at a bounded void, `false` when it looks at open space, `Err`
    /// when the three probe rays disagree (the answer is then genuinely unknown).
    ///
    /// `cadrum_face_id` is `Face::id()`; the face's own triangles are skipped so the ray cannot
    /// re-enter the patch it starts from.
    fn is_inner_cavity(&self, face_id: u32, cadrum_face_id: u64, center: DVec3, normal: DVec3) -> Result<bool, String> {
        let Some(outward) = normal.try_normalize() else {
            return Err(format!(
                "face_metadata: face {face_id} has a degenerate outward normal ({normal:?}); its inner-cavity state cannot be measured"
            ));
        };
        let origin = center + outward * self.offset_mm;
        // Two perpendicular directions so the jitter rays are not collinear with the main one.
        let helper = if outward.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
        let first = outward.cross(helper).normalize();
        let second = outward.cross(first).normalize();
        let jitter = CAVITY_PROBE_JITTER_RAD;
        let directions = [
            outward,
            (outward + first * jitter).normalize(),
            (outward + second * jitter).normalize(),
        ];
        let mut meeting = 0_usize;
        for direction in directions {
            if self.ray_meets_body(origin, direction, cadrum_face_id) > 0 {
                meeting += 1;
            }
        }
        match meeting {
            0 => Ok(false),
            3 => Ok(true),
            disagreeing => Err(format!(
                "face_metadata: the inner-cavity probe is undecided for face {face_id}: {disagreeing} of 3 outward rays meet the body again, {}/3 do not (a grazing or contradictory configuration); the flag is never guessed",
                3 - disagreeing
            )),
        }
    }

    /// Number of triangles of the body (other than `skip_face`) that the ray hits at `t > 0`.
    fn ray_meets_body(&self, origin: DVec3, direction: DVec3, skip_face: u64) -> usize {
        let mut hits = 0_usize;
        for triangle in &self.triangles {
            if triangle.face_id == skip_face {
                continue;
            }
            let edge1 = triangle.b - triangle.a;
            let edge2 = triangle.c - triangle.a;
            let pvec = direction.cross(edge2);
            let determinant = edge1.dot(pvec);
            // A ray parallel to the triangle's plane cannot cross it; `det == 0` is that case (and
            // also the numerically grazing one, where the answer would be noise).
            if determinant.abs() <= MIN_DIRECTION_LENGTH {
                continue;
            }
            let inverse = 1.0 / determinant;
            let tvec = origin - triangle.a;
            let u = tvec.dot(pvec) * inverse;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let qvec = tvec.cross(edge1);
            let v = direction.dot(qvec) * inverse;
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            let distance = edge2.dot(qvec) * inverse;
            if distance > 0.0 {
                hits += 1;
            }
        }
        hits
    }
}

/// Builds one [`FaceMetadataContract`] per face of `solid`, in `iter_face()` order.
///
/// `face_index` is T1's dense remapping for the same handle version, so `face_id` is the exact same
/// `u32` that [`crate::selector::query_selector`] returns for `Faces`-domain queries (contract D7.3).
/// `bboxes` is [`face_bboxes`] of a mesh of the same solid; see the module comment for the fallback
/// when a face has no triangles.
///
/// Two measured quantities are added here (WP-18.3):
///
/// * `is_inner_cavity` — the ray-parity verdict of [`CavityProbe`];
/// * `persistent_id` — the TNP name of the face inside this body's population, stamped by
///   [`aether_contracts::persistent_ids::assign_face_persistent_ids`] from the metadata channel
///   itself (surface kind, direction class, cavity flag), so a parameter edit that renumbers every
///   face still re-binds the same face.
pub(crate) fn face_metadata_from(
    solid: &Solid,
    face_index: &FaceIndex,
    bboxes: &HashMap<u64, FaceBBox>,
) -> Result<Vec<FaceMetadataContract>, String> {
    let probe = CavityProbe::build(solid)?;
    let mut metadata: Vec<FaceMetadataContract> = Vec::with_capacity(face_index.len());
    for face in solid.iter_face() {
        let face_id = dense_face_id(face_index, face.id())?;
        if face_id as usize != metadata.len() + 1 {
            return Err(format!(
                "face_metadata: the dense face index is not in iter_face() order (contract D7.3): expected id {}, got {face_id}",
                metadata.len() + 1
            ));
        }
        let area_mm2 = face.area();
        let centroid = face.center();
        // The only public way to get a face normal: the outward normal at the closest surface point
        // to the area centroid. On a curved face this is a *sampled* normal (contract D9.2) and the
        // centroid itself can sit off the surface (a full bore's centroid is its axis), so the probe
        // below starts from the **projected** point, never from the centroid.
        let (surface_point, normal) = face.project(centroid);
        if !area_mm2.is_finite() || !centroid.is_finite() || !normal.is_finite() || !surface_point.is_finite() {
            return Err(format!(
                "face_metadata: face {face_id} produced a non-finite area/centroid/normal ({area_mm2}, {centroid:?}, {normal:?}, {surface_point:?})"
            ));
        }
        let is_inner_cavity = probe.is_inner_cavity(face_id, face.id(), surface_point, normal)?;
        let (surface_kind, cylinder_radius_mm) = match face.surface() {
            // `None` is cadrum's bucket for non-analytic faces (B-spline/Bezier/offset); the
            // contract's `NurbsFreeform` is the honest tag for all of them (survey §1.5).
            None => (SurfaceTypeTag::NurbsFreeform, None),
            Some(surface) => match surface.kind {
                SurfaceKind::Plane => (SurfaceTypeTag::Plane, None),
                SurfaceKind::Cylinder { radius } => (SurfaceTypeTag::Cylinder, Some(radius)),
                SurfaceKind::Cone { .. } => (SurfaceTypeTag::Cone, None),
                SurfaceKind::Sphere { .. } => (SurfaceTypeTag::Sphere, None),
                SurfaceKind::Torus { .. } => (SurfaceTypeTag::Torus, None),
            },
        };
        let centroid_mm = centroid.to_array();
        // Contract D9.2: aggregate the mesh triangles by face id; a missing face (no triangles)
        // degrades to a degenerate box at the centroid rather than to a fabricated extent.
        let (bbox_min_mm, bbox_max_mm) = bboxes.get(&face.id()).copied().unwrap_or((centroid_mm, centroid_mm));
        metadata.push(FaceMetadataContract {
            face_id,
            surface_kind,
            area_mm2,
            centroid_mm,
            normal: normal.to_array(),
            bbox_min_mm,
            bbox_max_mm,
            // Contract D9.2 placeholder: cadrum has no feature provenance (only a per-operation
            // `[post, src]` history), so the feature name stays empty instead of invented.
            provenance_feature: String::new(),
            is_inner_cavity,
            cylinder_radius_mm,
            persistent_id: None,
        });
    }
    if metadata.len() != face_index.len() {
        return Err(format!(
            "face_metadata: walked {} faces but the dense index holds {} (the solid changed during the call, contract D7.3)",
            metadata.len(),
            face_index.len()
        ));
    }
    let bbox = solid.bounding_box();
    aether_contracts::persistent_ids::assign_face_persistent_ids(
        &mut metadata,
        (bbox[0].to_array(), bbox[1].to_array()),
    )
    .map_err(|error| format!("face_metadata: TNP names: {error}"))?;
    Ok(metadata)
}

/// Builds one [`EdgeMetadataContract`] per edge of `solid`, in `iter_edge()` order.
///
/// `face_index` / `edge_index` are T1's dense remappings for the same handle version, so
/// `edge_id` and `adjacent_face_ids` are the exact ids a `Faces`/`Edges`-domain
/// [`crate::selector::query_selector`] would return (contract D7.3).
///
/// A degenerate (zero-length) edge does **not** fail the channel: it is reported with
/// `length_mm == 0.0` and the honest fallbacks documented in the module header (T3b /
/// T5.5-review P2). Only a genuinely unreadable edge (non-finite geometry) is an error.
pub(crate) fn edge_metadata_from(
    solid: &Solid,
    face_index: &FaceIndex,
    edge_index: &EdgeIndex,
) -> Result<Vec<EdgeMetadataContract>, String> {
    let adjacency = EdgeFaceAdjacency::build(solid);
    let tessellation = crate::mesh::edge_metadata_tessellation();
    let mut metadata: Vec<EdgeMetadataContract> = Vec::with_capacity(edge_index.len());
    for edge in solid.iter_edge() {
        let edge_id = dense_edge_id(edge_index, edge.id())?;
        if edge_id as usize != metadata.len() + 1 {
            return Err(format!(
                "edge_metadata: the dense edge index is not in iter_edge() order (contract D7.3): expected id {}, got {edge_id}",
                metadata.len() + 1
            ));
        }
        let adjacent_faces = adjacency.faces_of_edge(edge.id());
        let adjacent_face_ids = adjacent_faces
            .iter()
            .map(|&face_id| dense_face_id(face_index, face_id))
            .collect::<Result<Vec<u32>, String>>()?;
        // A degenerate edge (coincident endpoints, e.g. the zero-length edge an OCCT fillet leaves
        // where two fillet faces meet) has no measurable midpoint, tangent or dihedral. That is a
        // property of the edge, not a failure of the channel: report the honest placeholders and
        // keep walking the remaining edges (T3b / T5.5-review P2).
        let Some(midpoint) = edge_midpoint(edge, tessellation)? else {
            metadata.push(EdgeMetadataContract {
                edge_id,
                length_mm: 0.0,
                midpoint_mm: degenerate_edge_midpoint(edge, tessellation)?.to_array(),
                tangent: [0.0; 3],
                dihedral_angle_deg: 180.0,
                convexity: EdgeConvexityTag::SmoothTangent,
                adjacent_face_ids,
                persistent_id: None,
            });
            continue;
        };
        let length_mm = edge_polyline_length(edge, tessellation)?;
        let tangent = edge_tangent(edge, midpoint);
        let (dihedral_angle_deg, convexity) = match adjacent_faces.len() {
            2 => two_face_dihedral(solid, edge, adjacent_faces, midpoint)?,
            // A seam edge belongs to one face and is the same surface on both sides, so it is
            // tangent-smooth by construction. The analytic backend reports exactly the same pair
            // for a boundary edge (`brep.rs`: `180.0` + `SmoothTangent`).
            1 => (180.0, EdgeConvexityTag::SmoothTangent),
            count => {
                return Err(format!(
                    "edge_metadata: edge {:#x} is shared by {count} faces; the OCCT metadata channel only states dihedral/convexity for a manifold edge (2 faces) or a seam edge (1 face) (contract D9.2/D7.5)",
                    edge.id()
                ));
            }
        };
        metadata.push(EdgeMetadataContract {
            edge_id,
            length_mm,
            midpoint_mm: midpoint.to_array(),
            tangent,
            dihedral_angle_deg,
            convexity,
            adjacent_face_ids,
            persistent_id: None,
        });
    }
    if metadata.len() != edge_index.len() {
        return Err(format!(
            "edge_metadata: walked {} edges but the dense index holds {} (the solid changed during the call, contract D7.3)",
            metadata.len(),
            edge_index.len()
        ));
    }
    let bbox = solid.bounding_box();
    aether_contracts::persistent_ids::assign_edge_persistent_ids(
        &mut metadata,
        (bbox[0].to_array(), bbox[1].to_array()),
    )
    .map_err(|error| format!("edge_metadata: TNP names: {error}"))?;
    Ok(metadata)
}

/// Face↔edge adjacency built from the only direction cadrum exposes: `Face::iter_edge()`.
///
/// `edge_faces` maps `Edge::id()` to the ids of the faces that list that edge, in face iteration
/// order and de-duplicated (a seam edge can be listed twice by its periodic face). Exactly one
/// adjacent face means "seam/boundary edge"; more than two means a non-manifold edge, which the
/// metadata channel refuses rather than guesses about.
struct EdgeFaceAdjacency {
    edge_faces: HashMap<u64, Vec<u64>>,
}

impl EdgeFaceAdjacency {
    fn build(solid: &Solid) -> Self {
        let mut edge_faces: HashMap<u64, Vec<u64>> = HashMap::new();
        for face in solid.iter_face() {
            let face_id = face.id();
            for edge in face.iter_edge() {
                let adjacent = edge_faces.entry(edge.id()).or_default();
                if !adjacent.contains(&face_id) {
                    adjacent.push(face_id);
                }
            }
        }
        Self { edge_faces }
    }

    fn faces_of_edge(&self, edge_id: u64) -> &[u64] {
        self.edge_faces.get(&edge_id).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// Exterior dihedral angle and convexity of an edge with exactly two adjacent faces.
///
/// T4's public two-sided `contains` probe answers the sign without any face orientation, so it is
/// reused verbatim (contract D9.2 says "反查邻面后自算（见 D7.5）", and D7.5 decision (b) is exactly
/// this probe). `probe_edge_convexity` needs exactly two adjacent faces — guaranteed by the caller.
///
/// * `Convex` (material angle < 180°): exterior angle = 180° + the normals' angle.
/// * `Concave` (material angle > 180°): exterior angle = 180° − the normals' angle.
/// * `SmoothTangent`: exterior angle = 180°.
///
/// The probe refuses (rather than guessing) for a dihedral too shallow for its offset or for a
/// degenerate normal; in those cases the angle-only fallback below is used.
fn two_face_dihedral(
    solid: &Solid,
    edge: &Edge,
    adjacent_faces: &[u64],
    midpoint: DVec3,
) -> Result<(f64, EdgeConvexityTag), String> {
    match probe_edge_convexity(solid, edge.id()) {
        Ok(probe) => {
            let first = DVec3::from_array(probe.first_normal);
            let second = DVec3::from_array(probe.second_normal);
            let normals_angle_deg = normals_angle_deg(first, second);
            match probe.measured {
                Some(EdgeConvexityTag::Convex) => Ok((180.0 + normals_angle_deg, EdgeConvexityTag::Convex)),
                Some(EdgeConvexityTag::Concave) => Ok((180.0 - normals_angle_deg, EdgeConvexityTag::Concave)),
                Some(EdgeConvexityTag::SmoothTangent) => Ok((180.0, EdgeConvexityTag::SmoothTangent)),
                // `Any` is not a measurement, and `None` means the two probes disagreed. Both are
                // undecided: use the angle-only fallback instead of inventing a sign.
                Some(EdgeConvexityTag::Any) | None => shallow_dihedral_fallback(solid, adjacent_faces, midpoint),
            }
        }
        // The probe refuses for a dihedral too shallow for its ε (the two probe points would be
        // within the classifier tolerance), a degenerate normal, or a failed curve sampling. The
        // angle can still be measured from the two outward normals; the sign cannot, so a shallow
        // bend is reported as tangent and anything sharper is an error (never a guessed sign).
        Err(probe_error) => shallow_dihedral_fallback(solid, adjacent_faces, midpoint).map_err(|fallback_error| {
            format!("edge_metadata: the convexity probe refused ({probe_error}) and the fallback could not decide: {fallback_error}")
        }),
    }
}

/// Angle-only fallback used when T4's probe cannot decide (see [`two_face_dihedral`]).
///
/// The sign of the exterior angle needs the probe; without it only two honest outcomes exist:
///
/// * the normals' angle is within [`DIHEDRAL_SMOOTH_TOL_DEG`] of 0° — the edge is tangent to within
///   the classifier's resolution, so `180°` / `SmoothTangent` is the same answer the analytic
///   backend gives for its own smooth band; or
/// * the faces really do meet at a visible angle and there is no way to tell convex from concave —
///   `Err`, never a guess (contract D7.5's rule: "cannot decide" is not `false`).
fn shallow_dihedral_fallback(
    solid: &Solid,
    adjacent_faces: &[u64],
    midpoint: DVec3,
) -> Result<(f64, EdgeConvexityTag), String> {
    let first = face_outward_normal_at(solid, adjacent_faces[0], midpoint)?;
    let second = face_outward_normal_at(solid, adjacent_faces[1], midpoint)?;
    if !first.is_finite()
        || !second.is_finite()
        || first.length() <= MIN_DIRECTION_LENGTH
        || second.length() <= MIN_DIRECTION_LENGTH
    {
        // A degenerate (zero) normal at the sample point: there is no angle to report. A sphere
        // pole surface is locally continuous, so "tangent" is the only honest tag.
        return Ok((180.0, EdgeConvexityTag::SmoothTangent));
    }
    let normals_angle_deg = normals_angle_deg(first, second);
    if !normals_angle_deg.is_finite() {
        return Ok((180.0, EdgeConvexityTag::SmoothTangent));
    }
    if normals_angle_deg <= DIHEDRAL_SMOOTH_TOL_DEG {
        return Ok((180.0, EdgeConvexityTag::SmoothTangent));
    }
    Err(format!(
        "the two adjacent faces meet at {normals_angle_deg:.3} deg but the convex/concave sign is undecidable without the two-sided probe"
    ))
}

/// Outward normal of `face_id` at `point`, found by walking the solid (face ids are instance-local
/// and `Face` has no `Clone`, so the face is re-borrowed, never stored — contract D1/D7.2).
fn face_outward_normal_at(solid: &Solid, face_id: u64, point: DVec3) -> Result<DVec3, String> {
    let face = solid.iter_face().find(|face| face.id() == face_id).ok_or_else(|| {
        format!("face {face_id:#x} is not part of this solid instance (ids are instance-local, contract D7.2)")
    })?;
    let (_, normal) = face.project(point);
    Ok(normal)
}

/// Angle in degrees between two normal vectors (0° = parallel, 180° = opposite).
fn normals_angle_deg(first: DVec3, second: DVec3) -> f64 {
    let cosine = first.normalize().dot(second.normalize()).clamp(-1.0, 1.0);
    cosine.acos().to_degrees()
}

/// Polyline approximation of one edge with the product tessellation.
///
/// `Edge::approximation_segments` returns an empty `Vec` when the discretizer fails (survey §1.4),
/// so every caller treats fewer than two points as "no sampling" and falls back where it can.
fn edge_polyline(edge: &Edge, tessellation: Tessellation) -> Vec<DVec3> {
    edge.approximation_segments(tessellation)
}

/// Arc-length midpoint of the tessellated polyline, snapped onto the true curve.
///
/// This is the same algorithm as T4's private `selector::edge_midpoint` (`T4.log` §13.5): the chord
/// midpoint of a curved edge can lie inside the material (0.095 mm at r = 12), so the candidate is
/// projected back onto the curve with `Edge::project`. The function is re-implemented here because
/// the selector's version is private and this task must not modify `selector.rs`.
///
/// `Ok(None)` means the edge is **degenerate**: its sampling has zero total length, so it has no
/// measurable midpoint. That is a legitimate result for a legal topological edge with coincident
/// endpoints, not an error (see the module docs, T3b / T5.5-review P2).
fn edge_midpoint(edge: &Edge, tessellation: Tessellation) -> Result<Option<DVec3>, String> {
    let Some(candidate) = polyline_midpoint(edge, tessellation)? else {
        return Ok(None);
    };
    let (on_curve, _) = edge.project(candidate);
    if !on_curve.is_finite() {
        return Err(format!(
            "edge_metadata: projecting the midpoint of edge {:#x} onto its curve gave a non-finite point",
            edge.id()
        ));
    }
    Ok(Some(on_curve))
}

/// Arc-length midpoint of the polyline, falling back to the endpoints' average when the curve could
/// not be sampled (straight edges are exact either way).
///
/// `Ok(None)` reports a **degenerate edge**: the samples all coincide, so their total length is
/// exactly zero and no midpoint exists. This is returned instead of an `Err` so one zero-length
/// edge cannot abort the whole `edge_metadata` channel (T3b / T5.5-review P2).
fn polyline_midpoint(edge: &Edge, tessellation: Tessellation) -> Result<Option<DVec3>, String> {
    let points = edge_polyline(edge, tessellation);
    if points.len() < 2 {
        let (start, end) = (edge.start_point(), edge.end_point());
        if start.is_finite() && end.is_finite() {
            // Zero chord distance with no usable sampling is the same degenerate case: the two
            // endpoints are the same point, so there is no direction and no midpoint to measure.
            if (end - start).length() == 0.0 {
                return Ok(None);
            }
            return Ok(Some((start + end) * 0.5));
        }
        return Err(format!(
            "edge_metadata: edge {:#x} produced no usable curve sampling, so its midpoint is undefined",
            edge.id()
        ));
    }
    let mut total = 0.0_f64;
    for pair in points.windows(2) {
        total += (pair[1] - pair[0]).length();
    }
    if !total.is_finite() {
        return Err(format!(
            "edge_metadata: the sampling of edge {:#x} has a non-finite length, so its midpoint is undefined",
            edge.id()
        ));
    }
    if total == 0.0 {
        // Every sample is the same point: a measured zero length, not a measurement failure.
        return Ok(None);
    }
    let half = total * 0.5;
    let mut walked = 0.0_f64;
    for pair in points.windows(2) {
        let segment = (pair[1] - pair[0]).length();
        if segment > 0.0 && walked + segment >= half {
            let fraction = (half - walked) / segment;
            return Ok(Some(pair[0] + (pair[1] - pair[0]) * fraction));
        }
        walked += segment;
    }
    points
        .last()
        .copied()
        .map(Some)
        .ok_or_else(|| format!("edge_metadata: cannot locate the midpoint of edge {:#x}", edge.id()))
}

/// Position reported for a degenerate edge (zero sampled length).
///
/// A degenerate edge's two endpoints coincide by definition, so `Edge::start_point` **is** its
/// midpoint. If cadrum cannot produce a finite start point either, the first finite sample of the
/// same polyline is used; only when both are unavailable does this become an error (a genuinely
/// unreadable edge, not a zero-length one).
fn degenerate_edge_midpoint(edge: &Edge, tessellation: Tessellation) -> Result<DVec3, String> {
    let start = edge.start_point();
    if start.is_finite() {
        return Ok(start);
    }
    edge_polyline(edge, tessellation)
        .into_iter()
        .find(|point| point.is_finite())
        .ok_or_else(|| {
            format!(
                "edge_metadata: degenerate edge {:#x} has neither a finite start point nor a finite curve sample, so its midpoint is undefined",
                edge.id()
            )
        })
}

/// Summed chord length of the edge's tessellated polyline (contract D9.2: cadrum has no `length()`).
///
/// For a closed edge (a full circle or a periodic spline) `GCPnts_TangentialDeflection` may omit the
/// closing vertex; in that case the missing chord back to the first sample is added, otherwise the
/// length would be short by one segment (T1's `longest_top_edge_id` applies the same correction).
fn edge_polyline_length(edge: &Edge, tessellation: Tessellation) -> Result<f64, String> {
    let points = edge_polyline(edge, tessellation);
    if points.len() >= 2 {
        let mut total = 0.0_f64;
        for pair in points.windows(2) {
            total += (pair[1] - pair[0]).length();
        }
        let (start, end) = (edge.start_point(), edge.end_point());
        if start.is_finite() && end.is_finite() && (end - start).length() <= POINT_MERGE_TOL_MM {
            let closing = (points[0] - points[points.len() - 1]).length();
            if closing > POINT_MERGE_TOL_MM {
                total += closing;
            }
        }
        if total.is_finite() && total > 0.0 {
            return Ok(total);
        }
    }
    // No usable sampling: the chord between the endpoints is the honest lower bound, not a guess.
    let (start, end) = (edge.start_point(), edge.end_point());
    if start.is_finite() && end.is_finite() {
        return Ok((end - start).length());
    }
    Err(format!(
        "edge_metadata: edge {:#x} produced no usable curve sampling and no finite endpoints, so its length is unknown",
        edge.id()
    ))
}

/// Unit tangent of the edge at `midpoint`.
///
/// `Edge::project` reports the unit tangent at the nearest curve point. A fully degenerate edge
/// (e.g. the collapsed edge at a cone apex) has no tangent at all; the zero vector is reported
/// honestly rather than a made-up direction (the contract has no `Option` for this field).
fn edge_tangent(edge: &Edge, midpoint: DVec3) -> [f64; 3] {
    let (_, tangent) = edge.project(midpoint);
    if tangent.is_finite() && tangent.length() > MIN_DIRECTION_LENGTH {
        return tangent.normalize().to_array();
    }
    let start_tangent = edge.start_tangent();
    if start_tangent.is_finite() && start_tangent.length() > MIN_DIRECTION_LENGTH {
        return start_tangent.normalize().to_array();
    }
    [0.0; 3]
}

/// Dense 1-based face id for one cadrum `u64` id, with the D7.3 diagnostics.
fn dense_face_id(face_index: &FaceIndex, id: u64) -> Result<u32, String> {
    face_index.id_to_u32(id).ok_or_else(|| {
        format!(
            "face_metadata: face {id:#x} is missing from T1's dense topology index; the solid changed during metadata construction (contract D7.3)"
        )
    })
}

/// Dense 1-based edge id for one cadrum `u64` id, with the D7.3 diagnostics.
fn dense_edge_id(edge_index: &EdgeIndex, id: u64) -> Result<u32, String> {
    edge_index.id_to_u32(id).ok_or_else(|| {
        format!(
            "edge_metadata: edge {id:#x} is missing from T1's dense topology index; the solid changed during metadata construction (contract D7.3)"
        )
    })
}

#[cfg(test)]
mod watertight_shell_cases {
    //! The two shelled boundary cases behind the watertight proxy (contract D6.1).
    //!
    //! Shelling is T3's feature operation and is not reachable through the public
    //! `GeometryKernelTrait` yet, so these unit tests build the shelled bodies directly with
    //! `cadrum::Solid::shell` and hand them to the kernel through the crate-internal handle table.
    //!
    //! `shell(t, faces)` grows **outward** for `t > 0` and **inward** for `t < 0` (contract D4.1),
    //! so a 2 mm inward wall on a 100 x 80 x 50 box is `shell(-2.0, ...)`.

    use aether_contracts::{GeometryKernelTrait, SolidMetricsContract};
    use cadrum::{DVec3, Solid};

    use crate::OcctKernel;

    /// 100 x 80 x 50 box, 2 mm inward wall, open at z = 50:
    /// 400000 - (100-4)(80-4)(50-2) = 400000 - 350208.
    const OPEN_TOP_VOLUME_MM3: f64 = 49_792.0;
    /// Same box, 2 mm inward wall, closed all round: 400000 - (100-4)(80-4)(50-4).
    const SEALED_VOLUME_MM3: f64 = 64_384.0;

    /// Relative tolerance for the analytic shell volumes (contract D4.2 asks for 1e-9).
    const REL_TOL: f64 = 1e-9;
    /// Absolute tolerance for the (tolerance-inflated) bounding box (contract D12).
    const BBOX_TOL_MM: f64 = 1e-5;

    fn assert_rel_eq(actual: f64, expected: f64, what: &str) {
        let relative = (actual - expected).abs() / expected.abs();
        assert!(
            relative < REL_TOL,
            "{what}: actual {actual:.15e}, expected {expected:.15e}, relative error {relative:.3e} >= {REL_TOL:.1e}"
        );
    }

    fn assert_bbox_unchanged(metrics: &SolidMetricsContract) {
        for (axis, expected) in [100.0_f64, 80.0, 50.0].into_iter().enumerate() {
            assert!(
                metrics.bbox_min_mm[axis].abs() <= BBOX_TOL_MM,
                "an inward shell must keep bbox_min[{axis}] at 0, got {:.9}",
                metrics.bbox_min_mm[axis]
            );
            assert!(
                (metrics.bbox_max_mm[axis] - expected).abs() <= BBOX_TOL_MM,
                "an inward shell must keep bbox_max[{axis}] at {expected}, got {:.9}",
                metrics.bbox_max_mm[axis]
            );
        }
    }

    #[test]
    fn an_open_top_shell_is_watertight() {
        // Serialise against the other OCCT unit tests in this binary (see OcctProcessGuard).
        let _occt = crate::OcctProcessGuard::acquire();
        let cube = Solid::cube(DVec3::ZERO, DVec3::new(100.0, 80.0, 50.0));
        // `Face` has no `Clone` and must not outlive the solid it was borrowed from, so the top
        // face is borrowed and consumed inside this expression (contract D1).
        let top = cube
            .iter_face()
            .find(|face| (face.center().z - 50.0).abs() < 1e-9)
            .expect("the box must expose its z = 50 face");
        let shelled = cube
            .shell(-2.0, [top])
            .expect("inward 2 mm shell of a 100x80x50 box with an open top");

        let kernel = OcctKernel::new();
        let handle = kernel.insert_new(shelled);
        let metrics = kernel.solid_metrics(handle).unwrap();
        println!(
            "[T2] open-top shell volume_mm3 = {:.15e}, is_watertight = {}",
            metrics.volume_mm3, metrics.is_watertight
        );
        assert_rel_eq(metrics.volume_mm3, OPEN_TOP_VOLUME_MM3, "open-top shell volume_mm3");
        assert_bbox_unchanged(&metrics);
        assert!(
            metrics.is_watertight,
            "an open-top shell is still exactly one closed shell, so the proxy must say true"
        );
    }

    #[test]
    fn a_sealed_shell_reports_a_false_negative() {
        // Serialise against the other OCCT unit tests in this binary (see OcctProcessGuard).
        let _occt = crate::OcctProcessGuard::acquire();
        let cube = Solid::cube(DVec3::ZERO, DVec3::new(100.0, 80.0, 50.0));
        // No opening: cadrum builds the outer shell plus a reversed inner shell and makes a single
        // solid out of both (OCCT permits multi-shell solids).
        let sealed = cube
            .shell(-2.0, std::iter::empty())
            .expect("inward 2 mm shell of a sealed 100x80x50 box");

        let kernel = OcctKernel::new();
        let handle = kernel.insert_new(sealed);
        let metrics = kernel.solid_metrics(handle).unwrap();
        println!(
            "[T2] sealed shell volume_mm3 = {:.15e}, is_watertight = {}",
            metrics.volume_mm3, metrics.is_watertight
        );
        assert_rel_eq(metrics.volume_mm3, SEALED_VOLUME_MM3, "sealed shell volume_mm3");
        assert_bbox_unchanged(&metrics);
        // KNOWN FALSE NEGATIVE, declared in `solid_metrics` above and in contract D6.1: the body
        // really is watertight (a valid solid with an inner cavity), but `sew` sees two shells and
        // fails, so the single-shell proxy reports `false`. This is the documented limit of the
        // proxy, NOT a bug to work around here; the authoritative gate is the STEP round-trip
        // (contract D6.2).
        assert!(
            !metrics.is_watertight,
            "the single closed-shell proxy is expected to hit its documented false negative on a \
             sealed (multi-shell) body"
        );
    }
}
