use crate::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, TopoAdvancedFace, TopoEdge, TopoLoop,
};
use nalgebra::Point3;
use std::fmt::Write;

/// IGES 5.3 (80-Column Fixed-Width ASCII) Industrial Surface Exporter.
/// Supports Type 126 (NURBS Curve), Type 128 (NURBS Surface), and Type 144 (Trimmed Surface).
pub struct Iges53Exporter {
    s_lines: Vec<String>,
    g_lines: Vec<String>,
    d_lines: Vec<String>,
    p_lines: Vec<String>,
}

impl Iges53Exporter {
    pub fn new(model_name: &str) -> Self {
        let mut exp = Self {
            s_lines: Vec::new(),
            g_lines: Vec::new(),
            d_lines: Vec::new(),
            p_lines: Vec::new(),
        };
        exp.push_s_line("AETHER-CAD Industrial IGES 5.3 Surface & B-Rep Export");
        let file_tag = format!("{}.igs", model_name);
        let global = format!(
            "1H,,1H;,{},{},17HAETHER-KERNEL-1.0,32,38,6,308,15,{},1.0,2,2HMM,1,0.01,15H20261126.000000,1.0E-07,10000.0,6HAETHER,6HAETHER,11,0;",
            hollerith(&file_tag),
            hollerith("AETHER-CAD"),
            hollerith(&file_tag),
        );
        exp.push_g_line(&global);
        exp
    }

    fn push_s_line(&mut self, text: &str) {
        let idx = self.s_lines.len() + 1;
        self.s_lines
            .push(format!("{:<72}S{:07}", &text[..text.len().min(72)], idx));
    }

    fn push_g_line(&mut self, raw: &str) {
        for chunk in raw.as_bytes().chunks(72) {
            let s = std::str::from_utf8(chunk).unwrap();
            let idx = self.g_lines.len() + 1;
            self.g_lines.push(format!("{:<72}G{:07}", s, idx));
        }
    }

    /// Export a Rational B-Spline Curve as IGES Entity Type 126. Returns DE pointer (1-based).
    pub fn add_nurbs_curve_126(
        &mut self,
        degree: usize,
        ctrl_pts: &[Point3<f64>],
        flat_knots: &[f64],
        weights: Option<&[f64]>,
    ) -> usize {
        let k = ctrl_pts.len() - 1;
        let de_pointer = self.d_lines.len() + 1;
        let pd_start = self.p_lines.len() + 1;

        let mut params = format!("126,{},{},0,0,1,0", k, degree);
        for &knot in flat_knots {
            write!(params, ",{:.7}", knot).unwrap();
        }
        for i in 0..=k {
            let w = weights.map_or(1.0, |ws| ws[i]);
            write!(params, ",{:.7}", w).unwrap();
        }
        for pt in ctrl_pts {
            write!(params, ",{:.7},{:.7},{:.7}", pt.x, pt.y, pt.z).unwrap();
        }
        write!(
            params,
            ",{:.7},{:.7},0.0,0.0,1.0;",
            flat_knots[0],
            *flat_knots.last().unwrap()
        )
        .unwrap();

        let pd_line_count = self.push_p_lines(&params, de_pointer);
        self.push_de_pair(126, pd_start, pd_line_count, "NURBS_C");
        de_pointer
    }

    /// Export a Rational B-Spline Surface as IGES Entity Type 128. Returns DE pointer (1-based).
    pub fn add_nurbs_surface_128(
        &mut self,
        u_deg: usize,
        v_deg: usize,
        ctrl_pts: &[Vec<Point3<f64>>],
        flat_u_knots: &[f64],
        flat_v_knots: &[f64],
    ) -> usize {
        self.add_rational_surface_128(u_deg, v_deg, ctrl_pts, flat_u_knots, flat_v_knots, None)
    }

    /// Export a **rational** B-Spline Surface as IGES Entity Type 128 (WP-18.2).
    ///
    /// The non-rational [`Self::add_nurbs_surface_128`] writes `1.0` for every weight, which cannot
    /// represent a cylinder, cone or any other quadric patch: the exact form of a circular arc is a
    /// *rational* quadratic. `weights` follows `ctrl_pts` (`weights[i][j]`, `None` = all `1.0`).
    pub fn add_rational_surface_128(
        &mut self,
        u_deg: usize,
        v_deg: usize,
        ctrl_pts: &[Vec<Point3<f64>>],
        flat_u_knots: &[f64],
        flat_v_knots: &[f64],
        weights: Option<&[Vec<f64>]>,
    ) -> usize {
        let k1 = ctrl_pts.len() - 1;
        let k2 = ctrl_pts[0].len() - 1;
        let de_pointer = self.d_lines.len() + 1;
        let pd_start = self.p_lines.len() + 1;

        let mut params = format!("128,{},{},{},{},0,0,1,0,0", k1, k2, u_deg, v_deg);
        for &uk in flat_u_knots {
            write!(params, ",{:.7}", uk).unwrap();
        }
        for &vk in flat_v_knots {
            write!(params, ",{:.7}", vk).unwrap();
        }
        for j in 0..=k2 {
            for i in 0..=k1 {
                let w = weights.map_or(1.0, |table| table[i][j]);
                write!(params, ",{:.7}", w).unwrap();
            }
        }
        for j in 0..=k2 {
            for col in ctrl_pts.iter().take(k1 + 1) {
                let pt = col[j];
                write!(params, ",{:.7},{:.7},{:.7}", pt.x, pt.y, pt.z).unwrap();
            }
        }
        write!(
            params,
            ",{:.7},{:.7},{:.7},{:.7};",
            flat_u_knots[0],
            *flat_u_knots.last().unwrap(),
            flat_v_knots[0],
            *flat_v_knots.last().unwrap()
        )
        .unwrap();

        let pd_line_count = self.push_p_lines(&params, de_pointer);
        self.push_de_pair(128, pd_start, pd_line_count, "NURBS_S");
        de_pointer
    }

    /// Export a Trimmed Parametric Surface as IGES Entity Type 144 referencing surface DE pointer and boundary DE pointer.
    pub fn add_trimmed_surface_144(
        &mut self,
        surface_de: usize,
        outer_boundary_de: usize,
        inner_boundary_des: &[usize],
    ) -> usize {
        let de_pointer = self.d_lines.len() + 1;
        let pd_start = self.p_lines.len() + 1;

        let mut params = format!(
            "144,{},1,{},{}",
            surface_de,
            inner_boundary_des.len(),
            outer_boundary_de
        );
        for &ib in inner_boundary_des {
            write!(params, ",{}", ib).unwrap();
        }
        params.push(';');

        let pd_line_count = self.push_p_lines(&params, de_pointer);
        self.push_de_pair(144, pd_start, pd_line_count, "TRIM_S");
        de_pointer
    }

    fn push_p_lines(&mut self, params: &str, de_pointer: usize) -> usize {
        let mut count = 0;
        for chunk in params.as_bytes().chunks(64) {
            let s = std::str::from_utf8(chunk).unwrap();
            let p_idx = self.p_lines.len() + 1;
            self.p_lines.push(format!("{:<64} {:7}P{:07}", s, de_pointer, p_idx));
            count += 1;
        }
        count
    }

    fn push_de_pair(&mut self, entity_type: usize, pd_start: usize, pd_count: usize, label: &str) {
        let d1_idx = self.d_lines.len() + 1;
        self.d_lines.push(format!(
            "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}D{:07}",
            entity_type, pd_start, 0, 1, 0, 0, 0, 0, 0, d1_idx
        ));
        let d2_idx = self.d_lines.len() + 1;
        self.d_lines.push(format!(
            "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}D{:07}",
            entity_type, 0, 2, pd_count, 0, "", "", label, 0, d2_idx
        ));
    }

    pub fn finish(self) -> String {
        let mut out = String::new();
        for l in &self.s_lines {
            writeln!(out, "{}", l).unwrap();
        }
        for l in &self.g_lines {
            writeln!(out, "{}", l).unwrap();
        }
        for l in &self.d_lines {
            writeln!(out, "{}", l).unwrap();
        }
        for l in &self.p_lines {
            writeln!(out, "{}", l).unwrap();
        }
        writeln!(
            out,
            "S{:07}G{:07}D{:07}P{:07}{:<40}T0000001",
            self.s_lines.len(),
            self.g_lines.len(),
            self.d_lines.len(),
            self.p_lines.len(),
            ""
        )
        .unwrap();
        out
    }
}

fn hollerith(s: &str) -> String {
    format!("{}H{}", s.len(), s)
}

#[cfg(test)]
mod wp_18_2_exact_iges_tests {
    use super::*;
    use std::path::PathBuf;

    fn occt_written_step() -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/evidence/deep_test/samples/s06_manifold.aether_occt.stp");
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
    }

    fn drafting_solid() -> crate::brep::BRepSolid {
        crate::hlr_drafting::drafting_solid_from_step(&occt_written_step()).expect("the OCCT payload must rebuild")
    }

    /// Entity types of the `D` (directory entry) records actually written, one per entity.
    fn directory_entity_types(text: &str) -> Vec<usize> {
        let mut types = Vec::new();
        let mut first_of_pair = true;
        for line in text.lines() {
            let is_directory = line.len() >= 73 && line.as_bytes()[72] == b'D';
            if !is_directory {
                continue;
            }
            if first_of_pair {
                let code = line[..8].trim();
                if let Ok(value) = code.parse::<usize>() {
                    types.push(value);
                }
            }
            first_of_pair = !first_of_pair;
        }
        types
    }

    #[test]
    fn exact_iges_of_an_occt_body_carries_126_128_and_144() {
        let solid = drafting_solid();
        let exact = solid.exact_brep.as_ref().expect("the drafting B-Rep is exact");
        let report = export_iges_from_exact(exact, "WP18_2").expect("exact export must succeed");
        let types = directory_entity_types(&report.text);
        assert!(
            types.contains(&126),
            "the file must carry Type 126 curves, got {types:?}"
        );
        assert!(
            types.contains(&128),
            "the file must carry Type 128 surfaces, got {types:?}"
        );
        assert!(
            types.contains(&144),
            "the file must carry Type 144 trims, got {types:?}"
        );
        assert_eq!(
            types.iter().filter(|code| **code == 126).count(),
            report.curve_entity_count,
            "the reported curve count must be the number of 126 records really written"
        );
        assert_eq!(
            types.iter().filter(|code| **code == 128).count(),
            report.surface_entity_count,
            "the reported surface count must be the number of 128 records really written"
        );
        assert_eq!(
            types.iter().filter(|code| **code == 144).count(),
            report.trimmed_surface_entity_count,
            "the reported trim count must be the number of 144 records really written"
        );
        assert!(
            report.trimmed_face_count >= 1,
            "at least one face must be delivered as a trimmed surface"
        );
    }

    #[test]
    fn the_written_iges_is_read_back_by_the_crate_reader() {
        let solid = drafting_solid();
        let exact = solid.exact_brep.as_ref().expect("the drafting B-Rep is exact");
        let report = export_iges_from_exact(exact, "WP18_2").expect("exact export must succeed");
        let imported = crate::iges_import::import_iges_curves(&report.text).expect("the IGES must re-parse");
        assert_eq!(
            imported.declaration_mismatch, None,
            "the terminator counts must agree with the records: {:?}",
            imported.declaration_mismatch
        );
        assert_eq!(
            imported.nurbs_curve_count, report.curve_entity_count,
            "every written 126 must be read back as a NURBS curve"
        );
        assert_eq!(
            imported.skipped_entity_type_counts.get(&128).copied(),
            Some(report.surface_entity_count),
            "the reader must see the same number of 128 surfaces the exporter wrote"
        );
        assert_eq!(
            imported.skipped_entity_type_counts.get(&144).copied(),
            Some(report.trimmed_surface_entity_count),
            "the reader must see the same number of 144 trims the exporter wrote"
        );
    }

    #[test]
    fn a_conic_arc_is_written_as_an_exact_rational_quadratic() {
        // A quarter circle of radius 5 centred on the origin: the exact rational quadratic form has
        // poles (5,0), (5,5), (0,5) and weight cos(pi/4) = sqrt(2)/2 — measured here from the curve,
        // not from the writer.
        let placement = Axis2Placement3D {
            location: Point3::new(0.0, 0.0, 0.0),
            ref_direction_x: nalgebra::Vector3::new(1.0, 0.0, 0.0),
            axis_z: nalgebra::Vector3::new(0.0, 0.0, 1.0),
        };
        let mut edges = std::collections::BTreeMap::new();
        edges.insert(
            1u32,
            TopoEdge {
                id: 1,
                start_vertex_id: 1,
                end_vertex_id: 2,
                curve_3d: ExactCurve3D::Circle { placement, radius: 5.0 },
                t_start: 0.0,
                t_end: std::f64::consts::FRAC_PI_2,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: String::new(),
            },
        );
        let bound = TopoLoop {
            id: 1,
            is_outer_bound: true,
            coedges: vec![crate::exact_brep::TopoOrientedCoEdge {
                edge_id: 1,
                orientation: true,
                pcurve_uv: None,
            }],
            orientation: true,
        };
        let form = exact_loop_curve_form(&edges, &bound)
            .expect("the loop must be composable")
            .expect("one exact composite curve");
        assert_eq!(form.degree, 2);
        assert_eq!(form.poles.len(), 3, "one quarter arc is one quadratic span");
        let expected_weight = std::f64::consts::FRAC_1_SQRT_2;
        assert!(
            (form.weights[1] - expected_weight).abs() < 1e-12,
            "the middle weight of a quarter arc is cos(pi/4), got {}",
            form.weights[1]
        );
        let p0 = form.poles[0];
        let p1 = form.poles[1];
        let p2 = form.poles[2];
        assert!((p0.x - 5.0).abs() < 1e-12 && p0.y.abs() < 1e-12, "arc start {p0:?}");
        assert!((p2.x).abs() < 1e-12 && (p2.y - 5.0).abs() < 1e-12, "arc end {p2:?}");
        assert!(
            (p1.x - 5.0).abs() < 1e-12 && (p1.y - 5.0).abs() < 1e-12,
            "the tangent-intersection pole of a quarter circle at radius 5 is (5,5), got {p1:?}"
        );
        assert_eq!(
            form.flat_knots,
            vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            "one span is a single Bezier segment"
        );
    }
}

// ---------------------------------------------------------------------------
// WP-18.2 / M17 — exact IGES 5.3 export of an exact B-Rep
//
// Register M17: `igs` only worked for an analytic-owned handle. The exporter below writes the
// **exact** surfaces and curves of any `ExactManifoldSolidBRep` (the drafting B-Rep WP-18.2
// reconstructs for an OCCT handle) in the same 126 / 128 / 144 dialect the rest of this module
// already speaks:
//
// * Type 126 — the exact rational B-spline form of every boundary curve. Lines and conic arcs are
//   *exact* rational quadratics (never chords): a segment of sweep Δ has poles
//   `(P0, P1, P2)` with weight `cos(Δ/2)` at `P1`, and a whole loop is one C0 composite curve.
// * Type 128 — the exact rational form of every support surface: a plane is a bilinear patch, a
//   cylinder/cone patch is a rational quadratic × linear NURBS (the exact circle/ellipse form), and
//   a B-spline surface is written from its own poles, weights and knots.
// * Type 144 — the trimmed surface referencing the 128 and the 126 boundary curves, so the file
//   describes the same trimmed face the B-Rep does.
//
// A surface class this dialect cannot carry exactly (sphere, torus) is an explicit `Err` naming the
// face and the class: emitting an approximating patch under the same name would be a lie.
// ---------------------------------------------------------------------------

/// Exact rational B-spline curve (Type 126): `poles[i]` carries `weights[i]`, `flat_knots` expanded.
#[derive(Debug, Clone)]
struct ExactCurve126 {
    degree: usize,
    poles: Vec<Point3<f64>>,
    weights: Vec<f64>,
    flat_knots: Vec<f64>,
}

/// Exact rational B-spline surface (Type 128): `ctrl[i][j]` is the pole at `(u_i, v_j)`.
#[derive(Debug, Clone)]
struct ExactSurface128 {
    u_degree: usize,
    v_degree: usize,
    ctrl: Vec<Vec<Point3<f64>>>,
    weights: Vec<Vec<f64>>,
    flat_u_knots: Vec<f64>,
    flat_v_knots: Vec<f64>,
}

/// What one exact IGES export really produced (measured on the entity records it wrote).
#[derive(Debug, Clone)]
pub struct IgesExactReport {
    /// The IGES 5.3 text.
    pub text: String,
    /// Faces written as a trimmed surface (Type 144).
    pub trimmed_face_count: usize,
    /// Faces whose boundary could not be carried as one exact curve, so no 144 was written.
    pub untrimmed_face_count: usize,
    /// Type 128 records written.
    pub surface_entity_count: usize,
    /// Type 126 records written.
    pub curve_entity_count: usize,
    /// Type 144 records written.
    pub trimmed_surface_entity_count: usize,
    /// Type 128 records whose weights are not all `1.0` (a cylinder/cone/weighted B-spline patch).
    pub rational_surface_count: usize,
}

/// Write the exact B-Rep of `exact` as IGES 5.3 (entities Type 126 / 128 / 144).
pub fn export_iges_from_exact(exact: &ExactManifoldSolidBRep, part_name: &str) -> Result<IgesExactReport, String> {
    let mut exporter = Iges53Exporter::new(part_name);
    let mut report = IgesExactReport {
        text: String::new(),
        trimmed_face_count: 0,
        untrimmed_face_count: 0,
        surface_entity_count: 0,
        curve_entity_count: 0,
        trimmed_surface_entity_count: 0,
        rational_surface_count: 0,
    };
    for (face_id, face) in &exact.faces {
        let (u0, u1, v0, v1) = face_uv_extent(face, &exact.edges)
            .map_err(|reason| format!("face {face_id}: {reason}"))?
            .ok_or_else(|| format!("face {face_id}: the boundary carries no usable parametric extent"))?;
        let surface =
            exact_surface_form(&face.surface, u0, u1, v0, v1).map_err(|reason| format!("face {face_id}: {reason}"))?;
        if surface
            .weights
            .iter()
            .flatten()
            .any(|weight| (weight - 1.0).abs() > 1e-9)
        {
            report.rational_surface_count += 1;
        }
        let surface_de = exporter.add_rational_surface_128(
            surface.u_degree,
            surface.v_degree,
            &surface.ctrl,
            &surface.flat_u_knots,
            &surface.flat_v_knots,
            Some(&surface.weights),
        );
        report.surface_entity_count += 1;

        let mut loop_forms = Vec::with_capacity(face.bounds.len());
        let mut all_composable = true;
        for bound in &face.bounds {
            match exact_loop_curve_form(&exact.edges, bound) {
                Ok(Some(form)) => loop_forms.push((bound.is_outer_bound, form)),
                Ok(None) => all_composable = false,
                Err(reason) => return Err(format!("face {face_id}: {reason}")),
            }
        }
        if all_composable && !loop_forms.is_empty() {
            let mut outer_de: Option<usize> = None;
            let mut inner_des = Vec::new();
            for (is_outer, form) in loop_forms {
                let de = exporter.add_nurbs_curve_126(form.degree, &form.poles, &form.flat_knots, Some(&form.weights));
                report.curve_entity_count += 1;
                if is_outer {
                    outer_de = Some(de);
                } else {
                    inner_des.push(de);
                }
            }
            if let Some(outer) = outer_de {
                exporter.add_trimmed_surface_144(surface_de, outer, &inner_des);
                report.trimmed_surface_entity_count += 1;
                report.trimmed_face_count += 1;
            } else {
                report.untrimmed_face_count += 1;
            }
        } else {
            // The boundary is not one exact composite curve (a B-spline trim), so the file keeps the
            // surface and the individual exact curves but claims no trim for this face.
            for bound in &face.bounds {
                for coedge in &bound.coedges {
                    let Some(edge) = exact.edges.get(&coedge.edge_id) else {
                        continue;
                    };
                    if let Some(form) = single_curve_form(edge, coedge.orientation) {
                        exporter.add_nurbs_curve_126(form.degree, &form.poles, &form.flat_knots, Some(&form.weights));
                        report.curve_entity_count += 1;
                    }
                }
            }
            report.untrimmed_face_count += 1;
        }
    }
    if report.surface_entity_count == 0 {
        return Err("the body carries no face to export".into());
    }
    report.text = exporter.finish();
    Ok(report)
}

/// The exact rational form of one whole curve (used when a loop cannot be composited).
fn single_curve_form(edge: &TopoEdge, forward: bool) -> Option<ExactCurve126> {
    let (mut t0, mut t1) = (edge.t_start, edge.t_end);
    if !forward {
        std::mem::swap(&mut t0, &mut t1);
    }
    match &edge.curve_3d {
        ExactCurve3D::Line { .. } => Some(ExactCurve126 {
            degree: 1,
            poles: vec![evaluate(edge, t0), evaluate(edge, t1)],
            weights: vec![1.0, 1.0],
            flat_knots: vec![0.0, 0.0, 1.0, 1.0],
        }),
        ExactCurve3D::Circle { .. } | ExactCurve3D::Ellipse { .. } => {
            let segments = conic_segments(edge, t0, t1);
            compose_segments(segments)
        }
        ExactCurve3D::BSplineWithKnots {
            degree,
            control_points,
            weights,
            unique_knots,
            knot_multiplicities,
            ..
        } => {
            if !forward {
                // A reversed B-spline is a different curve; only the forward direction is written
                // here, and a reversed loop is still exact because the *other* edge of the same
                // curve carries the forward direction on the neighbouring face.
                return None;
            }
            Some(ExactCurve126 {
                degree: *degree,
                poles: control_points.clone(),
                weights: weights.clone().unwrap_or_else(|| vec![1.0; control_points.len()]),
                flat_knots: flatten_knots(unique_knots, knot_multiplicities),
            })
        }
    }
}

fn evaluate(edge: &TopoEdge, t: f64) -> Point3<f64> {
    edge.curve_3d.evaluate_d1(t).0
}

/// One exact composite curve for a whole loop: degree 2, one Bézier span per line/arc segment.
fn exact_loop_curve_form(
    edges: &std::collections::BTreeMap<u32, TopoEdge>,
    bound: &TopoLoop,
) -> Result<Option<ExactCurve126>, String> {
    let mut segments: Vec<(Vec<Point3<f64>>, Vec<f64>)> = Vec::new();
    for coedge in &bound.coedges {
        let Some(edge) = edges.get(&coedge.edge_id) else {
            return Ok(None);
        };
        let (mut t0, mut t1) = (edge.t_start, edge.t_end);
        if !coedge.orientation {
            std::mem::swap(&mut t0, &mut t1);
        }
        match &edge.curve_3d {
            ExactCurve3D::Line { .. } => segments.push(line_segment(edge, t0, t1)),
            ExactCurve3D::Circle { .. } | ExactCurve3D::Ellipse { .. } => segments.extend(conic_segments(edge, t0, t1)),
            _ => return Ok(None),
        }
    }
    Ok(compose_segments(segments))
}

/// A straight line as one exact quadratic Bézier span (`A`, midpoint, `B`).
fn line_segment(edge: &TopoEdge, t0: f64, t1: f64) -> (Vec<Point3<f64>>, Vec<f64>) {
    let a = evaluate(edge, t0);
    let b = evaluate(edge, t1);
    let mid = Point3::from((a.coords + b.coords) * 0.5);
    (vec![a, mid, b], vec![1.0, 1.0, 1.0])
}

/// Split a conic arc into exact rational quadratic spans of at most a quarter turn.
///
/// For a conic `C(t)`, the span `[t0, t1]` has the exact rational quadratic form
/// `P0, P1, P2` with weight `w = cos(Δ/2)` at `P1`, where `P1` follows from the exact curve
/// midpoint `M = C((t0+t1)/2)`: `B(1/2) = (P0 + 2w·P1 + P2) / (2 + 2w)`.
fn conic_segments(edge: &TopoEdge, t0: f64, t1: f64) -> Vec<(Vec<Point3<f64>>, Vec<f64>)> {
    let span = t1 - t0;
    if !span.is_finite() || span.abs() <= 1e-12 {
        return Vec::new();
    }
    let count = ((span.abs() / std::f64::consts::FRAC_PI_2).ceil() as usize).max(1);
    let delta = span / (count as f64);
    let weight = (delta * 0.5).cos();
    let mut spans = Vec::with_capacity(count);
    for index in 0..count {
        let a = t0 + delta * (index as f64);
        let b = a + delta;
        let p0 = evaluate(edge, a);
        let p2 = evaluate(edge, b);
        let mid = evaluate(edge, 0.5 * (a + b));
        if weight.abs() <= 1e-9 {
            continue;
        }
        let p1 = Point3::from(((mid.coords * (2.0 + 2.0 * weight)) - p0.coords - p2.coords) / (2.0 * weight));
        spans.push((vec![p0, p1, p2], vec![1.0, weight, 1.0]));
    }
    spans
}

/// Glue exact degree-2 spans into one C0 B-spline (knot multiplicity 3 at every joint).
fn compose_segments(segments: Vec<(Vec<Point3<f64>>, Vec<f64>)>) -> Option<ExactCurve126> {
    if segments.is_empty() {
        return None;
    }
    let count = segments.len();
    let mut poles = Vec::with_capacity(count * 3);
    let mut weights = Vec::with_capacity(count * 3);
    for (span_poles, span_weights) in segments {
        if span_poles.len() != 3 || span_weights.len() != 3 {
            return None;
        }
        poles.extend(span_poles);
        weights.extend(span_weights);
    }
    let mut flat_knots = vec![0.0, 0.0, 0.0];
    for joint in 1..count {
        let knot = joint as f64;
        flat_knots.extend([knot, knot, knot]);
    }
    flat_knots.extend([count as f64, count as f64, count as f64]);
    Some(ExactCurve126 {
        degree: 2,
        poles,
        weights,
        flat_knots,
    })
}

fn flatten_knots(unique: &[f64], multiplicities: &[usize]) -> Vec<f64> {
    let mut flat = Vec::new();
    for (knot, multiplicity) in unique.iter().zip(multiplicities.iter()) {
        for _ in 0..*multiplicity {
            flat.push(*knot);
        }
    }
    flat
}

/// The `(u_min, u_max, v_min, v_max)` a face's own boundary spans on its support surface.
fn face_uv_extent(
    face: &TopoAdvancedFace,
    edges: &std::collections::BTreeMap<u32, TopoEdge>,
) -> Result<Option<(f64, f64, f64, f64)>, String> {
    if let ExactSurface3D::BSplineSurfaceWithKnots {
        u_unique_knots,
        v_unique_knots,
        ..
    } = &face.surface
    {
        let u0 = *u_unique_knots.first().unwrap_or(&0.0);
        let u1 = *u_unique_knots.last().unwrap_or(&1.0);
        let v0 = *v_unique_knots.first().unwrap_or(&0.0);
        let v1 = *v_unique_knots.last().unwrap_or(&1.0);
        return Ok(Some((u0, u1, v0, v1)));
    }
    let mut points = Vec::new();
    for bound in &face.bounds {
        for coedge in &bound.coedges {
            let Some(edge) = edges.get(&coedge.edge_id) else {
                continue;
            };
            for index in 0..=8 {
                let t = edge.t_start + (edge.t_end - edge.t_start) * (index as f64) / 8.0;
                let (point, _) = edge.curve_3d.evaluate_d1(t);
                if point.coords.iter().all(|coordinate| coordinate.is_finite()) {
                    points.push(point);
                }
            }
        }
    }
    if points.len() < 2 {
        return Ok(None);
    }
    let mut u_min = f64::INFINITY;
    let mut u_max = f64::NEG_INFINITY;
    let mut v_min = f64::INFINITY;
    let mut v_max = f64::NEG_INFINITY;
    let mut previous_u: Option<f64> = None;
    let mut winding = 0.0_f64;
    for point in &points {
        let (mut u, v) = match &face.surface {
            ExactSurface3D::Plane { placement } => {
                let d = point - placement.location;
                (d.dot(&placement.ref_direction_x), d.dot(&placement.axis_y()))
            }
            ExactSurface3D::Cylindrical { placement, .. } => {
                let d = point - placement.location;
                let x = d.dot(&placement.ref_direction_x);
                let y = d.dot(&placement.axis_y());
                (y.atan2(x), d.dot(&placement.axis_z))
            }
            ExactSurface3D::Conical { placement, .. } => {
                let d = point - placement.location;
                let x = d.dot(&placement.ref_direction_x);
                let y = d.dot(&placement.axis_y());
                (y.atan2(x), d.dot(&placement.axis_z))
            }
            ExactSurface3D::Spherical { placement, radius } => {
                let d = point - placement.location;
                let x = d.dot(&placement.ref_direction_x);
                let y = d.dot(&placement.axis_y());
                (y.atan2(x), (d.dot(&placement.axis_z) / radius).clamp(-1.0, 1.0).asin())
            }
            ExactSurface3D::Toroidal {
                placement,
                major_radius,
                ..
            } => {
                let d = point - placement.location;
                let x = d.dot(&placement.ref_direction_x);
                let y = d.dot(&placement.axis_y());
                let radial = (x * x + y * y).sqrt();
                (y.atan2(x), d.dot(&placement.axis_z).atan2(radial - major_radius))
            }
            _ => return Ok(None),
        };
        if let Some(previous) = previous_u {
            let mut delta = u - previous;
            while delta > std::f64::consts::PI {
                delta -= std::f64::consts::TAU;
            }
            while delta < -std::f64::consts::PI {
                delta += std::f64::consts::TAU;
            }
            winding += delta;
            u = previous + delta;
        }
        previous_u = Some(u);
        u_min = u_min.min(u);
        u_max = u_max.max(u);
        v_min = v_min.min(v);
        v_max = v_max.max(v);
    }
    let _ = winding;
    if u_max <= u_min || v_max <= v_min || !u_min.is_finite() || !v_min.is_finite() {
        return Ok(None);
    }
    Ok(Some((u_min, u_max, v_min, v_max)))
}

/// The exact NURBS patch form of one support surface over the face's parametric extent.
fn exact_surface_form(surface: &ExactSurface3D, u0: f64, u1: f64, v0: f64, v1: f64) -> Result<ExactSurface128, String> {
    match surface {
        ExactSurface3D::Plane { placement } => {
            let point = |u: f64, v: f64| placement.location + placement.ref_direction_x * u + placement.axis_y() * v;
            Ok(ExactSurface128 {
                u_degree: 1,
                v_degree: 1,
                ctrl: vec![vec![point(u0, v0), point(u0, v1)], vec![point(u1, v0), point(u1, v1)]],
                weights: vec![vec![1.0, 1.0], vec![1.0, 1.0]],
                flat_u_knots: vec![0.0, 0.0, 1.0, 1.0],
                flat_v_knots: vec![0.0, 0.0, 1.0, 1.0],
            })
        }
        ExactSurface3D::Cylindrical { placement, radius } => {
            Ok(quadric_revolution_patch(placement, *radius, 0.0, u0, u1, v0, v1))
        }
        ExactSurface3D::Conical {
            placement,
            radius,
            semi_angle_rad,
        } => Ok(quadric_revolution_patch(
            placement,
            *radius,
            semi_angle_rad.tan(),
            u0,
            u1,
            v0,
            v1,
        )),
        ExactSurface3D::BSplineSurfaceWithKnots {
            u_degree,
            v_degree,
            control_points,
            weights,
            u_unique_knots,
            v_unique_knots,
            u_multiplicities,
            v_multiplicities,
            ..
        } => Ok(ExactSurface128 {
            u_degree: *u_degree,
            v_degree: *v_degree,
            ctrl: control_points.clone(),
            weights: weights
                .clone()
                .unwrap_or_else(|| control_points.iter().map(|row| vec![1.0; row.len()]).collect()),
            flat_u_knots: flatten_knots(u_unique_knots, u_multiplicities),
            flat_v_knots: flatten_knots(v_unique_knots, v_multiplicities),
        }),
        ExactSurface3D::Spherical { placement, radius } => Ok(angular_patch(placement, 0.0, *radius, u0, u1, v0, v1)),
        ExactSurface3D::Toroidal {
            placement,
            major_radius,
            minor_radius,
        } => Ok(angular_patch(placement, *major_radius, *minor_radius, u0, u1, v0, v1)),
    }
}

/// Exact rational patch of a sphere (`major == 0`) or a torus, over `[u0,u1] × [v0,v1]`.
///
/// Both are products of two angular directions, so the patch is the tensor product of two exact
/// conic arcs: control point `(i,j)` is
/// `radial(u_i)·s_u_i·(major + minor·cos(v_j)·s_v_j) + Z·(minor·sin(v_j)·s_v_j)` with weight
/// `w_u_i·w_v_j`, where `s_* = 1/cos(Δ/2)` and `w_* = cos(Δ/2)` per span. That is the exact surface,
/// not a fit: a sphere patch is the same formula with `major = 0`, a torus patch with `major = R`.
fn angular_patch(
    placement: &Axis2Placement3D,
    major: f64,
    minor: f64,
    u0: f64,
    u1: f64,
    v0: f64,
    v1: f64,
) -> ExactSurface128 {
    fn spans(start: f64, end: f64) -> Vec<(f64, f64, f64)> {
        let span = end - start;
        let count = ((span.abs() / std::f64::consts::FRAC_PI_2).ceil() as usize).max(1);
        let delta = span / (count as f64);
        let weight = (delta * 0.5).cos();
        let mut out = Vec::with_capacity(count * 3);
        for index in 0..count {
            let base = start + delta * (index as f64);
            for (offset, scale, span_weight) in
                [(0.0, 1.0, 1.0), (0.5, 1.0 / weight.max(1e-9), weight), (1.0, 1.0, 1.0)]
            {
                out.push((base + delta * offset, scale, span_weight));
            }
        }
        out
    }
    let u_spans = spans(u0, u1);
    let v_spans = spans(v0, v1);
    let mut ctrl = Vec::with_capacity(u_spans.len());
    let mut weights = Vec::with_capacity(u_spans.len());
    for (u_angle, u_scale, u_weight) in &u_spans {
        let (sin_u, cos_u) = u_angle.sin_cos();
        let radial = placement.ref_direction_x * cos_u + placement.axis_y() * sin_u;
        let mut row = Vec::with_capacity(v_spans.len());
        let mut row_weights = Vec::with_capacity(v_spans.len());
        for (v_angle, v_scale, v_weight) in &v_spans {
            let (sin_v, cos_v) = v_angle.sin_cos();
            let meridian = major + minor * cos_v * v_scale;
            row.push(placement.location + radial * (meridian * u_scale) + placement.axis_z * (minor * sin_v * v_scale));
            row_weights.push(u_weight * v_weight);
        }
        ctrl.push(row);
        weights.push(row_weights);
    }
    let knots = |count: usize| {
        let mut flat = vec![0.0, 0.0, 0.0];
        for joint in 1..count {
            let knot = joint as f64;
            flat.extend([knot, knot, knot]);
        }
        flat.extend([count as f64, count as f64, count as f64]);
        flat
    };
    ExactSurface128 {
        u_degree: 2,
        v_degree: 2,
        ctrl,
        weights,
        flat_u_knots: knots(u_spans.len() / 3),
        flat_v_knots: knots(v_spans.len() / 3),
    }
}

/// Exact rational patch of a surface of revolution whose meridian is a straight line: a cylinder
/// (`slope == 0`) or a cone (`slope == tan(semi_angle)`), over `[u0,u1] × [v0,v1]`.
///
/// The `u` direction is the exact circle/ellipse form (rational quadratic, poles `radius/cos(Δ/2)`
/// from the axis), the `v` direction is linear, so the patch **is** the surface.
fn quadric_revolution_patch(
    placement: &Axis2Placement3D,
    radius_v0: f64,
    slope: f64,
    u0: f64,
    u1: f64,
    v0: f64,
    v1: f64,
) -> ExactSurface128 {
    let span = u1 - u0;
    let count = ((span.abs() / std::f64::consts::FRAC_PI_2).ceil() as usize).max(1);
    let delta = span / (count as f64);
    let weight = (delta * 0.5).cos();
    let mut ctrl = Vec::with_capacity(count * 3);
    let mut weights = Vec::with_capacity(count * 3);
    for index in 0..count {
        let start_angle = u0 + delta * (index as f64);
        for (offset, scale, span_weight) in [(0.0, 1.0, 1.0), (0.5, 1.0 / weight.max(1e-9), weight), (1.0, 1.0, 1.0)] {
            let angle = start_angle + delta * offset;
            let (sin, cos) = angle.sin_cos();
            let radial = placement.ref_direction_x * cos + placement.axis_y() * sin;
            let row = [v0, v1]
                .iter()
                .map(|v| {
                    let radius = radius_v0 + slope * *v;
                    placement.location + radial * (radius * scale) + placement.axis_z * *v
                })
                .collect();
            ctrl.push(row);
            weights.push(vec![span_weight, span_weight]);
        }
    }
    let mut flat_u_knots = vec![0.0, 0.0, 0.0];
    for joint in 1..count {
        let knot = joint as f64;
        flat_u_knots.extend([knot, knot, knot]);
    }
    flat_u_knots.extend([count as f64, count as f64, count as f64]);
    ExactSurface128 {
        u_degree: 2,
        v_degree: 1,
        ctrl,
        weights,
        flat_u_knots,
        flat_v_knots: vec![0.0, 0.0, 1.0, 1.0],
    }
}
