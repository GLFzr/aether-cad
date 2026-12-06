#![cfg(feature = "occt")]
//! WP-K10 review round: the `BREP_WITH_VOIDS` payload must survive a **real** STEP re-import.
//!
//! # Why this witness exists
//!
//! The first WP-K10 delivery wrote
//! `ORIENTED_CLOSED_SHELL('',#964,.F.)` — three parameters. `oriented_closed_shell` inherits
//! `name` and DERIVEs `cfs_faces` from `closed_shell_element` (ISO 10303-42), so a Part 21 file must
//! carry the derived attribute as a `*` placeholder: `ORIENTED_CLOSED_SHELL('',*,#964,.F.)`
//! (exactly what OCCT's own writer emits). The three-parameter form is *syntactically* invalid and
//! the project's OCCT STEP importer crashed on it (`STATUS_ACCESS_VIOLATION`), i.e. a CAD consumer
//! could not open the file at all.
//!
//! The original kernel-level witnesses only counted STEP entity names and read the in-memory
//! `solid.volume_mm3`, so they could not see this: the bytes looked right and the memory looked
//! right while the file was unreadable. This test closes that blind spot by **re-importing the
//! exported bytes through the OCCT reader** (`AutoKernel::read_step`) and checking the geometry and
//! the shell structure that came back out of the file.
//!
//! Run with: `cargo test -j 1 -p aether-kernel --features occt --test wp_k10_shell_step_reparse`

use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::auto_kernel::AutoKernel;
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::tessellator::HybridGeometryKernel;

/// Selects nothing: a *closed* shell (no face removed), so the result has an internal void shell.
fn no_open_face_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::WithinSphere {
            center: [1.0e6, 1.0e6, 1.0e6],
            radius_mm: 1.0,
        },
    }
}

fn assert_rel(observed: f64, expected: f64, tol: f64, what: &str) {
    let rel = (observed - expected).abs() / expected.abs().max(1.0);
    assert!(
        rel <= tol,
        "{what}: {observed:.9} vs {expected:.9} (relative error {rel:.3e} > {tol:.0e})"
    );
}

/// Number of `KIND(...)` entity records in a Part 21 payload.
///
/// Parsed from the entity head (`#id = KIND(`) rather than by substring, for two reasons: the
/// optional blanks around `=` differ between writers (our analytic writer emits `#1=TYPE(`, OCCT
/// emits `#1 = TYPE(`), and a plain `CLOSED_SHELL(` count would also match inside
/// `ORIENTED_CLOSED_SHELL(`.
fn count_entities(text: &str, kind: &str) -> usize {
    let head = format!("{kind}(");
    text.lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(_, body)| body.trim_start().starts_with(&head))
        .count()
}

/// Build the closed shell of a body, export it with the analytic writer, and return the STEP text.
fn export_closed_shell(drilled: bool, thickness: f64) -> String {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");
    let base = if drilled {
        let bore = kernel
            .create_cylinder(10.0, 60.0, [50.0, 40.0, -5.0], [0.0, 0.0, 1.0], "bore")
            .expect("bore");
        kernel
            .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drilled")
            .expect("drill")
    } else {
        base
    };
    let shelled = kernel
        .apply_shell(base, &no_open_face_selector(), thickness, "shelled")
        .expect("closed shell must build");
    let solid = kernel.get_solid(shelled).expect("shell state").solid.clone();
    StepPart21Writer::new(false).compile_brep_solid_to_stp_string(&solid)
}

/// The exported bytes must declare the ISO 10303-21 form a strict reader expects.
fn assert_part21_void_syntax(text: &str) {
    assert!(
        text.contains("BREP_WITH_VOIDS("),
        "the closed shell must be exported as BREP_WITH_VOIDS"
    );
    assert!(
        text.contains("ORIENTED_CLOSED_SHELL('',*,#"),
        "ORIENTED_CLOSED_SHELL must carry the derived-attribute placeholder `*` \
         (`ORIENTED_CLOSED_SHELL(name, cfs_faces(*), closed_shell_element, orientation)`); \
         the 3-parameter form is invalid Part 21 and crashes strict readers"
    );
}

/// Re-import the analytic writer's bytes through OCCT and return `(volume_mm3, faces, step_text)`
/// where `step_text` is OCCT's own re-export of the imported body.
fn reimport_through_occt(bytes: &str) -> (f64, usize, String) {
    let reader = AutoKernel::new();
    let handle = reader
        .read_step(bytes.as_bytes())
        .expect("our own BREP_WITH_VOIDS export must re-import through the OCCT STEP reader (no crash)");
    let metrics = reader
        .solid_metrics(handle)
        .expect("the imported body must have metrics");
    let faces = reader
        .face_metadata(handle)
        .expect("the imported body must expose faces")
        .len();
    let reexport = reader
        .write_step(handle)
        .expect("the imported body must re-export to STEP");
    let reexport = String::from_utf8(reexport).expect("OCCT STEP output is UTF-8 text");
    (metrics.volume_mm3, faces, reexport)
}

#[test]
fn closed_box_shell_step_reimports_through_occt() {
    // 100x80x50 box, closed shell t=2: 400,000 - 96*76*46 = 64,384 mm^3.
    let text = export_closed_shell(false, 2.0);
    // IMPORTANT ORDER: re-import first, then the syntax check. On the defective 3-parameter
    // `ORIENTED_CLOSED_SHELL` output the OCCT reader crashes inside this call — that crash *is* the
    // finding, so it must not be pre-empted by the byte-level assertion.
    let (volume, faces, reexport) = reimport_through_occt(&text);
    assert_part21_void_syntax(&text);
    assert_rel(volume, 64_384.0, 1e-6, "OCCT-reimported closed box shell volume");
    assert_eq!(
        count_entities(&reexport, "CLOSED_SHELL"),
        2,
        "the re-imported body must still carry the outer shell and the void shell as two CLOSED_SHELLs; \
         OCCT re-export head:\n{}",
        reexport.lines().take(12).collect::<Vec<_>>().join("\n")
    );
    assert!(
        faces >= 11,
        "the imported body must expose the hollow topology (outer boundary + cavity + sides), got {faces} faces"
    );
}

#[test]
fn closed_hole_shell_step_reimports_through_occt() {
    // 100x80x50 box with a Ø20 through hole, closed shell t=5:
    //   400,000 - 5,000*pi - (90*70*40 - 9,000*pi) = 148,000 + 4,000*pi = 160,566.370614...
    let expected = 148_000.0 + 4_000.0 * std::f64::consts::PI;
    let text = export_closed_shell(true, 5.0);
    let (volume, faces, reexport) = reimport_through_occt(&text);
    assert_part21_void_syntax(&text);
    assert_eq!(
        count_entities(&text, "CYLINDRICAL_SURFACE"),
        2,
        "the exported body must carry both hole walls (the Ø20 bore and the Ø30 void bore)"
    );
    assert_rel(volume, expected, 1e-6, "OCCT-reimported closed hole shell volume");
    assert_eq!(
        count_entities(&reexport, "CLOSED_SHELL"),
        2,
        "the re-imported body must still carry the outer shell and the void shell as two CLOSED_SHELLs; \
         OCCT re-export head:\n{}",
        reexport.lines().take(12).collect::<Vec<_>>().join("\n")
    );
    assert!(
        faces >= 14,
        "the imported body must expose the hollow topology (7 outer faces + 7 void faces), got {faces} faces"
    );
}
