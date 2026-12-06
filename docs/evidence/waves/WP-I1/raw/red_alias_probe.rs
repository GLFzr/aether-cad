//! baseline probe for the Lead review P1-1 alias defect (WP-I1, M08): a *population change* of
//! same-signature faces re-binds silently instead of being reported lost.
//!
//! This probe uses only APIs that exist on the pre-fix WP-I1 commit (`7e3c38f`), so it compiles and
//! runs there; it asserts the *required* behaviour (lost / explicit error), so it FAILS on the
//! pre-fix code and passes after the identity-verification fix.
//!
//! Captured at: `cargo test -j 1 -p aether-kernel --test wp_i1_alias_probe -- --nocapture`
//! Log: docs/evidence/waves/WP-I1/raw/red_alias_probe.log

use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, SemanticPredicateContract as P,
    SemanticSelectorContract as Sel, SurfaceTypeTag, TopologyDomain,
};
use aether_kernel::brep::AnalyticalSurface;
use aether_kernel::persistent_id::rematch;
use aether_kernel::tessellator::HybridGeometryKernel;

fn plate_with_holes(kernel: &HybridGeometryKernel, height: f64, bore_radius: f64, hole_xs: &[f64]) -> u64 {
    let mut handle = kernel.create_box(100.0, 80.0, height, "plate").expect("plate");
    for x in hole_xs {
        let bore = kernel
            .create_cylinder(bore_radius, height + 10.0, [*x, 40.0, -5.0], [0.0, 0.0, 1.0], "drill")
            .expect("bore tool");
        handle = kernel
            .boolean_op(handle, bore, ConstructiveOpKind::BooleanSubtract, "drill")
            .expect("drill");
    }
    handle
}

#[test]
fn alias_population_change_must_not_rebind_silently() {
    let kernel = HybridGeometryKernel::new();
    let bore_faces = Sel {
        domain: TopologyDomain::Faces,
        predicate: P::SurfaceKind(SurfaceTypeTag::Cylinder),
    };
    let one = plate_with_holes(&kernel, 50.0, 8.0, &[50.0]);
    let two = plate_with_holes(&kernel, 50.0, 8.0, &[30.0, 70.0]);
    let three = plate_with_holes(&kernel, 50.0, 8.0, &[20.0, 50.0, 80.0]);

    let bound_one = kernel.bind_selector(one, &bore_faces).expect("bind");
    assert_eq!(bound_one.persistent_ids.len(), 1);
    let old_id = bound_one.persistent_ids[0];
    let one_solid = kernel.get_solid(one).unwrap().solid.clone();
    let two_solid = kernel.get_solid(two).unwrap().solid.clone();

    // 1 -> 2 holes: the old bore wall id must be gone (or the rebind must refuse).
    let report = bound_one.rebind_report(&two_solid);
    println!(
        "1->2 rebind report: resolved={:?} missing={:?}",
        report.resolved, report.missing_ids
    );
    let rematch_report = rematch(&one_solid, &two_solid);
    println!("1->2 rematch: {}", rematch_report.summary());
    let bound_result = kernel.rebind_selection(two, &bound_one);
    match &bound_result {
        Ok(ids) => {
            let face = two_solid.faces.iter().find(|face| face.face_id == ids[0]).unwrap();
            let x = face.centroid[0];
            println!(
                "1->2 rebind returned Ok({ids:?}) -> bore wall centroid x = {x} (old bore was at x = 50; \
                 a silent alias to another hole is the defect)"
            );
        }
        Err(error) => println!("1->2 rebind returned Err: {error}"),
    }
    assert!(
        rematch_report.missing_face_ids.contains(&old_id),
        "ALIAS DEFECT: the old bore-wall id survived the 1->2 hole population change \
         (rematch matched it: {:?})",
        rematch_report
            .matched_faces
            .iter()
            .filter(|pair| pair.id == old_id)
            .collect::<Vec<_>>()
    );
    assert!(
        bound_result.is_err(),
        "ALIAS DEFECT: rebind returned {:?} for a 1->2 hole population change instead of an \
         explicit error",
        bound_result
    );

    // 2 -> 3 holes: both old bore walls must be lost.
    let bound_two = kernel.bind_selector(two, &bore_faces).expect("bind 2");
    assert_eq!(bound_two.persistent_ids.len(), 2);
    let three_solid = kernel.get_solid(three).unwrap().solid.clone();
    let report3 = bound_two.rebind_report(&three_solid);
    println!(
        "2->3 rebind report: resolved={:?} missing={:?}",
        report3.resolved, report3.missing_ids
    );
    let bound_result3 = kernel.rebind_selection(three, &bound_two);
    assert!(
        bound_result3.is_err(),
        "ALIAS DEFECT: rebind returned {:?} for a 2->3 hole population change",
        bound_result3
    );

    // Same-cardinality control: the positive path must stay usable.
    let one_tall = plate_with_holes(&kernel, 64.0, 8.0, &[50.0]);
    let resolved = kernel
        .rebind_selection(one_tall, &bound_one)
        .expect("a same-cardinality rebuild must still rebind");
    let tall_solid = kernel.get_solid(one_tall).unwrap().solid.clone();
    let face = tall_solid.faces.iter().find(|face| face.face_id == resolved[0]).unwrap();
    assert!(matches!(face.surface, AnalyticalSurface::Cylinder { radius, .. } if (radius - 8.0).abs() < 1e-9));
    assert!((face.centroid[0] - 50.0).abs() < 1e-6, "rebound wall x = {}", face.centroid[0]);
}
