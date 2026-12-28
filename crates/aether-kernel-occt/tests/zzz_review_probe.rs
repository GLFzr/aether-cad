// REVIEW PROBE (untracked, deleted before sign-off). Independent measurement of the
// variable-radius fillet law: dense station sweep + constant-radius control + volume integral.
#![cfg(feature = "occt")]
use aether_kernel_occt::features::surfacing;
use aether_kernel_occt::OcctKernel;

fn edge_near(kernel: &OcctKernel, handle: u64, target: [f64; 3]) -> u32 {
    let edges = kernel.edge_metadata(handle).expect("edge metadata");
    let mut best = (f64::INFINITY, 0_u32);
    for edge in &edges {
        let d = [
            edge.midpoint_mm[0] - target[0],
            edge.midpoint_mm[1] - target[1],
            edge.midpoint_mm[2] - target[2],
        ];
        let dist = d.iter().map(|v| v * v).sum::<f64>().sqrt();
        if dist < best.0 {
            best = (dist, edge.edge_id);
        }
    }
    assert!(best.1 > 0);
    best.1
}

fn build(kernel: &OcctKernel) -> u64 {
    kernel.create_box(40.0, 20.0, 20.0, "plate").expect("box")
}

/// radius of the fillet arc read off the finished body's section at z
fn r_at(kernel: &OcctKernel, body: u64, z: f64) -> (f64, bool, u32) {
    let (arcs, n) = surfacing::section_arc_radii(kernel, body, [0.0, 0.0, z], [0.0, 0.0, 1.0])
        .expect("section");
    let arc = arcs
        .iter()
        .filter(|a| a.radius_mm < 10.0)
        .max_by(|a, b| a.radius_mm.total_cmp(&b.radius_mm))
        .copied();
    match arc {
        Some(a) => (a.radius_mm, a.exact, n),
        None => (f64::NAN, false, n),
    }
}

fn probe_law(label: &str, law: &[f64], stations: &[f64]) {
    let kernel = OcctKernel::new();
    let body = build(&kernel);
    let metrics = kernel.solid_metrics(body).expect("metrics");
    let edge = edge_near(
        &kernel,
        body,
        [
            metrics.bbox_max_mm[0],
            metrics.bbox_min_mm[1],
            0.5 * (metrics.bbox_min_mm[2] + metrics.bbox_max_mm[2]),
        ],
    );
    let report = surfacing::fillet_variable(&kernel, body, &[edge], &[law.to_vec()])
        .unwrap_or_else(|e| panic!("{label}: {e}"));
    println!("\n=== {label} law={law:?} volume={:.9} contours={} faces={} valid={}", report.volume_mm3, report.contours, report.fillet_faces, report.valid);
    for &z in stations {
        let (r, exact, n) = r_at(&kernel, report.handle, z);
        println!("  {label} z={z:<7} r={r:.9} exact={exact} section_edges={n}");
    }
}

#[test]
fn probe_all() {
    let dense = [
        0.001, 0.05, 0.1, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 5.0, 8.0, 10.0, 12.0, 15.0, 17.0,
        18.0, 18.5, 19.0, 19.25, 19.5, 19.75, 19.9, 19.95, 19.999,
    ];
    probe_law("VARIABLE[2,6]", &[2.0, 6.0], &dense);
    probe_law("CONST[4,4]", &[4.0, 4.0], &dense);
    probe_law("CONST[2.2,2.2]", &[2.2, 2.2], &[0.05, 0.5, 1.0, 10.0, 19.0]);
    probe_law("CONST[5.8,5.8]", &[5.8, 5.8], &[1.0, 10.0, 19.0, 19.5, 19.95]);
    probe_law("CONST[2,2]", &[2.0, 2.0], &[0.05, 0.5, 1.0, 10.0, 19.0, 19.5]);
}
