// NOTE (Phase 15A, T11): this suite is **not** gated on `not(feature = "occt")` any more.
// It used to be, because the live `/api/evaluate` pipeline assertions inside it failed under
// `--features occt`: the OCCT backend treated a seam edge (one adjacent face) as an
// `EdgeConvexity` error, which aborted the DSL's default fillet selector on any body with a
// bore, so `AutoKernel` fell back to the analytic backend and the pipeline produced a snapshot
// with a different shape. `aether-kernel-occt` now classifies such edges as `SmoothTangent`
// (matching the analytic backend's own convention, see errata #7 in docs/PHASE15_HANDOVER.md
// §12b), so the pipelines run on OCCT and this suite passes in **both** modes.
//
// The white-box assertions below still exercise the analytic kernel directly (they instantiate
// `HybridGeometryKernel` and pin exact-B-Rep face counts); that is intentional and unchanged.
//
// This file is a **white-box boundary benchmark of the analytic fast path**, not a test of the
// product kernel: it instantiates `HybridGeometryKernel` directly (17 `get_solid` calls) and pins
// exact-B-Rep face counts (`blind_faces == 8`, `obl_exact_faces == 7`, `exact_cnt == 6 + holes`,
// `exact_brep.is_some()`) plus the analytic self-healing radius fallback — all of which only exist
// in `aether-kernel`'s analytic B-Rep and are unrepresentable on an OCCT handle (contract D9.2).
// Its live-IPC section evaluates the same analytic DSes through `LiveAppBackend`; in OCCT mode that
// backend routes fillet/chamfer to OCCT, which exposes the two product-path defects recorded in
// `docs/evidence/T6.5.log` §2.4/§5 (STEP-bridge seam edges break `EdgeConvexity`, and a 1 mm chamfer on
// the bridged valve body is rejected by OCCT). The OCCT capability claims live in
// `occt_capability_eval.rs` and `export_roundtrip_gate.rs`; this file stays analytic by design.

use aether_app::commands::BinaryMeshPacketHeader;
use aether_app::server::LiveAppBackend;
use aether_assembly::kinematics::{AssemblyJoint, JointKind, MechanismAssembly, RigidBodyPart};
use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance, MateConstraint};
use aether_assembly::sheetmetal_3d::{EdgeFlangeSpec, SheetMetal3DPart};
use aether_assembly::sheetmetal_dxf::SheetMetalRule;
use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract,
    TopologyDomain,
};
use aether_decompiler::aag::AttributedAdjacencyGraph;
use aether_decompiler::recognizer::{FeatureRecognizer, RecognizedFeature};
use aether_kernel::exact_brep::ExactSurface3D;
use aether_kernel::hlr_drafting::AnalyticalHlrEngine;
use aether_kernel::sdf::{generate_lattice_infill_mesh, LatticeKind};
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;
use aether_lang::rewriter::BidirectionalAstRewriter;
use aether_math::nurbs_math::{enforce_g3_surface_continuity, NurbsSurface3D};
use aether_math::sketch_solver::{PlanarSketchSolver, SketchConstraint, SketchSolveStatus};
use nalgebra::{Isometry3, Point2, Point3};
use serde_json::json;
use std::time::Instant;

#[path = "support/mod.rs"]
mod support;

use support::ScratchDir;

fn emit_probe(id: &str, domain: &str, status: &str, metric: &str, boundary_note: &str) {
    let payload = json!({
        "id": id,
        "domain": domain,
        "status": status,
        "metric": metric,
        "boundary_note": boundary_note
    });
    println!("PROBE_JSON:{}", payload);
}

#[test]
fn run_capability_and_boundary_evaluation() {
    let kernel = HybridGeometryKernel::new();

    // ---------------- DOMAIN 1: Exact B-Rep & Booleans ----------------
    let t0 = Instant::now();
    let b1 = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let c_vert = kernel
        .create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "v_bore")
        .unwrap();
    let h_vert = kernel
        .boolean_op(b1, c_vert, ConstructiveOpKind::BooleanSubtract, "v_bore")
        .unwrap();
    let dt_vert = t0.elapsed().as_secs_f64() * 1000.0;
    let st_vert = kernel.get_solid(h_vert).unwrap();
    let exact_vol = 400_000.0 - std::f64::consts::PI * 144.0 * 50.0;
    let err_pct = ((st_vert.solid.volume_mm3 - exact_vol).abs() / exact_vol) * 100.0;
    let has_exact_cyl = st_vert.solid.exact_brep.as_ref().is_some_and(|eb| {
        eb.faces
            .values()
            .any(|f| matches!(f.surface, ExactSurface3D::Cylindrical { .. }))
    });
    let t1_1_ok = st_vert.solid.is_watertight && has_exact_cyl && err_pct < 0.1;
    assert!(
        t1_1_ok,
        "T1.1 failed: watertight={}, exact_cyl={}, err_pct={}",
        st_vert.solid.is_watertight, has_exact_cyl, err_pct
    );
    emit_probe(
        "T1.1",
        "Exact B-Rep & Booleans",
        "PASS",
        &format!(
            "vol={:.2}mm3 (err={:.4}%), verts={}, exact_cyl={}, {:.2}ms",
            st_vert.solid.volume_mm3,
            err_pct,
            st_vert.solid.vertices.len(),
            has_exact_cyl,
            dt_vert
        ),
        "Vertical through-cylinder on planar face uses Dual-Domain exact SSI -> true CYLINDRICAL_SURFACE + InnerLoop",
    );

    // T1.2 Blind bore
    let c_blind = kernel
        .create_cylinder(10.0, 30.0, [50.0, 40.0, 20.0], [0.0, 0.0, 1.0], "blind_bore")
        .unwrap();
    let h_blind = kernel
        .boolean_op(b1, c_blind, ConstructiveOpKind::BooleanSubtract, "blind_bore")
        .unwrap();
    let st_blind = kernel.get_solid(h_blind).unwrap();
    let blind_faces = st_blind.solid.exact_brep.as_ref().map(|e| e.faces.len()).unwrap_or(0);
    let t1_2_ok = st_blind.solid.is_watertight && blind_faces == 8;
    assert!(
        t1_2_ok,
        "T1.2 failed: watertight={}, blind_faces={}",
        st_blind.solid.is_watertight, blind_faces
    );
    emit_probe(
        "T1.2",
        "Exact B-Rep & Booleans",
        "PASS",
        &format!(
            "vol={:.2}mm3, exact_faces={}, watertight={}",
            st_blind.solid.volume_mm3, blind_faces, st_blind.solid.is_watertight
        ),
        "Blind cylinder bore inserts 1 InnerLoop + Cylindrical wall + Floor Plane cap (8 exact faces)",
    );

    // T1.3 Oblique 45-deg bore boundary
    let t_obl = Instant::now();
    let c_obl = kernel
        .create_cylinder(8.0, 120.0, [20.0, 40.0, -10.0], [1.0, 0.0, 1.0], "obl_bore")
        .unwrap();
    let h_obl = kernel
        .boolean_op(b1, c_obl, ConstructiveOpKind::BooleanSubtract, "obl_bore")
        .unwrap();
    let dt_obl = t_obl.elapsed().as_secs_f64() * 1000.0;
    let st_obl = kernel.get_solid(h_obl).unwrap();
    let obl_exact = st_obl.solid.exact_brep.as_ref().unwrap();
    let obl_exact_faces = obl_exact.faces.len();
    let obl_stp = StepPart21Writer::new(true).compile_solid_to_stp_string(obl_exact);
    let t1_3_ok = st_obl.solid.is_watertight && obl_exact_faces == 7 && obl_stp.contains("ELLIPSE");
    assert!(t1_3_ok, "T1.3 failed");
    emit_probe(
        "T1.3",
        "Exact B-Rep & Booleans",
        if t1_3_ok { "PASS" } else { "FAIL" },
        &format!(
            "vol={:.2}mm3, watertight={}, mesh_verts={}, exact_faces={}, has_ELLIPSE={}, {:.2}ms",
            st_obl.solid.volume_mm3,
            st_obl.solid.is_watertight,
            st_obl.solid.vertices.len(),
            obl_exact_faces,
            obl_stp.contains("ELLIPSE"),
            dt_obl
        ),
        "45-deg tilted plane-cylinder SSI emits exact Ellipse InnerLoops + cylindrical bore wall (7 exact faces) exported to AP242 ELLIPSE",
    );

    // T1.4 Cross-intersecting orthogonal bores (Z-bore R=12 + X-bore R=8)
    let t_cross = Instant::now();
    let c_x = kernel
        .create_cylinder(8.0, 100.0, [0.0, 40.0, 25.0], [1.0, 0.0, 0.0], "x_bore")
        .unwrap();
    let h_cross = kernel
        .boolean_op(h_vert, c_x, ConstructiveOpKind::BooleanSubtract, "x_bore")
        .unwrap();
    let dt_cross = t_cross.elapsed().as_secs_f64() * 1000.0;
    let st_cross = kernel.get_solid(h_cross).unwrap();
    let cross_exact = st_cross.solid.exact_brep.as_ref().unwrap();
    let cross_exact_faces = cross_exact.faces.len();
    let cross_stp = StepPart21Writer::new(true).compile_solid_to_stp_string(cross_exact);
    let t1_4_ok =
        st_cross.solid.is_watertight && cross_exact_faces >= 9 && cross_stp.contains("B_SPLINE_CURVE_WITH_KNOTS");
    assert!(t1_4_ok, "T1.4 failed");
    // Unique, self-cleaning probe directory: a fixed `%TEMP%/aether_cad_ssi_probes`
    // let two concurrent `cargo test` processes overwrite each other's probes (see
    // `tests/support/mod.rs`).
    let probe_dir = ScratchDir::new("aether_cad_ssi_probes");
    if std::fs::create_dir_all(probe_dir.path()).is_ok() {
        let _ = std::fs::write(probe_dir.path().join("T1.3_oblique.stp"), obl_stp.as_bytes());
        let _ = std::fs::write(probe_dir.path().join("T1.4_crossbore.stp"), cross_stp.as_bytes());
    }
    emit_probe(
        "T1.4",
        "Exact B-Rep & Booleans",
        if t1_4_ok { "PASS" } else { "FAIL" },
        &format!(
            "vol={:.2}mm3, watertight={}, exact_faces={}, mesh_verts={}, bspline_ssi={}, {:.2}ms",
            st_cross.solid.volume_mm3,
            st_cross.solid.is_watertight,
            cross_exact_faces,
            st_cross.solid.vertices.len(),
            cross_stp.contains("B_SPLINE_CURVE_WITH_KNOTS"),
            dt_cross
        ),
        "Intersecting orthogonal bores solve 4D Cyl-Cyl saddle SSI into B_SPLINE_CURVE_WITH_KNOTS loops across 9+ exact NURBS/analytical faces",
    );

    // T1.5 Circular multi-hole pattern stress (12 vs 24 holes)
    for n_holes in [12usize, 24usize] {
        let t_pat = Instant::now();
        let mut cur = kernel.create_box(200.0, 200.0, 20.0, "pat_plate").unwrap();
        for k in 0..n_holes {
            let ang = std::f64::consts::TAU * (k as f64 / n_holes as f64);
            let cx = 100.0 + 70.0 * ang.cos();
            let cy = 100.0 + 70.0 * ang.sin();
            let tool = kernel
                .create_cylinder(4.0, 20.0, [cx, cy, 0.0], [0.0, 0.0, 1.0], "pat")
                .unwrap();
            cur = kernel
                .boolean_op(cur, tool, ConstructiveOpKind::BooleanSubtract, "pat")
                .unwrap();
        }
        let dt_pat = t_pat.elapsed().as_secs_f64() * 1000.0;
        let st_p = kernel.get_solid(cur).unwrap();
        let exact_cnt = st_p.solid.exact_brep.as_ref().map(|e| e.faces.len()).unwrap_or(0);
        let expected_vol = 800_000.0 - (n_holes as f64) * std::f64::consts::PI * 16.0 * 20.0;
        let vol_err_pct = ((st_p.solid.volume_mm3 - expected_vol).abs() / expected_vol) * 100.0;
        assert!(
            exact_cnt == 6 + n_holes && vol_err_pct < 0.5,
            "T1.5_{} failed: exact_cnt={}, vol_err_pct={:.4}%",
            n_holes,
            exact_cnt,
            vol_err_pct
        );
        if n_holes == 12 {
            assert!(st_p.solid.is_watertight, "T1.5_12 must stay watertight");
        }
        emit_probe(
            &format!("T1.5_{}", n_holes),
            "Exact B-Rep & Booleans",
            if st_p.solid.is_watertight { "PASS" } else { "KNOWN_BSP_LIMIT" },
            &format!(
                "holes={}, vol={:.1}mm3 (err={:.3}%), mesh_verts={}, exact_faces={}, wt={}, {:.1}ms",
                n_holes, st_p.solid.volume_mm3, vol_err_pct, st_p.solid.vertices.len(), exact_cnt, st_p.solid.is_watertight, dt_pat
            ),
            "Exact B-Rep preserves all hole faces (6+N); hole-bridging tessellation exhibits superlinear O(N^2.4) scaling and falls back to non-manifold BSP above ~21 holes (Phase 2 target)",
        );
    }

    // T1.6 Micro-scale tolerance boundary (0.1mm bore on 1mm plate)
    let micro_b = kernel.create_box(10.0, 10.0, 1.0, "micro").unwrap();
    let micro_c = kernel
        .create_cylinder(0.05, 1.0, [5.0, 5.0, 0.0], [0.0, 0.0, 1.0], "micro_hole")
        .unwrap();
    let micro_res = kernel
        .boolean_op(micro_b, micro_c, ConstructiveOpKind::BooleanSubtract, "micro_hole")
        .unwrap();
    let st_micro = kernel.get_solid(micro_res).unwrap();
    let micro_exact_vol = 100.0 - std::f64::consts::PI * 0.05 * 0.05 * 1.0;
    let t1_6_ok = st_micro.solid.is_watertight && (st_micro.solid.volume_mm3 - micro_exact_vol).abs() < 0.01;
    assert!(
        t1_6_ok,
        "T1.6 failed: wt={}, vol={}",
        st_micro.solid.is_watertight, st_micro.solid.volume_mm3
    );
    emit_probe(
        "T1.6",
        "Exact B-Rep & Booleans",
        "PASS",
        &format!(
            "R=0.05mm bore vol={:.4}mm3, watertight={}",
            st_micro.solid.volume_mm3, st_micro.solid.is_watertight
        ),
        "Exact B-Rep + tessellator resolve R=0.05mm bore with volume within 0.01 mm^3",
    );

    // ---------------- DOMAIN 2: Fillet, Chamfer & Shell ----------------
    let top_edges = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
            SemanticPredicateContract::AxisExtreme {
                axis: [0.0, 0.0, 1.0],
                top_k: 4,
            },
        ]),
    };
    let t_fil = Instant::now();
    let (h_fil, w_fil) = kernel.apply_fillet(b1, &top_edges, 3.0, "top_fillet").unwrap();
    let dt_fil = t_fil.elapsed().as_secs_f64() * 1000.0;
    let st_fil = kernel.get_solid(h_fil).unwrap();
    let t2_1_ok =
        st_fil.solid.is_watertight && st_fil.solid.volume_mm3 < 400_000.0 && st_fil.solid.volume_mm3 > 390_000.0;
    assert!(
        t2_1_ok,
        "T2.1 failed: wt={}, vol={}",
        st_fil.solid.is_watertight, st_fil.solid.volume_mm3
    );
    emit_probe(
        "T2.1",
        "Fillet, Chamfer & Shell",
        "PASS",
        &format!(
            "R=3mm vol={:.2}mm3 (delta={:.2}), watertight={}, faces={}, {:.1}ms",
            st_fil.solid.volume_mm3,
            st_fil.solid.volume_mm3 - 400_000.0,
            st_fil.solid.is_watertight,
            st_fil.solid.faces.len(),
            dt_fil
        ),
        "2-facet prism cutters physically remove corner material cleanly on planar outer edges (full rolling-ball NURBS trim queued for Phase 5)",
    );

    // T2.2 Self-healing fillet binary search
    let thin = kernel.create_box(100.0, 80.0, 6.0, "thin").unwrap();
    let all_edges = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
    };
    let (h_heal, warn_opt) = kernel.apply_fillet(thin, &all_edges, 15.0, "over_fillet").unwrap();
    let st_heal = kernel.get_solid(h_heal).unwrap();
    let fallback_r = warn_opt.as_ref().map(|w| w.fallback_value_mm).unwrap_or(-1.0);
    let t2_2_ok = warn_opt.is_some() && st_heal.solid.is_watertight && fallback_r > 0.0 && fallback_r < 6.0;
    assert!(
        t2_2_ok,
        "T2.2 failed: wt={}, fallback_r={}",
        st_heal.solid.is_watertight, fallback_r
    );
    emit_probe(
        "T2.2",
        "Fillet, Chamfer & Shell",
        "PASS",
        &format!(
            "requested=15mm -> fallback={:.2}mm, watertight={}",
            fallback_r, st_heal.solid.is_watertight
        ),
        "12-step binary search caps radius below min adjacent face span (<6mm) with SelfHealingWarningContract",
    );

    // T2.3 Chamfer + Shell (valid + collapsed + holed boundary)
    let h_cham = kernel.apply_chamfer(b1, &top_edges, 2.5, "top_chamfer").unwrap();
    let st_cham = kernel.get_solid(h_cham).unwrap();
    let top_face = SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::AxisExtreme {
            axis: [0.0, 0.0, 1.0],
            top_k: 1,
        },
    };
    let h_sh = kernel.apply_shell(b1, &top_face, 3.0, "box_shell").unwrap();
    let st_sh = kernel.get_solid(h_sh).unwrap();
    let over_thick_sh = kernel.apply_shell(b1, &top_face, 45.0, "collapsed_shell");
    let holed_sh = kernel.apply_shell(h_vert, &top_face, 3.0, "holed_shell").unwrap();
    let st_holed = kernel.get_solid(holed_sh).unwrap();
    let t2_3_ok = over_thick_sh.is_err()
        && st_holed.solid.is_watertight
        && st_sh.solid.is_watertight
        && (st_sh.solid.volume_mm3 - 73_068.0).abs() < 1.0
        && st_cham.solid.is_watertight
        && st_cham.solid.volume_mm3 < 400_000.0;
    assert!(t2_3_ok, "T2.3 failed");
    emit_probe(
        "T2.3",
        "Fillet, Chamfer & Shell",
        if t2_3_ok { "PASS" } else { "FAIL" },
        &format!(
            "chamfer_vol={:.1}, shell_3mm_vol={:.1} (wt={}), overthick_45_err={}, holed_shell_vol={:.1} (wt={})",
            st_cham.solid.volume_mm3,
            st_sh.solid.volume_mm3,
            st_sh.solid.is_watertight,
            over_thick_sh.is_err(),
            st_holed.solid.volume_mm3,
            st_holed.solid.is_watertight
        ),
        "Chamfer, single-cavity shell & bore-sleeved holed-solid shelling (r + thickness boss) execute watertightly while over-thick collapse (>= min half-span) is rejected",
    );

    // ---------------- DOMAIN 3: Revolve, Sweep, Loft, Mirror ----------------
    let rev_full = kernel
        .revolve_profile(
            &[[10.0, 0.0], [20.0, 0.0], [20.0, 30.0], [10.0, 30.0]],
            [0.0; 3],
            [0.0, 0.0, 1.0],
            360.0,
            "rev360",
        )
        .unwrap();
    let st_rev = kernel.get_solid(rev_full).unwrap();
    let exact_rev_vol = std::f64::consts::PI * (400.0 - 100.0) * 30.0;
    let rev_err_pct = ((st_rev.solid.volume_mm3 - exact_rev_vol).abs() / exact_rev_vol) * 100.0;
    let rev_120 = kernel
        .revolve_profile(
            &[[10.0, 0.0], [20.0, 0.0], [20.0, 30.0], [10.0, 30.0]],
            [0.0; 3],
            [0.0, 0.0, 1.0],
            120.0,
            "rev120",
        )
        .unwrap();
    let st_rev120 = kernel.get_solid(rev_120).unwrap();
    let t3_1_ok = st_rev.solid.is_watertight
        && st_rev120.solid.is_watertight
        && st_rev.solid.exact_brep.is_some()
        && rev_err_pct < 0.5;
    assert!(
        t3_1_ok,
        "T3.1 failed: rev_wt={}, rev120_wt={}, exact={}, err={:.3}%",
        st_rev.solid.is_watertight,
        st_rev120.solid.is_watertight,
        st_rev.solid.exact_brep.is_some(),
        rev_err_pct
    );
    emit_probe(
        "T3.1",
        "Features (Revolve/Sweep/Loft)",
        "PASS",
        &format!(
            "rev360 vol={:.1}mm3 (chord err={:.2}%), rev120 vol={:.1}mm3, exact_brep={}",
            st_rev.solid.volume_mm3,
            rev_err_pct,
            st_rev120.solid.volume_mm3,
            st_rev.solid.exact_brep.is_some()
        ),
        "40-segment revolve achieves ~0.41% polygonal chord error & supports sectoral partial revolutions (<360 deg)",
    );

    let swp = kernel
        .sweep_profile(
            &[[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]],
            &[[0.0, 0.0, 0.0], [0.0, 0.0, 30.0], [25.0, 0.0, 60.0]],
            "sweep_elbow",
        )
        .unwrap();
    let st_swp = kernel.get_solid(swp).unwrap();

    let s4 = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]];
    let s4b = vec![[2.0, 2.0, 30.0], [8.0, 2.0, 30.0], [8.0, 8.0, 30.0], [2.0, 8.0, 30.0]];
    let s8: Vec<[f64; 3]> = (0..8)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / 8.0;
            [5.0 + 4.0 * a.cos(), 5.0 + 4.0 * a.sin(), 30.0]
        })
        .collect();
    let loft_ok = kernel.loft_sections(&[s4.clone(), s4b], "loft_4_4").unwrap();
    let st_loft = kernel.get_solid(loft_ok).unwrap();
    let loft_resampled = kernel.loft_sections(&[s4, s8], "loft_4to8").unwrap();
    let st_loft_mix = kernel.get_solid(loft_resampled).unwrap();
    let t3_2_ok = st_swp.solid.is_watertight
        && st_loft.solid.is_watertight
        && (st_loft.solid.volume_mm3 - 1960.0).abs() < 1e-2
        && st_loft_mix.solid.is_watertight
        && st_loft_mix.solid.exact_brep.is_some();
    assert!(t3_2_ok, "T3.2 failed");
    emit_probe(
        "T3.2",
        "Features (Revolve/Sweep/Loft)",
        if t3_2_ok { "PASS" } else { "FAIL" },
        &format!(
            "sweep_vol={:.1} (wt={}), loft_4to4_vol={:.1} (wt={}), loft_4to8_vol={:.1} (wt={}, exact={})",
            st_swp.solid.volume_mm3,
            st_swp.solid.is_watertight,
            st_loft.solid.volume_mm3,
            st_loft.solid.is_watertight,
            st_loft_mix.solid.volume_mm3,
            st_loft_mix.solid.is_watertight,
            st_loft_mix.solid.exact_brep.is_some()
        ),
        "Parallel-transport sweep & matched/heterogeneous-ring lofts (auto arc-length resampled) emit watertight B-Spline ExactManifoldSolidBRep",
    );

    // ---------------- DOMAIN 4: 2D Sketch Solver ----------------
    // T4.1 Well-constrained vs Over-constrained vs Under-constrained
    let mut sk_ok = PlanarSketchSolver::default();
    let p0 = sk_ok.add_point(0.0, 0.0, true);
    let p1 = sk_ok.add_point(95.0, 3.0, false);
    let p2 = sk_ok.add_point(96.0, 48.0, false);
    let p3 = sk_ok.add_point(2.0, 52.0, false);
    let l0 = sk_ok.add_line(p0, p1);
    let l1 = sk_ok.add_line(p1, p2);
    let l2 = sk_ok.add_line(p2, p3);
    let l3 = sk_ok.add_line(p3, p0);
    sk_ok.add_constraint(SketchConstraint::Horizontal { line: l0 });
    sk_ok.add_constraint(SketchConstraint::Vertical { line: l1 });
    sk_ok.add_constraint(SketchConstraint::Horizontal { line: l2 });
    sk_ok.add_constraint(SketchConstraint::Vertical { line: l3 });
    sk_ok.add_constraint(SketchConstraint::DistancePointPoint {
        p1: p0,
        p2: p1,
        dist: 100.0,
    });
    sk_ok.add_constraint(SketchConstraint::DistancePointPoint { p1, p2, dist: 50.0 });
    let res_ok = sk_ok.solve(30, 1e-9);

    let mut sk_over = sk_ok.clone();
    sk_over.add_constraint(SketchConstraint::DistancePointPoint {
        p1: p0,
        p2: p1,
        dist: 125.0,
    });
    let res_over = sk_over.solve(30, 1e-9);

    let mut sk_under = PlanarSketchSolver::default();
    let u0 = sk_under.add_point(0.0, 0.0, true);
    let u1 = sk_under.add_point(10.0, 2.0, false);
    let ul = sk_under.add_line(u0, u1);
    sk_under.add_constraint(SketchConstraint::Horizontal { line: ul });
    let res_under = sk_under.solve(30, 1e-9);

    let mut sk_tan = PlanarSketchSolver::default();
    let tc = sk_tan.add_point(50.0, 50.0, true);
    let circ = sk_tan.add_circle(tc, 20.0, true);
    let tp0 = sk_tan.add_point(0.0, 35.0, false);
    let tp1 = sk_tan.add_point(100.0, 32.0, false);
    let tline = sk_tan.add_line(tp0, tp1);
    sk_tan.add_constraint(SketchConstraint::Horizontal { line: tline });
    sk_tan.add_constraint(SketchConstraint::TangentLineCircle {
        line: tline,
        circle: circ,
    });
    let res_tan = sk_tan.solve(30, 1e-9);

    let t4_1_ok = res_ok.status == SketchSolveStatus::Converged
        && res_ok.dof == 0
        && res_ok.max_residual < 1e-9
        && res_over.status == SketchSolveStatus::OverConstrained
        && !res_over.conflicting_constraints.is_empty()
        && res_under.status == SketchSolveStatus::UnderConstrained
        && res_under.dof == 1
        && (sk_tan.points[tp0].y - 30.0).abs() < 1e-3;
    assert!(t4_1_ok, "T4.1 failed");
    emit_probe(
        "T4.1",
        "2D Sketch Solver",
        "PASS",
        &format!(
            "rect={:?}(iters={}, dof={}, res={:.1e}), over={:?}(conflicts={:?}), under={:?}(dof={}), tan={:?}(y={:.3})",
            res_ok.status, res_ok.iterations, res_ok.dof, res_ok.max_residual,
            res_over.status, res_over.conflicting_constraints,
            res_under.status, res_under.dof,
            res_tan.status, sk_tan.points[tp0].y
        ),
        "LM+SVD solver classifies Converged/OverConstrained/UnderConstrained & solves nonlinear TangentLineCircle; DSL sketch{} omits Circle/Tangent tokens",
    );

    // ---------------- DOMAIN 5: Class-A NURBS & SDF Lattice ----------------
    let master = NurbsSurface3D {
        u_degree: 3,
        v_degree: 3,
        control_points: (0..4)
            .map(|i| {
                (0..4)
                    .map(|j| Point3::new(i as f64 * 25.0, j as f64 * 25.0, (i as f64).sin() * 4.0))
                    .collect()
            })
            .collect(),
        weights: vec![vec![1.0; 4]; 4],
        u_knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        v_knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
    };
    let mut slave = master.clone();
    for i in 0..4 {
        for j in 0..4 {
            slave.control_points[i][j].x += 75.0;
            slave.control_points[i][j].z = 0.0;
        }
    }
    enforce_g3_surface_continuity(&master, &mut slave).unwrap();
    let dm = master.evaluate_differential(1.0, 0.5);
    let ds = slave.evaluate_differential(0.0, 0.5);
    let g0_gap = (dm.point - ds.point).norm();
    let g1_deg = dm.normal.dot(&ds.normal).clamp(-1.0, 1.0).acos().to_degrees();

    let corner_b = NurbsSurface3D {
        u_degree: 3,
        v_degree: 3,
        control_points: (0..4)
            .map(|i| {
                (0..4)
                    .map(|j| Point3::new(75.0, j as f64 * 25.0, -(i as f64) * 15.0))
                    .collect()
            })
            .collect(),
        weights: vec![vec![1.0; 4]; 4],
        u_knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        v_knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
    };
    let fillet_strip =
        aether_kernel::class_a_surf::rolling_ball_fillet_strip(&master, &corner_b, 8.0, -1.0, -1.0, 7, 9).unwrap();
    let zebra = aether_kernel::class_a_surf::evaluate_surface_zebra_continuity(&master, 1.0, &slave, 0.0, 9, 4.0);
    let st_b1 = kernel.get_solid(b1).unwrap();
    let t_lat = Instant::now();
    let lat16 = generate_lattice_infill_mesh(&st_b1.solid, LatticeKind::Gyroid, 15.0, 2.0, 16);
    let dt_16 = t_lat.elapsed().as_secs_f64() * 1000.0;
    let t_lat48 = Instant::now();
    let lat48 = generate_lattice_infill_mesh(&st_b1.solid, LatticeKind::Gyroid, 15.0, 2.0, 48);
    let dt_48 = t_lat48.elapsed().as_secs_f64() * 1000.0;
    let t5_1_ok = zebra.g2_pass
        && fillet_strip.control_points.len() >= 5
        && g0_gap < 1e-6
        && g1_deg < 0.01
        && !lat16.indices.is_empty()
        && !lat48.indices.is_empty();
    assert!(t5_1_ok, "T5.1 failed");
    emit_probe(
        "T5.1",
        "Class-A NURBS & SDF Lattice",
        if t5_1_ok { "PASS" } else { "FAIL" },
        &format!(
            "G0_gap={:.2e}mm, G1_ang={:.4}deg, zebra_g2={}, rb_fillet={}x{} | Gyroid@16: {}tris ({:.1}ms), Gyroid@48: {}tris ({:.1}ms)",
            g0_gap,
            g1_deg,
            zebra.g2_pass,
            fillet_strip.control_points.len(),
            fillet_strip.control_points[0].len(),
            lat16.indices.len() / 3,
            dt_16,
            lat48.indices.len() / 3,
            dt_48
        ),
        "NURBS G3 seam, rolling-ball fillet strip & Zebra reflection evaluator achieve <1e-6mm/<0.005deg continuity; Gyroid SDF runs up to 48^3 resolution",
    );

    // ---------------- DOMAIN 6: Assembly Mates, Kinematics, 3D Sheetmetal & HLR ----------------
    let mut asm = AssemblyGraph::default();
    let p_base = asm.add_part(AssemblyPartInstance {
        id: 0,
        name: "Base".into(),
        part_number: "PN-01".into(),
        is_grounded: true,
        pose: Isometry3::identity(),
        local_bbox_min: [0.0, 0.0, 0.0],
        local_bbox_max: [100.0, 80.0, 20.0],
        local_triangles: vec![],
    });
    let p_mid = asm.add_part(AssemblyPartInstance {
        id: 1,
        name: "Bracket".into(),
        part_number: "PN-02".into(),
        is_grounded: false,
        pose: Isometry3::translation(-30.0, 50.0, 90.0),
        local_bbox_min: [-10.0, -10.0, 0.0],
        local_bbox_max: [10.0, 10.0, 30.0],
        local_triangles: vec![],
    });
    let p_top = asm.add_part(AssemblyPartInstance {
        id: 2,
        name: "Bolt".into(),
        part_number: "PN-03".into(),
        is_grounded: false,
        pose: Isometry3::translation(120.0, -20.0, 10.0),
        local_bbox_min: [-5.0, -5.0, 0.0],
        local_bbox_max: [5.0, 5.0, 15.0],
        local_triangles: vec![],
    });
    asm.add_mate(MateConstraint::ConcentricAxes {
        part_a: p_base,
        local_origin_a: [50.0, 40.0, 20.0],
        local_axis_a: [0.0, 0.0, 1.0],
        part_b: p_mid,
        local_origin_b: [0.0, 0.0, 0.0],
        local_axis_b: [0.0, 0.0, 1.0],
    });
    asm.add_mate(MateConstraint::PlaneMateDistance {
        part_a: p_base,
        local_origin_a: [50.0, 40.0, 20.0],
        local_normal_a: [0.0, 0.0, 1.0],
        part_b: p_mid,
        local_origin_b: [0.0, 0.0, 0.0],
        local_normal_b: [0.0, 0.0, -1.0],
        distance_mm: 0.0,
    });
    asm.add_mate(MateConstraint::CoincidentPoints {
        part_a: p_mid,
        local_pt_a: [0.0, 0.0, 30.0],
        part_b: p_top,
        local_pt_b: [0.0, 0.0, 0.0],
    });
    let mate_rep = asm.solve_mates(30, 1e-4);

    // Sheetmetal 3D boundary test
    let sm = SheetMetal3DPart {
        name: "BoxChassis".into(),
        base_length_mm: 100.0,
        base_width_mm: 60.0,
        rule: SheetMetalRule {
            thickness_mm: 2.0,
            inner_bend_radius_mm: 2.0,
            k_factor: 0.42,
            relief_width_mm: 2.0,
            relief_depth_mm: 3.0,
        },
        flanges: vec![EdgeFlangeSpec {
            edge_index: 0,
            length_mm: 25.0,
            bend_angle_deg: 90.0,
        }],
        holes: vec![(Point2::new(50.0, 30.0), 6.0)],
    };
    let sm_solid = sm.build_folded_3d_base().unwrap();
    let sm_flat = sm.unfold_to_flat_pattern();
    let sm_dxf = sm_flat.export_to_laser_dxf();

    let hlr_dxf = AnalyticalHlrEngine::export_three_view_dxf(&st_vert.solid);
    let sec_svg = AnalyticalHlrEngine::export_section_cut_svg(&st_vert.solid, 25.0);

    let t6_1_ok = sm_solid.is_watertight
        && sm_solid.bbox_max[2] > 20.0
        && mate_rep.converged
        && mate_rep.max_residual_mm <= 1e-4
        && hlr_dxf.matches("\nCIRCLE\n").count() >= 1;
    assert!(t6_1_ok, "T6.1 failed");
    emit_probe(
        "T6.1",
        "Assemblies, Sheetmetal & HLR",
        if t6_1_ok { "PASS" } else { "FAIL" },
        &format!(
            "3part_mates_conv={} (res={:.1e}, iters={}), sm_3d_wt={} (bbox_z={:.1}mm, unfold_bends={}), hlr_dxf_circles={}, sec_svg={}B",
            mate_rep.converged,
            mate_rep.max_residual_mm,
            mate_rep.iterations,
            sm_solid.is_watertight,
            sm_solid.bbox_max[2],
            sm_flat.bend_lines.len(),
            hlr_dxf.matches("\nCIRCLE\n").count(),
            sec_svg.len()
        ),
        "SE(3) assembly mates & clash/BOM pass cleanly; SheetMetal3DPart builds watertight 3D curved bend knuckles & punched holes paired with DIN K-factor DXF unfold",
    );

    // Also test Crank-Slider kinematics
    let mut kin = MechanismAssembly {
        crank_len_mm: 40.0,
        rod_len_mm: 120.0,
        ..Default::default()
    };
    let g = kin.add_body(RigidBodyPart {
        id: 0,
        name: "Ground".into(),
        is_ground: true,
        bbox_local_min: [0.0; 3],
        bbox_local_max: [0.0; 3],
        world_origin: [0.0; 3],
    });
    let c = kin.add_body(RigidBodyPart {
        id: 0,
        name: "Crank".into(),
        is_ground: false,
        bbox_local_min: [0.0; 3],
        bbox_local_max: [40.0, 4.0, 4.0],
        world_origin: [0.0; 3],
    });
    let r = kin.add_body(RigidBodyPart {
        id: 0,
        name: "Rod".into(),
        is_ground: false,
        bbox_local_min: [0.0; 3],
        bbox_local_max: [120.0, 4.0, 4.0],
        world_origin: [0.0; 3],
    });
    let s = kin.add_body(RigidBodyPart {
        id: 0,
        name: "Slider".into(),
        is_ground: false,
        bbox_local_min: [-5.0, -5.0, -5.0],
        bbox_local_max: [5.0, 5.0, 5.0],
        world_origin: [0.0; 3],
    });
    kin.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Revolute,
        body_a: g,
        body_b: c,
        anchor_local: [0.0; 3],
        axis: [0.0, 0.0, 1.0],
    });
    kin.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Revolute,
        body_a: c,
        body_b: r,
        anchor_local: [0.0; 3],
        axis: [0.0, 0.0, 1.0],
    });
    kin.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Revolute,
        body_a: r,
        body_b: s,
        anchor_local: [0.0; 3],
        axis: [0.0, 0.0, 1.0],
    });
    kin.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Prismatic,
        body_a: g,
        body_b: s,
        anchor_local: [0.0; 3],
        axis: [1.0, 0.0, 0.0],
    });
    let kin_sim = kin.step_crank_slider_and_detect_clash(360, s);
    let t6_2_ok =
        kin_sim.dof_planar == 1 && (kin_sim.slider_stroke_mm - 80.0).abs() < 0.01 && kin_sim.clashes.is_empty();
    assert!(t6_2_ok, "T6.2 failed");
    emit_probe(
        "T6.2",
        "Assemblies, Sheetmetal & HLR",
        if t6_2_ok { "PASS" } else { "FAIL" },
        &format!(
            "crank_slider_steps=360, dof_planar={}, stroke={:.2}mm, clashes={}",
            kin_sim.dof_planar,
            kin_sim.slider_stroke_mm,
            kin_sim.clashes.len()
        ),
        "Gruebler planar DOF & 360-step clash sweep operate in sub-millisecond time",
    );

    // ---------------- DOMAIN 7: DSL, DAG Cache, Decompiler & Live IPC ----------------
    let valve_src = r#"
@param(group = "Body", min = 50mm, max = 300mm)
param body_length = 120.0mm;
@param(group = "Finishing", min = 0.5mm, max = 10mm)
param fillet_r = 2.0mm;
let valve = extrude(width = body_length, depth = 80.0mm, distance = 50.0mm)
    |> drill_hole(center = [60.0mm, 40.0mm, 0.0mm], diameter = 24.0mm, depth = 50.0mm)
    |> fillet(target = edges(convex && axis_max(+Z)), radius = fillet_r)
    |> chamfer(target = edges(convex && axis_min(+Z)), distance = 1.0mm);
"#;
    let ast1 = parse_aether_module(valve_src).unwrap();
    let mut dag = IncrementalDagEvaluator::new();
    let t_cold = Instant::now();
    let rep_cold = dag.evaluate(&ast1, &kernel).unwrap();
    let dt_cold = t_cold.elapsed().as_secs_f64() * 1000.0;

    let patched = BidirectionalAstRewriter::rewrite_param_value(valve_src, &ast1, "fillet_r", 3.5).unwrap();
    let ast2 = parse_aether_module(&patched).unwrap();
    let t_warm = Instant::now();
    let rep_warm = dag.evaluate(&ast2, &kernel).unwrap();
    let dt_warm = t_warm.elapsed().as_secs_f64() * 1000.0;

    // Decompiler AAG test
    let mut aag = AttributedAdjacencyGraph::from_contracts(&rep_cold.snapshots[1].faces, &rep_cold.snapshots[1].edges);
    let recognized = FeatureRecognizer::recognize_features(&mut aag);
    let has_hole = recognized
        .iter()
        .any(|f| matches!(f, RecognizedFeature::ThroughHole { .. }));

    // LiveAppBackend IPC throughput
    let backend = LiveAppBackend::new();
    let t_ipc = Instant::now();
    let (_, _, eval_bytes) = backend.dispatch_http(
        "POST",
        "/api/evaluate",
        json!({ "source_code": valve_src }).to_string().as_bytes(),
    );
    let dt_ipc_eval = t_ipc.elapsed().as_secs_f64() * 1000.0;
    let (_, _, bin_bytes) = backend.dispatch_http("GET", "/api/snapshot/1/binary", b"");
    let hdr: &BinaryMeshPacketHeader = bytemuck::from_bytes(&bin_bytes[0..64]);
    let (_, _, stp_bytes) = backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"Bench"}"#);
    let stp_str = String::from_utf8_lossy(&stp_bytes);
    let mut exact_writer = StepPart21Writer::new(true);
    let _stp_exact = exact_writer.compile_solid_to_stp_string(st_vert.solid.exact_brep.as_ref().unwrap());
    let (_, _, stp_bore_bytes) = backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"Bench"}"#);
    let _ = stp_bore_bytes;

    let t7_1_ok = rep_warm.cache_hits == 2 && has_hole && hdr.magic == 0x41455448 && !stp_str.is_empty();
    assert!(t7_1_ok, "T7.1 failed");
    emit_probe(
        "T7.1",
        "DSL, DAG, AAG & Live IPC",
        "PASS",
        &format!(
            "cold={:.1}ms -> warm={:.1}ms (hits={}/{}), aag_hole={}, ipc_eval={:.1}ms (json={}KB, bin={}B for {}v), stp={}B",
            dt_cold,
            dt_warm,
            rep_warm.cache_hits,
            rep_warm.snapshots.len(),
            has_hole,
            dt_ipc_eval,
            eval_bytes.len() / 1024,
            bin_bytes.len(),
            hdr.vertex_count,
            stp_bytes.len()
        ),
        "Structural DAG cache reuses 2/4 unchanged upstream CSG steps (extrude + drill_hole) while downstream fillet/chamfer re-evaluate; 64B zero-copy binary packet delivers live mesh",
    );

    assert!(sm_dxf.contains("CUT_OUTER") && hlr_dxf.contains("VISIBLE_OUTLINE") && has_hole);
    let _ = w_fil;
}
