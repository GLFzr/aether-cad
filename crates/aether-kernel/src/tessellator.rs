use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, EdgeMetadataContract, FaceMetadataContract, GeometryKernelTrait,
    SelfHealingWarningContract, SemanticSelectorContract, SolidMetricsContract, SourceSpanContract,
    TessellatedSolidContract,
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
    loft_sections_brep, mirror_brep_solid, revolve_profile_brep, sweep_profile_brep, translate_brep_solid,
};
use crate::exact_tessellator::tessellate_exact_brep_to_solid;
use crate::healing::{apply_chamfer_geometry, apply_fillet_with_self_healing, apply_shell_with_self_healing};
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

// ---------------------------------------------------------------------------
// S02/S15: reject degenerate bodies at the construction / boolean boundary.
//
// Before this gate the kernel answered every one of these with an Ok handle, and the STEP writer
// turned the worst ones into small but legal-looking files (the audited 1,801 B empty
// `FACETED_BREP`): a box with `dx = 0` / `dx = -10` (volume 0 / −1000), a zero-radius cylinder
// (0 faces), an extrusion with a negative distance (volume −4000), a self-intersecting profile
// (volume 0), and a boolean whose result is empty or a zero-gap contact. The rule enforced here:
// **a body with no enclosed positive finite volume is not a body** — refuse with the offending
// parameter, edge index and coordinates instead of handing the caller a body-shaped lie.
// ---------------------------------------------------------------------------

/// Smallest enclosed volume (mm³) this kernel will still call a body. Deliberately far below any
/// real part (a 0.01 mm cube is 1e-6 mm³) and far above boolean round-off.
const MIN_SOLID_VOLUME_MM3: f64 = 1e-9;

/// Reject a non-finite or non-positive dimension at the construction layer.
fn require_positive_dimension(stage: &str, feature_tag: &str, name: &str, value: f64) -> Result<(), String> {
    if !value.is_finite() {
        return Err(format!("{stage}('{feature_tag}'): {name} must be finite, got {value}"));
    }
    if value <= 0.0 {
        return Err(format!(
            "{stage}('{feature_tag}'): {name} must be positive, got {value}; a zero or negative \
             dimension cannot define a solid"
        ));
    }
    Ok(())
}

/// Segment–segment intersection in the profile plane; `Some(point)` when the two closed segments
/// meet or cross (endpoints included).
fn profile_segments_intersection(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> Option<[f64; 2]> {
    let r = [b[0] - a[0], b[1] - a[1]];
    let s = [d[0] - c[0], d[1] - c[1]];
    let denom = r[0] * s[1] - r[1] * s[0];
    if denom.abs() <= 1e-12 {
        // Parallel/collinear: a non-adjacent collinear overlap is reported separately as a
        // coincident-vertex/pinched profile, never silently accepted.
        return None;
    }
    let ac = [c[0] - a[0], c[1] - a[1]];
    let t = (ac[0] * s[1] - ac[1] * s[0]) / denom;
    let u = (ac[0] * r[1] - ac[1] * r[0]) / denom;
    const TOUCH_EPS: f64 = 1e-9;
    if (-TOUCH_EPS..=1.0 + TOUCH_EPS).contains(&t) && (-TOUCH_EPS..=1.0 + TOUCH_EPS).contains(&u) {
        Some([a[0] + t * r[0], a[1] + t * r[1]])
    } else {
        None
    }
}

/// Validate a closed 2-D profile before it becomes an extrusion/revolve:
/// at least 3 finite vertices, every edge has length > 0, non-zero enclosed area, no coincident
/// non-adjacent vertices and no self-intersection. Errors name the edge/vertex indices and the
/// position so the caller can point at the offending sketch geometry.
fn validate_profile_2d(stage: &str, feature_tag: &str, pts: &[[f64; 2]]) -> Result<(), String> {
    let n = pts.len();
    if n < 3 {
        return Err(format!(
            "{stage}('{feature_tag}'): a profile needs at least 3 vertices, got {n}; a 0/1/2-point \
             profile has no area"
        ));
    }
    for (i, p) in pts.iter().enumerate() {
        if !p[0].is_finite() || !p[1].is_finite() {
            return Err(format!(
                "{stage}('{feature_tag}'): profile vertex {i} is not finite: [{}, {}]",
                p[0], p[1]
            ));
        }
    }
    // Zero-length edges (duplicate consecutive vertices) — a degenerate edge.
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (pts[i], pts[j]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        if dx * dx + dy * dy <= 1e-18 {
            return Err(format!(
                "{stage}('{feature_tag}'): degenerate edge {i} (vertex {i} -> vertex {j}) has zero \
                 length at [{:.6}, {:.6}]; consecutive profile vertices must be distinct",
                a[0], a[1]
            ));
        }
    }
    // Coincident non-adjacent vertices (pinched profile): the loop revisits a point.
    for i in 0..n {
        for j in (i + 1)..n {
            let adjacent = j == i + 1 || (i == 0 && j + 1 == n);
            if adjacent {
                continue;
            }
            let (a, b) = (pts[i], pts[j]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            if dx * dx + dy * dy <= 1e-18 {
                return Err(format!(
                    "{stage}('{feature_tag}'): coincident vertices {i} and {j} at [{:.6}, {:.6}]; a \
                     pinched profile is not a valid closed loop",
                    a[0], a[1]
                ));
            }
        }
    }
    // Self-intersection: reported before the area test so a bow-tie profile names its crossing
    // edges instead of only saying "zero area" (a bow-tie's two lobes cancel exactly).
    for i in 0..n {
        let i2 = (i + 1) % n;
        for j in (i + 1)..n {
            let adjacent = j == i + 1 || (i == 0 && j + 1 == n);
            if adjacent {
                continue;
            }
            let j2 = (j + 1) % n;
            if let Some(hit) = profile_segments_intersection(pts[i], pts[i2], pts[j], pts[j2]) {
                return Err(format!(
                    "{stage}('{feature_tag}'): self-intersecting profile: edge {i} (vertex {i} -> \
                     vertex {i2}) crosses edge {j} (vertex {j} -> vertex {j2}) at [{:.6}, {:.6}]",
                    hit[0], hit[1]
                ));
            }
        }
    }
    // Zero enclosed area (all vertices collinear or the orientation cancels).
    let mut twice_area = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        twice_area += pts[i][0] * pts[j][1] - pts[j][0] * pts[i][1];
    }
    if (twice_area * 0.5).abs() <= 1e-9 {
        return Err(format!(
            "{stage}('{feature_tag}'): the profile encloses zero area; a collinear/degenerate \
             profile cannot become a solid"
        ));
    }
    Ok(())
}

/// Validate a freshly-built solid before it gets a handle: it must enclose a positive, finite
/// volume and carry at least one triangulable face.
fn validate_constructed_solid(stage: &str, feature_tag: &str, solid: &BRepSolid) -> Result<(), String> {
    let triangles: usize = solid.faces.iter().map(|f| f.triangles.len()).sum();
    if solid.faces.is_empty() || solid.vertices.is_empty() || triangles == 0 {
        return Err(format!(
            "{stage}('{feature_tag}'): construction produced an empty solid (vertices={}, \
             faces={}, triangles={}); refusing to return an empty body as a successful build",
            solid.vertices.len(),
            solid.faces.len(),
            triangles
        ));
    }
    if !solid.volume_mm3.is_finite() || solid.volume_mm3 <= MIN_SOLID_VOLUME_MM3 {
        return Err(format!(
            "{stage}('{feature_tag}'): construction produced a non-positive enclosed volume \
             (volume_mm3={:.6e}, faces={}); a body with no enclosed material is not a solid",
            solid.volume_mm3,
            solid.faces.len()
        ));
    }
    Ok(())
}

/// Validate a boolean result: an empty set, a zero-gap contact, a consumed base and a zero/negative
/// volume are refusals, not successful bodies.
fn validate_boolean_result(
    op: ConstructiveOpKind,
    feature_tag: &str,
    solid: &BRepSolid,
    base_volume_mm3: f64,
    tool_volume_mm3: f64,
) -> Result<(), String> {
    let op_name = match op {
        ConstructiveOpKind::BooleanSubtract => "boolean_subtract",
        ConstructiveOpKind::BooleanUnion => "boolean_union",
        ConstructiveOpKind::BooleanIntersect => "boolean_intersect",
        _ => return Ok(()), // only the three CSG booleans are validated here
    };
    let triangles: usize = solid.faces.iter().map(|f| f.triangles.len()).sum();
    if solid.faces.is_empty() || solid.vertices.is_empty() || triangles == 0 {
        let why = match op {
            ConstructiveOpKind::BooleanIntersect => {
                "the operands do not overlap as bodies (disjoint, or touching with a zero-gap \
                 contact so the intersection encloses no volume); an empty intersection is not a body"
            }
            ConstructiveOpKind::BooleanSubtract => {
                "the tool removed the entire base solid, leaving no body; refusing to report an \
                 empty result as a successful cut"
            }
            _ => "both operands were empty, so the union encloses no volume",
        };
        return Err(format!(
            "{op_name}('{feature_tag}') produced an empty solid: {why} (base volume {base_volume_mm3:.6} \
             mm^3, tool volume {tool_volume_mm3:.6} mm^3)"
        ));
    }
    if !solid.volume_mm3.is_finite() {
        return Err(format!(
            "{op_name}('{feature_tag}') produced a non-finite volume ({} mm^3); the boolean result is \
             corrupt",
            solid.volume_mm3
        ));
    }
    if solid.volume_mm3.abs() <= MIN_SOLID_VOLUME_MM3 {
        return Err(format!(
            "{op_name}('{feature_tag}') produced a zero-volume solid (volume_mm3={:.6e}, faces={}): \
             the operands only touch (zero gap) or the tool consumed the base; an empty result is \
             not a body",
            solid.volume_mm3,
            solid.faces.len()
        ));
    }
    if solid.volume_mm3 < 0.0 {
        return Err(format!(
            "{op_name}('{feature_tag}') produced a negative-volume solid (volume_mm3={}); the result \
             orientation/topology is invalid and cannot be reported as a body",
            solid.volume_mm3
        ));
    }
    Ok(())
}

/// Pure-Rust Dual-Domain Exact B-Rep + BSP + SDF Hybrid Geometry Kernel implementing `GeometryKernelTrait`.
#[derive(Default)]
pub struct HybridGeometryKernel {
    next_handle: RwLock<u64>,
    solids: RwLock<HashMap<u64, Arc<StoredSolidState>>>,
}

impl HybridGeometryKernel {
    pub fn new() -> Self {
        Self {
            next_handle: RwLock::new(1),
            solids: RwLock::new(HashMap::new()),
        }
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
        // S15: `angle = 0` used to produce a single-face "solid" (volume 0) and a negative radial
        // coordinate inverted the body. A revolution needs a positive sweep angle and profiles that
        // do not cross the axis into negative radius.
        if !angle_deg.is_finite() || angle_deg <= 0.0 {
            return Err(format!(
                "revolve('{feature_tag}'): angle must be positive and finite, got {angle_deg}"
            ));
        }
        if angle_deg > 360.0 {
            return Err(format!(
                "revolve('{feature_tag}'): angle must be <= 360 deg, got {angle_deg}"
            ));
        }
        if profile_rz.len() < 2 {
            return Err(format!(
                "revolve('{feature_tag}'): a profile needs at least 2 (radius, height) points, got {}",
                profile_rz.len()
            ));
        }
        for (i, p) in profile_rz.iter().enumerate() {
            if !p[0].is_finite() || !p[1].is_finite() {
                return Err(format!(
                    "revolve('{feature_tag}'): profile point {i} is not finite: [{}, {}]",
                    p[0], p[1]
                ));
            }
            if p[0] < 0.0 {
                return Err(format!(
                    "revolve('{feature_tag}'): profile point {i} has negative radius {} at height {}; \
                     a profile crossing the axis is not a valid solid of revolution",
                    p[0], p[1]
                ));
            }
        }
        let t0 = Instant::now();
        let solid = revolve_profile_brep(profile_rz, axis_origin, axis_dir, angle_deg, feature_tag)?;
        validate_constructed_solid("revolve", feature_tag, &solid)?;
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
}

impl GeometryKernelTrait for HybridGeometryKernel {
    fn create_box(&self, dx: f64, dy: f64, dz: f64, feature_tag: &str) -> Result<u64, String> {
        // S15: a zero/negative box dimension used to build a body with volume 0 or −1000 that the
        // STEP writer still called MANIFOLD_SOLID_BREP. Reject it at the construction layer.
        require_positive_dimension("box", feature_tag, "dx", dx)?;
        require_positive_dimension("box", feature_tag, "dy", dy)?;
        require_positive_dimension("box", feature_tag, "dz", dz)?;
        let t0 = Instant::now();
        let solid = make_box_brep(dx, dy, dz, feature_tag);
        validate_constructed_solid("box", feature_tag, &solid)?;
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
        // S15: radius 0 used to produce a 0-face "solid"; negative height inverted it (volume
        // −3128.69). Both are refusals, not bodies.
        require_positive_dimension("cylinder", feature_tag, "radius", radius)?;
        require_positive_dimension("cylinder", feature_tag, "height", height)?;
        let t0 = Instant::now();
        let solid = make_cylinder_brep(radius, height, center, axis, feature_tag);
        validate_constructed_solid("cylinder", feature_tag, &solid)?;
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
        // S15: a negative distance inverted the prism (volume −4000) and a self-intersecting
        // profile became a 0-volume "solid" that still exported as MANIFOLD_SOLID_BREP. The
        // profile gate names the degenerate edge / crossing edges and their positions.
        if !distance.is_finite() {
            return Err(format!(
                "extrude('{feature_tag}'): distance must be finite, got {distance}"
            ));
        }
        if distance <= 0.0 {
            return Err(format!(
                "extrude('{feature_tag}'): distance must be positive, got {distance}; a zero or \
                 negative extrusion height cannot define a solid"
            ));
        }
        if !draft_deg.is_finite() || draft_deg.abs() >= 89.0 {
            return Err(format!(
                "extrude('{feature_tag}'): draft must be finite and |draft| < 89 deg, got {draft_deg}"
            ));
        }
        validate_profile_2d("extrude", feature_tag, pts_2d)?;
        let t0 = Instant::now();
        let mut solid = extrude_polygon_brep(pts_2d, plane_origin, plane_normal, distance, draft_deg, feature_tag)?;
        validate_constructed_solid("extrude", feature_tag, &solid)?;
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

        // S02: an empty boolean result (disjoint operands, a zero-gap/tangent contact, or a tool
        // that consumed the base) used to be returned as a handle, exported as a 1,801 B "legal"
        // FACETED STEP and answered with HTTP 200 — indistinguishable from "no interference".
        // Refuse it here, before the empty body can enter the workspace.
        validate_boolean_result(
            op,
            feature_tag,
            &solid,
            base_st.solid.volume_mm3,
            tool_st.solid.volume_mm3,
        )?;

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
        let (solid, warn) = apply_fillet_with_self_healing(&base_st.solid, selector, radius_mm, feature_tag)?;
        let h = self.alloc_solid(StoredSolidState {
            solid,
            ghost: None,
            volume_before_mm3: base_st.solid.volume_mm3,
            execution_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            warning: warn.clone(),
        });
        Ok((h, warn))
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
        let main_mesh = tessellate_brep_solid(&st.solid);
        let ghost_mesh = st.ghost.as_ref().map(tessellate_brep_solid);
        let faces = to_face_metadata(&st.solid.faces);
        let edges = to_edge_metadata(&st.solid.edges);

        Ok(ConstructiveStepSnapshot {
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
        })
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
        Ok(tessellate_brep_solid(&st.solid))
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
        // S02/S15: a degenerate body gets no export bytes and no "successful" channel answer.
        // Refuse with the reason instead of emitting a legal-looking empty Part 21 file.
        crate::step_io::validate_step_exportable_solid(&st.solid)?;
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
