//! WP-K11 follow-up (WP-S8 review B1/B2): **product delivery channel** regression tests.
//!
//! These drive the shipped HTTP entries only (`POST /api/evaluate`, `POST /api/export/stl`), not
//! kernel APIs, because the regression they pin was invisible at kernel level: the WP-S8 kernel
//! suite serialised `snapshot.main_solid_mesh` straight to STL, while the product exports STL from
//! the handle's `solid_mesh` channel. WP-K11's delivery-tessellation cache made those two sources
//! diverge (loft: snapshot 604 tri / 116,662.43 mm³ vs `/api/export/stl` 20 tri / 128,640 mm³,
//! +10.38 % — cylinder likewise 216 vs 156 triangles).
//!
//! Both tests are build-agnostic: they assert *channel agreement* and the honesty disclosure, not
//! fixed triangle counts, so they keep passing in the pure-analytic `--no-default-features` build
//! as well.
use aether_app::server::LiveAppBackend;
use serde_json::{json, Value};

/// `loft_g3` is the DSL face of the audited s07b blade (`docs/evidence/deep_test/models/s07b_loft_blade.aether`):
/// three fixed rectangular sections lofted into four B-spline side faces plus two planar caps.
const LOFT_S07B: &str = "let blade = loft_g3(width = 120.0mm, depth = 40.0mm, height = 60.0mm, taper = 0.55);";
const BOX: &str = "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);";
const CYLINDER: &str =
    "let c = cylinder(radius = 30.0mm, height = 60.0mm, center = [0mm, 0mm, 0mm], axis = [0mm, 0mm, 1mm]);";
const BOX_WITH_HOLE: &str = "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    \
    |> drill_hole(center = [50.0mm, 40.0mm, -1.0mm], diameter = 20.0mm, depth = 52.0mm, axis = [0.0mm, 0.0mm, 1.0mm]);";

fn evaluate(backend: &LiveAppBackend, source: &str) -> Value {
    let body = serde_json::to_vec(&json!({ "source_code": source })).unwrap();
    let (status, _content_type, response) = backend.dispatch_http("POST", "/api/evaluate", &body);
    assert_eq!(
        status,
        200,
        "evaluate must succeed: {}",
        String::from_utf8_lossy(&response)
    );
    serde_json::from_slice(&response).expect("evaluate response must be JSON")
}

fn export_stl(backend: &LiveAppBackend, part_name: &str) -> String {
    let body = serde_json::to_vec(&json!({ "part_name": part_name })).unwrap();
    let (status, _content_type, response) = backend.dispatch_http("POST", "/api/export/stl", &body);
    assert_eq!(
        status,
        200,
        "STL export must succeed: {}",
        String::from_utf8_lossy(&response)
    );
    String::from_utf8(response).expect("ASCII STL must be UTF-8")
}

fn final_mesh(document: &Value) -> &Value {
    document["snapshots"]
        .as_array()
        .and_then(|snapshots| snapshots.last())
        .and_then(|snapshot| snapshot.get("main_solid_mesh"))
        .expect("the evaluated model must produce a snapshot with a mesh")
}

/// Welded boundary (one-owner) edge count of a mesh: 0 for a closed 2-manifold triangulation.
fn boundary_edge_count(mesh: &Value) -> usize {
    let positions = mesh["positions"].as_array().expect("mesh positions");
    let indices = mesh["indices"].as_array().expect("mesh indices");
    let key = |i: usize| -> (i64, i64, i64) {
        let c = |axis: usize| (positions[3 * i + axis].as_f64().unwrap_or(f64::NAN) * 1e6).round() as i64;
        (c(0), c(1), c(2))
    };
    let mut edges: std::collections::HashMap<((i64, i64, i64), (i64, i64, i64)), usize> =
        std::collections::HashMap::new();
    for tri in indices.as_chunks::<3>().0 {
        let k = [
            key(tri[0].as_u64().unwrap() as usize),
            key(tri[1].as_u64().unwrap() as usize),
            key(tri[2].as_u64().unwrap() as usize),
        ];
        for j in 0..3 {
            let (u, v) = (k[j], k[(j + 1) % 3]);
            if u == v {
                continue;
            }
            let edge = if u < v { (u, v) } else { (v, u) };
            *edges.entry(edge).or_insert(0) += 1;
        }
    }
    edges.values().filter(|&&count| count == 1).count()
}

fn mesh_volume(vertices: &[[f64; 3]], triangles: &[(usize, usize, usize)]) -> f64 {
    let mut volume = 0.0;
    for &(a, b, c) in triangles {
        let (p, q, r) = (vertices[a], vertices[b], vertices[c]);
        volume += (p[0] * (q[1] * r[2] - q[2] * r[1]) - p[1] * (q[0] * r[2] - q[2] * r[0])
            + p[2] * (q[0] * r[1] - q[1] * r[0]))
            / 6.0;
    }
    volume
}

fn snapshot_mesh_volume(mesh: &Value) -> f64 {
    let positions = mesh["positions"].as_array().expect("mesh positions");
    let indices = mesh["indices"].as_array().expect("mesh indices");
    let vertices: Vec<[f64; 3]> = (0..positions.len() / 3)
        .map(|i| {
            [
                positions[3 * i].as_f64().unwrap(),
                positions[3 * i + 1].as_f64().unwrap(),
                positions[3 * i + 2].as_f64().unwrap(),
            ]
        })
        .collect();
    let triangles: Vec<(usize, usize, usize)> = indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            (
                t[0].as_u64().unwrap() as usize,
                t[1].as_u64().unwrap() as usize,
                t[2].as_u64().unwrap() as usize,
            )
        })
        .collect();
    mesh_volume(&vertices, &triangles)
}

/// Parse an ASCII STL the way a downstream consumer does (file text only) and integrate its volume.
fn stl_volume_and_facets(stl: &str) -> (f64, usize) {
    let mut vertices: Vec<[f64; 3]> = Vec::new();
    let mut triangles: Vec<(usize, usize, usize)> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    for line in stl.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() == 4 && tokens[0] == "vertex" {
            vertices.push([
                tokens[1].parse().expect("STL vertex x"),
                tokens[2].parse().expect("STL vertex y"),
                tokens[3].parse().expect("STL vertex z"),
            ]);
            current.push(vertices.len() - 1);
            if current.len() == 3 {
                triangles.push((current[0], current[1], current[2]));
                current.clear();
            }
        }
    }
    (mesh_volume(&vertices, &triangles), triangles.len())
}

fn rel_error(actual: f64, expected: f64) -> f64 {
    if expected.abs() > 1e-12 {
        (actual - expected).abs() / expected.abs()
    } else {
        (actual - expected).abs()
    }
}

/// B1: for every shape the two product delivery channels (`/api/evaluate` snapshot mesh and
/// `/api/export/stl`) must describe the same geometry: same triangle count and same
/// divergence-integral volume (relative ≤ 1e-6).
#[test]
fn snapshot_mesh_and_stl_are_the_same_geometry() {
    let backend = LiveAppBackend::new();
    let shapes: [(&str, &str); 4] = [
        ("loft_s07b", LOFT_S07B),
        ("box", BOX),
        ("cylinder", CYLINDER),
        ("box_with_hole", BOX_WITH_HOLE),
    ];
    print!("WP-K11 delivery channels:");
    for (name, source) in shapes {
        let document = evaluate(&backend, source);
        let mesh = final_mesh(&document);
        let snapshot_facets = mesh["indices"].as_array().unwrap().len() / 3;
        let snapshot_volume = snapshot_mesh_volume(mesh);
        let stl = export_stl(&backend, name);
        let (stl_volume, stl_facets) = stl_volume_and_facets(&stl);
        print!(
            " {name}: snapshot={snapshot_facets}tri/{snapshot_volume:.6}, stl={stl_facets}tri/{stl_volume:.6}, rel={:.2e};",
            rel_error(stl_volume, snapshot_volume)
        );
        assert_eq!(
            stl_facets, snapshot_facets,
            "{name}: /api/export/stl shipped {stl_facets} triangles but the snapshot mesh has \
             {snapshot_facets} — the two product channels describe different geometry (WP-S8 B1)"
        );
        assert!(
            rel_error(stl_volume, snapshot_volume) <= 1e-6,
            "{name}: STL volume {stl_volume:.6} vs snapshot mesh volume {snapshot_volume:.6} \
             (relative {:.3e} > 1e-6) — the two product channels describe different geometry",
            rel_error(stl_volume, snapshot_volume)
        );
        // Reference triangle counts the frozen (pre-regression) geometry produced; a silent change
        // here means the delivery path switched meshes again.
        let expected_facets = match name {
            "loft_s07b" => 604,
            "cylinder" => 216,
            "box" => 12,
            "box_with_hole" => 176,
            other => panic!("no reference for {other}"),
        };
        assert_eq!(
            snapshot_facets, expected_facets,
            "{name}: snapshot delivery mesh changed from the frozen {expected_facets} triangles \
             (got {snapshot_facets}) — check which tessellation the delivery channel uses"
        );
    }
    println!();
}

/// B2: the B-spline/loft delivery mesh is genuinely open today (304 welded boundary edges). That
/// must not be silent: the snapshot has to carry an explicit `representation_honesty.degraded`
/// record naming the open delivery mesh (its `is_watertight` field stays the solid-level claim —
/// the exact B-Rep is closed), while the exact-B-Rep shapes stay undegraded.
#[test]
fn open_delivery_mesh_is_disclosed_not_silent() {
    let backend = LiveAppBackend::new();

    let document = evaluate(&backend, LOFT_S07B);
    let snapshot = document["snapshots"].as_array().unwrap().last().unwrap();
    let mesh = final_mesh(&document);
    let boundary = boundary_edge_count(mesh);
    let honesty = snapshot
        .get("representation_honesty")
        .expect("the snapshot must carry representation honesty");
    println!(
        "WP-K11 loft delivery: boundary_edges={boundary} is_watertight={} degraded={} reason={}",
        snapshot["is_watertight"],
        honesty["degraded"],
        honesty["degraded_reason"].as_str().unwrap_or("<none>")
    );
    assert!(
        boundary > 0,
        "fixture changed: the loft delivery mesh is now closed; update this test to assert the \
         watertight behaviour instead"
    );
    // `snapshot.is_watertight` is the solid-level claim (the exact B-Rep IS closed); the open
    // delivery mesh is disclosed in the D17 honesty record. What must never happen is silence.
    assert_eq!(
        honesty["degraded"],
        json!(true),
        "an open delivery mesh must be disclosed through representation_honesty.degraded"
    );
    assert!(
        honesty["degraded_reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("boundary")),
        "the degraded reason must name the open delivery mesh, got {}",
        honesty["degraded_reason"]
    );

    // Control: the exact-B-Rep shapes have closed delivery meshes and stay exact/watertight.
    for (name, source) in [("box", BOX), ("cylinder", CYLINDER), ("box_with_hole", BOX_WITH_HOLE)] {
        let document = evaluate(&backend, source);
        let snapshot = document["snapshots"].as_array().unwrap().last().unwrap();
        let boundary = boundary_edge_count(final_mesh(&document));
        let honesty = snapshot.get("representation_honesty").unwrap();
        println!(
            "WP-K11 {name} delivery: boundary_edges={boundary} is_watertight={} degraded={}",
            snapshot["is_watertight"], honesty["degraded"]
        );
        assert_eq!(boundary, 0, "{name}: delivery mesh must stay closed");
        assert_eq!(snapshot["is_watertight"], json!(true), "{name}: must stay watertight");
        assert_eq!(honesty["degraded"], json!(false), "{name}: must stay exact/undegraded");
    }
}
