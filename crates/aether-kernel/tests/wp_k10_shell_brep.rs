//! WP-K10 — 抽壳解析 B-Rep（register R09 / F01 / F08）。
//!
//! # What these tests pin
//!
//! A shelled solid used to be a *mesh*: `HybridGeometryKernel::apply_shell` dropped the analytic
//! B-Rep (`exact_brep = None`), so STEP export of a shell fell back to `FACETED_BREP`. A **closed**
//! shell (no open face) keeps the base body's outer boundary and adds one or more internal void
//! shells; both are exact analytic surfaces, so the result is representable as a real B-Rep:
//!
//! * the outer boundary is the base solid's B-Rep (unchanged by a closed shell),
//! * the void boundary is the analytic offset body (`base eroded by t`), flipped so its faces are
//!   material-outward,
//! * ISO 10303-21 writes such a body as `BREP_WITH_VOIDS`: one `CLOSED_SHELL` for the outer boundary
//!   plus one `ORIENTED_CLOSED_SHELL(.F.)` per void, whose underlying `CLOSED_SHELL` holds the void
//!   faces oriented as a normal solid boundary (ISO 10303-42 WR1 requires every void oriented shell
//!   to be `.F.`).
//!
//! Before the fix: the 100x80x50 box with a Ø20 through hole shelled 5 mm was 160,514.76 mm^3
//! (0.032 % off the closed form, because the cavity came from the legacy tessellated envelope path)
//! and exported `FACETED_BREP`; a closed cylinder shell was 0.41 % off (40-gon facets); and an
//! over-thick open-top shell returned `Ok` with the *unchanged* input body (a silent no-op).
//!
//! The tests read the produced STEP bytes (not just the in-memory model) for the representation and
//! shell-closure claims, and compare the volume against a closed form (1e-6 relative) that is only
//! reachable through the analytic surfaces — a triangulated 40-gon cylinder cannot reach it.

use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::tessellator::HybridGeometryKernel;
use std::collections::BTreeMap;

/// Relative tolerance of every closed-form volume check (contract D6.2-level exactness; a faceted
/// 40-gon cylinder is 4.1e-3 off, so this cannot be satisfied by a mesh approximation).
const REL_TOL: f64 = 1e-6;

fn assert_closed_form(observed: f64, expected: f64, what: &str) {
    let rel = (observed - expected).abs() / expected.abs().max(1.0);
    assert!(
        rel <= REL_TOL,
        "{what}: measured volume {observed:.9} mm^3 vs closed form {expected:.9} mm^3 \
         (relative error {rel:.3e} > {REL_TOL:.0e})"
    );
}

/// Selects nothing: a *closed* shell (no face removed).
fn no_open_face_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::WithinSphere {
            center: [1.0e6, 1.0e6, 1.0e6],
            radius_mm: 1.0,
        },
    }
}

/// Opens the +Z face (the canonical `shell(open_faces = faces(normal ~ +Z))` request).
fn open_top_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::NormalParallel {
            dir: [0.0, 0.0, 1.0],
            angle_tol_deg: 1.0,
            bidirectional: false,
        },
    }
}

// ---------------------------------------------------------------------------------------------------
// Minimal STEP Part 21 reader for the shell-closure claim (the production parser only reconstructs
// the first MANIFOLD_SOLID_BREP, so it cannot be used to read a BREP_WITH_VOIDS back).
// ---------------------------------------------------------------------------------------------------

#[derive(Debug)]
struct StepEntity {
    kind: String,
    args: String,
}

fn step_entities(text: &str) -> BTreeMap<u32, StepEntity> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix('#') else { continue };
        let Some((head, body)) = rest.split_once('=') else {
            continue;
        };
        let Ok(id) = head.trim().parse::<u32>() else { continue };
        let body = body.trim().trim_end_matches(';');
        let Some(open) = body.find('(') else { continue };
        let kind = body[..open].trim().to_string();
        let args = body[open + 1..].trim_end_matches(')').to_string();
        out.insert(id, StepEntity { kind, args });
    }
    out
}

fn step_refs(args: &str) -> Vec<u32> {
    let bytes = args.as_bytes();
    let mut refs = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end > start {
                if let Ok(id) = args[start..end].parse::<u32>() {
                    refs.push(id);
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }
    refs
}

/// The orientation flag written as the *last* `.T.`/`.F.` token of an entity's argument list.
fn step_last_orientation(args: &str) -> bool {
    let t = args.rfind(".T.");
    let f = args.rfind(".F.");
    match (t, f) {
        (Some(t), Some(f)) => t > f,
        (None, Some(_)) => false,
        _ => true,
    }
}

fn count_entity(entities: &BTreeMap<u32, StepEntity>, kind: &str) -> usize {
    entities.values().filter(|e| e.kind == kind).count()
}

/// Every edge curve of the shell must be used exactly once forward and once reverse: that is the
/// closed-2-manifold half-edge condition, verified on the bytes handed to a CAD reader.
fn assert_shell_is_closed(entities: &BTreeMap<u32, StepEntity>, shell_id: u32, label: &str) {
    let shell = entities
        .get(&shell_id)
        .unwrap_or_else(|| panic!("{label}: shell #{shell_id} is missing"));
    assert_eq!(shell.kind, "CLOSED_SHELL", "{label}: #{shell_id} is not a CLOSED_SHELL");
    let face_ids = step_refs(&shell.args);
    assert!(!face_ids.is_empty(), "{label}: CLOSED_SHELL #{shell_id} has no faces");

    let mut usage: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
    for &fid in &face_ids {
        let face = entities
            .get(&fid)
            .unwrap_or_else(|| panic!("{label}: CLOSED_SHELL references missing face #{fid}"));
        assert_eq!(face.kind, "ADVANCED_FACE", "{label}: #{fid} is not an ADVANCED_FACE");
        for bound_id in step_refs(&face.args) {
            let Some(bound) = entities.get(&bound_id) else { continue };
            if bound.kind != "FACE_OUTER_BOUND" && bound.kind != "FACE_BOUND" {
                continue;
            }
            let loop_ref = *step_refs(&bound.args)
                .first()
                .unwrap_or_else(|| panic!("{label}: bound #{bound_id} has no loop"));
            let loop_ent = entities
                .get(&loop_ref)
                .unwrap_or_else(|| panic!("{label}: loop #{loop_ref} is missing"));
            assert_eq!(loop_ent.kind, "EDGE_LOOP", "{label}: #{loop_ref} is not an EDGE_LOOP");
            let loop_orientation = step_last_orientation(&loop_ent.args);
            for oe_id in step_refs(&loop_ent.args) {
                let oe = entities
                    .get(&oe_id)
                    .unwrap_or_else(|| panic!("{label}: oriented edge #{oe_id} is missing"));
                assert_eq!(oe.kind, "ORIENTED_EDGE", "{label}: #{oe_id} is not an ORIENTED_EDGE");
                let edge_ref = *step_refs(&oe.args)
                    .first()
                    .unwrap_or_else(|| panic!("{label}: oriented edge #{oe_id} has no edge"));
                let forward = step_last_orientation(&oe.args) ^ loop_orientation;
                let counts = usage.entry(edge_ref).or_insert((0, 0));
                if forward {
                    counts.0 += 1;
                } else {
                    counts.1 += 1;
                }
            }
        }
    }
    assert!(!usage.is_empty(), "{label}: shell #{shell_id} carries no edges");
    for (edge_id, (fwd, rev)) in &usage {
        assert_eq!(
            (*fwd, *rev),
            (1, 1),
            "{label}: edge #{edge_id} is used {fwd} time(s) forward and {rev} time(s) reverse; \
             a closed 2-manifold shell needs exactly one of each"
        );
    }
}

// ---------------------------------------------------------------------------------------------------
// 1. A closed shell of a drilled box is an exact B-Rep with an outer shell + a void shell, and its
//    STEP body is a BREP_WITH_VOIDS whose two CLOSED_SHELLs are both closed and still carry the hole
//    walls.
//
//    100x80x50 box with a Ø20 through hole, t = 5 mm, closed shell:
//      outer boundary  = 400,000 - 5,000*pi           (box minus Ø20 bore)
//      eroded interior = 90*70*40 - 9,000*pi          (inset box minus Ø30 expanded bore)
//      shell volume    = 148,000 + 4,000*pi = 160,566.370614... mm^3
// ---------------------------------------------------------------------------------------------------

#[test]
fn shell_with_holes_step_is_manifold() {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");
    let bore = kernel
        .create_cylinder(10.0, 60.0, [50.0, 40.0, -5.0], [0.0, 0.0, 1.0], "bore")
        .expect("bore");
    let drilled = kernel
        .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drilled")
        .expect("drill");
    let drilled_st = kernel.get_solid(drilled).expect("drilled state");
    assert!(
        drilled_st.solid.exact_brep.is_some(),
        "control: the base body must carry an analytic B-Rep, otherwise this test proves nothing"
    );

    let shelled = kernel
        .apply_shell(drilled, &no_open_face_selector(), 5.0, "shelled")
        .expect("the closed shell of a drilled box must build");
    let shelled_st = kernel.get_solid(shelled).expect("shell state");
    let solid = &shelled_st.solid;

    let expected = 148_000.0 + 4_000.0 * std::f64::consts::PI;
    assert_closed_form(
        solid.volume_mm3,
        expected,
        "closed shell of a 100x80x50 box with a Ø20 bore",
    );
    assert!(solid.is_watertight, "the shelled body must stay watertight");

    let exact = solid
        .exact_brep
        .as_ref()
        .expect("a closed analytic shell must carry an exact B-Rep (R09: not a mesh-only body)");
    assert_eq!(
        exact.void_shells.len(),
        1,
        "the closed shell has exactly one internal void shell (the hollow interior), got {}",
        exact.void_shells.len()
    );
    assert!(
        exact.void_shells[0].is_closed && !exact.void_shells[0].face_ids.is_empty(),
        "the void shell must be a non-empty closed shell: {:?}",
        exact.void_shells[0]
    );
    assert!(
        !exact.outer_shell.face_ids.is_empty(),
        "the outer shell must keep the base body's faces"
    );
    exact
        .validate_closed_manifold()
        .expect("the shelled exact B-Rep must satisfy the closed-2-manifold invariants");
    // F01: the written body must be the *shell*, never the pre-shell parent: the outer boundary still
    // has 7 faces (6 box planes with the bore holes + 1 bore cylinder) and the void adds its own.
    assert_eq!(
        exact.outer_shell.face_ids.len(),
        drilled_st.solid.faces.len(),
        "the outer shell must be the base body's boundary ({} faces), not a re-tessellation",
        drilled_st.solid.faces.len()
    );

    let export = StepPart21Writer::new(false).compile_brep_solid_to_stp_with_honesty(solid);
    assert!(
        !export.honesty.degraded,
        "a closed analytic shell must export a real B-Rep, not a degraded faceted approximation: {:?}",
        export.honesty.degraded_reason
    );
    assert!(
        !export.text.contains("FACETED_BREP"),
        "the shelled body must not fall back to FACETED_BREP:\n{}",
        export.text.lines().take(8).collect::<Vec<_>>().join("\n")
    );
    assert!(
        export.text.contains("BREP_WITH_VOIDS("),
        "a solid with an internal void must be written as BREP_WITH_VOIDS:\n{}",
        export.text.lines().take(8).collect::<Vec<_>>().join("\n")
    );

    let entities = step_entities(&export.text);
    let closed_shells: Vec<u32> = entities
        .iter()
        .filter(|(_, e)| e.kind == "CLOSED_SHELL")
        .map(|(&id, _)| id)
        .collect();
    assert_eq!(
        closed_shells.len(),
        2,
        "the STEP body must carry the outer shell and the void shell as two CLOSED_SHELL entities, got {}",
        closed_shells.len()
    );
    for &shell_id in &closed_shells {
        assert_shell_is_closed(&entities, shell_id, "hole shell");
    }
    assert_eq!(
        count_entity(&entities, "ORIENTED_CLOSED_SHELL"),
        1,
        "the void must be attached through exactly one ORIENTED_CLOSED_SHELL(.F.)"
    );
    let cylinders = count_entity(&entities, "CYLINDRICAL_SURFACE");
    assert!(
        cylinders >= 2,
        "the hole walls must survive the shell: expected the Ø20 bore surface and the Ø30 void \
         bore surface, found {cylinders} CYLINDRICAL_SURFACE entity/ies"
    );
}

// ---------------------------------------------------------------------------------------------------
// 2. A closed shell volume equals `base - erosion` for the primitive bodies that dominate industrial
//    parts, to 1e-6 — which is only reachable when the result keeps its analytic surfaces.
//
//    * box 100x80x50, t = 2: 400,000 - 96*76*46 = 64,384
//    * cylinder R=20, H=50, t = 2: pi*(R^2*H - (R-t)^2*(H-2t)) = 5,096*pi = 16,009.6605...
// ---------------------------------------------------------------------------------------------------

#[test]
fn shell_volume_matches_closed_form() {
    let kernel = HybridGeometryKernel::new();

    // (a) planar body: exactly representable even by a mesh, so this is the no-regression control.
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");
    let shelled = kernel
        .apply_shell(base, &no_open_face_selector(), 2.0, "box_shell")
        .expect("closed box shell");
    let box_shell = kernel.get_solid(shelled).expect("box shell state").solid.clone();
    assert_closed_form(box_shell.volume_mm3, 64_384.0, "closed 100x80x50 box shell, t=2");
    let box_exact = box_shell
        .exact_brep
        .as_ref()
        .expect("the planar closed shell must carry an exact B-Rep");
    assert_eq!(box_exact.void_shells.len(), 1, "closed box shell: one void shell");
    box_exact
        .validate_closed_manifold()
        .expect("closed box shell exact B-Rep must be closed-manifold");

    // (b) curved body: a 40-gon tessellation is 4.1e-3 off, so 1e-6 can only come from the
    //     analytic cylindrical surface being kept.
    let (r, h, t) = (20.0f64, 50.0f64, 2.0f64);
    let cyl = kernel
        .create_cylinder(r, h, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "cyl")
        .expect("cylinder");
    let cyl_shelled = kernel
        .apply_shell(cyl, &no_open_face_selector(), t, "cyl_shell")
        .expect("closed cylinder shell");
    let cyl_shell = kernel.get_solid(cyl_shelled).expect("cyl shell state").solid.clone();
    let expected = std::f64::consts::PI * (r * r * h - (r - t) * (r - t) * (h - 2.0 * t));
    assert_closed_form(cyl_shell.volume_mm3, expected, "closed R=20 H=50 cylinder shell, t=2");
    assert!(cyl_shell.is_watertight, "the shelled cylinder must stay watertight");
    let cyl_exact = cyl_shell
        .exact_brep
        .as_ref()
        .expect("the cylindrical closed shell must carry an exact B-Rep (R09)");
    assert_eq!(cyl_exact.void_shells.len(), 1, "closed cylinder shell: one void shell");
    assert_eq!(
        count_entity(
            &step_entities(&StepPart21Writer::new(false).compile_brep_solid_to_stp_string(&cyl_shell)),
            "CYLINDRICAL_SURFACE"
        ),
        2,
        "the shelled cylinder keeps two cylindrical surfaces: the outer wall and the offset void wall"
    );
}

// ---------------------------------------------------------------------------------------------------
// 3. R09/F08: an *open* top is legal and must never be rejected by a single-axis feasibility
//    precondition, while a truly collapsing request must be an explicit `Err` (never a silent
//    no-op `Ok` of the unchanged input).
//
//    * 100x80x50 open-top shell: the closed y axis needs 2t < 80, the open z axis needs t < 50, so
//      t = 30/35/39 are legal (cavities 40x20x20 / 30x10x15 / 22x2x11) and t = 40 collapses y.
//    * 100x80x2 open-top plate: z is open, so t = 1.5 (< 2) is legal while t = 2.0/2.5 would leave
//      no floor at all and must be refused.
// ---------------------------------------------------------------------------------------------------

#[test]
fn open_top_shell_is_allowed() {
    let kernel = HybridGeometryKernel::new();

    for (t, expected) in [(30.0f64, 384_000.0f64), (35.0, 395_500.0), (39.0, 399_516.0)] {
        let base = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");
        let shelled = kernel
            .apply_shell(base, &open_top_selector(), t, "open_top")
            .unwrap_or_else(|e| {
                panic!(
                    "F08 regression: the legal open-top 100x80x50 shell at t={t} mm was rejected ({e}); \
                 the open +Z axis only needs t < 50, the closed y axis 2t < 80"
                )
            });
        let solid = kernel.get_solid(shelled).expect("open top shell state").solid.clone();
        assert!(solid.is_watertight, "open-top shell t={t}: must stay watertight");
        assert_closed_form(solid.volume_mm3, expected, &format!("open-top 100x80x50 shell, t={t}"));
    }

    let base = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");
    let collapsed = kernel.apply_shell(base, &open_top_selector(), 40.0, "collapsed");
    assert!(
        collapsed.is_err(),
        "t=40 mm on an 80 mm closed y axis removes the last wall; it must be an explicit Err, not {:?}",
        collapsed.map(|h| kernel.get_solid(h).map(|st| st.solid.volume_mm3).ok())
    );

    // Thin open-top plate: the z axis is open (only one wall), so t below 2 mm stays legal...
    let plate = kernel.create_box(100.0, 80.0, 2.0, "plate").expect("plate");
    let legal = kernel
        .apply_shell(plate, &open_top_selector(), 1.5, "plate_shell")
        .expect("t=1.5 mm on a 2 mm open-top plate is a legal shell");
    let legal_volume = kernel.get_solid(legal).expect("plate shell state").solid.volume_mm3;
    assert_closed_form(legal_volume, 12_265.5, "open-top 100x80x2 plate shell, t=1.5");

    // ...and t >= 2 mm on that open z axis must be refused instead of returning the input unchanged.
    for t in [2.0f64, 2.5] {
        let plate = kernel.create_box(100.0, 80.0, 2.0, "plate").expect("plate");
        let rejected = kernel.apply_shell(plate, &open_top_selector(), t, "plate_shell");
        match rejected {
            Err(_) => {}
            Ok(handle) => {
                let volume = kernel
                    .get_solid(handle)
                    .map(|st| st.solid.volume_mm3)
                    .unwrap_or(f64::NAN);
                panic!(
                    "an open-top 2 mm plate shelled by t={t} mm has no floor left and must be refused; \
                     got Ok with volume {volume:.3} mm^3 (the unchanged 16,000 mm^3 input is a silent no-op)"
                );
            }
        }
    }
}
