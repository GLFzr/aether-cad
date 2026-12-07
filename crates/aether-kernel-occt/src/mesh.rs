//! Mesh, per-face/edge metadata and snapshot export for OCCT solids — **owned by T2m**.
//!
//! T2m maps `cadrum::Mesh` onto `TessellatedSolidContract` (contract D9.1) and builds
//! `FaceMetadataContract` / `EdgeMetadataContract` (contract D9.2). `triangle_face_ids`,
//! `face_metadata.face_id` and `edge_metadata.edge_id` must all go through the dense id mapping
//! in [`crate::topology`] — never a `u64 as u32` cast (contract D7.3).
//!
//! # `Mesh` → `TessellatedSolidContract` (contract D9.1)
//!
//! | contract field | cadrum source | handling |
//! |---|---|---|
//! | `positions: Vec<f32>` | `Mesh.vertices: Vec<DVec3>` | `f64 → f32` |
//! | `normals: Vec<f32>` | `Mesh.normals: Vec<DVec3>` | `f64 → f32`; per-vertex surface normal, the semantics match |
//! | `indices: Vec<u32>` | `Mesh.indices: Vec<usize>` | checked `usize → u32` (never truncated) |
//! | `triangle_face_ids: Vec<u32>` | `Mesh.face_ids: Vec<u64>` | **through [`FaceIndex`] (contract D7.3), never truncated** |
//! | `edge_polylines: Vec<f32>` | **`Solid::iter_edge()` + `Edge::start_point()`/`end_point()`** | **stride-7, one record per edge**: `[start.x, start.y, start.z, end.x, end.y, end.z, edge_id as f32]`; `edge_id` is the dense 1-based [`EdgeIndex`] id (contract D7.3), never `Edge::id() as f32` (a `u64` heap address loses precision in `f32`) |
//! | `dist_to_intersection: Vec<f32>` | **no cadrum source** | **all-zero placeholder, one entry per vertex** (see below) |
//!
//! ## The `edge_polylines` layout: stride-7, not cadrum's NaN-separated buffer
//!
//! The row above deliberately **does not** copy `Mesh.edges`. Contract D9.1's table says
//! "`Mesh.edges` (NaN separated) → `Vec<f32>`, keep the NaN separator", but that is a **contract
//! erratum**: the field's de-facto layout has three independent sources and all three say stride-7.
//!
//! 1. the analytic kernel (`aether-kernel/src/brep.rs`, `tessellate_brep_solid`) writes exactly
//!    `[start.xyz, end.xyz, edge_id as f32]` per edge;
//! 2. `TessellatedSolidContract`'s own `DeterministicMockKernel` fixture
//!    (`aether-contracts/src/lib.rs`) is `vec![-60.0, -35.0, 0.0, 60.0, -35.0, 0.0, 1.0]` — one
//!    stride-7 record with the edge id in the last slot;
//! 3. the workbench GUI (`apps/workbench-ui/src/components/Viewport3D.tsx`) parses the buffer with
//!    `i += 7` / `Math.floor(ep.length / 7)`.
//!
//! A NaN-separated polyline buffer would therefore render nothing (or NaN geometry) for an OCCT
//! handle, so this module follows the field's intent. Consequences: curved edges carry only their
//! two endpoints (the analytic backend does the same — it never emits intermediate edge points),
//! and every record's seventh float is the **dense** edge id so it matches `edge_metadata.edge_id`
//! and `query_selector` (contract D7.3). See `docs/evidence/T2m.log` §12 for the review finding.
//!
//! ## The one placeholder: `dist_to_intersection`
//!
//! cadrum produces no "distance to the nearest intersection curve" field — it only exists in the
//! analytic backend, where it feeds the renderer's fillet-blend shading (`brep.rs`,
//! `tessellate_brep_solid`). Contract D9.1 therefore makes it an explicit placeholder: this module
//! writes **one `0.0` per vertex** (same length convention as the analytic backend) and nothing
//! else in this crate reads it for geometry. The renderer is expected to treat an all-zero buffer
//! as "no blend field available", not as "every vertex lies on an intersection curve".
//!
//! # Tessellation
//!
//! cadrum's defaults (`deflection_linear = 0.004` relative, `deflection_angular = 0.5 rad` = 28.6°)
//! are too coarse for a displayed/interference-checked mesh (contract D9.1). Products use
//! [`occt_default_tessellation`], which keeps cadrum's linear deflection and tightens the angular
//! one to [`OCCT_DEFAULT_ANGULAR_DEFLECTION_RAD`] = 0.2 rad. Callers that need a different quality
//! (tests, offline export) go through [`mesh_with_tessellation`]; the trait method
//! [`crate::OcctKernel::solid_mesh`] is the product path.
//!
//! # Face / edge metadata (contract D9.2)
//!
//! The conversion lives in [`crate::metrics`] (`face_metadata_from` / `edge_metadata_from`) because
//! it is a metadata-to-contract concern rather than a mesh one. The two fields cadrum cannot
//! express are documented there and written as placeholders:
//!
//! * `provenance_feature` is always `""` — cadrum records a face-level `[post, src]` history, not
//!   the feature that produced a face.
//! * `is_inner_cavity` is always `false` — cadrum exposes no shell ownership at all.
//!
//! # Snapshot export (contract D9.1/D16)
//!
//! [`OcctKernel::export_snapshot`](crate::OcctKernel) fills every field it can derive from the
//! handle: mesh, faces, edges, volume/area/centroid/bbox and the watertight proxy. The
//! `volume_before_mm3` / `volume_delta_mm3` pair is **not** tracked by the OCCT handle table (it
//! only owns the shape), so this module writes the fresh-handle placeholder pair
//! `before = 0.0`, `delta = after - before`; `AutoKernel` (T5, contract D16 inference 3) owns the
//! real per-step record and overwrites both. `ghost_tool_mesh` / `healing_warning` are `None`: the
//! OCCT backend never keeps a tool body and never self-heals (contract D15.1).

use std::time::Instant;

use aether_contracts::{
    AccuracyContract, ConstructiveOpKind, ConstructiveStepSnapshot, EdgeMetadataContract, FaceMetadataContract,
    MaterialDensitySource, RepresentationHonesty, RepresentationKind, SourceSpanContract, TessellatedSolidContract,
    ToleranceReportContract, ToleranceSourceContract, DEFAULT_MATERIAL_DENSITY_KG_M3, OCCT_CONFUSION_TOL_MM,
};
use cadrum::{Mesh, Solid, Tessellation};

use crate::metrics::{edge_metadata_from, face_bboxes, face_metadata_from, solid_metrics};
use crate::topology::{EdgeIndex, FaceIndex};
use crate::OcctKernel;

/// Angular deflection (radians) used by the product path.
///
/// cadrum's own default is 0.5 rad = 28.6°, which visibly facetes a r = 6 mm fillet. Contract D9.1
/// recommends `<= 0.2 rad` (11.5°) for anything a user sees or that is checked for interference.
pub const OCCT_DEFAULT_ANGULAR_DEFLECTION_RAD: f64 = 0.2;

/// The tessellation the product path (`solid_mesh`, `export_snapshot`, metadata bboxes) uses.
///
/// Only the angular deflection is tightened; `deflection_linear` (0.004) and `relative_linear`
/// (`true`) stay cadrum's scale-independent defaults, as contract D9.1 asks.
pub fn occt_default_tessellation() -> Tessellation {
    Tessellation {
        deflection_angular: OCCT_DEFAULT_ANGULAR_DEFLECTION_RAD,
        ..Tessellation::default()
    }
}

/// Angular deflection (radians) of the chords behind `EdgeMetadataContract.length_mm` /
/// `midpoint_mm`.
///
/// cadrum has no `Edge::length()`, so those two fields are computed from an
/// `Edge::approximation_segments` polyline (contract D9.2). The summed chord length is short by
/// `(θ/2)²/6` relative for a segment angle θ: **0.167 %** for a full circle at the product
/// tessellation's 0.2 rad (measured on an r = 12 cylinder rim: 75.277 mm vs the exact 75.398 mm).
/// This tighter sampling is used **only** for the metadata estimate — the rendered mesh stays at
/// [`occt_default_tessellation`] — and brings the same rim to 0.010 % (measured 75.390 mm).
pub const EDGE_METADATA_ANGULAR_DEFLECTION_RAD: f64 = 0.05;

/// The tessellation used for the per-edge chord estimate (see
/// [`EDGE_METADATA_ANGULAR_DEFLECTION_RAD`]).
pub(crate) fn edge_metadata_tessellation() -> Tessellation {
    Tessellation {
        deflection_angular: EDGE_METADATA_ANGULAR_DEFLECTION_RAD,
        ..occt_default_tessellation()
    }
}

/// Tessellates `handle` with an explicit [`Tessellation`] and maps it onto the contract.
///
/// This is the testing/offline entry point: the trait method
/// [`GeometryKernelTrait::solid_mesh`](aether_contracts::GeometryKernelTrait::solid_mesh) takes no
/// tessellation parameter, so the product path always uses [`occt_default_tessellation`].
///
/// Errors instead of returning partially mapped data when cadrum's mesh is internally inconsistent
/// (index out of range, one face id per non-triangle, unknown face id) or when a mesh face id is
/// missing from the dense [`FaceIndex`] of the same handle version (contract D7.3).
pub fn mesh_with_tessellation(
    kernel: &OcctKernel,
    handle: u64,
    tessellation: Tessellation,
) -> Result<TessellatedSolidContract, String> {
    kernel.with_solid(handle, |solid| {
        let mesh = tessellate(solid, tessellation)?;
        let face_index = FaceIndex::from_solid(solid)?;
        let edge_index = EdgeIndex::from_solid(solid)?;
        contract_from_mesh(solid, &mesh, &face_index, &edge_index)
    })?
}

/// The product `solid_mesh`: cadrum meshing with [`occt_default_tessellation`].
pub(crate) fn solid_mesh(kernel: &OcctKernel, handle: u64) -> Result<TessellatedSolidContract, String> {
    mesh_with_tessellation(kernel, handle, occt_default_tessellation())
}

/// Per-face metadata for `handle` (contract D9.2).
///
/// The face bounding boxes are aggregated from a mesh of the same handle (contract D9.2 has no
/// per-face bbox API), so this call tessellates the body once with the product tessellation.
pub(crate) fn face_metadata(kernel: &OcctKernel, handle: u64) -> Result<Vec<FaceMetadataContract>, String> {
    kernel.with_solid(handle, |solid| {
        let mesh = tessellate(solid, occt_default_tessellation())?;
        let bboxes = face_bboxes(&mesh)?;
        let face_index = FaceIndex::from_solid(solid)?;
        face_metadata_from(solid, &face_index, &bboxes)
    })?
}

/// Per-edge metadata for `handle` (contract D9.2, dihedral/convexity via T4's two-sided probe).
pub(crate) fn edge_metadata(kernel: &OcctKernel, handle: u64) -> Result<Vec<EdgeMetadataContract>, String> {
    kernel.with_solid(handle, |solid| {
        let face_index = FaceIndex::from_solid(solid)?;
        let edge_index = EdgeIndex::from_solid(solid)?;
        edge_metadata_from(solid, &face_index, &edge_index)
    })?
}

/// `GeometryKernelTrait::export_snapshot` for OCCT handles.
///
/// All geometry fields come from the handle itself: metrics from
/// [`crate::metrics::solid_metrics`] (the same backend answers, contract D16 #16), the mesh and the
/// face/edge metadata from one tessellation of the same borrow, so `main_solid_mesh`,
/// `faces` and `edges` are guaranteed to describe the same version of the solid.
///
/// `volume_before_mm3` / `volume_delta_mm3` are the documented fresh-handle placeholders — the
/// handle table owns no per-step history and `AutoKernel`/T5 overwrites both (contract D16).
/// `ghost_tool_mesh` and `healing_warning` are `None` (no tool body is retained, no self-healing).
pub(crate) fn export_snapshot(
    kernel: &OcctKernel,
    handle: u64,
    step_index: usize,
    feature_name: &str,
    op_kind: ConstructiveOpKind,
    span: SourceSpanContract,
) -> Result<ConstructiveStepSnapshot, String> {
    let started = Instant::now();
    let metrics = solid_metrics(kernel, handle)?;
    let tessellation = occt_default_tessellation();
    let (main_solid_mesh, faces, edges) = kernel.with_solid(handle, |solid| -> Result<_, String> {
        let mesh = tessellate(solid, tessellation)?;
        let bboxes = face_bboxes(&mesh)?;
        let face_index = FaceIndex::from_solid(solid)?;
        let edge_index = EdgeIndex::from_solid(solid)?;
        let main_solid_mesh = contract_from_mesh(solid, &mesh, &face_index, &edge_index)?;
        let faces = face_metadata_from(solid, &face_index, &bboxes)?;
        let edges = edge_metadata_from(solid, &face_index, &edge_index)?;
        Ok((main_solid_mesh, faces, edges))
    })??;
    let execution_time_ms = started.elapsed().as_secs_f64() * 1000.0;

    let mut snapshot = ConstructiveStepSnapshot {
        step_index,
        feature_name: feature_name.to_string(),
        op_kind,
        source_span: span,
        // Documented placeholders: the OCCT handle table owns no per-step volume history
        // (`AutoKernel`/T5 supplies the real values, contract D16 inference 3). Keeping the pair
        // self-consistent mirrors what the analytic backend returns for a freshly created handle.
        volume_before_mm3: 0.0,
        volume_after_mm3: metrics.volume_mm3,
        volume_delta_mm3: metrics.volume_mm3,
        surface_area_mm2: metrics.surface_area_mm2,
        center_of_mass_mm: metrics.centroid_mm,
        bbox_min_mm: metrics.bbox_min_mm,
        bbox_max_mm: metrics.bbox_max_mm,
        is_watertight: metrics.is_watertight,
        execution_time_ms,
        main_solid_mesh,
        ghost_tool_mesh: None,
        faces,
        edges,
        healing_warning: None,
        // Filled by `set_mass_properties` below: the OCCT backend has real B-Rep second moments,
        // so the world-origin tensor becomes `Some` in kg·m² as soon as a density is assigned.
        density_kg_m3: None,
        mass_kg: None,
        inertia_world_origin_kg_m2: None,
        inertia_components_kg_m2: None,
        mass_property_accuracy: None,
        mass_property_note: None,
        density_source: None,
        // D-023 / contract D17: the OCCT backend produces a true B-Rep, so a clean result is an
        // exact `MANIFOLD_SOLID_BREP`. A *degraded* OCCT feature (a partially feasible fillet) is
        // joined onto this snapshot by `AutoKernel`, which owns the feature-warning channel.
        representation_honesty: Some(RepresentationHonesty::exact(
            RepresentationKind::ManifoldSolidBrep,
            AccuracyContract::exact(),
        )),
        // Contract v3.7 D20.1 / D20.4: an OCCT body's stated accuracy is `Precision::Confusion`
        // (1e-7 mm). Reported at body level only: the cadrum bridge exposes no per-entity
        // `BRep_Tool::Tolerance`, and inventing one would be a lie, so the note says so.
        tolerances: Some(occt_body_tolerance_report()),
    };
    // WP-D1 / M07: one place converts the backend's unit-density second moment into kg·m² at the
    // workspace material density (or reports the missing density/integrator explicitly).
    let (density_kg_m3, density_source) = match kernel.material_density() {
        Some(density) => (Some(density), MaterialDensitySource::Assigned),
        None => (
            Some(DEFAULT_MATERIAL_DENSITY_KG_M3),
            MaterialDensitySource::AssumedDefault,
        ),
    };
    snapshot.set_mass_properties(
        metrics.volume_mm3,
        metrics.inertia_world_origin_unit_density,
        density_kg_m3,
        density_source,
    );
    Ok(snapshot)
}

/// Runs cadrum's mesher on one solid and rejects parameters that would make it fail confusingly.
fn tessellate(solid: &Solid, tessellation: Tessellation) -> Result<Mesh, String> {
    if !tessellation.deflection_linear.is_finite() || tessellation.deflection_linear <= 0.0 {
        return Err(format!(
            "solid_mesh: deflection_linear must be finite and > 0, got {}",
            tessellation.deflection_linear
        ));
    }
    if !tessellation.deflection_angular.is_finite() || tessellation.deflection_angular <= 0.0 {
        return Err(format!(
            "solid_mesh: deflection_angular must be finite and > 0 (radians), got {}",
            tessellation.deflection_angular
        ));
    }
    Solid::mesh(std::iter::once(solid), tessellation)
        .map_err(|error| format!("solid_mesh: OCCT failed to tessellate this solid: {error}"))
}

/// Field-by-field `Mesh` → `TessellatedSolidContract` mapping (contract D9.1).
///
/// Every conversion is checked; nothing is silently truncated or dropped:
///
/// * `usize → u32` for indices;
/// * `u64` cadrum face id → dense [`FaceIndex`] `u32` (contract D7.3);
/// * `edge_polylines` is **not** taken from `Mesh.edges`: it is built from `Solid::iter_edge()` in
///   the cross-backend stride-7 layout, with the dense [`EdgeIndex`] id in the seventh slot
///   (see the module docs' `edge_polylines` section);
/// * one `dist_to_intersection` entry per vertex (`0.0` placeholder, see the module docs).
fn contract_from_mesh(
    solid: &Solid,
    mesh: &Mesh,
    face_index: &FaceIndex,
    edge_index: &EdgeIndex,
) -> Result<TessellatedSolidContract, String> {
    let vertex_count = mesh.vertices.len();
    if mesh.normals.len() != vertex_count {
        return Err(format!(
            "solid_mesh: Solid::mesh returned {vertex_count} vertices but {} normals",
            mesh.normals.len()
        ));
    }
    if !mesh.indices.len().is_multiple_of(3) {
        return Err(format!(
            "solid_mesh: Solid::mesh returned {} indices, which is not a triangle buffer",
            mesh.indices.len()
        ));
    }
    let triangle_count = mesh.indices.len() / 3;
    if mesh.face_ids.len() != triangle_count {
        return Err(format!(
            "solid_mesh: Solid::mesh returned {} face ids for {triangle_count} triangles",
            mesh.face_ids.len()
        ));
    }

    let mut positions: Vec<f32> = Vec::with_capacity(vertex_count * 3);
    let mut normals: Vec<f32> = Vec::with_capacity(vertex_count * 3);
    for (vertex, normal) in mesh.vertices.iter().zip(&mesh.normals) {
        positions.extend([vertex.x as f32, vertex.y as f32, vertex.z as f32]);
        normals.extend([normal.x as f32, normal.y as f32, normal.z as f32]);
    }

    let mut indices: Vec<u32> = Vec::with_capacity(mesh.indices.len());
    for &index in &mesh.indices {
        if index >= vertex_count {
            return Err(format!(
                "solid_mesh: Solid::mesh returned index {index} for only {vertex_count} vertices"
            ));
        }
        let dense = u32::try_from(index)
            .map_err(|_| format!("solid_mesh: vertex index {index} does not fit the contract's u32 id space"))?;
        indices.push(dense);
    }

    let mut triangle_face_ids: Vec<u32> = Vec::with_capacity(triangle_count);
    for &id in &mesh.face_ids {
        let dense = face_index.id_to_u32(id).ok_or_else(|| {
            format!(
                "solid_mesh: mesh face id {id:#x} is missing from the dense face index; the solid changed while it was being meshed (contract D7.3)"
            )
        })?;
        triangle_face_ids.push(dense);
    }

    // `edge_polylines` is **not** `Mesh.edges`: the contract's de-facto layout is stride-7 per edge
    // (start.xyz, end.xyz, dense edge id), shared by the analytic kernel, the contract's own
    // `DeterministicMockKernel` fixture and the workbench GUI parser. Contract D9.1's
    // "NaN separated" row is a contract erratum — see the module docs for the three sources and
    // `docs/evidence/T2m.log` §12 for the review finding. Curved edges carry only their endpoints,
    // exactly like the analytic backend (which never emits intermediate edge points).
    let mut edge_polylines: Vec<f32> = Vec::with_capacity(edge_index.len() * 7);
    for edge in solid.iter_edge() {
        let start = edge.start_point();
        let end = edge.end_point();
        if !start.is_finite() || !end.is_finite() {
            return Err(format!(
                "solid_mesh: edge {:#x} has a non-finite endpoint ({start:?} -> {end:?}), so its edge polyline cannot be emitted",
                edge.id()
            ));
        }
        let dense = edge_index.id_to_u32(edge.id()).ok_or_else(|| {
            format!(
                "solid_mesh: edge {:#x} is missing from the dense edge index; the solid changed while it was being meshed (contract D7.3)",
                edge.id()
            )
        })?;
        edge_polylines.extend([
            start.x as f32,
            start.y as f32,
            start.z as f32,
            end.x as f32,
            end.y as f32,
            end.z as f32,
            dense as f32,
        ]);
    }
    if edge_polylines.len() != edge_index.len() * 7 {
        return Err(format!(
            "solid_mesh: walked {} edges but the dense index holds {} (the solid changed during the call, contract D7.3)",
            edge_polylines.len() / 7,
            edge_index.len()
        ));
    }

    Ok(TessellatedSolidContract {
        positions,
        normals,
        // Contract D9.1 placeholder: cadrum has no "distance to the nearest intersection curve".
        // One entry per vertex, exactly like the analytic backend's buffer; all zero because this
        // backend cannot compute the field. Never read as geometry.
        dist_to_intersection: vec![0.0_f32; vertex_count],
        indices,
        triangle_face_ids,
        edge_polylines,
    })
}

/// The tolerance report an OCCT-owned body can honestly make (contract v3.7 D20.1 / D20.4).
///
/// `solid_tolerance_mm` is `Precision::Confusion()` — the OCCT modelling accuracy — and the
/// per-entity lists are **empty on purpose**: `cadrum` does not expose `BRep_Tool::Tolerance`, so a
/// per-face/edge number would have to be invented. The note names the limitation instead.
pub(crate) fn occt_body_tolerance_report() -> ToleranceReportContract {
    // `OCCT_CONFUSION_TOL_MM` is a compile-time constant that satisfies the contract's bounds
    // (0 < 1e-7 <= MAX_ENTITY_TOLERANCE_MM); asserting it at run time would be a constant assertion.
    ToleranceReportContract {
        solid_tolerance_mm: OCCT_CONFUSION_TOL_MM,
        max_entity_tolerance_mm: OCCT_CONFUSION_TOL_MM,
        tolerance_source: ToleranceSourceContract::OcctDefault,
        rule: format!("OCCT Precision::Confusion: {OCCT_CONFUSION_TOL_MM:.3e} mm, body level (contract v3.7 D20.4)"),
        face_tolerances: Vec::new(),
        edge_tolerances: Vec::new(),
        vertex_tolerances: Vec::new(),
        stored_topological_tolerance_mm: None,
        note: Some(
            "per-entity tolerances are unavailable on the OCCT backend: the cadrum bridge exposes no \
             BRep_Tool::Tolerance; the body-level Precision::Confusion value is reported instead of \
             inventing per-face numbers (contract v3.7 D20.4)"
                .to_string(),
        ),
    }
}
