//! Evidence generator for the prism-split conformity decision recorded in the WP-I9 report.
//!
//! The WP-I9 brief suggested splitting each triangular prism into **three** tetrahedra. This
//! example records, with measured output, why the shipped mesher instead uses the **eight-tet
//! centre-node** split:
//!
//! 1. Two prisms that share one lateral rectangle, each split with the standard 3-tet scheme in
//!    its own CCW order: the shared rectangle is covered by the same two triangles from both
//!    sides, so the two prisms agree on that particular face *here*, but the general case requires
//!    each triangle to pick one of its three edges as the "last" edge and every interior edge to
//!    be picked by exactly one of its two neighbours — a matching condition.
//! 2. That condition fails by counting for the cross-section triangulations this mesher actually
//!    produces: after two red refinements of a square, `E_interior = 40 > T = 32`, while each
//!    triangle has exactly one "last" edge, so at most T interior edges can ever be matched.
//!    A conforming 3-tet prism split of that mesh therefore does not exist (no search needed;
//!    the count is a necessary condition), which is why the mesher always uses the centre-node
//!    split that conforms for *any* triangulation.
//! 3. The same two-prism pair with the eight-tet centre-node split is measured: conforming.
//!
//! Run: `cargo run -p aether-fea --example prism_split_conformity`

use aether_fea::{MeshOptions, TetMesh};
use std::collections::HashMap;

/// Red-refines a 2-D triangulation `levels` times (the same 1-to-4 subdivision the mesher uses).
fn refine(mut triangles: Vec<[u32; 3]>, levels: usize) -> (usize, Vec<[u32; 3]>) {
    let mut node_count = 4usize; // the initial square's four corners
    for _ in 0..levels {
        let mut midpoint: HashMap<(u32, u32), u32> = HashMap::new();
        let mut refined = Vec::with_capacity(triangles.len() * 4);
        for t in &triangles {
            let mut mids = [0u32; 3];
            for k in 0..3 {
                let a = t[k];
                let b = t[(k + 1) % 3];
                let key = if a < b { (a, b) } else { (b, a) };
                let id = *midpoint.entry(key).or_insert_with(|| {
                    let id = node_count as u32;
                    node_count += 1;
                    id
                });
                mids[k] = id;
            }
            refined.push([t[0], mids[0], mids[2]]);
            refined.push([mids[0], t[1], mids[1]]);
            refined.push([mids[2], mids[1], t[2]]);
            refined.push([mids[0], mids[1], mids[2]]);
        }
        triangles = refined;
    }
    (node_count, triangles)
}

fn edge_census(triangles: &[[u32; 3]]) -> (usize, usize) {
    let mut counts: HashMap<(u32, u32), u32> = HashMap::new();
    for t in triangles {
        for k in 0..3 {
            let a = t[k];
            let b = t[(k + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    let interior = counts.values().filter(|c| **c == 2).count();
    let boundary = counts.values().filter(|c| **c == 1).count();
    (interior, boundary)
}

/// Two prisms sharing one lateral rectangle, bottom nodes 0..3 and top nodes 4..7
/// (a0,b0,c0,d0 -> a1,b1,c1,d1; the shared rectangle is a0-c0-a1-c1).
fn two_prism_mesh(three_tet: bool) -> TetMesh {
    let nodes = vec![
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [10.0, 10.0, 0.0],
        [0.0, 10.0, 0.0],
        [0.0, 0.0, 10.0],
        [10.0, 0.0, 10.0],
        [10.0, 10.0, 10.0],
        [0.0, 10.0, 10.0],
    ];
    let mut tets: Vec<[u32; 4]> = Vec::new();
    if three_tet {
        // P1 = triangle (a,b,c) in CCW order: 3-tet scheme (v0l,v1l,v2l,v0u), ...
        for t in [[0u32, 1, 2, 4], [1, 2, 4, 5], [2, 4, 5, 6]] {
            tets.push(t);
        }
        // P2 = triangle (a,c,d) in CCW order.
        for t in [[0u32, 2, 3, 4], [2, 3, 4, 6], [3, 4, 6, 7]] {
            tets.push(t);
        }
    } else {
        let mut all_nodes = nodes.clone();
        // Per-prism centre node + the same 8 boundary triangles the mesher uses.
        let add_centre = |all_nodes: &mut Vec<[f64; 3]>, ids: [u32; 6], tets: &mut Vec<[u32; 4]>| {
            let mut c = [0.0f64; 3];
            for &id in &ids {
                for k in 0..3 {
                    c[k] += all_nodes[id as usize][k] / 6.0;
                }
            }
            let centre = all_nodes.len() as u32;
            all_nodes.push(c);
            let [b0, b1, b2, t0, t1, t2] = ids;
            // caps
            tets.push([centre, b0, b1, b2]);
            tets.push([centre, t0, t1, t2]);
            // lateral rectangles, deterministic diagonal (depends only on the two shared node ids)
            for (i, j) in [(b0, b1), (b1, b2), (b2, b0)] {
                let bi = i;
                let bj = j;
                let ti = i - b0 + t0;
                let tj = j - b0 + t0;
                if i < j {
                    tets.push([centre, bi, bj, tj]);
                    tets.push([centre, bi, tj, ti]);
                } else {
                    tets.push([centre, bj, bi, ti]);
                    tets.push([centre, bj, ti, tj]);
                }
            }
        };
        add_centre(&mut all_nodes, [0, 1, 2, 4, 5, 6], &mut tets);
        add_centre(&mut all_nodes, [0, 2, 3, 4, 6, 7], &mut tets);
        return TetMesh::from_raw(all_nodes, tets).expect("8-tet two-prism mesh must be valid");
    }
    TetMesh::from_raw(nodes, tets).expect("3-tet two-prism mesh must be valid")
}

fn main() {
    // --- (1) the two-prism pair, three-tet split: a measured conformity observation -------------
    let mesh3 = two_prism_mesh(true);
    let q3 = mesh3.quality();
    println!(
        "3-tet two-prism pair: tets={} conforming={} violations={} volume_mm3={:.6}",
        q3.tet_count, q3.is_conforming, q3.nonconforming_face_count, q3.total_volume_mm3
    );

    // --- (2) the necessary-counting argument on the mesher's red-refined cross-sections ----------
    // Initial square split into two CCW triangles (a,b,c) and (a,c,d).
    let triangles = vec![[0u32, 1, 2], [0, 2, 3]];
    println!("levels triangles interior_edges boundary_edges conforming_3tet_possible(E_int<=T)");
    for levels in 0..=6 {
        let (node_count, tris) = refine(triangles.clone(), levels);
        let (interior, boundary) = edge_census(&tris);
        let possible = interior <= tris.len();
        println!(
            "{} {} {} {} {}  (nodes={node_count})",
            levels,
            tris.len(),
            interior,
            boundary,
            possible
        );
        assert_eq!(3 * tris.len(), 2 * interior + boundary, "edge census identity");
    }

    // --- (3) the same two prisms with the shipped eight-tet centre split: conforming --------------
    let mesh8 = two_prism_mesh(false);
    let q8 = mesh8.quality();
    println!(
        "8-tet two-prism pair: tets={} conforming={} violations={} volume_mm3={:.6}",
        q8.tet_count, q8.is_conforming, q8.nonconforming_face_count, q8.total_volume_mm3
    );
    assert!(q8.is_conforming);
    // The mesher supports the same shape family end to end (box surface -> mesh); a re-check that
    // the shipped options exist and are constructible keeps this evidence tied to the public API.
    let _options = MeshOptions::new(2, 32);
}
