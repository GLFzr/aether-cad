//! WP-24.1 — regression lock for the **existing 3×3 displacement path**.
//!
//! `BlockSparseMatrix` is generalized from a hard-wired `3×3`-block layout to a generic `1×1`/`3×3`
//! block CSR so the scalar thermal field can reuse the same assembly/solve machinery. That refactor
//! must leave the displacement path *bit for bit* unchanged, so this test records the exact
//! IEEE-754 bit patterns produced by the **pre-refactor** implementation and fails on any change in
//! floating-point operation order.
//!
//! The mesh is written out by hand (the Kuhn split of one box into six tetrahedra) so nothing in
//! this test depends on hash-map iteration order: the golden table is reproducible from the source
//! alone. The golden values were captured from `master @ d31ecfe`, i.e. **before** the CSR
//! generalization; see `docs/evidence/waves/WP-24.1/proven_red.json`.

use aether_fea::{solve_linear_static, Axis, BoundaryConditions, LinearElasticMaterial, Plane, TetMesh};

/// One box split into the six Kuhn tetrahedra that share the `0–7` main diagonal.
fn kuhn_box_mesh(dx: f64, dy: f64, dz: f64) -> TetMesh {
    let corners = [
        [0.0, 0.0, 0.0],
        [dx, 0.0, 0.0],
        [0.0, dy, 0.0],
        [dx, dy, 0.0],
        [0.0, 0.0, dz],
        [dx, 0.0, dz],
        [0.0, dy, dz],
        [dx, dy, dz],
    ];
    let tets = vec![
        [0, 1, 3, 7],
        [0, 1, 5, 7],
        [0, 2, 3, 7],
        [0, 2, 6, 7],
        [0, 4, 5, 7],
        [0, 4, 6, 7],
    ];
    TetMesh::from_raw(corners.to_vec(), tets).expect("Kuhn box mesh")
}

struct Bits {
    scalar_nonzeros: usize,
    iterations: usize,
    relative_residual: u64,
    strain_energy: u64,
    max_von_mises: u64,
    displacement: Vec<u64>,
    stress: Vec<u64>,
}

fn solution_bits() -> Bits {
    let mesh = kuhn_box_mesh(20.0, 10.0, 10.0);
    let material = LinearElasticMaterial::new(210_000.0, 0.3).expect("steel");
    let bc = BoundaryConditions::new()
        .with_fixed_plane(Plane::new(Axis::X, 0.0, 1.0e-9).expect("fixed plane"))
        .with_surface_traction(
            Plane::new(Axis::X, 20.0, 1.0e-9).expect("loaded plane"),
            [10.0, 0.0, 0.0],
        );
    let solution = solve_linear_static(&mesh, &material, &bc).expect("linear-static solve");
    let mut displacement = Vec::new();
    for d in &solution.displacements {
        for value in d {
            displacement.push(value.to_bits());
        }
    }
    let mut stress = Vec::new();
    for s in &solution.element_stress {
        for value in s {
            stress.push(value.to_bits());
        }
    }
    Bits {
        scalar_nonzeros: solution.matrix_scalar_nonzeros,
        iterations: solution.iterations,
        relative_residual: solution.relative_residual.to_bits(),
        strain_energy: solution.strain_energy_nmm.to_bits(),
        max_von_mises: solution.max_von_mises_mpa.to_bits(),
        displacement,
        stress,
    }
}

#[test]
fn displacement_block_path_is_bit_identical_to_the_baseline() {
    let bits = solution_bits();
    // Evidence dump: `cargo test -p aether-fea --test wp24_1_csr_invariance -- --nocapture`.
    println!("scalar_nonzeros = {}", bits.scalar_nonzeros);
    println!("iterations = {}", bits.iterations);
    println!("relative_residual = 0x{:016x}", bits.relative_residual);
    println!("strain_energy     = 0x{:016x}", bits.strain_energy);
    println!("max_von_mises     = 0x{:016x}", bits.max_von_mises);
    println!(
        "displacement = [{}]",
        bits.displacement
            .iter()
            .map(|b| format!("0x{b:016x}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!(
        "stress = [{}]",
        bits.stress
            .iter()
            .map(|b| format!("0x{b:016x}"))
            .collect::<Vec<_>>()
            .join(", ")
    );

    // 8 nodes × 3 dof, 6 tets; every node shares an element with every other node here, so the
    // 3×3 block CSR holds 8 × 8 blocks = 576 scalar nonzeros.
    assert_eq!(bits.scalar_nonzeros, 46 * 9);
    // Bit-exact golden table captured on `master @ d31ecfe` (before the CSR generalization).
    assert_eq!(bits.iterations, GOLDEN_ITERATIONS);
    assert_eq!(bits.relative_residual, GOLDEN_RELATIVE_RESIDUAL);
    assert_eq!(bits.strain_energy, GOLDEN_STRAIN_ENERGY);
    assert_eq!(bits.max_von_mises, GOLDEN_MAX_VON_MISES);
    assert_eq!(bits.displacement.len(), GOLDEN_DISPLACEMENT.len());
    for (index, (measured, golden)) in bits.displacement.iter().zip(&GOLDEN_DISPLACEMENT).enumerate() {
        assert_eq!(
            measured, golden,
            "displacement component {index} changed: {measured:#018x} != {golden:#018x} \
             (the 3×3 CSR path must stay bit-identical)"
        );
    }
    assert_eq!(bits.stress.len(), GOLDEN_STRESS.len());
    for (index, (measured, golden)) in bits.stress.iter().zip(&GOLDEN_STRESS).enumerate() {
        assert_eq!(measured, golden, "stress component {index} changed: {measured:#018x}");
    }
}

const GOLDEN_ITERATIONS: usize = 7;
const GOLDEN_RELATIVE_RESIDUAL: u64 = 0x3d1c9634425758d0;
const GOLDEN_STRAIN_ENERGY: u64 = 0x3fdadc83153a13fa;
const GOLDEN_MAX_VON_MISES: u64 = 0x40241d44160dcc0d;
const GOLDEN_DISPLACEMENT: [u64; 24] = [
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x3f4eed6c507a857d,
    0x3f26d56b081de9c2,
    0x3f26d56b081de98e,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x3f4b7a41d0a522e8,
    0x3f02e3827fe6b326,
    0x3f287c165e2ba6a0,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x3f4b7a41d0a522e7,
    0x3f287c165e2ba65c,
    0x3f02e3827fe6b4ad,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x3f481cf6fd44ef1a,
    0x3efa38d09934ace4,
    0x3efa38d09934ab1a,
];
const GOLDEN_STRESS: [u64; 36] = [
    0x402369a740abf3d6,
    0xbfc3133c4b9fb318,
    0xbfe0fa0f9aabaf78,
    0xbfc2cb17ea8181b8,
    0x3f8a13493d5843a8,
    0xbfc018f78512cd03,
    0x402369a740abf40a,
    0xbfe0fa0f9aabaa54,
    0xbfc3133c4b9f9d10,
    0xbfc018f78512cbef,
    0x3f8a13493d57bb78,
    0xbfc2cb17ea8182cd,
    0x4023c8e0b2499941,
    0x4008f49fb273d69e,
    0x3fe02f9b7c199980,
    0x3fc29f9543384936,
    0xbfb6c94c7bb200fe,
    0xbfb32c143877152e,
    0x4024cd780d0a72c3,
    0x4011d4b00b2d86f1,
    0x4011d4b00b2d86f1,
    0x3fb9da84489791ec,
    0x0000000000000000,
    0x3fb9da8448979029,
    0x4023c8e0b2499958,
    0x3fe02f9b7c199ce0,
    0x4008f49fb273d6fa,
    0xbfb32c14387716fe,
    0xbfb6c94c7bb20a89,
    0x3fc29f9543384ab7,
    0x4024cd780d0a72c3,
    0x4011d4b00b2d86f1,
    0x4011d4b00b2d86f1,
    0x3fb9da84489791ec,
    0x0000000000000000,
    0x3fb9da8448979029,
];
