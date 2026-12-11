use crate::exact_brep::{
    interpolate_cubic_bspline_2d, Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D,
    ParametricCurve2D, StepPmiAnnotation,
};
use aether_contracts::{step_file_schema, AccuracyContract, RepresentationHonesty, RepresentationKind, StepSchema};
use nalgebra::{Point2, Point3, Vector2, Vector3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

/// S02/S15: the **single** volume threshold that defines "a body" in this crate.
///
/// The kernel's construction/boolean gates (`crate::tessellator`) and this writer's export
/// precondition both call [`min_solid_volume_mm3`], so a body can never pass one gate and then be
/// rejected as "too small" by the other. It is deliberately far below any real part (a 0.01 mm cube
/// is 1e-6 mm³) and far above boolean round-off.
///
/// It is a **volume** threshold, not a gap-distance tolerance: a zero-gap contact between two
/// solids is refused because `boolean_intersect` enumerates ~0 mm³ of enclosed volume, not because
/// any clearance distance is compared with a tolerance.
///
/// Override for experiments with the environment variable `AETHER_MIN_SOLID_VOLUME_MM3` (mm³,
/// positive, finite); the default is [`DEFAULT_MIN_SOLID_VOLUME_MM3`].
pub const DEFAULT_MIN_SOLID_VOLUME_MM3: f64 = 1e-9;

/// The effective "this is a body" volume threshold in mm³ (see [`DEFAULT_MIN_SOLID_VOLUME_MM3`]).
pub fn min_solid_volume_mm3() -> f64 {
    static CONFIGURED: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *CONFIGURED.get_or_init(|| {
        std::env::var("AETHER_MIN_SOLID_VOLUME_MM3")
            .ok()
            .and_then(|raw| raw.trim().parse::<f64>().ok())
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(DEFAULT_MIN_SOLID_VOLUME_MM3)
    })
}

/// The timestamp written into a STEP `FILE_NAME` header: **the actual export instant**, never a
/// frozen literal.
///
/// Why this exists: the writer used to stamp every file with the constant `2026-11-26T00:00:00`.
/// That is dishonest metadata (iron law 10: "FILE_NAME uses the real generation time"), and it
/// makes the spec audit emit one `P2 STALE_STEP_TIMESTAMP` finding per exported part — 71 findings
/// of pure noise in the FSEC battery pack that bury the findings that matter.
///
/// Resolution order:
/// 1. `AETHER_STEP_TIMESTAMP` — a caller-pinned value, used by deterministic builds and by tests
///    that need byte-stable output. Any non-blank string is accepted verbatim;
/// 2. otherwise the system clock, in UTC, as `YYYY-MM-DDTHH:MM:SS`.
///
/// The audit compares the stamp with the file's mtime with a ±3 day tolerance, so a UTC stamp stays
/// valid on a local-time filesystem (the timezone skew is at most one day).
pub fn step_export_timestamp() -> String {
    if let Ok(pinned) = std::env::var("AETHER_STEP_TIMESTAMP") {
        let pinned = pinned.trim();
        if !pinned.is_empty() {
            return pinned.to_string();
        }
    }
    utc_now_iso8601()
}

/// The current UTC instant as `YYYY-MM-DDTHH:MM:SS` (no locale, no crate dependency).
fn utc_now_iso8601() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}",
        rem / 3_600,
        (rem % 3_600) / 60,
        rem % 60
    )
}

/// Howard Hinnant's `civil_from_days`: days since 1970-01-01 -> (year, month, day) in the proleptic
/// Gregorian calendar. Closed form, no lookup tables, valid for the whole `i64` range.
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if month <= 2 { y + 1 } else { y }, month, day)
}

/// S02/S15: is `solid` a body that may be written to STEP at all?
///
/// A failed boolean used to leave an **empty** `BRepSolid` behind (0 faces, 0 vertices, volume 0)
/// and this writer happily compiled it into a small but perfectly legal-looking Part 21 file
/// (`FACETED_BREP` with an empty shell, 1,741–1,801 B depending on the name). The HTTP layer then
/// answered `200` and a caller could not tell "the parts do not interfere" from "the boolean is
/// broken". A STEP file is a *claim about a body*, so a non-body must not get one:
///
/// 1. no vertices / no faces / no triangulable face → there is nothing to export;
/// 2. non-finite volume → the geometry is corrupt;
/// 3. enclosed volume at or below [`min_solid_volume_mm3`] (including negative) → no material
///    (zero-size, zero-gap result or inverted body).
///
/// Every real part built by this kernel has positive finite enclosed volume far above the
/// threshold, so no legitimate export changes behaviour.
pub fn validate_step_exportable_solid(solid: &crate::brep::BRepSolid) -> Result<(), String> {
    let triangles: usize = solid.faces.iter().map(|face| face.triangles.len()).sum();
    if solid.vertices.is_empty() || solid.faces.is_empty() || triangles == 0 {
        return Err(format!(
            "STEP export refused: '{}' has no solid body (vertices={}, faces={}, triangles={}); \
             an empty result of a failed boolean/construction is not an exportable part",
            solid.name,
            solid.vertices.len(),
            solid.faces.len(),
            triangles
        ));
    }
    if !solid.volume_mm3.is_finite() {
        return Err(format!(
            "STEP export refused: '{}' has a non-finite volume ({} mm^3); the geometry is corrupt",
            solid.name, solid.volume_mm3
        ));
    }
    if solid.volume_mm3 <= min_solid_volume_mm3() {
        return Err(format!(
            "STEP export refused: '{}' has zero/negative or negligible enclosed volume ({} mm^3, \
             minimum body volume {:.1e} mm^3); a body with no enclosed material is not a deliverable",
            solid.name,
            solid.volume_mm3,
            min_solid_volume_mm3()
        ));
    }
    Ok(())
}

/// D17 (表示诚实): one STEP export plus the honesty record of what was really written.
#[derive(Debug, Clone)]
pub struct StepExport {
    pub text: String,
    pub honesty: RepresentationHonesty,
}

/// Prefix the faceted STEP writer puts in `FILE_DESCRIPTION` when it has to fall back to
/// `FACETED_BREP`. A consumer that only looks at the file (no API access) must still be able to see
/// that the exact representation was unavailable — and a test can pin that with no new API.
pub const FACETED_EXPORT_DEGRADED_MARKER: &str =
    "DEGRADED: exact analytic B-Rep unavailable, FACETED_BREP approximation";

/// ISO 10303-21 (.stp / .step) Industrial Part 21 Physical File Compiler (AP214 & AP242).
pub struct StepPart21Writer {
    next_id: u32,
    entities: Vec<(u32, String)>,
    schema_ap242: bool,
    pcurve_ctx_id: Option<u32>,
}

impl StepPart21Writer {
    pub fn new(use_ap242_pmi: bool) -> Self {
        Self {
            next_id: 1,
            entities: Vec::with_capacity(4096),
            schema_ap242: use_ap242_pmi,
            pcurve_ctx_id: None,
        }
    }

    #[inline]
    fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    #[inline]
    fn push_entity(&mut self, body: String) -> u32 {
        let id = self.alloc_id();
        self.entities.push((id, body));
        id
    }

    #[inline]
    fn fmt_real(val: f64) -> String {
        let clean = if val.abs() < 1e-14 { 0.0 } else { val };
        format!("{:.7E}", clean)
    }

    pub fn write_cartesian_point(&mut self, name: &str, pt: Point3<f64>) -> u32 {
        let s = format!(
            "CARTESIAN_POINT('{}',({}, {}, {}))",
            name,
            Self::fmt_real(pt.x),
            Self::fmt_real(pt.y),
            Self::fmt_real(pt.z)
        );
        self.push_entity(s)
    }

    pub fn write_direction(&mut self, name: &str, dir: Vector3<f64>) -> u32 {
        let u = if dir.norm_squared() > 1e-16 {
            dir.normalize()
        } else {
            Vector3::z()
        };
        let s = format!(
            "DIRECTION('{}',({}, {}, {}))",
            name,
            Self::fmt_real(u.x),
            Self::fmt_real(u.y),
            Self::fmt_real(u.z)
        );
        self.push_entity(s)
    }

    pub fn write_vector(&mut self, name: &str, vec: Vector3<f64>) -> u32 {
        let mag = vec.norm();
        let dir_id = self.write_direction("", if mag > 1e-12 { vec / mag } else { Vector3::x() });
        let s = format!("VECTOR('{}',#{}, {})", name, dir_id, Self::fmt_real(mag));
        self.push_entity(s)
    }

    pub fn write_axis2_placement_3d(&mut self, name: &str, p: &Axis2Placement3D) -> u32 {
        let loc_id = self.write_cartesian_point("", p.location);
        let z_id = self.write_direction("", p.axis_z);
        let x_id = self.write_direction("", p.ref_direction_x);
        let s = format!("AXIS2_PLACEMENT_3D('{}',#{},#{},#{})", name, loc_id, z_id, x_id);
        self.push_entity(s)
    }

    fn write_cartesian_point_2d(&mut self, name: &str, pt: Point2<f64>) -> u32 {
        let s = format!(
            "CARTESIAN_POINT('{}',({}, {}))",
            name,
            Self::fmt_real(pt.x),
            Self::fmt_real(pt.y),
        );
        self.push_entity(s)
    }

    fn write_direction_2d(&mut self, name: &str, dir: Vector2<f64>) -> u32 {
        let u = if dir.norm_squared() > 1e-16 {
            dir.normalize()
        } else {
            Vector2::x()
        };
        let s = format!(
            "DIRECTION('{}',({}, {}))",
            name,
            Self::fmt_real(u.x),
            Self::fmt_real(u.y),
        );
        self.push_entity(s)
    }

    fn ensure_pcurve_ctx(&mut self) -> u32 {
        if let Some(id) = self.pcurve_ctx_id {
            return id;
        }
        let id = self.push_entity(
            "(GEOMETRIC_REPRESENTATION_CONTEXT(2) PARAMETRIC_REPRESENTATION_CONTEXT() REPRESENTATION_CONTEXT('2D SPACE',''))".into(),
        );
        self.pcurve_ctx_id = Some(id);
        id
    }

    /// Write a 2D parametric trim curve entity inside a 2D `(u, v)` surface domain.
    pub fn write_curve_2d(&mut self, curve: &ParametricCurve2D) -> u32 {
        match curve {
            ParametricCurve2D::Line2D { origin, dir } => {
                let pt_id = self.write_cartesian_point_2d("", *origin);
                let mag = dir.norm();
                let d = if mag > 1e-12 { *dir / mag } else { Vector2::x() };
                let dir_id = self.write_direction_2d("", d);
                let vec_id = self.push_entity(format!("VECTOR('',#{}, {})", dir_id, Self::fmt_real(mag.max(1e-12))));
                self.push_entity(format!("LINE('',#{},#{})", pt_id, vec_id))
            }
            ParametricCurve2D::Circle2D { center, radius } => {
                let c_id = self.write_cartesian_point_2d("", *center);
                let d_id = self.write_direction_2d("", Vector2::x());
                let ax_id = self.push_entity(format!("AXIS2_PLACEMENT_2D('',#{},#{})", c_id, d_id));
                self.push_entity(format!("CIRCLE('',#{},{})", ax_id, Self::fmt_real(*radius)))
            }
            ParametricCurve2D::Ellipse2D { center, axis_u, axis_v } => {
                let det = axis_u.x * axis_v.y - axis_u.y * axis_v.x;
                let ru = axis_u.norm();
                let rv = axis_v.norm();
                if axis_u.dot(axis_v).abs() < 1e-8 && det > 0.0 && ru > 1e-12 && rv > 1e-12 {
                    let c_id = self.write_cartesian_point_2d("", *center);
                    let d_id = self.write_direction_2d("", *axis_u);
                    let ax_id = self.push_entity(format!("AXIS2_PLACEMENT_2D('',#{},#{})", c_id, d_id));
                    if (ru - rv).abs() < 1e-9 {
                        self.push_entity(format!("CIRCLE('',#{},{})", ax_id, Self::fmt_real(ru)))
                    } else {
                        self.push_entity(format!(
                            "ELLIPSE('',#{},{},{})",
                            ax_id,
                            Self::fmt_real(ru),
                            Self::fmt_real(rv)
                        ))
                    }
                } else {
                    let n = 17usize;
                    let mut ts = Vec::with_capacity(n);
                    let mut uvs = Vec::with_capacity(n);
                    for i in 0..n {
                        let t = std::f64::consts::TAU * (i as f64 / (n - 1) as f64);
                        ts.push(t);
                        uvs.push(curve.evaluate(t));
                    }
                    let bsp = interpolate_cubic_bspline_2d(&ts, &uvs);
                    self.write_curve_2d(&bsp)
                }
            }
            ParametricCurve2D::BSplineCurve2D {
                degree,
                control_points,
                weights,
                knots,
                multiplicities,
            } => {
                let cp_refs: Vec<String> = control_points
                    .iter()
                    .map(|pt| format!("#{}", self.write_cartesian_point_2d("", *pt)))
                    .collect();
                let mults_str: Vec<String> = multiplicities.iter().map(|m| m.to_string()).collect();
                let knots_str: Vec<String> = knots.iter().map(|k| Self::fmt_real(*k)).collect();
                if let Some(ws) = weights {
                    let w_str: Vec<String> = ws.iter().map(|w| Self::fmt_real(*w)).collect();
                    let body = format!(
                        "(BOUNDED_CURVE() B_SPLINE_CURVE({},({}),.UNSPECIFIED.,.F.,.F.) B_SPLINE_CURVE_WITH_KNOTS(({}),({}),.UNSPECIFIED.) CURVE() GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_CURVE(({})) REPRESENTATION_ITEM(''))",
                        degree,
                        cp_refs.join(","),
                        mults_str.join(","),
                        knots_str.join(","),
                        w_str.join(",")
                    );
                    self.push_entity(body)
                } else {
                    let body = format!(
                        "B_SPLINE_CURVE_WITH_KNOTS('',{},({}),.UNSPECIFIED.,.F.,.F.,({}),({}),.UNSPECIFIED.)",
                        degree,
                        cp_refs.join(","),
                        mults_str.join(","),
                        knots_str.join(","),
                    );
                    self.push_entity(body)
                }
            }
        }
    }

    fn write_pcurve(&mut self, surf_step_id: u32, pc: &ParametricCurve2D) -> u32 {
        let c2d = self.write_curve_2d(pc);
        let pcurve_ctx = self.ensure_pcurve_ctx();
        let def_rep = self.push_entity(format!("DEFINITIONAL_REPRESENTATION('',(#{}),#{})", c2d, pcurve_ctx));
        self.push_entity(format!("PCURVE('',#{},#{})", surf_step_id, def_rep))
    }

    pub fn write_curve_3d(&mut self, curve: &ExactCurve3D) -> u32 {
        match curve {
            ExactCurve3D::Line { origin, dir } => {
                let pt_id = self.write_cartesian_point("", *origin);
                let vec_id = self.write_vector("", *dir);
                self.push_entity(format!("LINE('',#{},#{})", pt_id, vec_id))
            }
            ExactCurve3D::Circle { placement, radius } => {
                let ax_id = self.write_axis2_placement_3d("", placement);
                self.push_entity(format!("CIRCLE('',#{},{})", ax_id, Self::fmt_real(*radius)))
            }
            ExactCurve3D::Ellipse {
                placement,
                semi_axis_1,
                semi_axis_2,
            } => {
                let ax_id = self.write_axis2_placement_3d("", placement);
                self.push_entity(format!(
                    "ELLIPSE('',#{},{},{})",
                    ax_id,
                    Self::fmt_real(*semi_axis_1),
                    Self::fmt_real(*semi_axis_2)
                ))
            }
            ExactCurve3D::BSplineWithKnots {
                degree,
                control_points,
                weights,
                unique_knots,
                knot_multiplicities,
                is_closed,
            } => {
                let cp_ids: Vec<String> = control_points
                    .iter()
                    .map(|pt| format!("#{}", self.write_cartesian_point("", *pt)))
                    .collect();
                let cp_list = cp_ids.join(",");
                let mult_list: Vec<String> = knot_multiplicities.iter().map(|m| m.to_string()).collect();
                let knot_list: Vec<String> = unique_knots.iter().map(|k| Self::fmt_real(*k)).collect();
                let closed_flag = if *is_closed { ".T." } else { ".F." };

                if let Some(ws) = weights {
                    let w_list: Vec<String> = ws.iter().map(|w| Self::fmt_real(*w)).collect();
                    let complex = format!(
                        "(BOUNDED_CURVE() B_SPLINE_CURVE({},({}),.UNSPECIFIED.,{},.F.) B_SPLINE_CURVE_WITH_KNOTS(({}),({}),.UNSPECIFIED.) CURVE() GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_CURVE(({})) REPRESENTATION_ITEM(''))",
                        degree,
                        cp_list,
                        closed_flag,
                        mult_list.join(","),
                        knot_list.join(","),
                        w_list.join(",")
                    );
                    self.push_entity(complex)
                } else {
                    self.push_entity(format!(
                        "B_SPLINE_CURVE_WITH_KNOTS('',{},({}),.UNSPECIFIED.,{},.F.,({}),({}),.UNSPECIFIED.)",
                        degree,
                        cp_list,
                        closed_flag,
                        mult_list.join(","),
                        knot_list.join(",")
                    ))
                }
            }
        }
    }

    pub fn write_surface_3d(&mut self, surf: &ExactSurface3D) -> u32 {
        match surf {
            ExactSurface3D::Plane { placement } => {
                let ax_id = self.write_axis2_placement_3d("", placement);
                self.push_entity(format!("PLANE('',#{})", ax_id))
            }
            ExactSurface3D::Cylindrical { placement, radius } => {
                let ax_id = self.write_axis2_placement_3d("", placement);
                self.push_entity(format!(
                    "CYLINDRICAL_SURFACE('',#{},{})",
                    ax_id,
                    Self::fmt_real(*radius)
                ))
            }
            ExactSurface3D::Conical {
                placement,
                radius,
                semi_angle_rad,
            } => {
                let ax_id = self.write_axis2_placement_3d("", placement);
                self.push_entity(format!(
                    "CONICAL_SURFACE('',#{},{},{})",
                    ax_id,
                    Self::fmt_real(*radius),
                    Self::fmt_real(*semi_angle_rad)
                ))
            }
            ExactSurface3D::Spherical { placement, radius } => {
                let ax_id = self.write_axis2_placement_3d("", placement);
                self.push_entity(format!("SPHERICAL_SURFACE('',#{},{})", ax_id, Self::fmt_real(*radius)))
            }
            ExactSurface3D::Toroidal {
                placement,
                major_radius,
                minor_radius,
            } => {
                let ax_id = self.write_axis2_placement_3d("", placement);
                self.push_entity(format!(
                    "TOROIDAL_SURFACE('',#{},{},{})",
                    ax_id,
                    Self::fmt_real(*major_radius),
                    Self::fmt_real(*minor_radius)
                ))
            }
            ExactSurface3D::BSplineSurfaceWithKnots {
                u_degree,
                v_degree,
                control_points,
                weights,
                u_unique_knots,
                v_unique_knots,
                u_multiplicities,
                v_multiplicities,
                u_closed,
                v_closed,
            } => {
                let mut rows_str = Vec::with_capacity(control_points.len());
                for row in control_points {
                    let row_ids: Vec<String> = row
                        .iter()
                        .map(|pt| format!("#{}", self.write_cartesian_point("", *pt)))
                        .collect();
                    rows_str.push(format!("({})", row_ids.join(",")));
                }
                let cp_grid = rows_str.join(",");
                let u_mults: Vec<String> = u_multiplicities.iter().map(|m| m.to_string()).collect();
                let v_mults: Vec<String> = v_multiplicities.iter().map(|m| m.to_string()).collect();
                let u_knots: Vec<String> = u_unique_knots.iter().map(|k| Self::fmt_real(*k)).collect();
                let v_knots: Vec<String> = v_unique_knots.iter().map(|k| Self::fmt_real(*k)).collect();
                let uc = if *u_closed { ".T." } else { ".F." };
                let vc = if *v_closed { ".T." } else { ".F." };

                if let Some(w_grid) = weights {
                    let mut w_rows = Vec::with_capacity(w_grid.len());
                    for w_row in w_grid {
                        let wr: Vec<String> = w_row.iter().map(|w| Self::fmt_real(*w)).collect();
                        w_rows.push(format!("({})", wr.join(",")));
                    }
                    let complex = format!(
                        "(BOUNDED_SURFACE() B_SPLINE_SURFACE({},{},({}),.UNSPECIFIED.,{},{},.F.) B_SPLINE_SURFACE_WITH_KNOTS(({}),({}),({}),({}),.UNSPECIFIED.) GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_SURFACE(({})) REPRESENTATION_ITEM('') SURFACE())",
                        u_degree,
                        v_degree,
                        cp_grid,
                        uc,
                        vc,
                        u_mults.join(","),
                        v_mults.join(","),
                        u_knots.join(","),
                        v_knots.join(","),
                        w_rows.join(",")
                    );
                    self.push_entity(complex)
                } else {
                    self.push_entity(format!(
                        "B_SPLINE_SURFACE_WITH_KNOTS('',{},{},({}),.UNSPECIFIED.,{},{},.F.,({}),({}),({}),({}),.UNSPECIFIED.)",
                        u_degree,
                        v_degree,
                        cp_grid,
                        uc,
                        vc,
                        u_mults.join(","),
                        v_mults.join(","),
                        u_knots.join(","),
                        v_knots.join(",")
                    ))
                }
            }
        }
    }

    fn init_step_contexts(&mut self) -> (u32, u32, u32, u32) {
        self.next_id = 1;
        self.entities.clear();
        self.pcurve_ctx_id = None;
        let app_ctx =
            self.push_entity("APPLICATION_CONTEXT('core data for automotive mechanical design processes')".into());
        let schema_name = if self.schema_ap242 {
            "ap242_managed_model_based_3d_engineering"
        } else {
            "automotive_design"
        };
        self.push_entity(format!(
            "APPLICATION_PROTOCOL_DEFINITION('international standard','{}',2014,#{})",
            schema_name, app_ctx
        ));
        let prod_ctx = self.push_entity(format!("PRODUCT_CONTEXT('',#{},'mechanical')", app_ctx));
        let pd_ctx = self.push_entity(format!(
            "PRODUCT_DEFINITION_CONTEXT('part definition',#{},'design')",
            app_ctx
        ));

        let len_unit = self.push_entity("(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.))".into());
        let ang_unit = self.push_entity("(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.))".into());
        let solid_ang_unit = self.push_entity("(NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT())".into());
        let uncertainty = self.push_entity(format!(
            "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.0E-07),#{},'distance_accuracy_value','confusion accuracy')",
            len_unit
        ));
        let geom_ctx = self.push_entity(format!(
            "(GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{})) GLOBAL_UNIT_ASSIGNED_CONTEXT((#{},#{},#{})) REPRESENTATION_CONTEXT('Context #1','3D Context with UNIT and UNCERTAINTY'))",
            uncertainty, len_unit, ang_unit, solid_ang_unit
        ));
        (prod_ctx, pd_ctx, geom_ctx, len_unit)
    }

    fn render_part21_document(&self, description: &str, file_stem: &str, author_ts: &str) -> String {
        let schema_header = if self.schema_ap242 {
            "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 }"
        } else {
            "AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }"
        };

        let mut out = String::with_capacity(self.entities.len() * 96 + 1024);
        writeln!(out, "ISO-10303-21;").unwrap();
        writeln!(out, "HEADER;").unwrap();
        writeln!(out, "FILE_DESCRIPTION(('{}'),'2;1');", description).unwrap();
        writeln!(
            out,
            "FILE_NAME('{}.stp','{}',('AETHER-CAD AI Engine'),('AETHER Industrial Kernel'),'AETHER-KERNEL-1.0','AETHER-CAD','');",
            file_stem, author_ts
        )
        .unwrap();
        writeln!(out, "FILE_SCHEMA(('{}'));", schema_header).unwrap();
        writeln!(out, "ENDSEC;").unwrap();
        writeln!(out, "DATA;").unwrap();
        for (id, body) in &self.entities {
            writeln!(out, "#{} = {};", id, body).unwrap();
        }
        writeln!(out, "ENDSEC;").unwrap();
        writeln!(out, "END-ISO-10303-21;").unwrap();
        out
    }

    pub fn compile_solid_to_stp_string(&mut self, solid: &ExactManifoldSolidBRep) -> String {
        // S02/S15 fail-closed: an empty exact body compiles to a legal-looking header with no
        // geometry. Emit no bytes at all instead, so no caller can mistake it for an export.
        if solid.faces.is_empty() || solid.vertices.is_empty() {
            return String::new();
        }
        let (prod_ctx, pd_ctx, geom_ctx, len_unit) = self.init_step_contexts();
        let (_pd, pds, _shape_rep, _brep_id) =
            self.write_exact_shape_into_context(solid, prod_ctx, pd_ctx, geom_ctx, None);

        if self.schema_ap242 {
            for pmi in &solid.pmi_annotations {
                match pmi {
                    StepPmiAnnotation::DatumFeature { label, .. } => {
                        self.push_entity(format!("DATUM_FEATURE('{}',#{},.T.)", label, pds));
                    }
                    StepPmiAnnotation::GeometricTolerance {
                        kind,
                        tolerance_zone_mm,
                        ..
                    } => {
                        let tol_val = self.push_entity(format!(
                            "LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE({}),#{})",
                            Self::fmt_real(*tolerance_zone_mm),
                            len_unit
                        ));
                        self.push_entity(format!(
                            "GEOMETRIC_TOLERANCE('{}','{}',#{},#{})",
                            kind, kind, tol_val, pds
                        ));
                    }
                    StepPmiAnnotation::DimensionalSizeWithTolerance {
                        name,
                        nominal_mm,
                        upper_dev_mm,
                        lower_dev_mm,
                        ..
                    } => {
                        self.push_entity(format!(
                            "DIMENSIONAL_SIZE_WITH_PATH('{}','plus_minus_bounds:{}/{}/{}',#{})",
                            name,
                            Self::fmt_real(*nominal_mm),
                            Self::fmt_real(*upper_dev_mm),
                            Self::fmt_real(*lower_dev_mm),
                            pds
                        ));
                    }
                }
            }
        }

        self.render_part21_document(
            "AETHER-CAD Industrial Exact B-Rep Export",
            &solid.name,
            &step_export_timestamp(),
        )
    }

    fn write_rgb_style(&mut self, item_id: u32, geom_ctx: u32, rgb: [f64; 3]) {
        let col = self.push_entity(format!(
            "COLOUR_RGB('',{},{},{})",
            Self::fmt_real(rgb[0].clamp(0.0, 1.0)),
            Self::fmt_real(rgb[1].clamp(0.0, 1.0)),
            Self::fmt_real(rgb[2].clamp(0.0, 1.0))
        ));
        let fill_col = self.push_entity(format!("FILL_AREA_STYLE_COLOUR('',#{})", col));
        let fill_style = self.push_entity(format!("FILL_AREA_STYLE('',(#{}))", fill_col));
        let s_fill = self.push_entity(format!("SURFACE_STYLE_FILL_AREA(#{})", fill_style));
        let s_side = self.push_entity(format!("SURFACE_SIDE_STYLE('',(#{}))", s_fill));
        let s_usage = self.push_entity(format!("SURFACE_STYLE_USAGE(.BOTH.,#{})", s_side));
        let psa = self.push_entity(format!("PRESENTATION_STYLE_ASSIGNMENT((#{}))", s_usage));
        let styled = self.push_entity(format!("STYLED_ITEM('',(#{}),#{})", psa, item_id));
        self.push_entity(format!(
            "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('',(#{}),#{})",
            styled, geom_ctx
        ));
    }

    fn try_extract_exact_brep(solid: &crate::brep::BRepSolid) -> Option<ExactManifoldSolidBRep> {
        if let Some(ref exact) = solid.exact_brep {
            return Some(exact.clone());
        }
        if solid
            .faces
            .iter()
            .all(|f| matches!(f.surface, crate::brep::AnalyticalSurface::Plane { .. }))
        {
            if let Some(coalesced) = crate::exact_boolean::coalesce_solid_to_exact_brep(solid, &solid.name) {
                return Some(coalesced);
            }
        }
        None
    }

    /// Compile any `BRepSolid` into ISO 10303-21 STEP: true exact `MANIFOLD_SOLID_BREP` with
    /// `SURFACE_CURVE`/`SEAM_CURVE`/`PCURVE` when exact/coalesced topology exists, otherwise an
    /// honest `FACETED_BREP` (`POLY_LOOP` + `FACE_SURFACE`).
    pub fn compile_brep_solid_to_stp_string(&mut self, solid: &crate::brep::BRepSolid) -> String {
        self.compile_brep_solid_to_stp_string_colored(solid, None)
    }

    /// Colored variant of `compile_brep_solid_to_stp_string` attaching AP242 RGB presentation style.
    pub fn compile_brep_solid_to_stp_string_colored(
        &mut self,
        solid: &crate::brep::BRepSolid,
        rgb: Option<[f64; 3]>,
    ) -> String {
        self.compile_brep_solid_to_stp_parts(solid, rgb).0
    }

    /// D17: export any `BRepSolid` to STEP and return the representation-honesty record of the export.
    ///
    /// When an exact/coalescable analytic B-Rep exists the file is a real `MANIFOLD_SOLID_BREP`
    /// (`degraded = false`, `accuracy = EXACT`). Otherwise the writer still emits `FACETED_BREP`
    /// (never a fake exact header) **and** marks the result `degraded = true` with the reason, so a
    /// caller cannot mistake an approximated export for an exact one (register S06/A07).
    /// `honesty.schema` is derived from the bytes actually produced, so it can be verified with
    /// [`RepresentationHonesty::validate_schema_against_step`].
    ///
    /// S02/S15: a solid that is not a body (see [`validate_step_exportable_solid`]) yields **no
    /// bytes at all** plus a degraded-`Unknown` honesty record carrying the refusal reason, so the
    /// D17 caller cannot mistake "refused" for an export.
    pub fn compile_brep_solid_to_stp_with_honesty(&mut self, solid: &crate::brep::BRepSolid) -> StepExport {
        let (text, honesty) = self.compile_brep_solid_to_stp_parts(solid, None);
        StepExport { text, honesty }
    }

    fn compile_brep_solid_to_stp_parts(
        &mut self,
        solid: &crate::brep::BRepSolid,
        rgb: Option<[f64; 3]>,
    ) -> (String, RepresentationHonesty) {
        // S02/S15 fail-closed (WP-S7): a degenerate body gets no STEP bytes, and the D17 honesty
        // record says exactly that — degraded `Unknown` with the refusal reason and `schema: None`
        // (there is no file that could name a schema). Callers that can report a reason
        // (`write_step`) check `validate_step_exportable_solid` and surface the detailed error;
        // direct writer callers see the empty payload, which every export surface already treats
        // as a failed export rather than a success.
        if let Err(reason) = validate_step_exportable_solid(solid) {
            let honesty =
                RepresentationHonesty::degraded(RepresentationKind::Unknown, AccuracyContract::unknown(), reason)
                    .expect("a non-blank refusal reason always builds a valid D17 record");
            return (String::new(), honesty);
        }
        if let Some(mut exact) = Self::try_extract_exact_brep(solid) {
            if let Some(col) = rgb {
                for f in exact.faces.values_mut() {
                    f.rgb_color = Some(col);
                }
            }
            let text = self.compile_solid_to_stp_string(&exact);
            let mut honesty =
                RepresentationHonesty::exact(RepresentationKind::ManifoldSolidBrep, AccuracyContract::exact());
            // D17 rule 4 (file half): the claimed schema must be the one the bytes declare.
            honesty.schema = step_file_schema(text.as_bytes()).ok();
            return (text, honesty);
        }

        let (prod_ctx, pd_ctx, geom_ctx, _len_unit) = self.init_step_contexts();
        self.write_faceted_brep_into_context(solid, prod_ctx, pd_ctx, geom_ctx, rgb);
        let description = format!("AETHER-CAD Faceted B-Rep Export [{FACETED_EXPORT_DEGRADED_MARKER}]");
        let text = self.render_part21_document(&description, &solid.name, &step_export_timestamp());
        let honesty = Self::faceted_export_honesty(solid, &text);
        (text, honesty)
    }

    /// The D17 record of a `FACETED_BREP` export: why the exact representation was unavailable, how
    /// coarse the approximation unit is, and the schema the produced bytes really declare.
    fn faceted_export_honesty(solid: &crate::brep::BRepSolid, text: &str) -> RepresentationHonesty {
        let curved_faces = solid
            .faces
            .iter()
            .filter(|f| !matches!(f.surface, crate::brep::AnalyticalSurface::Plane { .. }))
            .count();
        let triangles: usize = solid.faces.iter().map(|f| f.triangles.len()).sum();
        let reason = format!(
            "STEP export fell back to FACETED_BREP for solid '{}': the exact MANIFOLD_SOLID_BREP \
             representation is unavailable because the solid carries no analytic B-Rep to serialise \
             (exact_brep is None and {} of {} face(s) are curved/non-coalescable, so the \
             every-face-planar-and-coalescable threshold is not met); the file writes {} planar triangle \
             facet(s) through POLY_LOOP/FACE_SURFACE, and the chord deviation of the curved faces is not \
             tracked by the polyhedral solid, so no accuracy bound is claimed",
            solid.name,
            curved_faces,
            solid.faces.len(),
            triangles
        );
        let mut honesty =
            RepresentationHonesty::degraded(RepresentationKind::FacetedBrep, AccuracyContract::unknown(), reason)
                .expect("a non-blank degraded reason always builds a valid D17 record");
        // D17 rule 4 (file half): report the schema the produced bytes actually declare.
        honesty.schema = step_file_schema(text.as_bytes()).ok();
        honesty
    }

    fn write_faceted_brep_into_context(
        &mut self,
        solid: &crate::brep::BRepSolid,
        prod_ctx: u32,
        pd_ctx: u32,
        geom_ctx: u32,
        rgb: Option<[f64; 3]>,
    ) -> (u32, u32, u32) {
        let product = self.push_entity(format!("PRODUCT('{}','{}','',(#{}))", solid.name, solid.name, prod_ctx));
        let pdf = self.push_entity(format!("PRODUCT_DEFINITION_FORMATION('','',#{})", product));
        let pd = self.push_entity(format!("PRODUCT_DEFINITION('design','',#{},#{})", pdf, pd_ctx));
        let pds = self.push_entity(format!("PRODUCT_DEFINITION_SHAPE('','',#{})", pd));

        let cp_ids: Vec<u32> = solid
            .vertices
            .iter()
            .map(|v| self.write_cartesian_point("", Point3::new(v[0], v[1], v[2])))
            .collect();

        let mut face_step_ids = Vec::new();
        // One entity range per `BRepFace` so the S11 body partition below can slice triangles per
        // body; triangle order inside `face_step_ids` is unchanged from the single-shell writer.
        let mut face_entity_ranges: Vec<std::ops::Range<usize>> = Vec::with_capacity(solid.faces.len());
        for f in &solid.faces {
            let first_entity = face_step_ids.len();
            for tri in &f.triangles {
                let [a, b, c] = *tri;
                if a == b || b == c || c == a {
                    continue;
                }
                let p0 = Vector3::from(solid.vertices[a]);
                let p1 = Vector3::from(solid.vertices[b]);
                let p2 = Vector3::from(solid.vertices[c]);
                let cross = (p1 - p0).cross(&(p2 - p0));
                if cross.norm_squared() < 1e-24 {
                    continue;
                }
                let n = cross.normalize();
                let x_dir = (p1 - p0).normalize();
                let ax_id = self.write_axis2_placement_3d("", &Axis2Placement3D::new(Point3::from(p0), n, x_dir));
                let plane_id = self.push_entity(format!("PLANE('',#{})", ax_id));
                let pl_id = self.push_entity(format!("POLY_LOOP('',(#{},#{},#{}))", cp_ids[a], cp_ids[b], cp_ids[c]));
                let fb_id = self.push_entity(format!("FACE_OUTER_BOUND('',#{},.T.)", pl_id));
                let fs_id = self.push_entity(format!(
                    "FACE_SURFACE('{}',(#{}),#{},.T.)",
                    f.provenance_feature, fb_id, plane_id
                ));
                face_step_ids.push(format!("#{}", fs_id));
            }
            face_entity_ranges.push(first_entity..face_step_ids.len());
        }

        // S11: a faceted mesh can carry several disjoint bodies too (a boolean whose exact coalesce
        // failed keeps the mesh). A CLOSED_SHELL must be connected, so emit one FACETED_BREP per
        // connected body. A single-body mesh yields one partition and byte-identical output.
        let bodies = crate::brep::partition_faceted_brep_bodies(solid);
        let mut fbrep_ids: Vec<u32> = Vec::with_capacity(bodies.len().max(1));
        for (body_index, body) in bodies.iter().enumerate() {
            let body_entity_refs: Vec<&str> = body
                .iter()
                .flat_map(|&face_position| {
                    let range = &face_entity_ranges[face_position];
                    face_step_ids[range.start..range.end].iter().map(String::as_str)
                })
                .collect();
            let shell_id = self.push_entity(format!("CLOSED_SHELL('',({}))", body_entity_refs.join(",")));
            let body_name = if body_index == 0 {
                solid.name.clone()
            } else {
                format!("{}#{}", solid.name, body_index + 1)
            };
            fbrep_ids.push(self.push_entity(format!("FACETED_BREP('{}',#{})", body_name, shell_id)));
        }
        let world_ax = self.write_axis2_placement_3d(
            "WorldOrigin",
            &Axis2Placement3D::new(Point3::origin(), Vector3::z(), Vector3::x()),
        );
        let mut shape_items: Vec<String> = fbrep_ids.iter().map(|id| format!("#{}", id)).collect();
        shape_items.push(format!("#{}", world_ax));
        let shape_rep = self.push_entity(format!(
            "FACETED_BREP_SHAPE_REPRESENTATION('{}',({}),#{})",
            solid.name,
            shape_items.join(","),
            geom_ctx
        ));
        self.push_entity(format!("SHAPE_DEFINITION_REPRESENTATION(#{},#{})", pds, shape_rep));
        if let Some(col) = rgb {
            for &fbrep_id in &fbrep_ids {
                self.write_rgb_style(fbrep_id, geom_ctx, col);
            }
        }
        (pd, shape_rep, fbrep_ids.first().copied().unwrap_or(0))
    }

    fn write_exact_shape_into_context(
        &mut self,
        solid: &ExactManifoldSolidBRep,
        prod_ctx: u32,
        pd_ctx: u32,
        geom_ctx: u32,
        rgb: Option<[f64; 3]>,
    ) -> (u32, u32, u32, u32) {
        let product = self.push_entity(format!("PRODUCT('{}','{}','',(#{}))", solid.name, solid.name, prod_ctx));
        let pdf = self.push_entity(format!("PRODUCT_DEFINITION_FORMATION('','',#{})", product));
        let pd = self.push_entity(format!("PRODUCT_DEFINITION('design','',#{},#{})", pdf, pd_ctx));
        let pds = self.push_entity(format!("PRODUCT_DEFINITION_SHAPE('','',#{})", pd));

        let mut face_surf_map = BTreeMap::new();
        for (&fid, face) in &solid.faces {
            face_surf_map.insert(fid, self.write_surface_3d(&face.surface));
        }

        // WP-K10 / R09: the faces of an internal void shell are stored material-outward, i.e. with
        // their `same_sense` inverted relative to a standalone solid's boundary. The ISO 10303-21
        // void `CLOSED_SHELL` must hold them as a *positively oriented* solid boundary, so they are
        // written with `same_sense` inverted back here and the shell is attached to the body through
        // `ORIENTED_CLOSED_SHELL(.F.)` below (ISO 10303-42 requires `.F.` for every void).
        let void_face_ids: std::collections::BTreeSet<u32> = solid
            .void_shells
            .iter()
            .flat_map(|shell| shell.face_ids.iter().copied())
            .collect();

        let mut edge_pcurves: HashMap<u32, Vec<(u32, u32, &ParametricCurve2D)>> = HashMap::new();
        for (&fid, face) in &solid.faces {
            let surf_step_id = face_surf_map[&fid];
            for lp in &face.bounds {
                for ce in &lp.coedges {
                    if let Some(ref pc) = ce.pcurve_uv {
                        edge_pcurves
                            .entry(ce.edge_id)
                            .or_default()
                            .push((fid, surf_step_id, pc));
                    }
                }
            }
        }

        let mut vertex_step_map = BTreeMap::new();
        for (&vid, vtx) in &solid.vertices {
            let cp_id = self.write_cartesian_point("", vtx.point);
            let vp_id = self.push_entity(format!("VERTEX_POINT('',#{})", cp_id));
            vertex_step_map.insert(vid, vp_id);
        }

        let mut edge_step_map = BTreeMap::new();
        for (&eid, edge) in &solid.edges {
            let v_start = vertex_step_map[&edge.start_vertex_id];
            let v_end = vertex_step_map[&edge.end_vertex_id];
            let raw_c3d = self.write_curve_3d(&edge.curve_3d);
            let curve_id = match edge_pcurves.get(&eid) {
                Some(pcs) if pcs.len() == 2 && pcs[0].0 == pcs[1].0 => {
                    let pc1 = self.write_pcurve(pcs[0].1, pcs[0].2);
                    let pc2 = self.write_pcurve(pcs[1].1, pcs[1].2);
                    self.push_entity(format!("SEAM_CURVE('',#{},(#{},#{}),.CURVE_3D.)", raw_c3d, pc1, pc2))
                }
                Some(pcs) if !pcs.is_empty() => {
                    let pc_refs: Vec<String> = pcs
                        .iter()
                        .take(2)
                        .map(|&(_fid, surf_step_id, pc)| format!("#{}", self.write_pcurve(surf_step_id, pc)))
                        .collect();
                    self.push_entity(format!(
                        "SURFACE_CURVE('',#{},({}),.CURVE_3D.)",
                        raw_c3d,
                        pc_refs.join(",")
                    ))
                }
                _ => raw_c3d,
            };
            let sense = if edge.same_sense { ".T." } else { ".F." };
            let ec_id = self.push_entity(format!(
                "EDGE_CURVE('{}',#{},#{},#{},{})",
                edge.provenance_feature, v_start, v_end, curve_id, sense
            ));
            edge_step_map.insert(eid, ec_id);
        }

        let mut face_step_ids: BTreeMap<u32, String> = BTreeMap::new();
        for (&fid, face) in &solid.faces {
            let surf_id = face_surf_map[&fid];
            let mut bound_ids = Vec::with_capacity(face.bounds.len());
            for lp in &face.bounds {
                let mut oe_ids = Vec::with_capacity(lp.coedges.len());
                for coedge in &lp.coedges {
                    let ec_id = edge_step_map[&coedge.edge_id];
                    let ori = if coedge.orientation { ".T." } else { ".F." };
                    let oe_id = self.push_entity(format!("ORIENTED_EDGE('',*,*,#{},{})", ec_id, ori));
                    oe_ids.push(format!("#{}", oe_id));
                }
                let el_id = self.push_entity(format!("EDGE_LOOP('',({}))", oe_ids.join(",")));
                let lp_ori = if lp.orientation { ".T." } else { ".F." };
                let b_id = if lp.is_outer_bound {
                    self.push_entity(format!("FACE_OUTER_BOUND('',#{},{})", el_id, lp_ori))
                } else {
                    self.push_entity(format!("FACE_BOUND('',#{},{})", el_id, lp_ori))
                };
                bound_ids.push(format!("#{}", b_id));
            }
            let face_sense = if face.same_sense != void_face_ids.contains(&fid) {
                ".T."
            } else {
                ".F."
            };
            let af_id = self.push_entity(format!(
                "ADVANCED_FACE('{}',({}),#{},{})",
                face.provenance_feature,
                bound_ids.join(","),
                surf_id,
                face_sense
            ));
            face_step_ids.insert(fid, format!("#{}", af_id));
        }

        // S11: a solid may carry several disjoint bodies (the union of two disjoint `let` solids
        // is the canonical case). ISO 10303-21 has no "shell with two disconnected pieces": each
        // connected body needs its own CLOSED_SHELL inside its own MANIFOLD_SOLID_BREP. A
        // single-body solid yields exactly one partition, so its bytes are unchanged.
        //
        // WP-K10 / R09: a body with internal void shells is a different case — its shells are
        // *nested*, not disjoint. ISO 10303-21 represents exactly that as BREP_WITH_VOIDS: one
        // CLOSED_SHELL for the outer boundary plus one ORIENTED_CLOSED_SHELL(.F.) per void. Writing
        // the void as a second MANIFOLD_SOLID_BREP would claim two overlapping solids.
        let mut brep_ids: Vec<u32> = Vec::new();
        if !solid.void_shells.is_empty() {
            let outer_face_refs: Vec<&str> = solid
                .outer_shell
                .face_ids
                .iter()
                .filter_map(|fid| face_step_ids.get(fid))
                .map(String::as_str)
                .collect();
            let outer_shell_id = self.push_entity(format!("CLOSED_SHELL('',({}))", outer_face_refs.join(",")));
            let mut void_refs: Vec<String> = Vec::with_capacity(solid.void_shells.len());
            for void in &solid.void_shells {
                let void_face_refs: Vec<&str> = void
                    .face_ids
                    .iter()
                    .filter_map(|fid| face_step_ids.get(fid))
                    .map(String::as_str)
                    .collect();
                let void_shell_id = self.push_entity(format!("CLOSED_SHELL('',({}))", void_face_refs.join(",")));
                // ISO 10303-21 writes the *derived* attribute `cfs_faces` (inherited from
                // `connected_face_set` and redeclared DERIVE in `oriented_closed_shell`) as a `*`
                // placeholder, so the entity has FOUR parameters:
                // `ORIENTED_CLOSED_SHELL(name, cfs_faces(*), closed_shell_element, orientation)`.
                // OCCT's own writer emits exactly that shape; omitting the placeholder makes the
                // file unreadable by strict Part 21 readers (our OCCT importer crashed with
                // STATUS_ACCESS_VIOLATION on the 3-parameter form).
                let oriented_id = self.push_entity(format!("ORIENTED_CLOSED_SHELL('',*,#{},.F.)", void_shell_id));
                void_refs.push(format!("#{}", oriented_id));
            }
            brep_ids.push(self.push_entity(format!(
                "BREP_WITH_VOIDS('{}',#{},({}))",
                solid.name,
                outer_shell_id,
                void_refs.join(",")
            )));
        } else {
            let shells = crate::brep::partition_exact_brep_shells(solid);
            brep_ids.reserve(shells.len().max(1));
            for (body_index, shell) in shells.iter().enumerate() {
                let shell_face_refs: Vec<&str> = shell.face_ids.iter().map(|fid| face_step_ids[fid].as_str()).collect();
                let shell_id = self.push_entity(format!("CLOSED_SHELL('',({}))", shell_face_refs.join(",")));
                // The first body keeps the part name so a single-body file stays byte-identical; the
                // remaining bodies get a stable, human-readable suffix instead of an anonymous list.
                let body_name = if body_index == 0 {
                    solid.name.clone()
                } else {
                    format!("{}#{}", solid.name, body_index + 1)
                };
                brep_ids.push(self.push_entity(format!("MANIFOLD_SOLID_BREP('{}',#{})", body_name, shell_id)));
            }
        }
        let world_ax = self.write_axis2_placement_3d(
            "WorldOrigin",
            &Axis2Placement3D::new(Point3::origin(), Vector3::z(), Vector3::x()),
        );
        let mut shape_items: Vec<String> = brep_ids.iter().map(|id| format!("#{}", id)).collect();
        shape_items.push(format!("#{}", world_ax));
        let shape_rep = self.push_entity(format!(
            "ADVANCED_BREP_SHAPE_REPRESENTATION('{}',({}),#{})",
            solid.name,
            shape_items.join(","),
            geom_ctx
        ));
        self.push_entity(format!("SHAPE_DEFINITION_REPRESENTATION(#{},#{})", pds, shape_rep));
        if let Some(col) = rgb.or_else(|| solid.faces.values().find_map(|f| f.rgb_color)) {
            for &brep_id in &brep_ids {
                self.write_rgb_style(brep_id, geom_ctx, col);
            }
        }
        (pd, pds, shape_rep, brep_ids.first().copied().unwrap_or(0))
    }

    /// Compile a multi-part hierarchical AP242 STEP assembly (`NEXT_ASSEMBLY_USAGE_OCCURRENCE`
    /// + `ITEM_DEFINED_TRANSFORMATION` + RGB styles) so CAD tools open all positioned parts in one `.stp`.
    pub fn compile_assembly_to_stp_string(
        &mut self,
        assembly_name: &str,
        instances: &[StepAssemblyInstance<'_>],
    ) -> String {
        // S02/S15: an assembly is only as valid as its parts — never write a file whose part has
        // no body (an empty part would be silently skipped/truncated by CAD readers).
        if instances
            .iter()
            .any(|inst| validate_step_exportable_solid(inst.solid).is_err())
        {
            return String::new();
        }
        let (prod_ctx, pd_ctx, geom_ctx, _len_unit) = self.init_step_contexts();

        // Root assembly product
        let root_prod = self.push_entity(format!(
            "PRODUCT('{}','{}','',(#{}))",
            assembly_name, assembly_name, prod_ctx
        ));
        let root_pdf = self.push_entity(format!("PRODUCT_DEFINITION_FORMATION('','',#{})", root_prod));
        let root_pd = self.push_entity(format!("PRODUCT_DEFINITION('design','',#{},#{})", root_pdf, pd_ctx));
        let root_pds = self.push_entity(format!("PRODUCT_DEFINITION_SHAPE('','',#{})", root_pd));
        let root_origin_ax = self.write_axis2_placement_3d(
            "AsmOrigin",
            &Axis2Placement3D::new(Point3::origin(), Vector3::z(), Vector3::x()),
        );
        let root_shape_rep = self.push_entity(format!(
            "SHAPE_REPRESENTATION('{}',(#{}),#{})",
            assembly_name, root_origin_ax, geom_ctx
        ));
        self.push_entity(format!(
            "SHAPE_DEFINITION_REPRESENTATION(#{},#{})",
            root_pds, root_shape_rep
        ));

        // Emit unique master component solids once, then instantiate N occurrences with transforms
        let mut master_cache: HashMap<String, (u32, u32)> = HashMap::new();
        for (idx, inst) in instances.iter().enumerate() {
            let (child_pd, child_rep) = if let Some(&cached) = master_cache.get(inst.part_number) {
                cached
            } else {
                let (pd, rep) = if let Some(exact) = Self::try_extract_exact_brep(inst.solid) {
                    let (pd, _pds, rep, _brep) =
                        self.write_exact_shape_into_context(&exact, prod_ctx, pd_ctx, geom_ctx, inst.rgb);
                    (pd, rep)
                } else {
                    let (pd, rep, _fbrep) =
                        self.write_faceted_brep_into_context(inst.solid, prod_ctx, pd_ctx, geom_ctx, inst.rgb);
                    (pd, rep)
                };
                master_cache.insert(inst.part_number.to_string(), (pd, rep));
                (pd, rep)
            };

            let nauo = self.push_entity(format!(
                "NEXT_ASSEMBLY_USAGE_OCCURRENCE('NAUO_{}','{}','',#{},#{},$)",
                idx + 1,
                inst.instance_name,
                root_pd,
                child_pd
            ));
            let nauo_pds = self.push_entity(format!("PRODUCT_DEFINITION_SHAPE('','',#{})", nauo));

            let rx = inst.rotation_deg[0].to_radians();
            let ry = inst.rotation_deg[1].to_radians();
            let rz = inst.rotation_deg[2].to_radians();
            let rot = nalgebra::Rotation3::from_euler_angles(rx, ry, rz);
            let z_ax = rot * Vector3::z();
            let x_ax = rot * Vector3::x();
            let dst_ax = self.write_axis2_placement_3d(
                inst.instance_name,
                &Axis2Placement3D::new(Point3::from(inst.translation_mm), z_ax, x_ax),
            );
            let idt = self.push_entity(format!(
                "ITEM_DEFINED_TRANSFORMATION('','',#{},#{})",
                root_origin_ax, dst_ax
            ));
            let rep_rel = self.push_entity(format!(
                "(REPRESENTATION_RELATIONSHIP('','',#{},#{}) REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{}) SHAPE_REPRESENTATION_RELATIONSHIP())",
                child_rep, root_shape_rep, idt
            ));
            self.push_entity(format!(
                "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{},#{})",
                rep_rel, nauo_pds
            ));
        }

        self.render_part21_document(
            "AETHER-CAD Industrial Multi-Part Assembly Export",
            assembly_name,
            &step_export_timestamp(),
        )
    }

    /// Compile a multi-part **hierarchical** AP242 STEP assembly: one root product whose
    /// `NEXT_ASSEMBLY_USAGE_OCCURRENCE`s point at named L1 sub-assembly products, and every part
    /// instance hanging under its own L1 `PRODUCT_DEFINITION` instead of the root.
    ///
    /// [`Self::compile_assembly_to_stp_string`] writes a *flat* assembly: every `NAUO` shares one
    /// relating parent (the root product definition), so a 777-instance battery pack reads back as a
    /// single level and the audit reports `FLAT_ASSEMBLY_TREE` / `MISSING_SUBASSEMBLY_NODE`. This
    /// writer emits the real AP242 product hierarchy instead, and it is purely additive — the flat
    /// writer keeps its exact bytes.
    ///
    /// # Entity structure written
    /// * root: `PRODUCT` / `PRODUCT_DEFINITION_FORMATION` / `PRODUCT_DEFINITION` +
    ///   `SHAPE_REPRESENTATION` (identity axis, no geometry);
    /// * one `PRODUCT` / `PRODUCT_DEFINITION_FORMATION` / `PRODUCT_DEFINITION` +
    ///   `SHAPE_REPRESENTATION` (identity axis) per named group;
    /// * one identity `NEXT_ASSEMBLY_USAGE_OCCURRENCE` from the root definition to each L1
    ///   definition, carrying its own `ITEM_DEFINED_TRANSFORMATION` /
    ///   `REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION` /
    ///   `CONTEXT_DEPENDENT_SHAPE_REPRESENTATION` placement chain;
    /// * one `NEXT_ASSEMBLY_USAGE_OCCURRENCE` per part instance whose relating product definition is
    ///   **that L1 definition**, with the instance's own placement chain against the L1 shape
    ///   representation (same `ITEM_DEFINED_TRANSFORMATION` encoding as the flat writer).
    ///
    /// # Placement invariance
    /// The L1 product is placed at the assembly origin by an identity transform, and every identity
    /// `AXIS2_PLACEMENT_3D` used as a transform item is numerically `(origin, +Z, +X)`, so the
    /// composed placement root → L1 → part is numerically identical to the flat writer's single
    /// root → part transform: no instance moves.
    ///
    /// # Honesty (D17) and fail-closed behaviour
    /// A master part without an exact analytic B-Rep is written through the faceted writer (an honest
    /// `FACETED_BREP`, never a faked exact body); when that happens the file description carries a
    /// `DEGRADED:` note with the fallback count. The method returns an **empty string** — never a
    /// partial file — when an instance's solid is not an exportable body (S02/S15), when the
    /// hierarchy contains no instance at all, or when a caller-supplied name cannot be written as an
    /// ISO 10303-21 string literal.
    ///
    /// The first occurrence of a part number defines its shared master solid / product definition;
    /// later occurrences in any group reuse that master, exactly like the flat writer.
    pub fn compile_assembly_to_stp_hierarchy_string(
        &mut self,
        root_name: &str,
        groups: &[(String, Vec<StepAssemblyInstance<'_>>)],
    ) -> String {
        // S02/S15: an assembly is only as valid as its parts — never write a file whose hierarchy
        // references a part that has no body.
        if groups
            .iter()
            .flat_map(|(_, instances)| instances.iter())
            .any(|inst| validate_step_exportable_solid(inst.solid).is_err())
        {
            return String::new();
        }
        // No instance anywhere: there is no body to export, so fail closed rather than shipping a
        // hierarchy of empty products.
        if groups.iter().all(|(_, instances)| instances.is_empty()) {
            return String::new();
        }
        let Ok(root_label) = encode_step_string(root_name) else {
            return String::new();
        };
        let (prod_ctx, pd_ctx, geom_ctx, _len_unit) = self.init_step_contexts();

        // ---- root assembly product (same identity-axis pattern as the flat writer) ------------
        let root_prod = self.push_entity(format!("PRODUCT('{root_label}','{root_label}','',(#{prod_ctx}))"));
        let root_pdf = self.push_entity(format!("PRODUCT_DEFINITION_FORMATION('','',#{root_prod})"));
        let root_pd = self.push_entity(format!("PRODUCT_DEFINITION('design','',#{root_pdf},#{pd_ctx})"));
        let root_pds = self.push_entity(format!("PRODUCT_DEFINITION_SHAPE('','',#{root_pd})"));
        let root_origin_ax = self.write_axis2_placement_3d(
            "AsmOrigin",
            &Axis2Placement3D::new(Point3::origin(), Vector3::z(), Vector3::x()),
        );
        let root_shape_rep = self.push_entity(format!(
            "SHAPE_REPRESENTATION('{root_label}',(#{root_origin_ax}),#{geom_ctx})"
        ));
        self.push_entity(format!(
            "SHAPE_DEFINITION_REPRESENTATION(#{root_pds},#{root_shape_rep})"
        ));

        // Masters are shared across the L1 groups: one product definition per part number.
        let mut master_cache: HashMap<String, (u32, u32)> = HashMap::new();
        let mut faceted_masters: usize = 0;
        let mut instance_ordinal: usize = 0;
        for (group_index, (group_name, instances)) in groups.iter().enumerate() {
            let Ok(group_label) = encode_step_string(group_name) else {
                return String::new();
            };
            // ---- L1 sub-assembly product definition (the hierarchy node the audit looks for) ---
            let l1_prod = self.push_entity(format!("PRODUCT('{group_label}','{group_label}','',(#{prod_ctx}))"));
            let l1_pdf = self.push_entity(format!("PRODUCT_DEFINITION_FORMATION('','',#{l1_prod})"));
            let l1_pd = self.push_entity(format!("PRODUCT_DEFINITION('design','',#{l1_pdf},#{pd_ctx})"));
            let l1_pds = self.push_entity(format!("PRODUCT_DEFINITION_SHAPE('','',#{l1_pd})"));
            let l1_origin_ax = self.write_axis2_placement_3d(
                &format!("{group_label}_Origin"),
                &Axis2Placement3D::new(Point3::origin(), Vector3::z(), Vector3::x()),
            );
            let l1_shape_rep = self.push_entity(format!(
                "SHAPE_REPRESENTATION('{group_label}',(#{l1_origin_ax}),#{geom_ctx})"
            ));
            self.push_entity(format!("SHAPE_DEFINITION_REPRESENTATION(#{l1_pds},#{l1_shape_rep})"));

            // root -> L1 occurrence: identity placement (both identity axes are numerically the same
            // frame), so declaring the L1 level does not move any part geometry.
            let l1_nauo = self.push_entity(format!(
                "NEXT_ASSEMBLY_USAGE_OCCURRENCE('NAUO_L1_{}','{}','',#{},#{},$)",
                group_index + 1,
                group_label,
                root_pd,
                l1_pd
            ));
            let l1_nauo_pds = self.push_entity(format!("PRODUCT_DEFINITION_SHAPE('','',#{l1_nauo})"));
            let l1_idt = self.push_entity(format!(
                "ITEM_DEFINED_TRANSFORMATION('','',#{l1_origin_ax},#{root_origin_ax})"
            ));
            let l1_rep_rel = self.push_entity(format!(
                "(REPRESENTATION_RELATIONSHIP('','',#{l1_shape_rep},#{root_shape_rep}) \
                 REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{l1_idt}) SHAPE_REPRESENTATION_RELATIONSHIP())"
            ));
            self.push_entity(format!(
                "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{l1_rep_rel},#{l1_nauo_pds})"
            ));

            for inst in instances {
                // The occurrence name is caller data: escape it once and reuse it in every string slot.
                let Ok(occurrence_label) = encode_step_string(inst.instance_name) else {
                    return String::new();
                };
                let (child_pd, child_rep) = if let Some(&cached) = master_cache.get(inst.part_number) {
                    cached
                } else {
                    let (pd, rep) = if let Some(exact) = Self::try_extract_exact_brep(inst.solid) {
                        let (pd, _pds, rep, _brep) =
                            self.write_exact_shape_into_context(&exact, prod_ctx, pd_ctx, geom_ctx, inst.rgb);
                        (pd, rep)
                    } else {
                        faceted_masters += 1;
                        let (pd, rep, _fbrep) =
                            self.write_faceted_brep_into_context(inst.solid, prod_ctx, pd_ctx, geom_ctx, inst.rgb);
                        (pd, rep)
                    };
                    master_cache.insert(inst.part_number.to_string(), (pd, rep));
                    (pd, rep)
                };

                instance_ordinal += 1;
                // Part occurrence: the relating parent is the L1 product definition, not the root.
                let instance_nauo = self.push_entity(format!(
                    "NEXT_ASSEMBLY_USAGE_OCCURRENCE('NAUO_{}','{}','',#{},#{},$)",
                    instance_ordinal, occurrence_label, l1_pd, child_pd
                ));
                let instance_nauo_pds = self.push_entity(format!("PRODUCT_DEFINITION_SHAPE('','',#{instance_nauo})"));
                let rx = inst.rotation_deg[0].to_radians();
                let ry = inst.rotation_deg[1].to_radians();
                let rz = inst.rotation_deg[2].to_radians();
                let rot = nalgebra::Rotation3::from_euler_angles(rx, ry, rz);
                let z_ax = rot * Vector3::z();
                let x_ax = rot * Vector3::x();
                let dst_ax = self.write_axis2_placement_3d(
                    &occurrence_label,
                    &Axis2Placement3D::new(Point3::from(inst.translation_mm), z_ax, x_ax),
                );
                let idt = self.push_entity(format!("ITEM_DEFINED_TRANSFORMATION('','',#{l1_origin_ax},#{dst_ax})"));
                let rep_rel = self.push_entity(format!(
                    "(REPRESENTATION_RELATIONSHIP('','',#{child_rep},#{l1_shape_rep}) \
                     REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{idt}) SHAPE_REPRESENTATION_RELATIONSHIP())"
                ));
                self.push_entity(format!(
                    "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{rep_rel},#{instance_nauo_pds})"
                ));
            }
        }

        // D17: say in the shipped bytes when any master had to fall back to FACETED_BREP.
        let description = if faceted_masters == 0 {
            "AETHER-CAD Industrial Hierarchical Assembly Export".to_string()
        } else {
            format!(
                "AETHER-CAD Industrial Hierarchical Assembly Export [DEGRADED: {} of {} master part(s) have \
                 no exact analytic B-Rep and are written as FACETED_BREP]",
                faceted_masters,
                master_cache.len()
            )
        };
        self.render_part21_document(&description, &root_label, &step_export_timestamp())
    }
}

pub struct StepAssemblyInstance<'a> {
    pub instance_name: &'a str,
    pub part_number: &'a str,
    pub solid: &'a crate::brep::BRepSolid,
    pub translation_mm: [f64; 3],
    pub rotation_deg: [f64; 3],
    pub rgb: Option<[f64; 3]>,
}

// ===========================================================================
// D04 metadata authority: the STEP part name (`FILE_NAME` / `PRODUCT`)
// ===========================================================================

/// Encode one value as an ISO 10303-21 string literal body (the part between the quotes).
///
/// A Part 21 string has no escape character: a single quote is doubled (`''`), and non-ASCII text
/// must use the `\X2\`…`\X0\` UCS-2 hex encoding. Control characters cannot be represented at all
/// and are refused instead of being silently dropped (a dropped byte would make the file name a
/// different part name on disk than the caller asked for).
fn encode_step_string(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        return Err("the part name is empty (a STEP part name must be non-blank)".to_string());
    }
    if value.chars().any(char::is_control) {
        return Err(format!(
            "the part name {value:?} contains a control character, which cannot be written into an \
             ISO 10303-21 string"
        ));
    }
    Ok(if value.is_ascii() {
        value.replace('\'', "''")
    } else {
        let mut encoded = String::from("\\X2\\");
        for unit in value.encode_utf16() {
            let _ = write!(encoded, "{:04X}", unit);
        }
        encoded.push_str("\\X0\\");
        encoded
    })
}

/// Byte index of the closing quote of the Part 21 string literal that starts at `start_byte`
/// (which must point at an opening `'`). Doubled quotes inside the literal are skipped.
fn step_string_end(text: &str, start_byte: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.get(start_byte) != Some(&b'\'') {
        return None;
    }
    let mut i = start_byte + 1;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            if bytes.get(i + 1) == Some(&b'\'') {
                i += 2;
                continue;
            }
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Rewrite the first `count` string arguments of the first entity that starts with `token`
/// (for example `PRODUCT(`), leaving every other byte of the payload untouched.
fn rewrite_entity_strings(text: &str, token: &str, count: usize, new_value: &str) -> Result<String, String> {
    let token_at = text
        .find(token)
        .ok_or_else(|| format!("the STEP payload has no `{token}` entity to carry the part name"))?;
    let mut spans: Vec<(usize, usize)> = Vec::with_capacity(count);
    let mut cursor = token_at + token.len();
    for _ in 0..count {
        while matches!(
            text.as_bytes().get(cursor),
            Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n') | Some(b',')
        ) {
            cursor += 1;
        }
        if text.as_bytes().get(cursor) != Some(&b'\'') {
            return Err(format!(
                "the `{token}` entity does not have {count} leading string argument(s); refusing to \
                 rewrite metadata it cannot locate"
            ));
        }
        let end = step_string_end(text, cursor)
            .ok_or_else(|| format!("unterminated string in `{token}` entity of the STEP payload"))?;
        spans.push((cursor, end));
        cursor = end + 1;
    }
    let mut out = String::with_capacity(text.len() + count * 16);
    let mut copied = 0;
    for (open, close) in spans {
        out.push_str(&text[copied..open]);
        out.push('\'');
        out.push_str(new_value);
        out.push('\'');
        copied = close + 1;
    }
    out.push_str(&text[copied..]);
    Ok(out)
}

/// Attach the caller's **part name** to a serialised STEP payload (register D04).
///
/// `GeometryKernelTrait::write_step(handle)` has no name channel (contract D16 #19) and two writers
/// implement it: the analytic AP242 writer (which names the file after its last feature, e.g.
/// `FILE_NAME('drill_hole.stp',…) / PRODUCT('drill_hole','drill_hole',…)`) and OpenCASCADE (which
/// writes its defaults `FILE_NAME('Open CASCADE Shape Model',…) / PRODUCT('COMPOUND','COMPOUND',…)`).
/// The export layer is the only place that knows the requested `part_name`, so the name is attached
/// here — once, uniformly for both backends — instead of growing two writer-specific naming paths.
///
/// Only the two metadata sites change: the `FILE_NAME` name field becomes `<part_name>.stp` and the
/// first `PRODUCT` entity's id and name become `<part_name>` (the first product is the part itself;
/// in an assembly export it is the root). Geometry, topology, schema and all other header fields are
/// byte-identical. A payload that has no `FILE_NAME`/`PRODUCT` entity is an `Err`: an export that
/// cannot carry its requested name must fail explicitly rather than silently keep the internal name.
pub fn retitle_step_part_name(stp: &str, part_name: &str) -> Result<String, String> {
    if !stp.contains("ISO-10303-21") {
        return Err("the export payload is not an ISO 10303-21 (STEP) file".to_string());
    }
    let escaped = encode_step_string(part_name)?;
    let out = rewrite_entity_strings(stp, "FILE_NAME(", 1, &format!("{escaped}.stp"))?;
    rewrite_entity_strings(&out, "PRODUCT(", 2, &escaped)
}

/// Census of the AP242 PMI entities present in a serialised STEP payload (register M09/R56).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepPmiCensus {
    pub datum_features: usize,
    pub geometric_tolerances: usize,
    pub dimensional_sizes: usize,
    pub total: usize,
}

/// Count the AP242 PMI entities of a STEP payload by their entity names.
///
/// This is a *text census*, not a semantic import: it answers "how many PMI entities does this
/// file carry" for a caller that cannot run a full PMI-aware STEP reader. The names counted are
/// exactly those [`attach_ap242_pmi`] writes (`DATUM_FEATURE`, `GEOMETRIC_TOLERANCE`,
/// `DIMENSIONAL_SIZE_WITH_PATH`), so the count cannot drift from the writer.
pub fn census_step_pmi(stp: &str) -> StepPmiCensus {
    // Count only entity definitions (`#id = NAME(`) so a header string that happens to contain the
    // word cannot inflate the count.
    let count = |entity: &str| -> usize {
        let needle = format!("= {entity}(");
        stp.match_indices(&needle).count()
    };
    let datum_features = count("DATUM_FEATURE");
    let geometric_tolerances = count("GEOMETRIC_TOLERANCE");
    let dimensional_sizes = count("DIMENSIONAL_SIZE_WITH_PATH");
    StepPmiCensus {
        datum_features,
        geometric_tolerances,
        dimensional_sizes,
        total: datum_features + geometric_tolerances + dimensional_sizes,
    }
}

/// Attach the model's AP242 PMI annotations (tolerance-driven dimensional sizes, GD&T tolerances
/// and datum features) to an already serialised **AP242** STEP payload (register M09/R56).
///
/// Both export backends write the geometry with their own writer (analytic exact B-rep / OCCT
/// `write_step`), and neither writer channel can carry PMI — `GeometryKernelTrait::write_step`
/// takes no annotations (contract D16 #19). The export layer is the only place that knows the
/// model's tolerance snapshot, so the PMI entities are appended here, once, for both backends.
///
/// # Contract
/// * `annotations` empty → the payload is returned **unchanged**: a model without tolerated
///   parameters/files without GD&T carries no PMI entity (task WP-I2 action 3, "无公差的参数默认无
///   PMI"). This function never invents an annotation.
/// * non-AP242 payload → `Err`: PMI is AP242 semantics; writing `GEOMETRIC_TOLERANCE` into an
///   AP214 file would produce a file whose declared schema does not support it.
/// * a payload with no `DATA` section, or with no entity that can anchor the PMI (no
///   `PRODUCT_DEFINITION_SHAPE`, no shape representation, no `MANIFOLD_SOLID_BREP`) → `Err`
///   instead of dangling references.
///
/// # What is written (AETHER PMI profile)
/// The shape of the entities matches what [`StepPart21Writer`] writes when a solid already carries
/// [`StepPmiAnnotation`]s, and what the kernel's own [`crate::step_parser`] reads back:
///
/// * `DATUM_FEATURE('A',#anchor,.T.)`
/// * `GEOMETRIC_TOLERANCE('FLATNESS','FLATNESS',#length_measure,#anchor)`
/// * `DIMENSIONAL_SIZE_WITH_PATH('bore_d','plus_minus_bounds:24/0.021/-0.021',#anchor)`
///
/// It is a *recognisable PMI subset* attached to the shape representation, not a fully populated
/// AP242 tolerance-zone graph (no `TOLERANCE_ZONE`/`SHAPE_ASPECT` instances): the count and the
/// tolerance values are verifiable, the complete semantic model is not claimed.
pub fn attach_ap242_pmi(stp: &str, annotations: &[StepPmiAnnotation]) -> Result<String, String> {
    if annotations.is_empty() {
        return Ok(stp.to_string());
    }
    if stp.trim().is_empty() {
        return Err(
            "attach_ap242_pmi: the STEP payload is empty; refusing to attach PMI to an export that \
             has no geometry"
                .to_string(),
        );
    }
    let schema = step_file_schema(stp.as_bytes()).map_err(|error| {
        format!(
            "attach_ap242_pmi: the STEP payload carries no readable FILE_SCHEMA ({error}); refusing \
             to attach PMI to a file whose schema cannot be verified"
        )
    })?;
    if schema != StepSchema::Ap242 {
        return Err(format!(
            "attach_ap242_pmi: the STEP payload declares {} instead of AP242; PMI entities are AP242 \
             semantics and are not attached to a file whose declared schema does not support them",
            schema.as_str()
        ));
    }
    let end_iso = stp
        .rfind("END-ISO-10303-21;")
        .ok_or_else(|| "attach_ap242_pmi: the payload has no END-ISO-10303-21 terminator".to_string())?;
    let data_end = stp[..end_iso]
        .rfind("ENDSEC;")
        .ok_or_else(|| "attach_ap242_pmi: the payload has no DATA-section ENDSEC to insert before".to_string())?;
    let data_start = stp
        .find("DATA;")
        .ok_or_else(|| "attach_ap242_pmi: the payload has no DATA section".to_string())?;
    let data = &stp[data_start..data_end];
    let mut next_id = max_entity_id(data) + 1;
    // Prefer the product-definition shape the PMI is attached to; fall back to the shape
    // representation / the solid when a writer does not emit one (all three are legal anchors for
    // the profile this function writes, which references the shape by entity id).
    let anchor = [
        "PRODUCT_DEFINITION_SHAPE",
        "ADVANCED_BREP_SHAPE_REPRESENTATION",
        "SHAPE_REPRESENTATION",
        "MANIFOLD_SOLID_BREP",
    ]
    .iter()
    .find_map(|entity| entity_id_of(data, entity))
    .ok_or_else(|| {
        "attach_ap242_pmi: the payload has no PRODUCT_DEFINITION_SHAPE, shape representation \
             or MANIFOLD_SOLID_BREP to reference from the PMI entities; refusing to write dangling \
             references"
            .to_string()
    })?;
    let len_unit = entity_id_of(data, "(LENGTH_UNIT");
    // B1 (review WP-I2, rev-i2 2026-12-07): the id of every emitted entity is allocated and stored
    // **with its body** here. The previous version reserved ids while building the bodies but then
    // re-assigned ids sequentially at write time, so a `GEOMETRIC_TOLERANCE` kept referencing the
    // reserved-but-never-written `#measure` id: the tolerance-zone `LENGTH_MEASURE_WITH_UNIT`
    // became an orphan and the GD&T zone read back as 0.0 (dangling `#N` reference in the shipped
    // AP242 file). An id is now assigned exactly once, when the body is created, and the write loop
    // uses that id verbatim.
    let mut entities: Vec<(u32, String)> = Vec::new();
    for annotation in annotations {
        match annotation {
            StepPmiAnnotation::DatumFeature { label, .. } => {
                let escaped = encode_step_string(label)?;
                push_pmi_entity(
                    &mut entities,
                    &mut next_id,
                    format!("DATUM_FEATURE('{escaped}',#{anchor},.T.)"),
                );
            }
            StepPmiAnnotation::GeometricTolerance {
                kind,
                tolerance_zone_mm,
                datum_refs,
                ..
            } => {
                if !tolerance_zone_mm.is_finite() || *tolerance_zone_mm <= 0.0 {
                    return Err(format!(
                        "attach_ap242_pmi: geometric tolerance '{kind}' has zone {tolerance_zone_mm}, \
                         which is not a finite positive length; refusing to write it"
                    ));
                }
                let unit = match len_unit {
                    Some(unit) => unit,
                    None => push_pmi_entity(
                        &mut entities,
                        &mut next_id,
                        "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.))".to_string(),
                    ),
                };
                let measure = push_pmi_entity(
                    &mut entities,
                    &mut next_id,
                    format!(
                        "LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE({}),#{})",
                        StepPart21Writer::fmt_real(*tolerance_zone_mm),
                        unit
                    ),
                );
                let kind = encode_step_string(kind)?;
                // Datum references are carried in the description field (`KIND|datums:A,B`) rather
                // than appended as a Part 21 comment, so the kernel's own parser keeps reading the
                // entity as `GEOMETRIC_TOLERANCE(name, description, #measure, #anchor)`.
                let description = if datum_refs.is_empty() {
                    kind.clone()
                } else {
                    format!("{kind}|datums:{}", datum_refs.join(","))
                };
                push_pmi_entity(
                    &mut entities,
                    &mut next_id,
                    format!("GEOMETRIC_TOLERANCE('{kind}','{description}',#{measure},#{anchor})"),
                );
            }
            StepPmiAnnotation::DimensionalSizeWithTolerance {
                name,
                nominal_mm,
                upper_dev_mm,
                lower_dev_mm,
                ..
            } => {
                if !nominal_mm.is_finite() || !upper_dev_mm.is_finite() || !lower_dev_mm.is_finite() {
                    return Err(format!(
                        "attach_ap242_pmi: dimensional size '{name}' has a non-finite nominal or \
                         deviation ({nominal_mm}, {upper_dev_mm}, {lower_dev_mm}); refusing to write it"
                    ));
                }
                if upper_dev_mm < lower_dev_mm {
                    return Err(format!(
                        "attach_ap242_pmi: dimensional size '{name}' has upper deviation \
                         {upper_dev_mm} below its lower deviation {lower_dev_mm}; the band is empty"
                    ));
                }
                let escaped = encode_step_string(name)?;
                push_pmi_entity(
                    &mut entities,
                    &mut next_id,
                    format!(
                        "DIMENSIONAL_SIZE_WITH_PATH('{escaped}','plus_minus_bounds:{}/{}/{}',#{anchor})",
                        StepPart21Writer::fmt_real(*nominal_mm),
                        StepPart21Writer::fmt_real(*upper_dev_mm),
                        StepPart21Writer::fmt_real(*lower_dev_mm)
                    ),
                );
            }
        }
    }
    let mut out = String::with_capacity(stp.len() + entities.len() * 96);
    out.push_str(&stp[..data_end]);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    for (id, body) in &entities {
        let _ = writeln!(out, "#{id} = {body};");
    }
    out.push_str(&stp[data_end..]);
    Ok(out)
}

/// Allocate the next STEP entity id and store the body under that id (B1 fix, see
/// [`attach_ap242_pmi`]). The body may reference ids allocated earlier in the same batch; it must
/// never reference an id that will merely be assigned later by the writer.
fn push_pmi_entity(entities: &mut Vec<(u32, String)>, next_id: &mut u32, body: String) -> u32 {
    let id = *next_id;
    *next_id += 1;
    entities.push((id, body));
    id
}

/// Result of [`check_step_entity_graph`]: the entity graph of a STEP `DATA` section.
///
/// B1 (review WP-I2): an entity that references an id which the file never defines is a dangling
/// reference — a strict STEP reader drops the referencing entity (the GD&T tolerance zone read back
/// as 0.0 in the shipped file because its `LENGTH_MEASURE_WITH_UNIT` was never written under the id
/// the tolerance pointed at). Entity counts alone cannot detect that, so the graph is checked
/// directly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepEntityGraph {
    /// Number of `#id = …` definitions in the `DATA` section.
    pub definitions: usize,
    /// Number of distinct ids referenced anywhere in the `DATA` section.
    pub references: usize,
    /// Sorted ids that are referenced but never defined (empty = a closed graph).
    pub undefined_references: Vec<u32>,
}

/// Check the internal reference closure of a STEP payload's `DATA` section.
///
/// This is a **text-level graph check** (the kernel does not ship a full Part 21 schema validator):
/// it finds `#id = …` definitions and every `#id` occurrence inside the `DATA` section, and reports
/// the referenced ids that are never defined. A dangling reference is exactly the B1 defect class,
/// so both the generated PMI payload and the shipped evidence file are checked with it.
pub fn check_step_entity_graph(stp: &str) -> Result<StepEntityGraph, String> {
    if stp.trim().is_empty() {
        return Err("check_step_entity_graph: the STEP payload is empty".to_string());
    }
    let data_start = stp
        .find("DATA;")
        .ok_or_else(|| "check_step_entity_graph: the payload has no DATA section".to_string())?;
    let end_iso = stp
        .rfind("END-ISO-10303-21;")
        .ok_or_else(|| "check_step_entity_graph: the payload has no END-ISO-10303-21 terminator".to_string())?;
    let data_end = stp[..end_iso]
        .rfind("ENDSEC;")
        .ok_or_else(|| "check_step_entity_graph: the payload has no DATA-section ENDSEC".to_string())?;
    let data = &stp[data_start..data_end];
    let bytes = data.as_bytes();
    let mut definitions = std::collections::BTreeSet::new();
    let mut references = std::collections::BTreeSet::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'#' {
            index += 1;
            continue;
        }
        let start = index + 1;
        let mut end = start;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if end == start {
            index += 1;
            continue;
        }
        let Ok(id) = data[start..end].parse::<u32>() else {
            index = end;
            continue;
        };
        // A definition is `#id` optionally followed by whitespace and `=`; everything else is a
        // reference.
        let mut probe = end;
        while probe < bytes.len() && (bytes[probe] == b' ' || bytes[probe] == b'\t') {
            probe += 1;
        }
        if probe < bytes.len() && bytes[probe] == b'=' {
            definitions.insert(id);
        } else {
            references.insert(id);
        }
        index = end;
    }
    let undefined_references: Vec<u32> = references.difference(&definitions).copied().collect();
    Ok(StepEntityGraph {
        definitions: definitions.len(),
        references: references.len(),
        undefined_references,
    })
}

/// Highest `#<id>` referenced/defined in a STEP DATA chunk; `0` when there is none.
fn max_entity_id(data: &str) -> u32 {
    let bytes = data.as_bytes();
    let mut index = 0;
    let mut max = 0_u32;
    while index < bytes.len() {
        if bytes[index] == b'#' {
            let start = index + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end > start {
                if let Ok(value) = data[start..end].parse::<u32>() {
                    max = max.max(value);
                }
                index = end;
                continue;
            }
        }
        index += 1;
    }
    max
}

/// Id of the first entity whose definition starts with `entity_name` (`#12 = NAME(...)`).
///
/// `starts_with` matches the text right after the `=`, so `MANIFOLD_SOLID_BREP` and
/// `ADVANCED_MANIFOLD_SOLID_BREP` cannot be confused, and the anchor lookup for
/// `(LENGTH_UNIT` (a unit context starts with a parenthesis) works on the writer's own layout.
fn entity_id_of(data: &str, entity_name: &str) -> Option<u32> {
    let needle = format!("= {entity_name}");
    let mut search_from = 0;
    while let Some(found) = data[search_from..].find(&needle) {
        let absolute = search_from + found;
        // The `#id` must immediately precede the `=` (whitespace allowed).
        let before = data[..absolute].trim_end();
        if let Some(hash) = before.rfind('#') {
            let digits = before[hash + 1..].trim();
            if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(id) = digits.parse::<u32>() {
                    return Some(id);
                }
            }
        }
        search_from = absolute + needle.len();
    }
    None
}

#[cfg(test)]
mod wp03_ap242_schema {
    //! Contract D01/D17 (WP0.3): the analytic writer is the AP242 side of the product, and its
    //! bytes must stay readable by the kernel's own STEP reader. The assertions are made against
    //! the shipped bytes (`FILE_SCHEMA`, entity names), not against the writer's configuration.

    use aether_contracts::{step_file_schema, GeometryKernelTrait, StepSchema};

    use crate::tessellator::HybridGeometryKernel;

    #[test]
    fn analytic_export_is_ap242_and_roundtrips_through_the_kernel() {
        let kernel = HybridGeometryKernel::new();
        let handle = kernel
            .create_box(100.0, 80.0, 50.0, "box")
            .expect("create_box must succeed");
        let before = kernel
            .solid_metrics(handle)
            .expect("metrics must be readable")
            .volume_mm3;
        assert!(
            (before - 400_000.0).abs() < 1e-6,
            "100 x 80 x 50 box volume oracle, got {before}"
        );

        let bytes = kernel.write_step(handle).expect("write_step must succeed");
        let text = String::from_utf8_lossy(&bytes);
        assert_eq!(
            step_file_schema(&bytes).expect("the export must declare FILE_SCHEMA"),
            StepSchema::Ap242,
            "the analytic export must declare AP242 (register D01)"
        );
        assert!(
            text.contains("ADVANCED_FACE"),
            "the analytic export of a box must be an exact B-rep (ADVANCED_FACE), got kind {:?}",
            text.lines()
                .find(|line| line.contains("BREP"))
                .unwrap_or("<no BREP line>")
        );
        assert_eq!(
            text.matches("FACE_SURFACE(").count(),
            0,
            "a box must not fall back to the faceted FACE_SURFACE encoding"
        );

        let imported = kernel
            .read_step(&bytes)
            .expect("read_step must accept our own AP242 export");
        let after = kernel
            .solid_metrics(imported)
            .expect("metrics must be readable")
            .volume_mm3;
        let relative = (after - before).abs() / before;
        println!(
            "[WP0.3] analytic AP242 roundtrip volume before = {before:.15e}, after = {after:.15e}, rel = {relative:.6e}"
        );
        assert!(
            relative <= 1e-6,
            "AP242 roundtrip volume drift {relative:.3e} > 1e-6 (before {before:.15e}, after {after:.15e})"
        );
    }
}

#[cfg(test)]
mod hierarchical_assembly_tree {
    //! T1: the hierarchical assembly writer must keep the flat writer's placement geometry while
    //! turning the named L1 groups into real `PRODUCT_DEFINITION` parents in the `NAUO` tree.

    use super::{check_step_entity_graph, StepAssemblyInstance, StepPart21Writer};
    use crate::brep::make_box_brep;
    use std::collections::HashMap;

    /// `(entity id, entity body without the trailing ';')` for every `#id = ENTITY(...);` line. The
    /// writer emits one entity per line, so line splitting is a faithful reader for this test.
    fn step_entity_bodies(stp: &str) -> Vec<(u32, String)> {
        stp.lines()
            .filter_map(|line| {
                let rest = line.trim().strip_prefix('#')?;
                let (id, body) = rest.split_once(" = ")?;
                Some((id.parse().ok()?, body.strip_suffix(';')?.to_string()))
            })
            .collect()
    }

    /// Every `#N` reference in one entity argument list, in textual order.
    fn step_refs(args: &str) -> Vec<u32> {
        let mut refs = Vec::new();
        let mut rest = args;
        while let Some(hash) = rest.find('#') {
            let after = &rest[hash + 1..];
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(id) = digits.parse() {
                refs.push(id);
            }
            rest = &after[digits.len()..];
        }
        refs
    }

    /// The first ISO 10303-21 string literal body of one entity argument list (the names in this test
    /// carry no doubled quotes, so the first closing quote terminates the literal).
    fn first_step_string(args: &str) -> Option<String> {
        let open = args.find('\'')?;
        let rest = &args[open + 1..];
        let close = rest.find('\'')?;
        Some(rest[..close].to_string())
    }

    /// Every distinct `CARTESIAN_POINT(...)` body of the payload, with its occurrence count.
    fn cartesian_point_counts(stp: &str) -> HashMap<String, usize> {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for (_id, body) in step_entity_bodies(stp) {
            if body.starts_with("CARTESIAN_POINT(") {
                *counts.entry(body).or_insert(0) += 1;
            }
        }
        counts
    }

    fn place<'a>(
        instance_name: &'a str,
        part_number: &'a str,
        solid: &'a crate::brep::BRepSolid,
        xyz: [f64; 3],
    ) -> StepAssemblyInstance<'a> {
        StepAssemblyInstance {
            instance_name,
            part_number,
            solid,
            translation_mm: xyz,
            rotation_deg: [0.0, 0.0, 0.0],
            rgb: None,
        }
    }

    #[test]
    fn hierarchy_creates_l1_product_definitions_and_keeps_placements() {
        let part_a = make_box_brep(10.0, 11.0, 12.0, "PART-A");
        let part_b = make_box_brep(20.0, 21.0, 22.0, "PART-B");
        let groups: Vec<(String, Vec<StepAssemblyInstance<'_>>)> = vec![
            (
                "BAT-MOD-ASM".to_string(),
                vec![
                    place("A_1", "PART-A", &part_a, [10.0, 0.0, 0.0]),
                    StepAssemblyInstance {
                        instance_name: "B_1",
                        part_number: "PART-B",
                        solid: &part_b,
                        translation_mm: [20.0, 0.0, 0.0],
                        rotation_deg: [0.0, 0.0, 0.0],
                        rgb: Some([0.2, 0.3, 0.4]),
                    },
                ],
            ),
            (
                "BOX-ASM".to_string(),
                vec![StepAssemblyInstance {
                    instance_name: "A_2",
                    part_number: "PART-A",
                    solid: &part_a,
                    translation_mm: [0.0, 40.0, 0.0],
                    rotation_deg: [0.0, 0.0, 90.0],
                    rgb: None,
                }],
            ),
        ];

        let hierarchy = StepPart21Writer::new(true).compile_assembly_to_stp_hierarchy_string("BAT-ASM", &groups);
        assert!(
            !hierarchy.is_empty(),
            "a valid hierarchy must compile to a STEP payload, not the fail-closed empty string"
        );
        let graph = check_step_entity_graph(&hierarchy).expect("the hierarchy must have a DATA section");
        assert!(
            graph.undefined_references.is_empty(),
            "the hierarchy payload must be reference-closed, dangling: {:?}",
            graph.undefined_references
        );

        let bodies = step_entity_bodies(&hierarchy);
        let mut product_names: HashMap<u32, String> = HashMap::new();
        let mut pdf_product: HashMap<u32, u32> = HashMap::new();
        let mut pd_pdf: HashMap<u32, u32> = HashMap::new();
        let mut occurrence_edges: Vec<(u32, u32)> = Vec::new();
        let mut idt_count = 0_usize;
        for (id, body) in &bodies {
            if let Some(args) = body.strip_prefix("PRODUCT(") {
                product_names.insert(*id, first_step_string(args).expect("PRODUCT carries a name"));
            } else if let Some(args) = body.strip_prefix("PRODUCT_DEFINITION_FORMATION(") {
                pdf_product.insert(*id, step_refs(args)[0]);
            } else if let Some(args) = body.strip_prefix("PRODUCT_DEFINITION(") {
                pd_pdf.insert(*id, step_refs(args)[0]);
            } else if let Some(args) = body.strip_prefix("NEXT_ASSEMBLY_USAGE_OCCURRENCE(") {
                let refs = step_refs(args);
                occurrence_edges.push((refs[0], refs[1]));
            } else if body.starts_with("ITEM_DEFINED_TRANSFORMATION(") {
                idt_count += 1;
            }
        }
        // Resolve every product definition to the PRODUCT name its formation chain carries.
        let mut pd_names: HashMap<u32, String> = HashMap::new();
        for (&pd, &pdf) in &pd_pdf {
            if let Some(&prod) = pdf_product.get(&pdf) {
                if let Some(name) = product_names.get(&prod) {
                    pd_names.insert(pd, name.clone());
                }
            }
        }
        assert_eq!(
            pd_names.len(),
            pd_pdf.len(),
            "every PRODUCT_DEFINITION must resolve to a named PRODUCT"
        );

        // 1 root -> 2 L1 occurrences + 3 part occurrences.
        assert_eq!(occurrence_edges.len(), 5, "expected 2 L1 + 3 part NAUO occurrences");
        assert_eq!(
            idt_count, 5,
            "every NAUO occurrence must carry its own placement transform"
        );

        let mut children_by_parent: HashMap<String, Vec<String>> = HashMap::new();
        for (parent, child) in &occurrence_edges {
            let parent_name = pd_names
                .get(parent)
                .expect("NAUO parent must be a known product definition");
            let child_name = pd_names
                .get(child)
                .expect("NAUO child must be a known product definition");
            children_by_parent
                .entry(parent_name.clone())
                .or_default()
                .push(child_name.clone());
        }
        let mut root_children = children_by_parent
            .remove("BAT-ASM")
            .expect("the root must own occurrences");
        root_children.sort();
        assert_eq!(
            root_children,
            ["BAT-MOD-ASM", "BOX-ASM"],
            "the root must own the L1 sub-assemblies, not the flat part instances"
        );
        let mut module_children = children_by_parent
            .remove("BAT-MOD-ASM")
            .expect("BAT-MOD-ASM must own its part occurrences");
        module_children.sort();
        assert_eq!(module_children, ["PART-A", "PART-B"]);
        let mut box_children = children_by_parent
            .remove("BOX-ASM")
            .expect("BOX-ASM must own its part occurrences");
        box_children.sort();
        assert_eq!(box_children, ["PART-A"]);
        assert!(
            children_by_parent.is_empty(),
            "unexpected NAUO parent(s): {:?}",
            children_by_parent.keys().collect::<Vec<_>>()
        );

        // The audit's MISSING_SUBASSEMBLY_NODE also reads PRODUCT names directly, so the required L1
        // node must be a real PRODUCT, not only an NAUO description.
        for required in ["BAT-MOD-ASM", "BOX-ASM"] {
            assert!(
                hierarchy.contains(&format!("PRODUCT('{required}','{required}'")),
                "'{required}' must be written as a PRODUCT entity"
            );
        }

        // Same instances through the flat writer: every cartesian point of the flat payload must
        // still be present in the hierarchy (the L1 level is an identity transform), so neither the
        // master geometry nor a placement moved.
        let flat_instances: Vec<StepAssemblyInstance<'_>> = vec![
            place("A_1", "PART-A", &part_a, [10.0, 0.0, 0.0]),
            StepAssemblyInstance {
                instance_name: "B_1",
                part_number: "PART-B",
                solid: &part_b,
                translation_mm: [20.0, 0.0, 0.0],
                rotation_deg: [0.0, 0.0, 0.0],
                rgb: Some([0.2, 0.3, 0.4]),
            },
            StepAssemblyInstance {
                instance_name: "A_2",
                part_number: "PART-A",
                solid: &part_a,
                translation_mm: [0.0, 40.0, 0.0],
                rotation_deg: [0.0, 0.0, 90.0],
                rgb: None,
            },
        ];
        let flat = StepPart21Writer::new(true).compile_assembly_to_stp_string("BAT-ASM", &flat_instances);
        assert!(!flat.is_empty(), "the flat reference payload must compile");
        let flat_points = cartesian_point_counts(&flat);
        let hierarchy_points = cartesian_point_counts(&hierarchy);
        for (point, &flat_occurrences) in &flat_points {
            let hierarchy_occurrences = hierarchy_points.get(point).copied().unwrap_or(0);
            assert!(
                hierarchy_occurrences >= flat_occurrences,
                "hierarchy lost {flat_occurrences} instance(s) of flat placement point {point} \
                 (found {hierarchy_occurrences})"
            );
        }
    }
}

#[cfg(test)]
mod export_timestamp {
    //! Iron law 10: the `FILE_NAME` stamp is the **real** export instant. The writer used to emit
    //! the frozen literal `2026-11-26T00:00:00` into every STEP, which is dishonest metadata and
    //! floods the spec audit with one `P2 STALE_STEP_TIMESTAMP` per exported part (71 findings in
    //! the FSEC battery pack that buried the findings that mattered).

    use super::{civil_from_days, step_export_timestamp, StepAssemblyInstance, StepPart21Writer};
    use crate::tessellator::HybridGeometryKernel;
    use aether_contracts::GeometryKernelTrait;

    /// `AETHER_STEP_TIMESTAMP` is process-global, so the tests that touch it must not overlap.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn lock_env() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The retired literal. Any EXACT export still carrying it is a regression of this fix.
    const RETIRED_LITERAL: &str = "2026-11-26T00:00:00";

    fn exported_box_step() -> String {
        let kernel = HybridGeometryKernel::new();
        let handle = kernel.create_box(10.0, 10.0, 10.0, "ts_box").expect("create_box");
        let bytes = kernel.write_step(handle).expect("write_step");
        String::from_utf8_lossy(&bytes).into_owned()
    }

    #[test]
    fn civil_from_days_matches_known_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1), "epoch");
        assert_eq!(civil_from_days(-1), (1969, 12, 31), "pre-epoch");
        assert_eq!(civil_from_days(19_723), (2024, 1, 1), "2024-01-01");
        assert_eq!(civil_from_days(20_000), (2024, 10, 4), "2024-10-04");
        assert_eq!(civil_from_days(11_016), (2000, 2, 29), "leap day 2000-02-29");
    }

    #[test]
    fn default_stamp_is_the_current_utc_instant() {
        let _guard = lock_env();
        std::env::remove_var("AETHER_STEP_TIMESTAMP");

        let stamp = step_export_timestamp();
        let bytes = stamp.as_bytes();
        assert_eq!(bytes.len(), 19, "stamp '{stamp}' is not YYYY-MM-DDTHH:MM:SS");
        for (index, byte) in bytes.iter().enumerate() {
            match index {
                4 | 7 => assert_eq!(*byte, b'-', "stamp '{stamp}': separator at {index}"),
                10 => assert_eq!(*byte, b'T', "stamp '{stamp}': 'T' at 10"),
                13 | 16 => assert_eq!(*byte, b':', "stamp '{stamp}': ':' at {index}"),
                _ => assert!(byte.is_ascii_digit(), "stamp '{stamp}': digit at {index}"),
            }
        }
        assert_ne!(stamp, RETIRED_LITERAL, "the retired frozen literal is back");

        // The date half must be today (UTC), not a value frozen at build time.
        let now_days = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after the epoch")
            .as_secs()
            / 86_400) as i64;
        let (year, month, day) = civil_from_days(now_days);
        assert_eq!(
            &stamp[..10],
            format!("{year:04}-{month:02}-{day:02}"),
            "stamp '{stamp}' does not carry today's date"
        );
    }

    #[test]
    fn pinned_stamp_reaches_the_file_name_header() {
        let _guard = lock_env();
        std::env::set_var("AETHER_STEP_TIMESTAMP", "2031-05-06T07:08:09");

        assert_eq!(step_export_timestamp(), "2031-05-06T07:08:09");
        let text = exported_box_step();
        assert!(
            text.contains("FILE_NAME('ts_box.stp','2031-05-06T07:08:09'"),
            "the pinned stamp must reach FILE_NAME verbatim; header was:\n{}",
            text.lines().take(5).collect::<Vec<_>>().join("\n")
        );
        assert!(
            !text.contains(RETIRED_LITERAL),
            "a pinned export must not contain the retired literal"
        );

        // A blank pin falls back to the clock instead of writing an empty stamp.
        std::env::set_var("AETHER_STEP_TIMESTAMP", "   ");
        assert_ne!(step_export_timestamp(), "   ");
        std::env::remove_var("AETHER_STEP_TIMESTAMP");
    }

    #[test]
    fn assembly_exports_carry_the_same_stamp() {
        use crate::brep::make_box_brep;

        let _guard = lock_env();
        std::env::set_var("AETHER_STEP_TIMESTAMP", "2031-05-06T07:08:09");

        let part = make_box_brep(10.0, 11.0, 12.0, "PART-A");
        let place = || StepAssemblyInstance {
            instance_name: "A_1",
            part_number: "PART-A",
            solid: &part,
            translation_mm: [0.0, 0.0, 0.0],
            rotation_deg: [0.0, 0.0, 0.0],
            rgb: None,
        };

        let flat = StepPart21Writer::new(true).compile_assembly_to_stp_string("BAT-ASM", &[place()]);
        assert!(flat.contains("'2031-05-06T07:08:09'"), "flat assembly stamp missing");
        assert!(!flat.contains("2026-11-29"), "flat assembly kept the retired literal");

        let groups = vec![("BAT-MOD-ASM".to_string(), vec![place()])];
        let hierarchy = StepPart21Writer::new(true).compile_assembly_to_stp_hierarchy_string("BAT-ASM", &groups);
        assert!(!hierarchy.is_empty(), "the hierarchy must compile");
        assert!(
            hierarchy.contains("'2031-05-06T07:08:09'"),
            "hierarchical assembly stamp missing; header was:\n{}",
            hierarchy.lines().take(5).collect::<Vec<_>>().join("\n")
        );
        assert!(
            !hierarchy.contains("2026-11-29"),
            "hierarchical assembly kept the retired literal"
        );

        std::env::remove_var("AETHER_STEP_TIMESTAMP");
    }
}
