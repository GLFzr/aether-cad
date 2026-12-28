//! TEMPORARY reviewer probe (deleted after use; not part of the change under review).
use aether_contracts::{FaceMetadataContract, GeometryKernelTrait};
use aether_fea::fem::{
    solve_linear_static_faces, solve_steady_conduction, solve_transient_conduction, solve_thermoelastic_static,
    FaceBoundaryConditions, FaceTopology, InitialTemperature, PersistentFace, ThermalBoundaryConditions,
    ThermalMaterial, ThermoelasticMaterial, TransientSettings, VolumetricHeatSource,
};
use aether_fea::{mesh_prismatic, LinearElasticMaterial, MeshOptions, TetMesh, TriMesh};
use aether_kernel::tessellator::HybridGeometryKernel;
use std::io::Write;

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

struct Body {
    mesh: TetMesh,
    faces: Vec<FaceMetadataContract>,
    topology: FaceTopology,
}

fn bar(length: f64, layers: u32) -> Body {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(length, 10.0, 10.0, "probe").expect("create_box");
    let faces = kernel.face_metadata(handle).expect("face_metadata");
    let contract = kernel.solid_mesh(handle).expect("solid_mesh");
    let surface = TriMesh::from_tessellated_contract_default(&contract).expect("weld");
    let (mesh, _r) = mesh_prismatic(&surface, &MeshOptions::new(0, layers)).expect("mesh");
    let topology = FaceTopology::from_faces(faces.clone()).expect("topology");
    Body { mesh, faces, topology }
}

fn face_by_normal(faces: &[FaceMetadataContract], normal: [f64; 3]) -> PersistentFace {
    for face in faces {
        let len = dot(face.normal, face.normal).sqrt();
        if len > 0.0 && dot(face.normal, normal) / len > 0.999 {
            return PersistentFace::new(face.persistent_id.expect("id")).expect("non-zero");
        }
    }
    panic!("no face with normal {normal:?}");
}

fn dump_mesh(tag: &str, mesh: &TetMesh) {
    let path = format!("G:/newcad/target/probe_{tag}.txt");
    let mut out = String::new();
    out.push_str(&format!("NODES {}\n", mesh.node_count()));
    for p in mesh.nodes() {
        out.push_str(&format!("{:.17e} {:.17e} {:.17e}\n", p[0], p[1], p[2]));
    }
    out.push_str(&format!("TETS {}\n", mesh.tet_count()));
    for t in mesh.tets() {
        out.push_str(&format!("{} {} {} {}\n", t[0], t[1], t[2], t[3]));
    }
    let mut f = std::fs::File::create(&path).expect("create");
    f.write_all(out.as_bytes()).expect("write");
    println!("wrote {path} ({} nodes, {} tets)", mesh.node_count(), mesh.tet_count());
}

#[test]
fn review_probe() {
    // ---- mesh dumps for the independent python check ----
    for layers in [8u32, 16, 32] {
        let body = bar(100.0, layers);
        dump_mesh(&format!("l{layers}"), &body.mesh);
    }

    // ---- face metadata of the 100 mm build ----
    let body = bar(100.0, 8);
    for face in &body.faces {
        println!(
            "face id={:?} kind={:?} normal={:?} area={:.9} centroid={:?} bbox=({:?},{:?})",
            face.persistent_id, face.surface_kind, face.normal, face.area_mm2, face.centroid_mm,
            face.bbox_min_mm, face.bbox_max_mm
        );
    }
    let body120 = bar(120.0, 8);
    for face in &body120.faces {
        println!(
            "120 face id={:?} kind={:?} normal={:?} area={:.9} centroid={:?}",
            face.persistent_id, face.surface_kind, face.normal, face.area_mm2, face.centroid_mm
        );
    }

    // ---- TNP tip-displacement convergence trend (own solver, refined meshes) ----
    let mat = LinearElasticMaterial::structural_steel();
    for length in [100.0, 120.0] {
        for layers in [4u32, 8, 16, 32, 64] {
            let b = bar(length, layers);
            let fixed = face_by_normal(&b.faces, [-1.0, 0.0, 0.0]);
            let loaded = face_by_normal(&b.faces, [1.0, 0.0, 0.0]);
            let bc = FaceBoundaryConditions::new()
                .with_fixed_face(fixed, [true, true, true])
                .with_face_traction(loaded, [10.0, 0.0, 0.0]);
            let sol = solve_linear_static_faces(&b.mesh, &mat, &b.topology, &bc).expect("solve");
            let mut sum = 0.0;
            let mut count = 0usize;
            for (node, p) in b.mesh.nodes().iter().enumerate() {
                if (p[0] - length).abs() < 1.0e-9 {
                    sum += sol.displacements[node][0];
                    count += 1;
                }
            }
            let tip = sum / count as f64;
            let analytic = 10.0 * length / mat.young_modulus_mpa;
            println!(
                "TNP trend L={length} layers={layers} nodes={} tets={} area={:.9} load={:?} tip={tip:.9e} analytic={analytic:.9e} rel={:.6e}",
                b.mesh.node_count(),
                b.mesh.tet_count(),
                sol.boundary_traction_area_mm2,
                sol.applied_load_n,
                (tip - analytic).abs() / analytic
            );
        }
    }

    // ---- thermal: same mesh, but with the fine axial refinement the test does not run ----
    let thermal = ThermalMaterial::new(0.05, 7.85e-6, 460.0).expect("thermal");
    for layers in [8u32, 16, 32, 64, 128] {
        let b = bar(100.0, layers);
        let left = face_by_normal(&b.faces, [-1.0, 0.0, 0.0]);
        let right = face_by_normal(&b.faces, [1.0, 0.0, 0.0]);
        let bc = ThermalBoundaryConditions::new()
            .with_fixed_face(left, 0.0)
            .with_fixed_face(right, 0.0)
            .with_volumetric_source(VolumetricHeatSource::SpatiallyVarying(|p| {
                0.02 * (std::f64::consts::PI * p[0] / 100.0).cos()
            }));
        let sol = solve_steady_conduction(&b.mesh, &thermal, &b.topology, &bc).expect("steady");
        let a = 0.02 * 100.0 * 100.0 / (0.05 * std::f64::consts::PI * std::f64::consts::PI);
        let mut worst = 0.0f64;
        let mut scale = 0.0f64;
        for (node, p) in b.mesh.nodes().iter().enumerate() {
            let exact = a * ((std::f64::consts::PI * p[0] / 100.0).cos() - 1.0 + 2.0 * p[0] / 100.0);
            worst = worst.max((sol.temperatures_k[node] - exact).abs());
            scale = scale.max(exact.abs());
        }
        println!(
            "steady-cosine layers={layers} nodes={} worst={worst:.6e} scale={scale:.6} rel={:.6e}",
            b.mesh.node_count(),
            worst / scale
        );
    }

    // ---- transient with a finer dt than the test uses ----
    for (layers, dt) in [(32u32, 0.25f64), (32, 0.125), (64, 0.25), (64, 0.125)] {
        let b = bar(100.0, layers);
        let left = face_by_normal(&b.faces, [-1.0, 0.0, 0.0]);
        let right = face_by_normal(&b.faces, [1.0, 0.0, 0.0]);
        let bc = ThermalBoundaryConditions::new()
            .with_fixed_face(left, 300.0)
            .with_fixed_face(right, 300.0);
        let steps = (50.0 / dt).round() as usize;
        let settings = TransientSettings::new(dt, steps, 1).expect("settings");
        let sol = solve_transient_conduction(
            &b.mesh,
            &thermal,
            &b.topology,
            &bc,
            &InitialTemperature::Uniform(400.0),
            &settings,
        )
        .expect("transient");
        println!(
            "transient layers={layers} dt={dt} nodes={} iterations={} maxres={:.3e}",
            b.mesh.node_count(),
            sol.total_iterations,
            sol.max_relative_residual
        );
    }

    // ---- thermoelastic reaction bookkeeping ----
    let th = ThermoelasticMaterial::new(LinearElasticMaterial::structural_steel(), 1.2e-5).expect("mat");
    let b = bar(100.0, 8);
    let left = face_by_normal(&b.faces, [-1.0, 0.0, 0.0]);
    let right = face_by_normal(&b.faces, [1.0, 0.0, 0.0]);
    let fy = face_by_normal(&b.faces, [0.0, -1.0, 0.0]);
    let fz = face_by_normal(&b.faces, [0.0, 0.0, -1.0]);
    let bc = FaceBoundaryConditions::new()
        .with_fixed_face(left, [true, false, false])
        .with_fixed_face(right, [true, false, false])
        .with_fixed_face(fy, [false, true, false])
        .with_fixed_face(fz, [false, false, true]);
    let field = vec![100.0; b.mesh.node_count()];
    let sol = solve_thermoelastic_static(&b.mesh, &th, &b.topology, &bc, &field).expect("thermoelastic");
    println!("axial restraint reaction_n = {:?}", sol.reaction_n);
}
