use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, EdgeMetadataContract, FaceMetadataContract, GeometryKernelTrait,
    MaterialDensitySource, RepresentationHonesty, SelfHealingWarningContract, SemanticSelectorContract,
    SolidMetricsContract, SourceSpanContract, TessellatedSolidContract, DEFAULT_MATERIAL_DENSITY_KG_M3,
};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::Instant;

use crate::brep::{
    boolean_brep, extrude_polygon_brep, make_box_brep, make_cylinder_brep, tessellate_brep_solid, to_edge_metadata,
    to_face_metadata, BRepSolid,
};
use crate::exact_boolean::{boolean_exact_brep, extrude_polygon_exact};
use crate::exact_features::{
    loft_sections_brep, mirror_brep_solid, revolve_profile_brep, rotate_brep_solid, scale_brep_solid,
    sweep_profile_brep, translate_brep_solid,
};
use crate::exact_tessellator::{
    tessellate_exact_brep_to_solid, tessellate_exact_brep_with_facet_tolerance, FacetTolerance, FacetToleranceReport,
};
use crate::healing::{apply_chamfer_geometry, apply_fillet_with_self_healing_report, apply_shell_with_self_healing};
use crate::selector::evaluate_selector;
use crate::step_io::StepPart21Writer;
use crate::step_parser::StepPart21Parser;

#[derive(Debug, Clone)]
pub struct StoredSolidState {
    pub solid: BRepSolid,
    pub ghost: Option<BRepSolid>,
    pub volume_before_mm3: f64,
    pub execution_time_ms: f64,
    pub warning: Option<SelfHealingWarningContract>,
}

/// Pure-Rust Dual-Domain Exact B-Rep + BSP + SDF Hybrid Geometry Kernel implementing `GeometryKernelTrait`.
#[derive(Default)]
pub struct HybridGeometryKernel {
    next_handle: RwLock<u64>,
    solids: RwLock<HashMap<u64, Arc<StoredSolidState>>>,
    /// D17 (表示诚实): the representation-honesty record of the features that can degrade a result.
    ///
    /// The contract's snapshot structure deliberately does not carry the field yet (D17 freezes the
    /// integration point but does not add it in `aether-contracts`), so the kernel exposes it through
    /// [`HybridGeometryKernel::representation_honesty`] instead of silently dropping it.
    representation_honesty: RwLock<HashMap<u64, RepresentationHonesty>>,
    /// Workspace material density in kg/m³ (WP-D1 / M07). `None` = no material explicitly
    /// assigned: snapshots then use the documented default material (structural steel,
    /// 7850 kg/m³) and label it `density_source=assumed_default`.
    mass_density_kg_m3: RwLock<Option<f64>>,
    /// A07: chord (sagitta) tolerance the delivered tessellation must honour. Defaults to
    /// [`FacetTolerance::default`] (0.05 mm); a caller can tighten it to make the delivered
    /// mesh's divergence-integral volume agree with the analytic B-Rep volume (register A06).
    facet_tolerance: RwLock<FacetTolerance>,
    /// A07: what the last delivered tessellation of each handle actually achieved. The snapshot
    /// contract has no field for it (a contract change is a separate work package), so the kernel
    /// exposes it through [`HybridGeometryKernel::facet_tolerance_report`] instead of dropping it.
    facet_tolerance_reports: RwLock<HashMap<u64, FacetToleranceReport>>,
}

impl HybridGeometryKernel {
    pub fn new() -> Self {
        Self {
            next_handle: RwLock::new(1),
            solids: RwLock::new(HashMap::new()),
            representation_honesty: RwLock::new(HashMap::new()),
            mass_density_kg_m3: RwLock::new(None),
            facet_tolerance: RwLock::new(FacetTolerance::default()),
            facet_tolerance_reports: RwLock::new(HashMap::new()),
        }
    }

    /// A07: the chord (sagitta) tolerance currently requested for delivered tessellations.
    pub fn facet_tolerance(&self) -> FacetTolerance {
        *self.facet_tolerance.read().unwrap()
    }

    /// A07: make the chord tolerance configurable. Returns the previous value on success.
    ///
    /// The tolerance must be finite and strictly positive; the default is the documented
    /// [`FacetTolerance::default`] (0.05 mm). Tightening it makes the delivered mesh's
    /// divergence-integral volume converge onto the analytic B-Rep volume (register A06), at the
    /// cost of more triangles.
    pub fn set_facet_tolerance(&self, tolerance: FacetTolerance) -> Result<FacetTolerance, String> {
        if !tolerance.chord_tol_mm.is_finite() || tolerance.chord_tol_mm <= 0.0 {
            return Err(format!(
                "facet chord tolerance must be finite and > 0 mm, got {}",
                tolerance.chord_tol_mm
            ));
        }
        Ok(std::mem::replace(
            &mut *self.facet_tolerance.write().unwrap(),
            tolerance,
        ))
    }

    /// A07: the chord-tolerance report of the last mesh delivered for `handle`, when its solid
    /// carries an exact B-Rep (a mesh-only solid cannot state a chord bound).
    pub fn facet_tolerance_report(&self, handle: u64) -> Option<FacetToleranceReport> {
        self.facet_tolerance_reports.read().unwrap().get(&handle).cloned()
    }

    fn store_facet_tolerance_report(&self, handle: u64, report: FacetToleranceReport) {
        self.facet_tolerance_reports.write().unwrap().insert(handle, report);
    }

    /// A07/A06: the mesh handed to delivery consumers (snapshots, STL/3MF export, assembly).
    ///
    /// For a solid with an exact B-Rep this is the *tolerance-driven* tessellation of that B-Rep
    /// (and its measured report), never the historical internal mesh: the delivered triangles are
    /// then a representation of the analytic solid whose chord deviation is known. A mesh-only
    /// solid keeps its own triangles and reports no chord bound.
    fn delivery_tessellation(
        &self,
        solid: &crate::brep::BRepSolid,
    ) -> (TessellatedSolidContract, Option<FacetToleranceReport>) {
        match solid.exact_brep.as_ref() {
            Some(exact) => {
                let (tessellated, report) = tessellate_exact_brep_with_facet_tolerance(exact, self.facet_tolerance());
                (crate::brep::tessellate_brep_solid(&tessellated), Some(report))
            }
            None => (crate::brep::tessellate_brep_solid(solid), None),
        }
    }

    /// D17: the representation-honesty record produced together with `handle`, when the operation that
    /// produced it has one to report. `None` means "this feature does not degrade the representation".
    pub fn representation_honesty(&self, handle: u64) -> Option<RepresentationHonesty> {
        self.representation_honesty.read().unwrap().get(&handle).cloned()
    }

    fn store_representation_honesty(&self, handle: u64, honesty: RepresentationHonesty) {
        self.representation_honesty.write().unwrap().insert(handle, honesty);
    }

    /// D17: export `handle` to STEP and return the representation honesty of *that export*.
    ///
    /// The trait's `write_step` can only return bytes (it has no channel for the five fields), so the
    /// honest variant lives here: a `FACETED_BREP` fallback is reported as `degraded: true` with the
    /// reason instead of looking like a normal export (register S06/A07).
    pub fn write_step_with_honesty(&self, handle: u64) -> Result<(Vec<u8>, RepresentationHonesty), String> {
        let st = self.get_solid(handle)?;
        let mut writer = StepPart21Writer::new(true);
        let export = writer.compile_brep_solid_to_stp_with_honesty(&st.solid);
        Ok((export.text.into_bytes(), export.honesty))
    }

    pub fn alloc_solid(&self, state: StoredSolidState) -> u64 {
        let mut h_guard = self.next_handle.write().unwrap();
        let h = *h_guard;
        *h_guard += 1;
        drop(h_guard);
        self.solids.write().unwrap().insert(h, Arc::new(state));
        h
    }

    pub fn get_solid(&self, handle: u64) -> Result<Arc<StoredSolidState>, String> {
        self.solids
            .read()
            .unwrap()
            .get(&handle)
            .cloned()
            .ok_or_else(|| format!("Invalid solid handle {}", handle))
    }

    pub fn revolve_profile(
        &self,
        profile_rz: &[[f64; 2]],
        axis_origin: [f64; 3],
        axis_dir: [f64; 3],
        angle_deg: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let solid = revolve_profile_brep(profile_rz, axis_origin, axis_dir, angle_deg, feature_tag)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    pub fn sweep_profile(
        &self,
        profile_2d: &[[f64; 2]],
        path_3d: &[[f64; 3]],
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let solid = sweep_profile_brep(profile_2d, path_3d, feature_tag)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    pub fn loft_sections(&self, sections: &[Vec<[f64; 3]>], feature_tag: &str) -> Result<u64, String> {
        let t0 = Instant::now();
        let solid = loft_sections_brep(sections, feature_tag)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    pub fn mirror_solid(
        &self,
        base_handle: u64,
        plane_origin: [f64; 3],
        plane_normal: [f64; 3],
        merge_union: bool,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let base = self.get_solid(base_handle)?;
        let mirrored = mirror_brep_solid(&base.solid, plane_origin, plane_normal, feature_tag);
        let solid = if merge_union {
            let (u, _) = boolean_brep(&base.solid, &mirrored, ConstructiveOpKind::BooleanUnion, feature_tag)?;
            u
        } else {
            mirrored
        };
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: base.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    pub fn translate_solid(&self, base_handle: u64, delta: [f64; 3], feature_tag: &str) -> Result<u64, String> {
        // WP-K6 (D-017 Q4 / action 4): a non-finite delta would propagate NaN into every vertex
        // and still report success. Refuse it before the B-Rep is touched, matching the OCCT
        // backend's `translate_solid` guard.
        if !delta.iter().all(|c| c.is_finite()) {
            return Err(format!(
                "translate_solid: delta must be finite, got {delta:?}; a NaN/infinite translation \
                 would produce NaN geometry while reporting success"
            ));
        }
        let t0 = Instant::now();
        let base = self.get_solid(base_handle)?;
        let moved = translate_brep_solid(&base.solid, delta, feature_tag);
        Ok(self.alloc_solid(StoredSolidState {
            solid: moved,
            ghost: None,
            volume_before_mm3: base.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    /// Rotate about `axis` through the world origin by `angle_deg` degrees (contract v3.2, D11 #21).
    ///
    /// The rotation is a proper isometry: volume is preserved and the analytical B-Rep survives.
    pub fn rotate_solid(
        &self,
        base_handle: u64,
        axis: [f64; 3],
        angle_deg: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let base = self.get_solid(base_handle)?;
        let rotated = rotate_brep_solid(&base.solid, axis, angle_deg, feature_tag)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid: rotated,
            ghost: None,
            volume_before_mm3: base.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    /// Uniformly scale about the world origin by `factor` (contract v3.2, D11 #22).
    pub fn scale_solid(&self, base_handle: u64, factor: f64, feature_tag: &str) -> Result<u64, String> {
        let t0 = Instant::now();
        let base = self.get_solid(base_handle)?;
        let scaled = scale_brep_solid(&base.solid, factor, feature_tag)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid: scaled,
            ghost: None,
            volume_before_mm3: base.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }
}

impl GeometryKernelTrait for HybridGeometryKernel {
    fn create_box(&self, dx: f64, dy: f64, dz: f64, feature_tag: &str) -> Result<u64, String> {
        // S15: a non-positive extent would build a degenerate or negative-volume solid.
        // `make_box_brep` is infallible, so the guard belongs here, on the public trait
        // entry point that every direct kernel caller goes through.
        if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() || dx <= 0.0 || dy <= 0.0 || dz <= 0.0 {
            return Err(format!(
                "create_box: extents must be finite and positive, got ({dx}, {dy}, {dz}); \
                 a non-positive extent would build a degenerate or negative-volume solid"
            ));
        }
        let t0 = Instant::now();
        let solid = make_box_brep(dx, dy, dz, feature_tag);
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn create_cylinder(
        &self,
        radius: f64,
        height: f64,
        center: [f64; 3],
        axis: [f64; 3],
        feature_tag: &str,
    ) -> Result<u64, String> {
        // S15: a non-positive radius/height would build a degenerate or negative-volume solid.
        // The OCCT backend documents a signed height there (negative = shaft points the other way),
        // but the analytic backend has no such direction convention: `make_cylinder_brep` with a
        // negative height produced a watertight solid whose signed volume is negative (silent
        // wrong part). It is therefore refused here, consistently with `create_box`. DSL callers
        // are additionally guarded by the evaluator's `positive_dimension` check.
        if !radius.is_finite() || radius <= 0.0 {
            return Err(format!(
                "create_cylinder: radius must be a finite positive dimension, got {radius}"
            ));
        }
        if !height.is_finite() || height <= 0.0 {
            return Err(format!(
                "create_cylinder: height must be a finite positive dimension, got {height}; \
                 the analytic backend has no reverse-direction convention, so a negative height \
                 would build a negative-volume solid"
            ));
        }
        if !center.iter().all(|c| c.is_finite()) || !axis.iter().all(|c| c.is_finite()) {
            return Err(format!(
                "create_cylinder: centre {center:?} / axis {axis:?} must be finite"
            ));
        }
        let t0 = Instant::now();
        let solid = make_cylinder_brep(radius, height, center, axis, feature_tag);
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn extrude_polygon(
        &self,
        pts_2d: &[[f64; 2]],
        plane_origin: [f64; 3],
        plane_normal: [f64; 3],
        distance: f64,
        draft_deg: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        // S15: a zero/negative extrusion distance would build an inverted or empty solid.
        if !distance.is_finite() || distance <= 0.0 {
            return Err(format!(
                "extrude_polygon: distance must be a finite positive dimension, got {distance}"
            ));
        }
        let t0 = Instant::now();
        let mut solid = extrude_polygon_brep(pts_2d, plane_origin, plane_normal, distance, draft_deg, feature_tag)?;
        if let Ok(exact) = extrude_polygon_exact(pts_2d, plane_origin, plane_normal, distance, draft_deg, feature_tag) {
            solid.exact_brep = Some(exact);
        }
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn boolean_op(
        &self,
        base_handle: u64,
        tool_handle: u64,
        op: ConstructiveOpKind,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let base_st = self.get_solid(base_handle)?;
        let tool_st = self.get_solid(tool_handle)?;

        // Try Exact Dual-Domain B-Rep Boolean first so analytical surfaces & PCurve loops survive!
        let exact_attempt = match (&base_st.solid.exact_brep, &tool_st.solid.exact_brep) {
            (Some(ea), Some(eb)) => boolean_exact_brep(ea, eb, op, feature_tag).ok(),
            _ => None,
        };

        let (solid, ghost) = if let Some((exact_res, exact_ghost)) = exact_attempt {
            let exact_solid = tessellate_exact_brep_to_solid(&exact_res);
            if exact_solid.is_watertight && exact_solid.volume_mm3 > 1e-6 {
                let ghost_solid = exact_ghost.map(|eg| tessellate_exact_brep_to_solid(&eg));
                (exact_solid, ghost_solid)
            } else {
                boolean_brep(&base_st.solid, &tool_st.solid, op, feature_tag)?
            }
        } else {
            boolean_brep(&base_st.solid, &tool_st.solid, op, feature_tag)?
        };

        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost,
            volume_before_mm3: base_st.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn apply_fillet(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        radius_mm: f64,
        feature_tag: &str,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
        let t0 = Instant::now();
        let base_st = self.get_solid(base_handle)?;
        let (solid, report) = apply_fillet_with_self_healing_report(&base_st.solid, selector, radius_mm, feature_tag)?;
        let h = self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: base_st.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: report.warning.clone(),
        });
        // D17: the fillet result is a faceted approximation of the rolling-ball arc and may carry a
        // reduced radius; that record travels with the handle instead of being dropped.
        self.store_representation_honesty(h, report.honesty.clone());
        Ok((h, report.warning))
    }

    fn apply_chamfer(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        distance_mm: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let base_st = self.get_solid(base_handle)?;
        let solid = apply_chamfer_geometry(&base_st.solid, selector, distance_mm, feature_tag)?;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: base_st.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn revolve_profile(
        &self,
        profile_rz: &[[f64; 2]],
        axis_origin: [f64; 3],
        axis_dir: [f64; 3],
        angle_deg: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        HybridGeometryKernel::revolve_profile(self, profile_rz, axis_origin, axis_dir, angle_deg, feature_tag)
    }

    fn sweep_profile(&self, profile_2d: &[[f64; 2]], path_3d: &[[f64; 3]], feature_tag: &str) -> Result<u64, String> {
        HybridGeometryKernel::sweep_profile(self, profile_2d, path_3d, feature_tag)
    }

    fn loft_sections(&self, sections: &[Vec<[f64; 3]>], feature_tag: &str) -> Result<u64, String> {
        HybridGeometryKernel::loft_sections(self, sections, feature_tag)
    }

    fn mirror_solid(
        &self,
        base_handle: u64,
        plane_origin: [f64; 3],
        plane_normal: [f64; 3],
        merge_union: bool,
        feature_tag: &str,
    ) -> Result<u64, String> {
        HybridGeometryKernel::mirror_solid(self, base_handle, plane_origin, plane_normal, merge_union, feature_tag)
    }

    fn translate_solid(&self, base_handle: u64, delta: [f64; 3], feature_tag: &str) -> Result<u64, String> {
        HybridGeometryKernel::translate_solid(self, base_handle, delta, feature_tag)
    }

    fn rotate_solid(&self, base_handle: u64, axis: [f64; 3], angle_deg: f64, feature_tag: &str) -> Result<u64, String> {
        HybridGeometryKernel::rotate_solid(self, base_handle, axis, angle_deg, feature_tag)
    }

    fn scale_solid(&self, base_handle: u64, factor: f64, feature_tag: &str) -> Result<u64, String> {
        HybridGeometryKernel::scale_solid(self, base_handle, factor, feature_tag)
    }

    fn apply_shell(
        &self,
        base_handle: u64,
        open_faces: &SemanticSelectorContract,
        thickness_mm: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let t0 = Instant::now();
        let base_st = self.get_solid(base_handle)?;
        let mut solid = apply_shell_with_self_healing(&base_st.solid, open_faces, thickness_mm, feature_tag)?;
        // The shell is currently produced as a mesh: `apply_shell_with_self_healing` never emits an
        // `ExactManifoldSolidBRep`, so any `exact_brep` on this solid would be the *parent's* pre-shell
        // B-Rep, i.e. the un-hollowed block. Inheriting it here made STEP export write the original
        // solid (a 100x80x50 box shelled 2 mm measured 400,000 mm^3 after export vs 49,792 mm^3 in
        // memory, still labelled MANIFOLD_SOLID_BREP). Declaring no analytic B-Rep is the honest
        // outcome: the STEP writer then emits FACETED_BREP + POLY_LOOP for the real shelled mesh.
        // When analytic offset shelling learns to emit an ExactManifoldSolidBRep, set it here instead.
        solid.exact_brep = None;
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: base_st.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }

    fn query_selector(&self, handle: u64, selector: &SemanticSelectorContract) -> Result<Vec<u32>, String> {
        let st = self.get_solid(handle)?;
        evaluate_selector(&st.solid, selector)
    }

    fn export_snapshot(
        &self,
        handle: u64,
        step_index: usize,
        feature_name: &str,
        op_kind: ConstructiveOpKind,
        span: SourceSpanContract,
    ) -> Result<ConstructiveStepSnapshot, String> {
        let st = self.get_solid(handle)?;
        // A07/A06: deliver the tolerance-driven tessellation of the exact B-Rep (when there is
        // one) and keep its measured chord/volume report on the handle. The ghost/tool body is
        // never delivered as a part, so it keeps the internal mesh.
        let (main_mesh, facet_report) = self.delivery_tessellation(&st.solid);
        if let Some(report) = facet_report {
            self.store_facet_tolerance_report(handle, report);
        }
        let ghost_mesh = st.ghost.as_ref().map(tessellate_brep_solid);
        let faces = to_face_metadata(&st.solid.faces);
        let edges = to_edge_metadata(&st.solid.edges);

        let mut snapshot = ConstructiveStepSnapshot {
            step_index,
            feature_name: feature_name.to_string(),
            op_kind,
            source_span: span,
            volume_before_mm3: st.volume_before_mm3,
            volume_after_mm3: st.solid.volume_mm3,
            volume_delta_mm3: st.solid.volume_mm3 - st.volume_before_mm3,
            surface_area_mm2: st.solid.surface_area_mm2,
            center_of_mass_mm: st.solid.center_of_mass,
            bbox_min_mm: st.solid.bbox_min,
            bbox_max_mm: st.solid.bbox_max,
            is_watertight: st.solid.is_watertight,
            execution_time_ms: st.execution_time_ms,
            main_solid_mesh: main_mesh,
            ghost_tool_mesh: ghost_mesh,
            faces,
            edges,
            healing_warning: st.warning.clone(),
            // Filled by `set_mass_properties` below: the analytic kernel has *no* second-moment
            // integrator, so its inertia is always `None` + an explicit reason (contract D5),
            // while its closed-form volume gives an exact mass as soon as a density is assigned.
            density_kg_m3: None,
            mass_kg: None,
            inertia_world_origin_kg_m2: None,
            inertia_components_kg_m2: None,
            mass_property_accuracy: None,
            mass_property_note: None,
            density_source: None,
        };
        // WP-D1 / M07: an explicitly assigned density is used as-is; with no assignment the
        // documented default material (structural steel) is used and labelled as an assumption.
        let (density_kg_m3, density_source) = match self.mass_density_kg_m3() {
            Some(density) => (Some(density), MaterialDensitySource::Assigned),
            None => (
                Some(DEFAULT_MATERIAL_DENSITY_KG_M3),
                MaterialDensitySource::AssumedDefault,
            ),
        };
        snapshot.set_mass_properties(st.solid.volume_mm3, None, density_kg_m3, density_source);
        Ok(snapshot)
    }

    fn set_mass_density_kg_m3(&self, density_kg_m3: Option<f64>) -> Result<(), String> {
        if let Some(density) = density_kg_m3 {
            if !density.is_finite() || density <= 0.0 {
                return Err(format!("mass density must be finite and > 0 kg/m³, got {density}"));
            }
        }
        *self.mass_density_kg_m3.write().unwrap() = density_kg_m3;
        Ok(())
    }

    fn mass_density_kg_m3(&self) -> Option<f64> {
        *self.mass_density_kg_m3.read().unwrap()
    }

    fn solid_metrics(&self, handle: u64) -> Result<SolidMetricsContract, String> {
        let st = self.get_solid(handle)?;
        let solid = &st.solid;
        Ok(SolidMetricsContract {
            volume_mm3: solid.volume_mm3,
            surface_area_mm2: solid.surface_area_mm2,
            centroid_mm: solid.center_of_mass,
            bbox_min_mm: solid.bbox_min,
            bbox_max_mm: solid.bbox_max,
            // The analytic kernel has no mass-property integrator. Contract D5: `None` means
            // "this backend does not provide inertia"; never substitute an all-zero matrix.
            // Ask the OCCT backend when inertia is required.
            inertia_world_origin_unit_density: None,
            is_watertight: solid.is_watertight,
        })
    }

    fn solid_mesh(&self, handle: u64) -> Result<TessellatedSolidContract, String> {
        let st = self.get_solid(handle)?;
        let (mesh, facet_report) = self.delivery_tessellation(&st.solid);
        if let Some(report) = facet_report {
            self.store_facet_tolerance_report(handle, report);
        }
        Ok(mesh)
    }

    fn face_metadata(&self, handle: u64) -> Result<Vec<FaceMetadataContract>, String> {
        let st = self.get_solid(handle)?;
        Ok(to_face_metadata(&st.solid.faces))
    }

    fn edge_metadata(&self, handle: u64) -> Result<Vec<EdgeMetadataContract>, String> {
        let st = self.get_solid(handle)?;
        Ok(to_edge_metadata(&st.solid.edges))
    }

    fn write_step(&self, handle: u64) -> Result<Vec<u8>, String> {
        let st = self.get_solid(handle)?;
        let stp_text = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&st.solid);
        Ok(stp_text.into_bytes())
    }

    fn read_step(&self, bytes: &[u8]) -> Result<u64, String> {
        let t0 = Instant::now();
        let text =
            std::str::from_utf8(bytes).map_err(|e| format!("read_step: the STEP payload is not valid UTF-8: {e}"))?;
        let exact = StepPart21Parser::parse_stp_to_solid(text)?;
        let solid = tessellate_exact_brep_to_solid(&exact);
        // Contract D9 decision 3: the analytic parser returns a *silently empty* solid for
        // geometry it cannot reconstruct (every CADRUM-written STEP lands here with volume 0 and
        // no faces). Refuse that instead of reporting a successful import.
        if solid.volume_mm3 <= 0.0 || solid.faces.is_empty() {
            return Err(format!(
                "read_step: the analytic parser produced an empty solid (volume_mm3={}, faces={}); \
                 refusing to report a successful import (contract D9 decision 3)",
                solid.volume_mm3,
                solid.faces.len()
            ));
        }
        Ok(self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: 0.0,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: None,
        }))
    }
}
