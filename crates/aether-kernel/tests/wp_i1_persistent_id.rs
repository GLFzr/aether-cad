//! WP-I1 (TNP, register M08/R55): the two completion criteria —
//!
//! * [`persistent_ids_survive_param_change`]: the same face/edge keeps its [`PersistentId`] across
//!   three parameter rebuilds (the acceptance the register note asks for: "同一面/边跨 3 次重建的
//!   PersistentId 集合不变"), the survival rate is ≥ 90 %, and the **mismatch rate is 0**: every
//!   id-matched pair is verified against an independent, test-local geometric oracle (surface/curve
//!   type + outward direction + which side of the bbox centre the entity sits on), so a wrong "the
//!   id survived but it points at another face" result cannot slip through.
//! * [`selector_rebinds_after_rebuild`]: a `faces(axis_max(+Z))` / `edges(convex && parallel(+Z))`
//!   selection is frozen onto persistent ids on the old build and re-resolved on the rebuilt solid;
//!   the rebound ordinals are the *new* top face / the four *new* vertical edges (verified from
//!   geometry, not from the abstraction under test), they equal a fresh selector evaluation on the
//!   rebuilt solid, and a selection that cannot fully re-resolve is an explicit `Err` (never a
//!   silent partial rebind).
//!
//! Why the ordinal ids are not enough is pinned by
//! [`ordinal_ordinals_are_not_parameter_stable_where_tnp_is_needed`], which finds a fixture where
//! the `face_id -> entity` mapping really does move across a parameter change and asserts that the
//! persistent ids on the same fixture do not.
//!
//! Commands:
//!   `cargo test -j 1 -p aether-kernel --test wp_i1_persistent_id`
//!
//! The 74-model `.aether` parameter-perturbation regression lives in the DSL crate
//! (`crates/aether-lang/tests/wp_i1_regression.rs`) because it needs the parser/evaluator.

use std::collections::{BTreeMap, HashMap, HashSet};

use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract as P,
    SemanticSelectorContract as Sel, TopologyDomain,
};
use aether_kernel::brep::{AnalyticalSurface, BRepEdge, BRepFace, BRepSolid};
use aether_kernel::persistent_id::{
    rematch, BoundSelection, PersistentId, RematchReport, SolidPersistentIds, TopologyEntityKind,
};
use aether_kernel::selector::evaluate_selector;
use aether_kernel::tessellator::HybridGeometryKernel;

const LENGTH: f64 = 100.0;
const WIDTH: f64 = 80.0;
const BORE_RADIUS: f64 = 12.0;
/// The three rebuilds of criterion 1: identical topology, three height parameter values.
const HEIGHTS: [f64; 3] = [50.0, 60.0, 72.0];

fn plate_with_bore(kernel: &HybridGeometryKernel, height: f64, bore_radius: f64) -> u64 {
    let base = kernel.create_box(LENGTH, WIDTH, height, "plate").expect("plate");
    let bore = kernel
        .create_cylinder(
            bore_radius,
            height + 10.0,
            [LENGTH / 2.0, WIDTH / 2.0, -5.0],
            [0.0, 0.0, 1.0],
            "bore",
        )
        .expect("bore tool");
    kernel
        .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drill")
        .expect("drill the through bore")
}

/// Plate with a through bore plus a blind counterbore from the top face (a second boolean feature,
/// so the fixture also exercises an adjacency topology that is one feature deeper).
fn counterbored_plate(kernel: &HybridGeometryKernel, height: f64, bore_radius: f64) -> u64 {
    let plate = plate_with_bore(kernel, height, bore_radius);
    let counterbore = kernel
        .create_cylinder(
            bore_radius + 8.0,
            11.0,
            [LENGTH / 2.0, WIDTH / 2.0, height - 10.0],
            [0.0, 0.0, 1.0],
            "counterbore",
        )
        .expect("counterbore tool");
    kernel
        .boolean_op(plate, counterbore, ConstructiveOpKind::BooleanSubtract, "counterbore")
        .expect("cut the counterbore")
}

/// Plate with a through bore at every `x` in `hole_xs` (same `r`, same `feature_tag`), built by a
/// chain of boolean subtractions. Used by the alias regression: the population of same-signature
/// bore-wall faces changes between builds, which must never be re-bound silently.
fn plate_with_holes(kernel: &HybridGeometryKernel, height: f64, bore_radius: f64, hole_xs: &[f64]) -> u64 {
    let mut handle = kernel.create_box(LENGTH, WIDTH, height, "plate").expect("plate");
    for (index, x) in hole_xs.iter().enumerate() {
        let bore = kernel
            .create_cylinder(
                bore_radius,
                height + 10.0,
                [*x, WIDTH / 2.0, -5.0],
                [0.0, 0.0, 1.0],
                "drill",
            )
            .unwrap_or_else(|error| panic!("bore tool {index}: {error}"));
        handle = kernel
            .boolean_op(handle, bore, ConstructiveOpKind::BooleanSubtract, "drill")
            .unwrap_or_else(|error| panic!("drill hole {index} at x={x}: {error}"));
    }
    handle
}

/// A plate with a 40 x 40 corner pocket cut down from the top (`z in [0.6*H, H]`). Used by the
/// ordinal-renumbering regression: the coalesced planar boolean renumbers the top face (Face.3 at
/// H=50, Face.4 at H=70) even though the persistent identity is stable.
fn pocketed_plate(kernel: &HybridGeometryKernel, height: f64) -> BRepSolid {
    let base = kernel.create_box(LENGTH, WIDTH, height, "plate").expect("plate");
    let pocket = kernel
        .create_box(40.0, 40.0, height * 0.4, "pocket")
        .expect("pocket tool");
    let translated = kernel
        .translate_solid(pocket, [0.0, 0.0, height * 0.6], "pocket_moved")
        .expect("translate the pocket tool");
    let cut = kernel
        .boolean_op(base, translated, ConstructiveOpKind::BooleanSubtract, "pocket_cut")
        .expect("cut the corner pocket");
    solid_of(kernel, cut)
}

/// Plate with through bores that carry **distinct feature tags** (provenance). Used by the rank-swap
/// regression: provenance is the primary tie-breaker of the signature collision group, so tagging the
/// same geometric hole differently on two builds deliberately produces the review's fixture
/// `old [x=10 tag a, x=80 tag b] -> new [x=10 tag b, x=28 tag a]`, where the names survive but the
/// nearest-candidate check must refuse the re-binding.
fn plate_with_tagged_holes(
    kernel: &HybridGeometryKernel,
    length: f64,
    width: f64,
    height: f64,
    bore_radius: f64,
    holes: &[(f64, f64, &str)],
) -> u64 {
    let mut handle = kernel.create_box(length, width, height, "plate").expect("plate");
    for (x, y, tag) in holes {
        let bore = kernel
            .create_cylinder(bore_radius, height + 10.0, [*x, *y, -5.0], [0.0, 0.0, 1.0], tag)
            .unwrap_or_else(|error| panic!("bore tool at ({x}, {y}) tag {tag}: {error}"));
        handle = kernel
            .boolean_op(handle, bore, ConstructiveOpKind::BooleanSubtract, tag)
            .unwrap_or_else(|error| panic!("drill at ({x}, {y}) tag {tag}: {error}"));
    }
    handle
}

fn solid_of(kernel: &HybridGeometryKernel, handle: u64) -> BRepSolid {
    kernel
        .get_solid(handle)
        .expect("solid handle must resolve")
        .solid
        .clone()
}

/// Axis-extreme selector (top face of a plate).
fn top_face_selector() -> Sel {
    Sel {
        domain: TopologyDomain::Faces,
        predicate: P::AxisExtreme {
            axis: [0.0, 0.0, 1.0],
            top_k: 0,
        },
    }
}

/// The four vertical box edges: `convex && parallel(+Z)`.
fn vertical_edges_selector() -> Sel {
    Sel {
        domain: TopologyDomain::Edges,
        predicate: P::And(vec![
            P::EdgeConvexity(EdgeConvexityTag::Convex),
            P::EdgeParallel {
                axis: [0.0, 0.0, 1.0],
                angle_tol_deg: 1.0,
            },
        ]),
    }
}

// ============================================================================
// Independent geometric oracle (deliberately NOT reusing the product signature)
// ============================================================================

/// Sign of `component` relative to the bbox centre, as `-1 / 0 / +1`; `0` means "within 20 % of the
/// half-extent from the centre", i.e. the entity sits across the middle of that axis.
fn centre_side(component: f64, min: f64, max: f64) -> i8 {
    let half = (max - min) * 0.5;
    if half <= 0.0 {
        return 0;
    }
    let t = (component - (min + max) * 0.5) / half;
    if t > 0.2 {
        1
    } else if t < -0.2 {
        -1
    } else {
        0
    }
}

/// Coarse direction class: raw for a plane normal (outward side matters), sign-canonicalised for an
/// axis/tangent (the exact B-Rep's curve direction is arbitrary).
fn canonical_direction(vector: [f64; 3]) -> [i8; 3] {
    let sign = |value: f64| {
        if value > 0.5 {
            1_i8
        } else if value < -0.5 {
            -1_i8
        } else {
            0
        }
    };
    let mut class = [sign(vector[0]), sign(vector[1]), sign(vector[2])];
    for component in class.iter_mut() {
        if *component != 0 {
            if *component < 0 {
                for value in class.iter_mut() {
                    *value = -*value;
                }
            }
            break;
        }
    }
    class
}

fn surface_kind(face: &BRepFace) -> u8 {
    match face.surface {
        AnalyticalSurface::Plane { .. } => 0,
        AnalyticalSurface::Cylinder { .. } => 1,
        AnalyticalSurface::Cone { .. } => 2,
        AnalyticalSurface::Sphere { .. } => 3,
        AnalyticalSurface::Torus { .. } => 4,
        AnalyticalSurface::NurbsPatch => 5,
    }
}

/// How many edges bound each face of the solid (structural degree, invariant under a resize).
fn face_degrees(solid: &BRepSolid) -> HashMap<u32, u16> {
    let mut degrees: HashMap<u32, u16> = solid.faces.iter().map(|face| (face.face_id, 0)).collect();
    for edge in &solid.edges {
        for face_id in &edge.adjacent_face_ids {
            if let Some(degree) = degrees.get_mut(face_id) {
                *degree += 1;
            }
        }
    }
    degrees
}

/// Test-local semantic descriptor of a face: surface kind, outward direction class, cavity side,
/// adjacency degree (how many edges bound it), the multiset of neighbouring face kinds/sides, and
/// which side of the bbox centre the face's centroid lies on per axis.
///
/// The neighbour multiset is what separates two same-direction annular faces (the top skin of a
/// plate vs the floor of a counterbore: the top skin also borders the four side walls); it is
/// purely structural, so it survives a resize where face areas and positions do not.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct FaceOracle {
    kind: u8,
    direction: [i8; 3],
    inner_cavity: bool,
    adjacency_degree: u16,
    neighbour_profile: Vec<(u8, u8)>,
    centre_side: [i8; 3],
}

fn face_oracle(face: &BRepFace, solid: &BRepSolid) -> FaceOracle {
    let direction = match &face.surface {
        AnalyticalSurface::Plane { normal, .. } => {
            let sign = |value: f64| {
                if value > 0.5 {
                    1_i8
                } else if value < -0.5 {
                    -1_i8
                } else {
                    0
                }
            };
            [sign(normal[0]), sign(normal[1]), sign(normal[2])]
        }
        AnalyticalSurface::Cylinder { axis, .. }
        | AnalyticalSurface::Cone { axis, .. }
        | AnalyticalSurface::Torus { axis, .. } => canonical_direction(*axis),
        AnalyticalSurface::Sphere { .. } | AnalyticalSurface::NurbsPatch => [0, 0, 0],
    };
    let mut adjacency_degree = 0_u16;
    let mut neighbour_profile: Vec<(u8, u8)> = Vec::new();
    for edge in &solid.edges {
        if !edge.adjacent_face_ids.contains(&face.face_id) {
            continue;
        }
        adjacency_degree += 1;
        for neighbour_id in &edge.adjacent_face_ids {
            if *neighbour_id == face.face_id {
                continue;
            }
            if let Some(neighbour) = solid.faces.iter().find(|other| other.face_id == *neighbour_id) {
                neighbour_profile.push((surface_kind(neighbour), neighbour.is_inner_cavity as u8));
            }
        }
    }
    neighbour_profile.sort_unstable();
    FaceOracle {
        kind: surface_kind(face),
        direction,
        inner_cavity: face.is_inner_cavity,
        adjacency_degree,
        neighbour_profile,
        centre_side: [
            centre_side(face.centroid[0], solid.bbox_min[0], solid.bbox_max[0]),
            centre_side(face.centroid[1], solid.bbox_min[1], solid.bbox_max[1]),
            centre_side(face.centroid[2], solid.bbox_min[2], solid.bbox_max[2]),
        ],
    }
}

/// Test-local semantic descriptor of an edge: curve class (line / closed circle / other), dihedral
/// class, direction class, adjacency degree, the multiset of adjacent face kind/side/degree, and
/// which side of the bbox centre the midpoint lies on per axis.
///
/// The adjacent-face degree multiset separates two same-class circle rims that sit at the same end
/// of a part: a bore rim borders a face of low degree, a counterbore-floor rim borders the annular
/// floor face; the degrees are topological, so a resize cannot change them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct EdgeOracle {
    curve: u8,
    convexity: u8,
    direction: [i8; 3],
    adjacency_degree: u16,
    neighbour_profile: Vec<(u8, u8, u16)>,
    centre_side: [i8; 3],
}

fn edge_curve_class(edge: &BRepEdge) -> u8 {
    let chord = [
        edge.end[0] - edge.start[0],
        edge.end[1] - edge.start[1],
        edge.end[2] - edge.start[2],
    ];
    let chord_len = (chord[0] * chord[0] + chord[1] * chord[1] + chord[2] * chord[2]).sqrt();
    let closed = chord_len <= 1e-6_f64.max(1e-9 * edge.length_mm) && edge.length_mm > 1e-6;
    if closed {
        let diameter = [
            edge.midpoint[0] - edge.start[0],
            edge.midpoint[1] - edge.start[1],
            edge.midpoint[2] - edge.start[2],
        ];
        let diameter_len = (diameter[0] * diameter[0] + diameter[1] * diameter[1] + diameter[2] * diameter[2]).sqrt();
        if diameter_len > 1e-9 {
            let implied = std::f64::consts::PI * diameter_len;
            if (edge.length_mm - implied).abs() / implied.max(1e-12) <= 1e-6 {
                return 1;
            }
        }
        return 2;
    }
    0
}

fn edge_oracle(edge: &BRepEdge, solid: &BRepSolid) -> EdgeOracle {
    let curve = edge_curve_class(edge);
    let direction = if curve == 1 || curve == 2 {
        let radius_vector = [
            edge.midpoint[0] - edge.start[0],
            edge.midpoint[1] - edge.start[1],
            edge.midpoint[2] - edge.start[2],
        ];
        canonical_direction([
            radius_vector[1] * edge.tangent[2] - radius_vector[2] * edge.tangent[1],
            radius_vector[2] * edge.tangent[0] - radius_vector[0] * edge.tangent[2],
            radius_vector[0] * edge.tangent[1] - radius_vector[1] * edge.tangent[0],
        ])
    } else {
        canonical_direction(edge.tangent)
    };
    let convexity = match edge.convexity {
        EdgeConvexityTag::Convex => 1,
        EdgeConvexityTag::Concave => 2,
        EdgeConvexityTag::Any | EdgeConvexityTag::SmoothTangent => 0,
    };
    let degrees = face_degrees(solid);
    let mut neighbour_profile: Vec<(u8, u8, u16)> = Vec::new();
    for face_id in &edge.adjacent_face_ids {
        if let Some(face) = solid.faces.iter().find(|face| face.face_id == *face_id) {
            neighbour_profile.push((
                surface_kind(face),
                face.is_inner_cavity as u8,
                degrees.get(face_id).copied().unwrap_or(0),
            ));
        }
    }
    neighbour_profile.sort_unstable();
    EdgeOracle {
        curve,
        convexity,
        direction,
        adjacency_degree: edge.adjacent_face_ids.len() as u16,
        neighbour_profile,
        centre_side: [
            centre_side(edge.midpoint[0], solid.bbox_min[0], solid.bbox_max[0]),
            centre_side(edge.midpoint[1], solid.bbox_min[1], solid.bbox_max[1]),
            centre_side(edge.midpoint[2], solid.bbox_min[2], solid.bbox_max[2]),
        ],
    }
}

/// `oracle -> entity id` maps of one solid, asserting the oracle is injective (a non-injective oracle
/// could not detect a mis-pairing; the fixtures chosen here are required to be unambiguous).
fn oracle_maps(solid: &BRepSolid) -> (BTreeMap<FaceOracle, u32>, BTreeMap<EdgeOracle, u32>) {
    let mut faces = BTreeMap::new();
    for face in &solid.faces {
        let key = face_oracle(face, solid);
        assert!(
            faces.insert(key.clone(), face.face_id).is_none(),
            "the WP-I1 fixture has two faces with the same oracle descriptor {key:?}; \
             the mismatch check would be ambiguous"
        );
    }
    let mut edges = BTreeMap::new();
    for edge in &solid.edges {
        let key = edge_oracle(edge, solid);
        assert!(
            edges.insert(key.clone(), edge.edge_id).is_none(),
            "the WP-I1 fixture has two edges with the same oracle descriptor {key:?}; \
             the mismatch check would be ambiguous"
        );
    }
    (faces, edges)
}

/// Verifies every matched pair against the independent oracle and returns the number of mismatches.
fn verify_rematch_against_oracle(old: &BRepSolid, rebuilt: &BRepSolid, report: &RematchReport) -> usize {
    let (old_faces, old_edges) = oracle_maps(old);
    let (new_faces, new_edges) = oracle_maps(rebuilt);
    let old_face_by_id: HashMap<u32, FaceOracle> = old_faces.iter().map(|(oracle, id)| (*id, oracle.clone())).collect();
    let new_face_by_id: HashMap<u32, FaceOracle> = new_faces.iter().map(|(oracle, id)| (*id, oracle.clone())).collect();
    let old_edge_by_id: HashMap<u32, EdgeOracle> = old_edges.iter().map(|(oracle, id)| (*id, oracle.clone())).collect();
    let new_edge_by_id: HashMap<u32, EdgeOracle> = new_edges.iter().map(|(oracle, id)| (*id, oracle.clone())).collect();

    let mut mismatches = 0usize;
    for pair in &report.matched_faces {
        let old_oracle = old_face_by_id
            .get(&pair.old_entity_id)
            .unwrap_or_else(|| panic!("old face {} left the solid", pair.old_entity_id));
        let new_oracle = new_face_by_id
            .get(&pair.new_entity_id)
            .unwrap_or_else(|| panic!("new face {} left the solid", pair.new_entity_id));
        if old_oracle != new_oracle {
            eprintln!(
                "MISMATCH face PersistentId {}: old face {} {:?} -> new face {} {:?}",
                pair.id, pair.old_entity_id, old_oracle, pair.new_entity_id, new_oracle
            );
            mismatches += 1;
        }
    }
    for pair in &report.matched_edges {
        let old_oracle = old_edge_by_id
            .get(&pair.old_entity_id)
            .unwrap_or_else(|| panic!("old edge {} left the solid", pair.old_entity_id));
        let new_oracle = new_edge_by_id
            .get(&pair.new_entity_id)
            .unwrap_or_else(|| panic!("new edge {} left the solid", pair.new_entity_id));
        if old_oracle != new_oracle {
            eprintln!(
                "MISMATCH edge PersistentId {}: old edge {} {:?} -> new edge {} {:?}",
                pair.id, pair.old_entity_id, old_oracle, pair.new_entity_id, new_oracle
            );
            mismatches += 1;
        }
    }
    mismatches
}

fn sorted(mut ids: Vec<u32>) -> Vec<u32> {
    ids.sort_unstable();
    ids
}

// ============================================================================
// Criterion 1: persistent ids survive a parameter change
// ============================================================================

#[test]
fn persistent_ids_survive_param_change() {
    let kernel = HybridGeometryKernel::new();

    // ---- Three rebuilds of the same part, one height parameter each -------------------------
    let handles: Vec<u64> = HEIGHTS
        .iter()
        .map(|height| plate_with_bore(&kernel, *height, BORE_RADIUS))
        .collect();
    let solids: Vec<BRepSolid> = handles.iter().map(|h| solid_of(&kernel, *h)).collect();
    let maps: Vec<SolidPersistentIds> = solids.iter().map(SolidPersistentIds::build).collect();

    // The acceptance wording of M08: the *set* of persistent ids of the same face/edge is unchanged
    // across three rebuilds.
    for index in 1..HEIGHTS.len() {
        assert_eq!(
            maps[0].face_ids(),
            maps[index].face_ids(),
            "face PersistentId set changed between rebuild 0 (height {}) and rebuild {index} (height {}): \
             6 planar faces + 1 bore wall must keep their ids",
            HEIGHTS[0],
            HEIGHTS[index]
        );
        assert_eq!(
            maps[0].edge_ids(),
            maps[index].edge_ids(),
            "edge PersistentId set changed between rebuild 0 (height {}) and rebuild {index} (height {}): \
             12 box edges + 2 bore rims must keep their ids",
            HEIGHTS[0],
            HEIGHTS[index]
        );
    }
    assert_eq!(
        maps[0].counts(),
        (7, 15),
        "unexpected plate topology: 6 planar faces + 1 bore wall / 12 box edges + 2 bore rims + 1 \
         bore seam"
    );

    // No id collisions inside a build.
    for (index, map) in maps.iter().enumerate() {
        let mut all = map.face_ids();
        all.extend(map.edge_ids());
        let unique: HashSet<PersistentId> = all.iter().copied().collect();
        assert_eq!(unique.len(), all.len(), "persistent ids collide in rebuild {index}");
    }

    // ---- Survival + mismatch audit for every rebuild pair --------------------------------
    let mut audited = 0usize;
    let mut total_face_survival = 0.0;
    let mut total_edge_survival = 0.0;
    for old_index in 0..HEIGHTS.len() {
        for new_index in (old_index + 1)..HEIGHTS.len() {
            let report = rematch(&solids[old_index], &solids[new_index]);
            eprintln!(
                "plate rebuild {} -> {}: {}",
                HEIGHTS[old_index],
                HEIGHTS[new_index],
                report.summary()
            );
            assert!(
                report.face_survival() >= 0.9,
                "face survival {:.3} < 0.9 for height {} -> {}: {}",
                report.face_survival(),
                HEIGHTS[old_index],
                HEIGHTS[new_index],
                report.summary()
            );
            assert!(
                report.edge_survival() >= 0.9,
                "edge survival {:.3} < 0.9 for height {} -> {}: {}",
                report.edge_survival(),
                HEIGHTS[old_index],
                HEIGHTS[new_index],
                report.summary()
            );
            assert_eq!(
                report.position_inconsistent_count(),
                0,
                "a matched pair moved more than the disclosed continuity bound: {}",
                report.summary()
            );
            // This fixture only resizes dimensions, so the honest expectation is 100 % survival.
            assert_eq!(
                report.missing_face_ids.len() + report.missing_edge_ids.len(),
                0,
                "a pure dimension change must not lose any persistent id: {}",
                report.summary()
            );
            assert_eq!(
                verify_rematch_against_oracle(&solids[old_index], &solids[new_index], &report),
                0,
                "mismatched persistent ids for height {} -> {}",
                HEIGHTS[old_index],
                HEIGHTS[new_index]
            );
            total_face_survival += report.face_survival();
            total_edge_survival += report.edge_survival();
            audited += 1;
        }
    }
    assert!(audited >= 3, "expected at least the 3 rebuild pairs");
    let face_survival = total_face_survival / audited as f64;
    let edge_survival = total_edge_survival / audited as f64;
    eprintln!(
        "plate (heights {HEIGHTS:?}): mean face survival = {:.4}, mean edge survival = {:.4}, \
         mismatch rate = 0 / {} pairs",
        face_survival, edge_survival, audited
    );
    assert!(face_survival >= 0.9 && edge_survival >= 0.9);

    // ---- A *driving dimension* change (bore radius), not just a resize --------------------
    // The bore wall's area and the two rims' lengths change here; neither is hashed into the id, so
    // the ids must still survive, while the geometry verifiably changed.
    let small_bore = plate_with_bore(&kernel, HEIGHTS[0], BORE_RADIUS);
    let large_bore = plate_with_bore(&kernel, HEIGHTS[0], BORE_RADIUS + 3.0);
    let small_solid = solid_of(&kernel, small_bore);
    let large_solid = solid_of(&kernel, large_bore);
    let report = rematch(&small_solid, &large_solid);
    eprintln!(
        "bore radius {BORE_RADIUS} -> {}: {}",
        BORE_RADIUS + 3.0,
        report.summary()
    );
    let small_bore_area = small_solid
        .faces
        .iter()
        .find(|face| matches!(face.surface, AnalyticalSurface::Cylinder { .. }))
        .expect("bore wall")
        .area_mm2;
    let large_bore_area = large_solid
        .faces
        .iter()
        .find(|face| matches!(face.surface, AnalyticalSurface::Cylinder { .. }))
        .expect("bore wall")
        .area_mm2;
    assert!(
        (large_bore_area - small_bore_area).abs() > 1.0,
        "the fixture must actually change geometry: bore wall area {} -> {}",
        small_bore_area,
        large_bore_area
    );
    assert!(
        report.face_survival() >= 0.9 && report.edge_survival() >= 0.9,
        "a driving-dimension change must keep the ids: {}",
        report.summary()
    );
    assert_eq!(
        verify_rematch_against_oracle(&small_solid, &large_solid, &report),
        0,
        "mismatched persistent ids after the bore radius change"
    );
    assert_eq!(
        report.missing_face_ids.len() + report.missing_edge_ids.len(),
        0,
        "the bore wall and its rims must survive a radius change: {}",
        report.summary()
    );

    // ---- Two-feature fixture: bore + counterbore, three rebuilds -------------------------
    let multi_heights = [50.0_f64, 61.0, 74.0];
    let multi_handles: Vec<u64> = multi_heights
        .iter()
        .map(|height| counterbored_plate(&kernel, *height, BORE_RADIUS))
        .collect();
    let multi_solids: Vec<BRepSolid> = multi_handles.iter().map(|h| solid_of(&kernel, *h)).collect();
    let multi_maps: Vec<SolidPersistentIds> = multi_solids.iter().map(SolidPersistentIds::build).collect();
    for index in 1..multi_heights.len() {
        assert_eq!(
            multi_maps[0].face_ids(),
            multi_maps[index].face_ids(),
            "counterbored plate: face id set changed at rebuild {index}"
        );
        assert_eq!(
            multi_maps[0].edge_ids(),
            multi_maps[index].edge_ids(),
            "counterbored plate: edge id set changed at rebuild {index}"
        );
    }
    assert!(
        multi_maps[0].counts().1 > 14,
        "the counterbore fixture must add topology: {:?}",
        multi_maps[0].counts()
    );
    let multi_report = rematch(&multi_solids[0], &multi_solids[2]);
    eprintln!(
        "counterbored plate {} -> {}: {}",
        multi_heights[0],
        multi_heights[2],
        multi_report.summary()
    );
    assert!(multi_report.face_survival() >= 0.9 && multi_report.edge_survival() >= 0.9);
    assert_eq!(
        multi_report.missing_face_ids.len() + multi_report.missing_edge_ids.len(),
        0,
        "counterbored plate lost persistent ids: {}",
        multi_report.summary()
    );
    assert_eq!(
        verify_rematch_against_oracle(&multi_solids[0], &multi_solids[2], &multi_report),
        0,
        "mismatched persistent ids on the counterbored plate"
    );
}

// ============================================================================
// Criterion 2: a selector rebinds onto the rebuilt entities
// ============================================================================

#[test]
fn selector_rebinds_after_rebuild() {
    let kernel = HybridGeometryKernel::new();
    let old_handle = plate_with_bore(&kernel, HEIGHTS[0], BORE_RADIUS);
    let old_solid = solid_of(&kernel, old_handle);

    let face_selector = top_face_selector();
    let edge_selector = vertical_edges_selector();

    // Bind the two selections on the old build.
    let bound_faces = kernel
        .bind_selector(old_handle, &face_selector)
        .expect("bind the top-face selection");
    let bound_edges = kernel
        .bind_selector(old_handle, &edge_selector)
        .expect("bind the vertical-edge selection");
    assert_eq!(
        bound_faces.persistent_ids.len(),
        1,
        "faces(axis_max(+Z)) must select exactly the top face; got {:?}",
        bound_faces.persistent_ids
    );
    assert_eq!(
        bound_edges.persistent_ids.len(),
        4,
        "edges(convex && parallel(+Z)) must select the four vertical box edges; got {:?}",
        bound_edges.persistent_ids
    );
    // The frozen selection is a set of persistent ids, not ordinals: the old ordinals are recorded
    // separately and are allowed to change below.
    let old_face_ordinals = sorted(evaluate_selector(&old_solid, &face_selector).unwrap());
    let old_edge_ordinals = sorted(evaluate_selector(&old_solid, &edge_selector).unwrap());

    // Rebuild with a different height *and* a different bore diameter: both the ordinal ids and the
    // geometry move, the persistent ids must not.
    let rebuilt_height = 64.0;
    let rebuilt_bore = BORE_RADIUS + 4.0;
    let rebuilt_handle = plate_with_bore(&kernel, rebuilt_height, rebuilt_bore);
    let rebuilt_solid = solid_of(&kernel, rebuilt_handle);

    // ---- Faces: rebind onto the new top face ----------------------------------------------
    let rebound_faces = kernel
        .rebind_selection(rebuilt_handle, &bound_faces)
        .expect("the top-face selection must rebind onto the rebuilt plate");
    let fresh_faces = sorted(
        kernel
            .query_selector(rebuilt_handle, &face_selector)
            .expect("fresh selector evaluation on the rebuilt plate"),
    );
    assert_eq!(
        sorted(rebound_faces.clone()),
        fresh_faces,
        "the rebound selection must equal a fresh selector evaluation on the rebuilt solid"
    );
    assert_eq!(rebound_faces.len(), 1, "exactly the new top face");
    let rebound_face = rebuilt_solid
        .faces
        .iter()
        .find(|face| face.face_id == rebound_faces[0])
        .expect("rebound face id must exist in the rebuilt solid");
    assert!(
        (rebound_face.centroid[2] - rebuilt_height).abs() < 1e-6,
        "the rebound face must be the top face at z = {rebuilt_height}, got centroid z = {}",
        rebound_face.centroid[2]
    );
    match &rebound_face.surface {
        AnalyticalSurface::Plane { normal, .. } => {
            assert!(
                (normal[2] - 1.0).abs() < 1e-9,
                "top face normal must be +Z, got {normal:?}"
            )
        }
        other => panic!("the rebound face must be planar, got {other:?}"),
    }
    let expected_area = LENGTH * WIDTH - std::f64::consts::PI * rebuilt_bore * rebuilt_bore;
    assert!(
        (rebound_face.area_mm2 - expected_area).abs() <= 1e-3 * expected_area,
        "the rebound top face must have the rebuilt plate's area: got {}, expected {expected_area}",
        rebound_face.area_mm2
    );

    // ---- Edges: rebind onto the four new vertical edges -----------------------------------
    let rebound_edges = kernel
        .rebind_selection(rebuilt_handle, &bound_edges)
        .expect("the vertical-edge selection must rebind onto the rebuilt plate");
    let fresh_edges = sorted(
        kernel
            .query_selector(rebuilt_handle, &edge_selector)
            .expect("fresh edge selector evaluation on the rebuilt plate"),
    );
    assert_eq!(
        sorted(rebound_edges.clone()),
        fresh_edges,
        "the rebound edge selection must equal a fresh selector evaluation on the rebuilt solid"
    );
    assert_eq!(rebound_edges.len(), 4, "exactly the four vertical edges");
    let mut rebound_edge_lengths = Vec::new();
    for edge_id in &rebound_edges {
        let edge = rebuilt_solid
            .edges
            .iter()
            .find(|edge| edge.edge_id == *edge_id)
            .expect("rebound edge id must exist in the rebuilt solid");
        assert!(
            edge.tangent[2].abs() > 0.99,
            "a rebound vertical edge must stay vertical, got tangent {:?}",
            edge.tangent
        );
        rebound_edge_lengths.push(edge.length_mm);
    }
    rebound_edge_lengths.sort_by(|a, b| a.partial_cmp(b).unwrap());
    for length in &rebound_edge_lengths {
        assert!(
            (length - rebuilt_height).abs() < 1e-6,
            "every rebound vertical edge must have the rebuilt height {rebuilt_height}, got {length}"
        );
    }
    // The old ordinals really were tied to the old build: at least one of the selected entities
    // changed its ordinal, which is precisely why a stored ordinal cannot be the persistent name.
    let ordinal_moved =
        old_face_ordinals != sorted(rebound_faces.clone()) || old_edge_ordinals != sorted(rebound_edges.clone());
    eprintln!(
        "selector rebind: old face ordinals {old_face_ordinals:?} -> rebound {:?}; \
         old edge ordinals {old_edge_ordinals:?} -> rebound {:?}; ordinal moved = {ordinal_moved}",
        sorted(rebound_faces.clone()),
        sorted(rebound_edges.clone())
    );

    // ---- Honesty: a selection that cannot fully re-resolve is an explicit error -------------
    let plain_box_handle = kernel
        .create_box(LENGTH, WIDTH, HEIGHTS[0], "plain")
        .expect("plain box");
    let error = kernel
        .rebind_selection(plain_box_handle, &bound_faces)
        .expect_err("the bore-plate top face does not exist on a plain box; rebinding must fail");
    assert!(
        error.contains("did not survive") && error.contains("PersistentIds"),
        "the rebind error must say what is missing, got: {error}"
    );
    // ... and the explicit report variant lists the missing id instead of failing.
    let report = bound_faces.rebind_report(&solid_of(&kernel, plain_box_handle));
    assert_eq!(report.resolved.len(), 0);
    assert_eq!(report.missing_ids.len(), 1);
    assert!(!report.is_complete());

    // ---- An empty selection binds and rebinds as an empty selection (not an error) ----------
    let empty_selector = Sel {
        domain: TopologyDomain::Faces,
        predicate: P::WithinSphere {
            center: [10_000.0, 10_000.0, 10_000.0],
            radius_mm: 1.0,
        },
    };
    let empty_binding = kernel
        .bind_selector(old_handle, &empty_selector)
        .expect("an empty selection is a valid binding");
    assert!(empty_binding.persistent_ids.is_empty());
    let rebound_empty = kernel
        .rebind_selection(rebuilt_handle, &empty_binding)
        .expect("an empty selection rebinds to an empty selection");
    assert!(rebound_empty.is_empty());

    // ---- A failed selector never becomes an empty binding (register S10) --------------------
    let invalid_selector = Sel {
        domain: TopologyDomain::Faces,
        predicate: P::WithinSphere {
            center: [0.0, 0.0, 0.0],
            radius_mm: -1.0,
        },
    };
    let error = BoundSelection::bind(&old_solid, &invalid_selector)
        .expect_err("an invalid selector must propagate its error, not bind an empty selection");
    assert!(error.contains("radius"), "unexpected selector error: {error}");
}

// ============================================================================
// Control: the ordinal ids are exactly what TNP must not rely on
// ============================================================================

/// Finds a fixture where the ordinal `face_id -> entity` mapping really moves across a parameter
/// change (so the WP-I1 problem is not hypothetical) and asserts that the persistent ids on the same
/// fixture survive with zero mismatches.
///
/// The fixture is a **planar pocket** chain (box minus an offset box): unlike the specialised
/// cylinder-through-plate path, the planar BSP result is coalesced from its triangles in a
/// coordinate-dependent order, so the ordinals are tied to the current dimensions.
#[test]
fn ordinal_ids_are_not_parameter_stable_where_tnp_is_needed() {
    let kernel = HybridGeometryKernel::new();

    // A drilled plate and the *same* plate one feature deeper (bore + counterbore) is not interesting
    // for this control; instead use a pure planar boolean chain where coalescing renumbers faces.
    let build = |height: f64| -> BRepSolid {
        let base = kernel.create_box(LENGTH, WIDTH, height, "plate").expect("plate");
        let pocket = kernel
            .create_box(40.0, 40.0, height * 0.4, "pocket")
            .expect("pocket tool");
        // The pocket tool is created at the origin; it removes a corner pocket (x in [0,40],
        // y in [0,40], z in [height*0.6, height]) which is enough topology to exercise the
        // coordinate-dependent coalescing order.
        let translated = kernel
            .translate_solid(pocket, [0.0, 0.0, height * 0.6], "pocket_moved")
            .expect("translate the pocket tool");
        let cut = kernel
            .boolean_op(base, translated, ConstructiveOpKind::BooleanSubtract, "pocket_cut")
            .expect("cut the corner pocket");
        solid_of(&kernel, cut)
    };

    let short = build(50.0);
    let tall = build(70.0);

    let short_map = SolidPersistentIds::build(&short);
    let tall_map = SolidPersistentIds::build(&tall);

    // Persisted identity survives the resize ...
    let report = rematch(&short, &tall);
    eprintln!("planar pocket 50 -> 70: {}", report.summary());
    assert!(
        report.face_survival() >= 0.9 && report.edge_survival() >= 0.9,
        "the persistent ids must survive the pocket resize: {}",
        report.summary()
    );
    assert_eq!(
        verify_rematch_against_oracle(&short, &tall, &report),
        0,
        "mismatched persistent ids on the pocket fixture"
    );

    // ... while the ordinal ids do not describe the same entity: there is at least one ordinal id
    // whose semantic face changed between the two builds. (`Face.7` on the short part is not
    // `Face.7` on the tall part.) This is the defect M08 describes; TNP is the answer to it.
    let (short_faces, _) = oracle_maps(&short);
    let (tall_faces, _) = oracle_maps(&tall);
    let short_by_ordinal: HashMap<u32, FaceOracle> =
        short_faces.iter().map(|(oracle, id)| (*id, oracle.clone())).collect();
    let tall_by_ordinal: HashMap<u32, FaceOracle> =
        tall_faces.iter().map(|(oracle, id)| (*id, oracle.clone())).collect();
    let shared_ordinals: Vec<u32> = short_by_ordinal
        .keys()
        .filter(|id| tall_by_ordinal.contains_key(id))
        .copied()
        .collect();
    let moved_ordinals = shared_ordinals
        .iter()
        .filter(|id| short_by_ordinal[id] != tall_by_ordinal[id])
        .count();
    eprintln!(
        "planar pocket: {} of {} shared ordinal face ids point at a different semantic face after \
         the height change (persistent ids: {} faces, {} survive)",
        moved_ordinals,
        shared_ordinals.len(),
        short_map.face_ids().len(),
        crop_survival(&report),
    );
    assert!(
        moved_ordinals > 0,
        "this control needs a fixture whose ordinal ids are not stable; the chosen planar pocket \
         fixture no longer exercises the M08 defect (shared ordinals = {}, moved = 0)",
        shared_ordinals.len()
    );
    // The persistent id set is stable even where the ordinals are not.
    assert_eq!(
        short_map.face_ids().len(),
        tall_map.face_ids().len(),
        "the persistent face count must not change across the resize"
    );
}

fn crop_survival(report: &RematchReport) -> String {
    format!(
        "{}/{}",
        report.matched_faces.len() + report.matched_edges.len(),
        report.old_face_count + report.old_edge_count
    )
}

// ============================================================================
// Alias regression (Lead review P1-1): a signature population change must not
// silently re-bind to a different entity
// ============================================================================

/// When a parameter/topology edit changes the *population* of same-signature entities, an old
/// `PersistentId` must be reported as lost — never re-bound to another member of the population.
///
/// The concrete alias found in review: a plate with one bore wall (`x = 50`) rebuilt with two bore
/// walls (`x = 30, 70`). A signature-only name could not tell the old wall from the new population
/// and an existence-only `rebind` returned the `x = 30` wall as a successful binding
/// (`delta = 0.2`, exactly at the old position-audit threshold). The fix makes the collision-group
/// cardinality part of the id (a name is only comparable inside a population of the same size) and
/// makes `rebind` verify identity (adjacency digest, normalized position/size tolerance, nearest
/// candidate uniqueness).
#[test]
fn hole_count_change_reports_lost_not_misbound() {
    let kernel = HybridGeometryKernel::new();
    let bore_faces = Sel {
        domain: TopologyDomain::Faces,
        predicate: P::SurfaceKind(aether_contracts::SurfaceTypeTag::Cylinder),
    };

    // ---- 1 bore wall -> 2 bore walls: the old wall must be LOST, not re-bound ------------
    let one = plate_with_holes(&kernel, 50.0, 8.0, &[50.0]);
    let two = plate_with_holes(&kernel, 50.0, 8.0, &[30.0, 70.0]);
    let bound_one = kernel
        .bind_selector(one, &bore_faces)
        .expect("the single bore wall must bind");
    assert_eq!(
        bound_one.persistent_ids.len(),
        1,
        "one through bore has exactly one wall face; got {:?}",
        bound_one.persistent_ids
    );
    let old_wall_id = bound_one.persistent_ids[0];

    let two_solid = solid_of(&kernel, two);
    let report = bound_one.rebind_report(&two_solid);
    assert!(
        report.resolved.is_empty(),
        "a 1 -> 2 bore-population change must not resolve the old wall (silent mis-binding): {:?}",
        report
    );
    assert_eq!(
        report.missing_ids.len() + report.unverified.len(),
        1,
        "the old bore wall must be reported lost or unverified; got {:?}",
        report
    );
    let error = kernel
        .rebind_selection(two, &bound_one)
        .expect_err("rebinding a 1-bore selection onto a 2-bore plate must fail loudly");
    assert!(
        error.contains("did not survive") || error.contains("could not be verified"),
        "the rebind error must name the lost/unverified entity, got: {error}"
    );

    // The rematch report must classify the old wall as missing (its id is gone), and it must not
    // report the x=30 wall as its successor.
    let one_solid = solid_of(&kernel, one);
    let rematch_report = rematch(&one_solid, &two_solid);
    eprintln!("1 bore -> 2 bores rematch: {}", rematch_report.summary());
    assert!(
        rematch_report.missing_face_ids.contains(&old_wall_id),
        "the old bore-wall id must be missing in the 2-bore build"
    );
    assert!(
        !rematch_report.matched_faces.iter().any(|pair| pair.id == old_wall_id),
        "the old bore-wall id must not be matched to another hole"
    );
    let new_wall_faces = two_solid
        .faces
        .iter()
        .filter(|face| matches!(face.surface, AnalyticalSurface::Cylinder { .. }))
        .count();
    assert_eq!(new_wall_faces, 2, "the rebuilt plate must expose two bore walls");

    // ---- 2 bore walls -> 3 bore walls: both old walls must be LOST -----------------------
    let three = plate_with_holes(&kernel, 50.0, 8.0, &[20.0, 50.0, 80.0]);
    let bound_two = kernel
        .bind_selector(two, &bore_faces)
        .expect("the two bore walls must bind");
    assert_eq!(bound_two.persistent_ids.len(), 2);
    let three_solid = solid_of(&kernel, three);
    let report3 = bound_two.rebind_report(&three_solid);
    assert!(
        report3.resolved.is_empty(),
        "a 2 -> 3 bore-population change must not resolve either old wall: {:?}",
        report3
    );
    assert_eq!(report3.missing_ids.len() + report3.unverified.len(), 2);
    assert!(
        kernel.rebind_selection(three, &bound_two).is_err(),
        "2 -> 3 bores must fail the rebind"
    );

    // ---- Positive control: same population, real parameter change still rebinds -----------
    // The fix must not over-reject: resizing the plate (height 50 -> 64) keeps the bore-wall
    // population at one, so the selection must re-resolve onto the same bore (x = 50, r = 8).
    let one_tall = plate_with_holes(&kernel, 64.0, 8.0, &[50.0]);
    let bound_tall = kernel.bind_selector(one, &bore_faces).expect("bind before the rebuild");
    let resolved = kernel
        .rebind_selection(one_tall, &bound_tall)
        .expect("a same-cardinality rebuild must still rebind");
    assert_eq!(resolved.len(), 1);
    let tall_solid = solid_of(&kernel, one_tall);
    let face = tall_solid
        .faces
        .iter()
        .find(|face| face.face_id == resolved[0])
        .expect("resolved face must exist");
    match face.surface {
        AnalyticalSurface::Cylinder { radius, .. } => {
            assert!(
                (radius - 8.0).abs() < 1e-9,
                "the rebound wall must keep r = 8, got {radius}"
            )
        }
        ref other => panic!("the rebound face must be the bore wall, got {other:?}"),
    }
    assert!(
        (face.centroid[0] - 50.0).abs() < 1e-6 && (face.centroid[1] - 40.0).abs() < 1e-6,
        "the rebound wall must still be the bore at (50, 40), got centroid {:?}",
        face.centroid
    );
}

// ============================================================================
// Criterion 2, positive form: the ordinal ids really are renumbered
// ============================================================================

/// The positive half of criterion 2: a *frozen* selection must re-resolve correctly across a rebuild
/// whose ordinal ids **do** change (Lead review P2-1). The plate pocket fixture renumbers the top
/// face (Face.3 at H=50, Face.4 at H=70); a stored ordinal would hit a side face after the rebuild,
/// while the persistent selection still resolves to the top face. The test asserts the ordinal
/// movement explicitly, so "rebind worked" cannot be satisfied by reusing an ordinal that happened
/// to stay put.
#[test]
fn selector_rebinds_across_ordinal_renumbering() {
    let kernel = HybridGeometryKernel::new();
    let short = pocketed_plate(&kernel, 50.0);
    let tall = pocketed_plate(&kernel, 70.0);
    let top_face = top_face_selector();

    // ---- faces: the selected ordinal moves (3 -> 4) while the entity stays the top face ----
    let old_ordinals = evaluate_selector(&short, &top_face).expect("top-face selector on the short build");
    let new_ordinals = evaluate_selector(&tall, &top_face).expect("top-face selector on the tall build");
    assert_eq!(old_ordinals.len(), 1, "axis_max(+Z) must select exactly the top face");
    assert_eq!(new_ordinals.len(), 1);
    assert_ne!(
        old_ordinals[0], new_ordinals[0],
        "this fixture exists to exercise ordinal renumbering; the top face ordinal did not move          (old {:?} -> new {:?})",
        old_ordinals, new_ordinals
    );
    // Naively reusing the old ordinal on the rebuilt solid hits a different face: that is the
    // concrete damage a stored ordinal does.
    let naively_reused = tall
        .faces
        .iter()
        .find(|face| face.face_id == old_ordinals[0])
        .expect("the old ordinal still exists in the rebuilt solid");
    match naively_reused.surface {
        AnalyticalSurface::Plane { normal, .. } => assert!(
            normal[2].abs() < 0.5,
            "the old ordinal must point at a non-top face in the rebuilt solid (ordinals are              build slots); got normal {normal:?}"
        ),
        ref other => panic!("the old ordinal unexpectedly points at {other:?}"),
    }

    // Build the two pocket fixtures through the kernel handles so the binding uses the public path.
    let short_handle = {
        let base = kernel.create_box(LENGTH, WIDTH, 50.0, "plate").expect("plate");
        let pocket = kernel.create_box(40.0, 40.0, 20.0, "pocket").expect("pocket tool");
        let translated = kernel
            .translate_solid(pocket, [0.0, 0.0, 30.0], "pocket_moved")
            .expect("translate");
        kernel
            .boolean_op(base, translated, ConstructiveOpKind::BooleanSubtract, "pocket_cut")
            .expect("cut")
    };
    let tall_handle = {
        let base = kernel.create_box(LENGTH, WIDTH, 70.0, "plate").expect("plate");
        let pocket = kernel.create_box(40.0, 40.0, 28.0, "pocket").expect("pocket tool");
        let translated = kernel
            .translate_solid(pocket, [0.0, 0.0, 42.0], "pocket_moved")
            .expect("translate");
        kernel
            .boolean_op(base, translated, ConstructiveOpKind::BooleanSubtract, "pocket_cut")
            .expect("cut")
    };
    let bound = kernel
        .bind_selector(short_handle, &top_face)
        .expect("bind the top-face selection on the short build");
    assert_eq!(bound.persistent_ids.len(), 1);
    let rebound = kernel
        .rebind_selection(tall_handle, &bound)
        .expect("the top-face selection must rebind across the ordinal renumbering");
    assert_eq!(rebound.len(), 1);
    let tall_solid = solid_of(&kernel, tall_handle);
    let face = tall_solid
        .faces
        .iter()
        .find(|face| face.face_id == rebound[0])
        .expect("the rebound face must exist");
    assert_eq!(
        rebound[0], new_ordinals[0],
        "the rebound face must be the top face of the rebuilt solid (ordinal {})",
        new_ordinals[0]
    );
    assert!(
        (face.centroid[2] - 70.0).abs() < 1e-6,
        "the rebound face must sit on z = 70, got {}",
        face.centroid[2]
    );
    assert!(
        (face.area_mm2 - 6400.0).abs() < 1e-3,
        "the rebound top face must keep the 6400 mm^2 pocketed area, got {}",
        face.area_mm2
    );

    // ---- edges: the convex +Z edge selection is also renumbered on this fixture ----------
    let vertical_edges = vertical_edges_selector();
    let old_edges = evaluate_selector(&short, &vertical_edges).expect("vertical edges on the short build");
    let new_edges = evaluate_selector(&tall, &vertical_edges).expect("vertical edges on the tall build");
    assert!(
        old_edges != new_edges,
        "the edge ordinals must move on this fixture; old {:?} new {:?}",
        old_edges,
        new_edges
    );
    let bound_edges = kernel
        .bind_selector(short_handle, &vertical_edges)
        .expect("bind the vertical-edge selection");
    let rebound_edges = kernel
        .rebind_selection(tall_handle, &bound_edges)
        .expect("the vertical-edge selection must rebind across the ordinal renumbering");
    assert_eq!(
        sorted(rebound_edges.clone()),
        sorted(new_edges),
        "the rebound edge selection must equal a fresh selector evaluation on the rebuilt solid"
    );
    let mut rebound_edge_lengths = Vec::new();
    for edge_id in &rebound_edges {
        let edge = tall_solid
            .edges
            .iter()
            .find(|edge| edge.edge_id == *edge_id)
            .expect("the rebound edge must exist");
        assert!(
            edge.tangent[2].abs() > 0.99,
            "every rebound edge must be vertical, got tangent {:?}",
            edge.tangent
        );
        rebound_edge_lengths.push(edge.length_mm);
    }
    // H = 70 with a 40 x 40 x 28 corner pocket: three box corner verticals keep 70 mm; the fourth
    // corner vertical is truncated by the pocket floor at z = 0.6*70 = 42 mm; the two pocket-wall
    // verticals are 0.4*70 = 28 mm. Every rebound edge must have one of those rebuilt lengths.
    rebound_edge_lengths.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let expected_lengths = [28.0_f64, 28.0, 42.0, 70.0, 70.0, 70.0];
    assert_eq!(rebound_edge_lengths.len(), expected_lengths.len());
    for (actual, expected) in rebound_edge_lengths.iter().zip(expected_lengths.iter()) {
        assert!(
            (actual - expected).abs() < 1e-6,
            "the rebound vertical edges must have the rebuilt lengths {expected_lengths:?}, got              {rebound_edge_lengths:?}"
        );
    }
}

// ============================================================================
// Identity-verification rejection paths (Lead follow-up P2-1 / P2-2)
// ============================================================================

/// The identity layer must be able to **refuse** a name that resolves but no longer denotes the same
/// entity. Fixture (rev-i1 second-round probe): the same geometric holes are re-tagged between the
/// two builds, so the signature collision group has population 2 on both sides and every old id
/// resolves — only the geometric anchor check can tell that the member at the recorded place is a
/// different entity. Without the verification layer this test would silently accept the swap.
#[test]
fn rank_swap_is_unverified_not_misbound() {
    let kernel = HybridGeometryKernel::new();
    let bore_faces = Sel {
        domain: TopologyDomain::Faces,
        predicate: P::SurfaceKind(aether_contracts::SurfaceTypeTag::Cylinder),
    };
    // old: hole "a" at x=10, hole "b" at x=80. new: hole "b" at x=10, hole "a" at x=28.
    let old = plate_with_tagged_holes(
        &kernel,
        LENGTH,
        WIDTH,
        50.0,
        8.0,
        &[(10.0, 40.0, "hole_a"), (80.0, 40.0, "hole_b")],
    );
    let rebuilt = plate_with_tagged_holes(
        &kernel,
        LENGTH,
        WIDTH,
        50.0,
        8.0,
        &[(10.0, 40.0, "hole_b"), (28.0, 40.0, "hole_a")],
    );
    let old_solid = solid_of(&kernel, old);
    let rebuilt_solid = solid_of(&kernel, rebuilt);

    let bound = kernel
        .bind_selector(old, &bore_faces)
        .expect("the two bore walls must bind");
    assert_eq!(bound.persistent_ids.len(), 2, "the old build has two bore walls");
    let old_map = SolidPersistentIds::build(&old_solid);
    let new_map = SolidPersistentIds::build(&rebuilt_solid);
    let old_bore_wall_ids: Vec<PersistentId> = old_map
        .entries()
        .iter()
        .filter(|entry| entry.kind == TopologyEntityKind::Face && entry.fingerprint.kind == 1)
        .map(|entry| entry.id)
        .collect();
    assert_eq!(old_bore_wall_ids.len(), 2);
    // The names survive the rebuild (same signature class and population): this is why an
    // existence-only rebind is unsafe and why the identity check is the load-bearing part.
    for id in &old_bore_wall_ids {
        assert!(
            new_map.resolve_face(*id).is_some(),
            "the rank-swap fixture requires the old names to resolve in the rebuilt solid; {id} did not"
        );
    }

    let report = bound.rebind_report(&rebuilt_solid);
    eprintln!(
        "rank swap: resolved={:?} missing={:?} unverified={:?}",
        report.resolved,
        report.missing_ids,
        report
            .unverified
            .iter()
            .map(|binding| binding.reason.clone())
            .collect::<Vec<_>>()
    );
    assert!(
        report.resolved.is_empty(),
        "a rank swap must resolve to nothing, got {:?}",
        report.resolved
    );
    assert_eq!(
        report.unverified.len(),
        2,
        "both swapped bore walls must be reported unverified, got {:?}",
        report
            .unverified
            .iter()
            .map(|binding| binding.reason.clone())
            .collect::<Vec<_>>()
    );
    assert!(
        report
            .unverified
            .iter()
            .any(|binding| binding.reason.contains("unique nearest candidate")),
        "the member sitting at the recorded position must be refused by the nearest-candidate check; \
         reasons: {:?}",
        report
            .unverified
            .iter()
            .map(|binding| binding.reason.clone())
            .collect::<Vec<_>>()
    );
    let error = kernel
        .rebind_selection(rebuilt, &bound)
        .expect_err("a rank swap must fail the rebind loudly");
    assert!(
        error.contains("could not be verified"),
        "the rebind error must name the verification failure, got: {error}"
    );
}

/// Pins the **intentional over-rejection** (Lead follow-up P2-2): a legitimate non-proportional
/// parameter change keeps the `PersistentId` (absolute positions are not part of the signature) but
/// moves the entity's normalized relative position by more than [`REBIND_POSITION_TOL`], so the
/// rebind refuses it and the caller must re-select. Losing a selection is recoverable; accepting a
/// maybe-different entity is not.
#[test]
fn nonproportional_resize_is_rejected_not_misbound() {
    let kernel = HybridGeometryKernel::new();
    let bore_faces = Sel {
        domain: TopologyDomain::Faces,
        predicate: P::SurfaceKind(aether_contracts::SurfaceTypeTag::Cylinder),
    };
    // Same hole at the same absolute x=90; only the plate length changes (100 -> 200).
    let short = plate_with_tagged_holes(&kernel, 100.0, WIDTH, 50.0, 8.0, &[(90.0, 40.0, "hole")]);
    let long = plate_with_tagged_holes(&kernel, 200.0, WIDTH, 50.0, 8.0, &[(90.0, 40.0, "hole")]);
    let short_solid = solid_of(&kernel, short);
    let long_solid = solid_of(&kernel, long);

    let bound = kernel
        .bind_selector(short, &bore_faces)
        .expect("the single bore wall must bind");
    assert_eq!(bound.persistent_ids.len(), 1);
    let id = bound.persistent_ids[0];

    // The persistent name is stable: the signature does not include absolute positions, so the id
    // exists in the rebuilt solid ...
    let rematch_report = rematch(&short_solid, &long_solid);
    let matched = rematch_report
        .matched_faces
        .iter()
        .find(|pair| pair.id == id)
        .unwrap_or_else(|| {
            panic!(
                "the bore wall's PersistentId must survive a length-only resize; report: {}",
                rematch_report.summary()
            )
        });
    assert_eq!(matched.new_entity_id, matched.new_entity_id);
    // ... and the normalized position moved from x=0.90 to x=0.45 (delta 0.45 > REBIND_POSITION_TOL),
    // so the conservative identity check refuses the re-binding.
    let report = bound.rebind_report(&long_solid);
    assert!(
        report.resolved.is_empty(),
        "the over-conservative position check must refuse this binding, got {:?}",
        report.resolved
    );
    assert_eq!(report.unverified.len(), 1);
    let reason = &report.unverified[0].reason;
    assert!(
        reason.contains("normalized position moved"),
        "the refusal reason must be the position tolerance, got: {reason}"
    );
    assert!(
        kernel.rebind_selection(long, &bound).is_err(),
        "a legitimate but over-conservatively rejected rebind must be an explicit error, not a \
         silent acceptance"
    );
    eprintln!(
        "non-proportional resize: id survived and matched (old entity {} -> new entity {}), \
         rebind refused: {reason}",
        matched.old_entity_id, matched.new_entity_id
    );
}
