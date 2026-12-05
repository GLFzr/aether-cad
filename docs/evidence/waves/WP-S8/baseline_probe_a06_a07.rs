//! WP-S8 proven-red baseline probe (runs against unfixed master).
use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, SourceSpanContract, TessellatedSolidContract,
};
use aether_kernel::tessellator::HybridGeometryKernel;

fn mesh_vol(mesh: &TessellatedSolidContract) -> f64 {
    let mut v = 0.0f64;
    for t in mesh.indices.chunks(3) {
        let p = |i: u32| {
            let i = i as usize * 3;
            [mesh.positions[i] as f64, mesh.positions[i + 1] as f64, mesh.positions[i + 2] as f64]
        };
        let a = p(t[0]);
        let b = p(t[1]);
        let c = p(t[2]);
        v += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    v / 6.0
}

fn snap(kernel: &HybridGeometryKernel, h: u64) -> aether_contracts::ConstructiveStepSnapshot {
    kernel
        .export_snapshot(h, 0, "probe", ConstructiveOpKind::Extrude, SourceSpanContract::default())
        .unwrap()
}

#[test]
fn probe_a06_channel_mismatch() {
    let kernel = HybridGeometryKernel::new();
    for (label, radius, height) in [("cylinder-r12", 12.0, 50.0), ("cylinder-r500", 500.0, 20.0)] {
        let h = kernel.create_cylinder(radius, height, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], label).unwrap();
        let s = snap(&kernel, h);
        let mv = mesh_vol(&s.main_solid_mesh);
        println!(
            "A06 baseline {label}: snapshot={:.9} stl_divergence={:.9} rel={:+.6e} tris={}",
            s.volume_after_mm3,
            mv,
            (mv - s.volume_after_mm3) / s.volume_after_mm3,
            s.main_solid_mesh.indices.len() / 3
        );
        // worst chord sagitta of the boundary ring at the top z level
        let mesh = &s.main_solid_mesh;
        let zmax = mesh.positions.chunks(3).map(|p| p[2] as f64).fold(f64::NEG_INFINITY, f64::max);
        let mut ring: Vec<(f64, f64)> = Vec::new();
        for p in mesh.positions.chunks(3) {
            if (p[2] as f64 - zmax).abs() < 1e-3 {
                ring.push((p[0] as f64, p[1] as f64));
            }
        }
        ring.sort_by(|a, b| a.1.atan2(a.0).partial_cmp(&b.1.atan2(b.0)).unwrap());
        ring.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
        let mut max_sag = 0.0f64;
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let mx = 0.5 * (a.0 + b.0);
            let my = 0.5 * (a.1 + b.1);
            max_sag = max_sag.max(radius - (mx * mx + my * my).sqrt());
        }
        println!("A07 baseline {label}: ring_points={n} max_chord_sagitta={max_sag:.6} mm");
    }
}

#[test]
fn probe_a06_loft_mismatch() {
    let kernel = HybridGeometryKernel::new();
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
    let handle = kernel.loft_sections(&[s0, s1, s2], "probe-blade").unwrap();
    let s = snap(&kernel, handle);
    let mv = mesh_vol(&s.main_solid_mesh);
    println!(
        "A06 baseline loft-blade: snapshot={:.9} stl_divergence={:.9} rel={:+.6e} tris={}",
        s.volume_after_mm3,
        mv,
        (mv - s.volume_after_mm3) / s.volume_after_mm3,
        s.main_solid_mesh.indices.len() / 3
    );
}
