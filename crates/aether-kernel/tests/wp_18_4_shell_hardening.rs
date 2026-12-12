//! WP-18.4 — the two shell defects that `WP-K10` recorded but did not fix.
//!
//! # Defect 1 — "shell of a shell" panics (`brep.rs` `QuantizedVertex` overflow)
//!
//! `WP-K10` §5.7: shelling an already shelled body reached `build_brep_solid_from_polys` with a
//! vertex that is `NaN`/`±inf` (the analytic inner offset of a body that already carries inverted
//! void faces has no solution), and `QuantizedVertex::from_vec`'s `(v.x * SCALE).floor() as i64`
//! plus the `±1` bucket sweep in `intern_vertex` then overflowed `i64` → a **debug panic**, not an
//! `Err`. A panic aborts the whole evaluation (`/api/evaluate` never answers) and takes the
//! workspace mutex with it, so this is a robustness defect, not a cosmetic one.
//!
//! The criterion is not "it becomes fast", it is "it becomes an explicit `Err`": a request whose
//! geometry cannot be built must be refused with a reason, never with a `panic!`.
//!
//! # Defect 2 — a locally over-thick cavity is silently swallowed by a false envelope
//!
//! `WP-K10` §5.6 (REVIEW P2-2): a Ø40/Ø20 x 50 tube (10 mm wall) closed-shelled by `t = 5/6` is
//! physically impossible — the inner offset `r_bore + t` meets the outer offset `r_out - t` — yet
//! `apply_shell_legacy` fell through to `apply_holed_shell`, which replaces the *whole* inner
//! boundary with an axis-aligned bounding-box envelope minus cylindrical sleeves and returns `Ok`.
//! The result is neither the input body nor a constant-wall shell: it is an artifact of the
//! envelope, and it was `88 %` of the input volume for a request that must leave nothing
//! (measured below). An envelope is not a shell — the honest answer is `Err`.
//!
//! Both tests therefore assert on *behaviour under an impossible request*, and both are paired
//! with the feasible control (`t = 2` on the same tube) so a blanket refusal cannot pass them.

use aether_contracts::{ConstructiveOpKind, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain};
use aether_kernel::brep::{
    boolean_brep_fast, make_box_brep, make_cylinder_brep, solid_to_csg_polys, try_build_brep_solid_from_polys,
    BRepSolid,
};
use aether_kernel::healing::apply_shell_with_self_healing;

/// Selects no face at all: a fully closed shell (every face keeps a wall).
fn no_open_face_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::WithinSphere {
            center: [1.0e6, 1.0e6, 1.0e6],
            radius_mm: 1.0,
        },
    }
}

/// A Ø40/Ø20 x 50 tube: an analytic cylinder with a coaxial through bore, i.e. a body that really
/// exposes `is_inner_cavity` faces.
fn hollow_tube(r_outer: f64, r_bore: f64, height: f64) -> BRepSolid {
    let outer = make_cylinder_brep(r_outer, height, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "tube_outer");
    let bore = make_cylinder_brep(r_bore, height + 10.0, [0.0, 0.0, -5.0], [0.0, 0.0, 1.0], "tube_bore");
    let (hollow, _) = boolean_brep_fast(&outer, &bore, ConstructiveOpKind::BooleanSubtract, "tube_bore", false)
        .expect("the tube bore must cut");
    assert!(hollow.is_watertight, "the tube fixture must be a closed solid");
    assert!(
        hollow.faces.iter().any(|f| f.is_inner_cavity),
        "the tube fixture must expose the bore as an inner cavity face"
    );
    hollow
}

/// The weld-table guard, pinned **directly** (defence in depth).
///
/// The review of this WP (R2a/R2b/R2d) established the attribution precisely: the re-shell panic's
/// root cause is the double-negation sign error in `shell_signed_distance`, and this guard is *not*
/// what turns that fixture into an `Err` — with the guard reverted the fixture stays green, because
/// the sign fix means the offset no longer diverges. The guard still earns its place: it turns a
/// coordinate that no real part can have into a *named* `Err` instead of an `i64` overflow in the
/// `±1` bucket sweep, and `−2^64` mm is exactly the value the divergence used to reach.
///
/// The layers below are measured, not assumed, so the test states which one answers:
///
/// * a **finite but absurd** coordinate (`−2^64`) passes the polygon-area filter and is refused here
///   with the representable extent named;
/// * a **NaN** coordinate already fails `CsgPoly::area()` (`NaN > 1e-9` is false), so that polygon is
///   dropped before the weld table sees it and the result is simply not watertight — no panic;
/// * the infallible entry point never panics either: it answers with the empty, non-watertight
///   stand-in, which every caller's watertight/volume gate rejects.
#[test]
fn a_non_finite_or_out_of_range_polygon_vertex_is_refused_by_name() {
    let box_solid = make_box_brep(10.0, 10.0, 10.0, "guard_probe");

    // (1) The value the divergence actually produced: refused, with the extent named.
    let mut polys = solid_to_csg_polys(&box_solid);
    polys[0].verts[0].z = -1.8446744073709552e19;
    let refused = try_build_brep_solid_from_polys("guard_probe", polys)
        .expect_err("a coordinate beyond the welded extent must be refused, never overflowed");
    assert!(
        refused.contains("exceeds") && refused.contains("weld table"),
        "the refusal must name the representable extent, got: {refused}"
    );

    // (2) A non-finite coordinate: either the guard refuses it or the area filter drops the polygon
    //     first; what must never happen is a panic or a watertight body that silently lost a face.
    for poisoned in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut polys = solid_to_csg_polys(&box_solid);
        polys[0].verts[0].x = poisoned;
        match try_build_brep_solid_from_polys("guard_probe", polys) {
            Err(reason) => assert!(
                reason.contains("not finite") || reason.contains("weld table"),
                "a refusal must say why the vertex cannot be welded, got: {reason}"
            ),
            Ok(solid) => assert!(
                !solid.is_watertight,
                "a polygon set with a {poisoned} vertex must not build a watertight solid"
            ),
        }
    }

    // (3) The infallible entry point cannot panic either.
    let mut polys = solid_to_csg_polys(&box_solid);
    polys[0].verts[0].y = f64::NAN;
    let degenerate = aether_kernel::brep::build_brep_solid_from_polys("guard_probe", polys);
    assert!(
        !degenerate.is_watertight,
        "a refused polygon set must not come back as a watertight solid"
    );
    println!("[WP-18.4] weld-table guard: {refused}");
}

#[test]
fn re_shell_of_a_closed_shell_is_refused_instead_of_panicking() {
    let block = make_box_brep(100.0, 80.0, 50.0, "re_shell_block");
    for thickness in [5.0f64, 2.0] {
        let first = apply_shell_with_self_healing(&block, &no_open_face_selector(), thickness, "re_shell_first")
            .expect("the first shell of a solid block must succeed");
        assert!(first.is_watertight, "the first shell must be watertight");
        assert!(
            first.faces.iter().any(|f| f.is_inner_cavity),
            "the first (closed) shell must carry the inner cavity faces that make a second shell \
             undefined"
        );

        let second = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            apply_shell_with_self_healing(&first, &no_open_face_selector(), thickness, "re_shell_second")
        }));
        match second {
            Ok(Ok(shell)) => panic!(
                "shelling an already shelled body must not report success: the inner offset of a body \
                 that already carries inverted void faces has no certified solution, yet t={thickness} \
                 returned Ok with volume {:.3} mm^3 (input {:.3} mm^3)",
                shell.volume_mm3, first.volume_mm3
            ),
            Ok(Err(reason)) => {
                println!("[WP-18.4] re-shell t={thickness} refused: {reason}");
                assert!(
                    !reason.trim().is_empty(),
                    "a refused re-shell must carry a reason, not an empty error"
                );
            }
            Err(_) => panic!(
                "shelling an already shelled body must return Err, not panic (brep.rs: the \
                 QuantizedVertex bucket sweep overflows on the non-finite offset vertex); t={thickness}"
            ),
        }
    }
}

#[test]
fn locally_over_thick_cavity_is_refused_not_swallowed_by_a_bounding_envelope() {
    let tube = hollow_tube(20.0, 10.0, 50.0);

    // Feasible control: a 10 mm wall with t = 2 leaves 6 mm of wall, so the shell is real and its
    // volume is the closed form `π(R² − r²)h − π((R−t)² − (r+t)²)(h − 2t)`.
    let feasible = apply_shell_with_self_healing(&tube, &no_open_face_selector(), 2.0, "tube_shell_t2")
        .expect("a 10 mm wall closed-shelled by 2 mm is feasible");
    assert!(feasible.is_watertight, "the feasible tube shell must stay watertight");
    let expected: f64 = std::f64::consts::PI * (20.0f64.powi(2) - 10.0f64.powi(2)) * 50.0
        - std::f64::consts::PI * (18.0f64.powi(2) - 12.0f64.powi(2)) * 46.0;
    let rel = (feasible.volume_mm3 - expected).abs() / expected;
    println!(
        "[WP-18.4] feasible tube shell t=2: {:.3} mm^3 vs closed form {expected:.3} mm^3 (rel {rel:.3e})",
        feasible.volume_mm3
    );
    assert!(
        rel < 2e-2,
        "the feasible t=2 tube shell must be a constant-wall shell: {:.3} mm^3 vs closed form \
         {expected:.3} mm^3 (relative error {rel:.3e})",
        feasible.volume_mm3
    );

    // Impossible requests: `r_bore + t >= r_outer - t` (t >= 5) leaves no wall at all. The
    // historical answer was `Ok` with a bounding-envelope artifact (t=5: 38,463.891 mm^3 = 81.6 %
    // of the 47,123.890 mm^3 input; t=6: 44,203.829 mm^3, *more* material for a thicker shell).
    let input_volume = tube.volume_mm3;
    for thickness in [5.0f64, 6.0] {
        let result = apply_shell_with_self_healing(&tube, &no_open_face_selector(), thickness, "tube_shell_thick");
        match result {
            Ok(shell) => panic!(
                "a {thickness} mm inward shell of a Ø40/Ø20 tube (10 mm wall) leaves no cavity and must be \
                 refused; got Ok with {:.3} mm^3 out of the {input_volume:.3} mm^3 input, i.e. the \
                 bounding-box envelope artifact found by WP-K10 REVIEW P2-2",
                shell.volume_mm3
            ),
            Err(reason) => {
                println!("[WP-18.4] over-thick cavity shell t={thickness} refused: {reason}");
                assert!(
                    reason.contains("cavity"),
                    "the refusal must name the cause (an inner cavity the analytic offset cannot \
                     certify), got: {reason}"
                );
            }
        }
    }
}
