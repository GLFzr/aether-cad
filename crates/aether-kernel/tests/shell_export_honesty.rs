//! A shelled solid must never export the *un-shelled* parent's analytic B-Rep.
//!
//! Regression cover for a defect found by an independent audit: `HybridGeometryKernel::apply_shell`
//! inherited `base_st.solid.exact_brep` whenever the shell result carried none. Because
//! `apply_shell_with_self_healing` produces a mesh and never emits an `ExactManifoldSolidBRep`, the
//! shelled solid ended up advertising the parent's pre-shell B-Rep, so STEP export wrote the original
//! solid: a 100x80x50 box shelled by 2 mm measured 49,792 mm^3 in memory but 400,000 mm^3 after a
//! write+reparse roundtrip, while still being labelled `MANIFOLD_SOLID_BREP`.
//!
//! The honest state is: a mesh-only shell declares *no* analytic B-Rep, so the STEP writer emits
//! `FACETED_BREP` for the real hollow geometry. These tests pin that, and pin that the cases which
//! were always correct (an un-shelled analytic box, and an analytic box minus a bore) keep exporting
//! real analytic B-Rep.

use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;

/// Open the +Z face of the box so the shell has an opening, which is the shape a DSL `shell(...)`
/// call over `NormalParallel { dir: +Z }` produces.
fn open_top_face_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::NormalParallel {
            dir: [0.0, 0.0, 1.0],
            angle_tol_deg: 1.0,
            bidirectional: false,
        },
    }
}

fn export_step(kernel: &HybridGeometryKernel, handle: u64) -> String {
    let st = kernel.get_solid(handle).expect("solid handle must resolve");
    StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&st.solid)
}

#[test]
fn shelled_solid_declares_no_parent_analytic_brep() {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "base").expect("box");
    let base_st = kernel.get_solid(base).expect("base state");
    assert!(
        base_st.solid.exact_brep.is_some(),
        "control: a raw box must carry an analytic B-Rep, otherwise this test proves nothing"
    );

    let shell = kernel
        .apply_shell(base, &open_top_face_selector(), 2.0, "shelled")
        .expect("shell must succeed");
    let shell_st = kernel.get_solid(shell).expect("shell state");

    assert!(
        shell_st.solid.exact_brep.is_none(),
        "a mesh-only shell must NOT advertise the parent's pre-shell analytic B-Rep; got {} face(s)",
        shell_st.solid.exact_brep.as_ref().map(|e| e.faces.len()).unwrap_or(0)
    );
    assert!(
        shell_st.solid.is_watertight,
        "the shelled mesh itself must stay watertight"
    );
}

#[test]
fn shelled_solid_exports_its_own_geometry_not_the_parent_block() {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "base").expect("box");
    let base_st = kernel.get_solid(base).expect("base state");
    let parent_faces = base_st.solid.faces.len();
    assert_eq!(parent_faces, 6, "a box has 6 faces");

    let shell = kernel
        .apply_shell(base, &open_top_face_selector(), 2.0, "shelled")
        .expect("shell must succeed");
    let shell_st = kernel.get_solid(shell).expect("shell state");
    let shell_faces = shell_st.solid.faces.len();
    assert!(
        shell_faces > parent_faces,
        "sanity: a shelled block has more faces than the box ({shell_faces} vs {parent_faces})"
    );
    // A 2 mm wall out of a 100x80x50 block is ~50k mm^3, nowhere near the 400,000 mm^3 parent.
    assert!(
        shell_st.solid.volume_mm3 < base_st.solid.volume_mm3 * 0.5,
        "sanity: the shell must remove most of the material ({} vs {})",
        shell_st.solid.volume_mm3,
        base_st.solid.volume_mm3
    );

    let stp = export_step(&kernel, shell);
    // The writer is allowed to reconstruct an analytic B-Rep from the mesh when the shell's faces are
    // exactly representable (a shelled box is all planar, so it legitimately round-trips as
    // MANIFOLD_SOLID_BREP). What it must never do is emit the *parent block*. The decisive check is
    // therefore geometric, not nominal: the STEP must carry the shell's face count, not the box's six.
    let parsed = StepPart21Parser::parse_stp_to_solid(&stp).expect("STEP must reparse");
    assert_ne!(
        parsed.faces.len(),
        parent_faces,
        "the exported STEP carries {parent_faces} faces, which is the un-shelled parent block, not the \
         shell ({shell_faces} faces). This is the exact defect: the pre-shell exact B-Rep was written \
         instead of the shelled geometry. STEP head:\n{}",
        stp.lines().take(12).collect::<Vec<_>>().join("\n")
    );
    assert_eq!(
        parsed.faces.len(),
        shell_faces,
        "the exported STEP must carry the shelled mesh's {shell_faces} face(s); got {}",
        parsed.faces.len()
    );
    assert!(
        stp.contains("MANIFOLD_SOLID_BREP") || stp.contains("FACETED_BREP"),
        "the shell must be exported under one of the two solid representations; STEP head:\n{}",
        stp.lines().take(12).collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn un_shelled_analytic_parts_still_export_real_analytic_brep() {
    // Control: the fix must not degrade the cases that were always right.
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "base").expect("box");
    let stp = export_step(&kernel, base);
    assert!(
        stp.contains("MANIFOLD_SOLID_BREP"),
        "an analytic box must stay analytic"
    );

    let bore = kernel
        .create_cylinder(5.0, 60.0, [50.0, 40.0, -5.0], [0.0, 0.0, 1.0], "bore")
        .expect("cylinder");
    let drilled = kernel
        .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drilled")
        .expect("boolean subtract");
    let drilled_st = kernel.get_solid(drilled).expect("drilled state");
    let stp2 = export_step(&kernel, drilled);
    assert!(
        stp2.contains("MANIFOLD_SOLID_BREP"),
        "an analytic box-minus-bore must stay analytic after the shell fix"
    );
    let parsed = StepPart21Parser::parse_stp_to_solid(&stp2).expect("analytic STEP must reparse");
    assert_eq!(
        parsed.faces.len(),
        drilled_st.solid.faces.len(),
        "analytic roundtrip must preserve the face count"
    );
}
