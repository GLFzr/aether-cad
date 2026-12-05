//! WP-S8 — delivery consistency gate (register A06 / A07 / A08).
//!
//! The three defects this file pins:
//!
//! * **A06** — the volume reported in a snapshot was the *analytic* B-Rep volume while the
//!   delivered triangles came from a different (historical, fixed-density) tessellation, so the
//!   STL a customer received integrated to a different volume (loft +10.4 %, cylinder −0.41 %).
//! * **A07** — circular edges were always split into exactly 40 chords and B-spline patches used
//!   fixed grids regardless of radius, so a R500 bore left a 1.54 mm sagitta and nothing in the
//!   result said which tolerance the mesh honoured.
//! * **A08** — the own STEP writer -> own STEP parser round trip of a pocket cut into a hole wall
//!   changed the volume by +0.28 % (the audit fixture reported +1.61 %): the parser normalised the
//!   circle parameter of every arc into `[0, 2*pi)`, which moved it one full turn away from the
//!   writer's PCURVE parameter domain; those PCURVEs then evaluated outside their own domain and
//!   clamped to a constant, collapsing the cylindrical trim loops into straight chords.
//!
//! The gate has three independent volume channels for the same solid — the snapshot's reported
//! volume, the divergence integral of the shipped STL, and the volume of the STEP the product
//! writes after re-parsing it — plus a tolerance report and a surface-kind/geometry agreement
//! check. All tolerances below are fixed by the work package; none is widened by a fixture.

use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, SourceSpanContract, SurfaceTypeTag, TessellatedSolidContract,
};
use aether_kernel::exact_tessellator::tessellate_exact_brep_to_solid;
use aether_kernel::mesh_3mf_stl::export_ascii_stl;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_kernel::{FacetTolerance, FacetToleranceReport};

/// Contract direction of the delivery gate: the three volume channels must agree to 1e-6 relative.
const DELIVERY_REL_TOL: f64 = 1e-6;

/// The documented default chord tolerance (register A07): 0.05 mm.
const DEFAULT_CHORD_TOL_MM: f64 = 0.05;

fn rel_error(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs().max(1e-12)
}

fn assert_rel(actual: f64, expected: f64, what: &str) {
    let rel = rel_error(actual, expected);
    assert!(
        rel <= DELIVERY_REL_TOL,
        "{what}: actual {actual:.9}, expected {expected:.9}, relative error {rel:.3e} > {DELIVERY_REL_TOL:.0e}"
    );
}

fn snapshot_of(kernel: &HybridGeometryKernel, handle: u64, name: &str) -> aether_contracts::ConstructiveStepSnapshot {
    kernel
        .export_snapshot(
            handle,
            0,
            name,
            ConstructiveOpKind::Extrude,
            SourceSpanContract::default(),
        )
        .expect("snapshot export must succeed")
}

/// Divergence-integral volume of a snapshot mesh, in mm^3.
fn mesh_volume(mesh: &TessellatedSolidContract) -> f64 {
    let mut volume = 0.0_f64;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let p = |i: u32| {
            let i = i as usize * 3;
            [
                mesh.positions[i] as f64,
                mesh.positions[i + 1] as f64,
                mesh.positions[i + 2] as f64,
            ]
        };
        let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
        volume += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    volume / 6.0
}

/// Independent ASCII-STL parser + divergence integral.
///
/// Written from the file text (not from the in-memory mesh), so the shipped artefact is what is
/// measured: the task's definition is `V = sum(dot(v0, cross(v1, v2)) / 6)` over the STL facets.
fn stl_divergence_volume(stl: &str) -> (f64, usize) {
    let mut volume = 0.0_f64;
    let mut facet: Vec<[f64; 3]> = Vec::with_capacity(3);
    let mut facets = 0usize;
    for line in stl.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("vertex ") {
            let mut it = rest.split_whitespace();
            let p = [
                it.next().expect("vertex x").parse::<f64>().expect("vertex x number"),
                it.next().expect("vertex y").parse::<f64>().expect("vertex y number"),
                it.next().expect("vertex z").parse::<f64>().expect("vertex z number"),
            ];
            facet.push(p);
            if facet.len() == 3 {
                let (a, b, c) = (facet[0], facet[1], facet[2]);
                volume += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]);
                facets += 1;
                facet.clear();
            }
        }
    }
    assert!(facet.is_empty(), "the STL ended with a partial facet");
    (volume / 6.0, facets)
}

fn step_roundtrip_volume(kernel: &HybridGeometryKernel, handle: u64) -> f64 {
    let step = kernel.write_step(handle).expect("STEP export must succeed");
    let text = std::str::from_utf8(&step).expect("the analytic writer emits UTF-8 STEP");
    let parsed = StepPart21Parser::parse_stp_to_solid(text).expect("the written STEP must re-parse");
    let reimported = tessellate_exact_brep_to_solid(&parsed);
    assert!(
        reimported.is_watertight,
        "the re-parsed solid must be watertight: {:?}",
        parsed.validate_closed_manifold()
    );
    reimported.volume_mm3
}

/// A lofted blade: four B-spline side faces plus two planar caps. The audit fixture behind A06
/// reported 116,544 mm^3 while the shipped STL integrated to 122,800 mm^3 (+4.7 %).
fn loft_blade(kernel: &HybridGeometryKernel) -> u64 {
    let (w0, d0, h, taper) = (120.0, 40.0, 60.0, 0.55);
    let s0 = vec![[0.0, 0.0, 0.0], [w0, 0.0, 0.0], [w0, d0, 0.0], [0.0, d0, 0.0]];
    let s1 = vec![
        [w0 * (1.0 - taper) * 0.5, d0 * (1.0 - taper) * 0.5, h * 0.5],
        [w0 * (1.0 + taper) * 0.5, d0 * (1.0 - taper) * 0.5, h * 0.5],
        [w0 * (1.0 + taper) * 0.5, d0 * (1.0 + taper) * 0.5, h * 0.5],
        [w0 * (1.0 - taper) * 0.5, d0 * (1.0 + taper) * 0.5, h * 0.5],
    ];
    let s2 = vec![
        [w0 * 0.25, d0 * 0.25, h],
        [w0 * 0.75, d0 * 0.25, h],
        [w0 * 0.75, d0 * 0.75, h],
        [w0 * 0.25, d0 * 0.75, h],
    ];
    kernel
        .loft_sections(&[s0, s1, s2], "wp_s8_loft_blade")
        .expect("loft must build")
}

/// `box(100x80x50) - bore(r12 through Z) - pocket(20x20x20 cutting the bore wall)`.
///
/// This is the audit's "pocket cut into a hole wall" class (register A08): the pocket wall cuts
/// through the bore's axis, so the bore surface becomes a trimmed cylindrical patch whose loops
/// mix circle arcs and straight lines.
fn pocket_into_hole_wall(kernel: &HybridGeometryKernel) -> u64 {
    let base = kernel.create_box(100.0, 80.0, 50.0, "wp_s8_box").expect("box");
    let bore = kernel
        .create_cylinder(12.0, 60.0, [50.0, 40.0, -5.0], [0.0, 0.0, 1.0], "wp_s8_bore")
        .expect("bore tool");
    let drilled = kernel
        .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "wp_s8_drilled")
        .expect("through bore must subtract");
    let pocket_tool = kernel
        .create_box(20.0, 20.0, 20.0, "wp_s8_pocket_tool")
        .expect("pocket tool");
    let pocket_tool = kernel
        .translate_solid(pocket_tool, [50.0, 30.0, 15.0], "wp_s8_pocket_tool")
        .expect("pocket tool translate");
    kernel
        .boolean_op(
            drilled,
            pocket_tool,
            ConstructiveOpKind::BooleanSubtract,
            "wp_s8_pocket_into_hole_wall",
        )
        .expect("pocket cut into the hole wall must subtract")
}

// ===========================================================================
// A06 + A08: the three volume channels agree to 1e-6 relative.
// ===========================================================================

#[test]
fn volume_triangulates_consistently() {
    let kernel = HybridGeometryKernel::new();
    // Tighten the chord tolerance so the delivered mesh's divergence integral converges onto the
    // analytic volume: this is exactly what the configurable tolerance (A07) is for. 1e-5 mm on a
    // 116,544 mm^3 blade keeps the volume error ~2e-7 relative, well inside the 1e-6 gate.
    let tolerance = FacetTolerance::new(1e-5).expect("1e-5 mm is a valid chord tolerance");
    kernel
        .set_facet_tolerance(tolerance)
        .expect("kernel must accept a finite positive tolerance");
    let handle = loft_blade(&kernel);
    let snap = snapshot_of(&kernel, handle, "wp_s8_loft_blade");

    // Channel 1: the volume the product reports for this step.
    let reported_volume = snap.volume_after_mm3;
    assert!(reported_volume > 0.0, "control: the blade must have positive volume");
    assert!(
        (reported_volume - 116_544.0).abs() / 116_544.0 < 1e-4,
        "control: the blade's analytic volume changed unexpectedly: {reported_volume}"
    );

    // Channel 2: the volume of the shipped STL, integrated from the file text only.
    let stl = export_ascii_stl("wp_s8_loft_blade", &snap.main_solid_mesh);
    let (stl_volume, stl_facets) = stl_divergence_volume(&stl);
    assert!(stl_facets > 0, "the shipped STL must contain facets");
    assert_eq!(
        stl_facets,
        snap.main_solid_mesh.indices.len() / 3,
        "the STL must ship exactly the snapshot mesh's facets"
    );

    // Channel 3: the volume of the STEP the product writes, after re-parsing it with its own
    // parser (the analytic back end's STEP channel).
    let step_volume = step_roundtrip_volume(&kernel, handle);

    assert_rel(
        stl_volume,
        reported_volume,
        "STL divergence integral vs snapshot volume (A06)",
    );
    assert_rel(
        step_volume,
        reported_volume,
        "STEP re-parse volume vs snapshot volume (A08)",
    );
    assert_rel(
        stl_volume,
        step_volume,
        "STL divergence integral vs STEP re-parse volume",
    );

    // The delivery report must describe the mesh that was actually shipped.
    let report = kernel
        .facet_tolerance_report(handle)
        .expect("a solid with an exact B-Rep must carry a facet-tolerance report");
    assert_eq!(
        report.triangle_count,
        snap.main_solid_mesh.indices.len() / 3,
        "the report must describe the delivered triangle count"
    );
    assert!(
        rel_error(report.tessellated_volume_mm3, stl_volume) <= DELIVERY_REL_TOL,
        "the report's tessellated volume {:.6} must be the shipped STL's volume {:.6}",
        report.tessellated_volume_mm3,
        stl_volume
    );
    assert!(
        report.volume_rel_error <= DELIVERY_REL_TOL,
        "the report must state the mesh-vs-analytic volume error it measured: {:.3e}",
        report.volume_rel_error
    );
    assert_eq!(report.requested_chord_tol_mm, tolerance.chord_tol_mm);
    println!(
        "A06/A07/A08 delivery gate: reported={reported_volume:.6} stl={stl_volume:.6} step={step_volume:.6} \
         facets={stl_facets} chord_tol={:.1e} measured_sagitta={:.3e} volume_rel_err={:.3e}",
        report.requested_chord_tol_mm, report.measured_max_chord_deviation_mm, report.volume_rel_error
    );
}

#[test]
fn step_roundtrip_rel_error_below_1e6() {
    // Register A08: the own-writer -> own-parser round trip of a pocket cut into a hole wall.
    let kernel = HybridGeometryKernel::new();
    let handle = pocket_into_hole_wall(&kernel);
    let st = kernel.get_solid(handle).expect("solid handle");
    let in_memory = st.solid.volume_mm3;
    assert!(in_memory > 0.0, "control: the pocketed body must have positive volume");

    let step = kernel.write_step(handle).expect("STEP export must succeed");
    let text = std::str::from_utf8(&step).expect("the analytic writer emits UTF-8 STEP");
    assert!(
        text.contains("MANIFOLD_SOLID_BREP"),
        "an exact analytic B-Rep must be written as MANIFOLD_SOLID_BREP, not a faceted approximation"
    );
    let parsed = StepPart21Parser::parse_stp_to_solid(text).expect("the written STEP must re-parse");
    assert!(
        parsed.validate_closed_manifold().is_ok(),
        "the re-parsed B-Rep must stay a closed manifold: {:?}",
        parsed.validate_closed_manifold()
    );
    let reimported = tessellate_exact_brep_to_solid(&parsed);
    assert!(
        reimported.is_watertight,
        "the re-parsed body must tessellate watertight"
    );
    assert_eq!(
        reimported.faces.len(),
        st.solid.faces.len(),
        "the round trip must preserve the face count"
    );

    let relative = rel_error(reimported.volume_mm3, in_memory);
    assert!(
        relative <= DELIVERY_REL_TOL,
        "STEP write+reparse changed the volume: in memory {in_memory:.6} mm^3, re-parsed {:.6} mm^3, \
         relative error {relative:.3e} > {DELIVERY_REL_TOL:.0e} (register A08)",
        reimported.volume_mm3
    );
    println!(
        "A08 STEP round trip: in_memory={in_memory:.6} reimported={:.6} relative={relative:.3e}",
        reimported.volume_mm3
    );
}

// ===========================================================================
// A07: the chord tolerance is configurable, has a default, and is reported.
// ===========================================================================

fn assert_report_matches_mesh(report: &FacetToleranceReport, snap: &aether_contracts::ConstructiveStepSnapshot) {
    let mesh_volume = mesh_volume(&snap.main_solid_mesh);
    assert_eq!(
        report.triangle_count,
        snap.main_solid_mesh.indices.len() / 3,
        "report triangle count must equal the delivered mesh's triangle count"
    );
    assert!(
        rel_error(report.tessellated_volume_mm3, mesh_volume) <= DELIVERY_REL_TOL,
        "report volume {:.6} must equal the delivered mesh volume {:.6}",
        report.tessellated_volume_mm3,
        mesh_volume
    );
    assert!(
        rel_error(report.analytic_volume_mm3, snap.volume_after_mm3) <= DELIVERY_REL_TOL,
        "report analytic volume {:.6} must equal the snapshot's reported volume {:.6}",
        report.analytic_volume_mm3,
        snap.volume_after_mm3
    );
    assert!(
        report.measured_max_chord_deviation_mm.is_finite() && report.measured_max_chord_deviation_mm >= 0.0,
        "the measured chord deviation must be a finite non-negative number"
    );
}

#[test]
fn facet_tolerance_is_reported() {
    let kernel = HybridGeometryKernel::new();

    // (a) There is a documented default and the kernel starts on it.
    assert_eq!(
        FacetTolerance::default().chord_tol_mm,
        DEFAULT_CHORD_TOL_MM,
        "the documented default chord tolerance (A07) must be 0.05 mm"
    );
    assert_eq!(
        kernel.facet_tolerance().chord_tol_mm,
        DEFAULT_CHORD_TOL_MM,
        "a fresh kernel must use the documented default chord tolerance"
    );

    // (b) The reported tolerance is the one actually used, and the mesh really meets it: a R500
    // bore is the audit's worst case (the historical fixed 40 chords left a 1.54 mm sagitta).
    let big = kernel
        .create_cylinder(500.0, 20.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "wp_s8_r500_bore")
        .expect("R500 cylinder");
    let big_snap = snapshot_of(&kernel, big, "wp_s8_r500_bore");
    let big_report = kernel
        .facet_tolerance_report(big)
        .expect("a cylinder has an exact B-Rep and must report its facet tolerance");
    assert_eq!(
        big_report.requested_chord_tol_mm, DEFAULT_CHORD_TOL_MM,
        "the report must state the requested tolerance (the default, before any setter call)"
    );
    assert!(
        big_report.measured_max_chord_deviation_mm <= DEFAULT_CHORD_TOL_MM,
        "the delivered R500 mesh must satisfy the requested chord tolerance: measured {:.6} mm > {} mm",
        big_report.measured_max_chord_deviation_mm,
        DEFAULT_CHORD_TOL_MM
    );
    assert!(
        big_report.triangle_count > 156,
        "tolerance-driven subdivision must deliver more than the historical fixed-40-chord mesh \
         (got {} triangles)",
        big_report.triangle_count
    );
    assert!(
        big_report.within_requested_tolerance(),
        "the report's own within-tolerance verdict must agree with its measured deviation"
    );
    assert_report_matches_mesh(&big_report, &big_snap);

    // (c) The tolerance is configurable: tightening it produces a strictly finer mesh whose
    // measured sagitta meets the tighter bound and whose volume converges onto the analytic one.
    let r12 = kernel
        .create_cylinder(12.0, 50.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "wp_s8_r12_gauge")
        .expect("R12 cylinder");
    let _coarse = snapshot_of(&kernel, r12, "wp_s8_r12_gauge");
    let coarse_report = kernel.facet_tolerance_report(r12).expect("R12 cylinder facet report");
    let tightened = FacetTolerance::new(1e-4).expect("1e-4 mm is a valid tolerance");
    let previous = kernel
        .set_facet_tolerance(tightened)
        .expect("kernel must accept a tighter tolerance");
    assert_eq!(
        previous.chord_tol_mm, DEFAULT_CHORD_TOL_MM,
        "set_facet_tolerance must report the tolerance it replaced"
    );
    assert_eq!(kernel.facet_tolerance().chord_tol_mm, 1e-4);
    let fine = snapshot_of(&kernel, r12, "wp_s8_r12_gauge");
    let fine_report = kernel.facet_tolerance_report(r12).expect("tightened R12 facet report");
    assert_eq!(fine_report.requested_chord_tol_mm, 1e-4);
    assert!(
        fine_report.measured_max_chord_deviation_mm <= 1e-4,
        "the tightened mesh must meet the requested 1e-4 mm chord tolerance: measured {:.6} mm",
        fine_report.measured_max_chord_deviation_mm
    );
    assert!(
        fine_report.triangle_count > coarse_report.triangle_count,
        "tightening the tolerance must strictly increase the triangle count ({} -> {})",
        coarse_report.triangle_count,
        fine_report.triangle_count
    );
    assert!(
        fine_report.volume_rel_error < coarse_report.volume_rel_error,
        "tightening the tolerance must reduce the mesh-vs-analytic volume error ({:.3e} -> {:.3e})",
        coarse_report.volume_rel_error,
        fine_report.volume_rel_error
    );
    assert_report_matches_mesh(&fine_report, &fine);

    // (d) Invalid tolerances are refused, not silently clamped.
    assert!(FacetTolerance::new(0.0).is_err(), "zero tolerance must be refused");
    assert!(FacetTolerance::new(-1.0).is_err(), "negative tolerance must be refused");
    assert!(FacetTolerance::new(f64::NAN).is_err(), "NaN tolerance must be refused");
    assert!(
        FacetTolerance::new(f64::INFINITY).is_err(),
        "infinite tolerance must be refused"
    );
    assert!(
        kernel
            .set_facet_tolerance(FacetTolerance { chord_tol_mm: f64::NAN })
            .is_err(),
        "the kernel must refuse a NaN tolerance"
    );
    println!(
        "A07 facet tolerance reported: default={}mm r500(measured sag={:.6}mm, tris={}) -> tightened=1e-4mm \
         (measured sag={:.6}mm, tris={}, volume_rel_err {:.3e}->{:.3e})",
        big_report.requested_chord_tol_mm,
        big_report.measured_max_chord_deviation_mm,
        big_report.triangle_count,
        fine_report.measured_max_chord_deviation_mm,
        fine_report.triangle_count,
        coarse_report.volume_rel_error,
        fine_report.volume_rel_error
    );
}

// ===========================================================================
// A06/A07 support: every face's declared `surface_kind` matches its geometry.
// ===========================================================================

#[test]
fn face_surface_kinds_match_geometry() {
    let kernel = HybridGeometryKernel::new();
    let handle = pocket_into_hole_wall(&kernel);
    let st = kernel.get_solid(handle).expect("solid handle");
    // Delivering the mesh is what fills the report; the check below then verifies the labels
    // against the geometry.
    let _ = snapshot_of(&kernel, handle, "wp_s8_kinds");
    let report = kernel
        .facet_tolerance_report(handle)
        .expect("snapshot delivery must record the facet-tolerance report");
    let tol = report.applied_chord_tol_mm.max(1e-9);
    let _ = tol;

    let mut planar = 0usize;
    let mut cylindrical = 0usize;
    for face in &st.solid.faces {
        let (label, is_plane, mut max_violation) = match &face.surface {
            aether_kernel::brep::AnalyticalSurface::Plane { origin, normal } => {
                let n = nalgebra::Vector3::from(*normal);
                let o = nalgebra::Vector3::from(*origin);
                let mut worst: f64 = 0.0;
                for tri in &face.triangles {
                    let v = nalgebra::Vector3::from(st.solid.vertices[tri[0] as usize]);
                    worst = worst.max((v - o).dot(&n).abs());
                }
                // A planar face must be flat, and its stored outward normal must be parallel to
                // the plane's own normal (either sense is legal in the B-Rep).
                let n_mesh = nalgebra::Vector3::from(face.normal);
                assert!(
                    n_mesh.norm() > 0.5,
                    "face {} is labelled Plane but has no usable normal",
                    face.face_id
                );
                assert!(
                    n_mesh.normalize().dot(&n.normalize()).abs() > 0.99,
                    "face {} is labelled Plane but its mesh normal {n_mesh:?} is not parallel to the \
                     plane normal {n:?}",
                    face.face_id
                );
                planar += 1;
                ("Planar", true, worst)
            }
            aether_kernel::brep::AnalyticalSurface::Cylinder { origin, axis, radius } => {
                let a = nalgebra::Vector3::from(*axis).normalize();
                let o = nalgebra::Vector3::from(*origin);
                let mut dr: f64 = 0.0;
                for tri in &face.triangles {
                    for idx in tri {
                        let v = nalgebra::Vector3::from(st.solid.vertices[*idx as usize]);
                        let rel = v - o;
                        let r = (rel - a * rel.dot(&a)).norm();
                        dr = dr.max((r - *radius).abs());
                    }
                }
                assert_eq!(
                    face.cylinder_radius_mm,
                    Some(*radius),
                    "face {} is labelled Cylinder but does not carry the cylinder radius",
                    face.face_id
                );
                cylindrical += 1;
                ("Cylindrical", false, dr)
            }
            other => {
                // No curved non-cylindrical face is expected in this fixture; if one appears the
                // surface-kind check below still runs through the metadata channel.
                let _ = other;
                ("Other", false, 0.0)
            }
        };
        // A flat face is exact; a cylindrical face's *vertices* lie on the analytic cylinder and
        // only its chords fall inside by the (reported) sagitta. The delivered mesh never leaves
        // the declared surface by more than the applied tolerance.
        let allowed = if is_plane { 1e-6 } else { 1e-6 };
        assert!(
            max_violation <= allowed,
            "face {} declares surface kind {label} but its geometry violates it: max deviation \
             {max_violation:.6e} mm > {allowed:.6e} mm",
            face.face_id
        );

        // The metadata channel must carry the same surface kind the geometry does.
        let meta = aether_kernel::brep::to_face_metadata(std::slice::from_ref(face));
        assert_eq!(meta.len(), 1);
        let expected = match &face.surface {
            aether_kernel::brep::AnalyticalSurface::Plane { .. } => SurfaceTypeTag::Plane,
            aether_kernel::brep::AnalyticalSurface::Cylinder { .. } => SurfaceTypeTag::Cylinder,
            _ => unreachable!(),
        };
        assert_eq!(
            meta[0].surface_kind, expected,
            "face {} metadata surface_kind does not match its geometry",
            face.face_id
        );
    }
    assert_eq!(
        planar, 11,
        "the box minus a through bore minus a pocket has 11 planar faces"
    );
    assert_eq!(
        cylindrical, 1,
        "the fixture has exactly one cylindrical face (the bore wall)"
    );
    println!(
        "surface kinds verified: {planar} planar (coplanar, normal parallel) + {cylindrical} cylindrical \
         (constant radius, |r-R| <= {tol:.3e} mm)"
    );
}
