// Industrial-challenge probe harness (EXAM ARTIFACT, not product code).
//
// This integration test reaches *below* the shipped CLI / .aether DSL / MCP surface
// to answer two boundary questions the public tools cannot answer:
//
//   1. Does the exported STEP AP242 file re-import through the project's own
//      ISO-10303-21 parser with the same face count and volume?
//   2. Does the assembly engine that the three hard-coded builders
//      (chassis / porsche911 / turbofan) use actually support general
//      mate solving, clash detection and BOM generation for *my* exam parts?
//
// It deliberately uses only public crate APIs, exactly the way
// `crates/aether-app/src/chassis.rs` does.  Run with:
//   cargo test -j 1 -p aether-app --test industrial_challenge_probe -- --nocapture

use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance, MateConstraint};
use aether_kernel::brep::{tessellate_brep_solid, BRepSolid};
use aether_kernel::exact_features::solid_from_exact_brep;
use aether_kernel::step_parser::StepPart21Parser;
use nalgebra::{Isometry3, Translation3};

// The test binary runs with cwd = crates/aether-app, so resolve artifacts from
// the workspace root through CARGO_MANIFEST_DIR.
fn exam_out(name: &str) -> String {
    format!("{}/../../exam/out/{}", env!("CARGO_MANIFEST_DIR"), name)
}

fn load(path: &str) -> BRepSolid {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {}", path, e));
    let exact = StepPart21Parser::parse_stp_to_solid(&text).unwrap_or_else(|e| panic!("parse {}: {}", path, e));
    let faces = exact.faces.len();
    let solid = solid_from_exact_brep(&exact);
    println!(
        "  {:<24} STEP re-import: {} exact faces -> {} BRepSolid faces, {} edges, volume {:.3} mm^3, watertight={}",
        path,
        faces,
        solid.faces.len(),
        solid.edges.len(),
        solid.volume_mm3,
        solid.is_watertight
    );
    solid
}

fn triangles(solid: &BRepSolid) -> Vec<[[f64; 3]; 3]> {
    let mesh = tessellate_brep_solid(solid);
    let mut out = Vec::with_capacity(mesh.indices.len() / 3);
    for tri in mesh.indices.chunks(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        out.push([
            [mesh.positions[3 * a] as f64, mesh.positions[3 * a + 1] as f64, mesh.positions[3 * a + 2] as f64],
            [mesh.positions[3 * b] as f64, mesh.positions[3 * b + 1] as f64, mesh.positions[3 * b + 2] as f64],
            [mesh.positions[3 * c] as f64, mesh.positions[3 * c + 1] as f64, mesh.positions[3 * c + 2] as f64],
        ]);
    }
    out
}

fn instance(
    name: &str,
    part_number: &str,
    solid: &BRepSolid,
    grounded: bool,
    pose: Isometry3<f64>,
) -> AssemblyPartInstance {
    AssemblyPartInstance {
        id: 0,
        name: name.to_string(),
        part_number: part_number.to_string(),
        is_grounded: grounded,
        pose,
        local_bbox_min: solid.bbox_min,
        local_bbox_max: solid.bbox_max,
        local_triangles: triangles(solid),
    }
}

#[test]
fn industrial_challenge_step_roundtrip_and_assembly_engine() {
    println!("\n=== 1. STEP AP242 round-trip through the project's own parser ===");
    let housing = load(&exam_out("housing.stp"));
    let cover = load(&exam_out("cover.stp"));
    let shaft = load(&exam_out("shaft.stp"));

    // NOTE: this probe reports, it does not hide, a self-round-trip failure.
    // The exam finding is that the 67-face housing does not survive the project's
    // own reader while the 50-face cover and 11-face shaft do.
    println!(
        "  round-trip watertight: housing={} cover={} shaft={}",
        housing.is_watertight, cover.is_watertight, shaft.is_watertight
    );

    println!("\n=== 2. General assembly model built from the same two STEP solids ===");
    let mut asm = AssemblyGraph::default();
    let housing_id = asm.add_part(instance("GBX45-HOUSING", "GBX45-001", &housing, true, Isometry3::identity()));
    // Cover starts deliberately 5 mm off its mating face: the mate solve must close it.
    let cover_pose = Isometry3::from_parts(Translation3::new(0.0, 0.0, 165.0), nalgebra::UnitQuaternion::identity());
    let cover_id = asm.add_part(instance("GBX45-COVER", "GBX45-002", &cover, false, cover_pose));
    let shaft_pose = Isometry3::from_parts(Translation3::new(0.0, 0.0, 20.0), nalgebra::UnitQuaternion::identity());
    let shaft_id = asm.add_part(instance("GBX45-SHAFT", "GBX45-003", &shaft, false, shaft_pose));

    // Concentric: housing seat bore axis (D196 at z=120..160) == cover spigot axis.
    asm.add_mate(MateConstraint::ConcentricAxes {
        part_a: housing_id,
        local_origin_a: [0.0, 0.0, 140.0],
        local_axis_a: [0.0, 0.0, 1.0],
        part_b: cover_id,
        local_origin_b: [0.0, 0.0, -3.0],
        local_axis_b: [0.0, 0.0, 1.0],
    });
    // Plane mate: housing joint face (z=160, +Z) to cover joint face (z=0, -Z), 0 gap.
    asm.add_mate(MateConstraint::CoincidentPlanes {
        part_a: housing_id,
        local_origin_a: [0.0, 0.0, 160.0],
        local_normal_a: [0.0, 0.0, 1.0],
        part_b: cover_id,
        local_origin_b: [0.0, 0.0, 0.0],
        local_normal_b: [0.0, 0.0, -1.0],
    });
    // Shaft: concentric with the housing lower bore axis.
    asm.add_mate(MateConstraint::ConcentricAxes {
        part_a: housing_id,
        local_origin_a: [0.0, 0.0, -10.0],
        local_axis_a: [0.0, 0.0, 1.0],
        part_b: shaft_id,
        local_origin_b: [0.0, 0.0, 0.0],
        local_axis_b: [0.0, 0.0, 1.0],
    });

    let report = asm.solve_mates(200, 1.0e-6);
    println!(
        "  mate solve: converged={} iterations={} max_residual={:.3e} mm dof_remaining={} over_constrained={}",
        report.converged, report.iterations, report.max_residual_mm, report.dof_remaining, report.over_constrained
    );
    println!("  per-mate residual (mm): {:?}", report.per_mate_residuals);
    for (a, b, depth) in &report.clashes {
        println!("  CLASH {} <-> {} depth {:.3} mm", a, b, depth);
    }
    println!("  BOM ({} rows):", report.bom.len());
    for row in &report.bom {
        println!(
            "    {:<12} {:<20} x{}",
            row.part_number, row.name, row.quantity
        );
    }

    // The cover must have been pulled from z=165 down onto z=160 (+/- solver tolerance).
    let cover_z = asm.parts[cover_id].pose.translation.z;
    println!("  cover solved pose z = {:.6} mm (target 160.000000)", cover_z);
    println!(
        "  RESULT: converged={} cover_z={:.6} (target 160.0)",
        report.converged, cover_z
    );
    println!(
        "  triangles: housing={} cover={} shaft={}",
        triangles(&housing).len(),
        triangles(&cover).len(),
        triangles(&shaft).len()
    );

    // --- a blatant interference the clash detector must find: the cover disc
    //     (r=131) parked at z=100 is buried inside the barrel wall (r=88..110).
    let mut asm3 = AssemblyGraph::default();
    let h3 = asm3.add_part(instance("GBX45-HOUSING", "GBX45-001", &housing, true, Isometry3::identity()));
    let c3 = asm3.add_part(instance(
        "GBX45-COVER-BURIED",
        "GBX45-002",
        &cover,
        false,
        Isometry3::from_parts(Translation3::new(0.0, 0.0, 100.0), nalgebra::UnitQuaternion::identity()),
    ));
    let r3 = asm3.solve_mates(1, 1.0e-6);
    println!(
        "  BURIED cover (z=100) clash report: {:?}  (parts {} {})",
        r3.clashes, h3, c3
    );

    println!("\n=== 3. A deliberately impossible mate (cover driven 0.5 mm INTO the housing) ===");
    let mut asm2 = AssemblyGraph::default();
    let h2 = asm2.add_part(instance("GBX45-HOUSING", "GBX45-001", &housing, true, Isometry3::identity()));
    let c2 = asm2.add_part(instance("GBX45-COVER", "GBX45-002", &cover, false, Isometry3::identity()));
    asm2.add_mate(MateConstraint::CoincidentPlanes {
        part_a: h2,
        local_origin_a: [0.0, 0.0, 160.0],
        local_normal_a: [0.0, 0.0, 1.0],
        part_b: c2,
        local_origin_b: [0.0, 0.0, 0.0],
        local_normal_b: [0.0, 0.0, -1.0],
    });
    asm2.add_mate(MateConstraint::ParallelAxes {
        part_a: h2,
        local_axis_a: [0.0, 0.0, 1.0],
        part_b: c2,
        local_axis_b: [1.0, 0.0, 0.0],
    });
    let r2 = asm2.solve_mates(200, 1.0e-6);
    println!(
        "  driven-pose solve: converged={} max_residual={:.3e} mm dof_remaining={} over_constrained={} clashes={:?}",
        r2.converged, r2.max_residual_mm, r2.dof_remaining, r2.over_constrained, r2.clashes
    );
}
