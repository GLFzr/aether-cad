//! Semantic selector evaluation over OCCT topology — **owned by T4** (contract D7).
//!
//! # Contract surface
//!
//! Two entry points share one evaluator:
//!
//! * `query_selector` evaluates a [`SemanticSelectorContract`] and returns the dense `u32` ids of
//!   [`crate::topology::FaceIndex`] / [`crate::topology::EdgeIndex`] **built with T1's
//!   `FaceIndex::from_solid` / `EdgeIndex::from_solid`** (contract D7.3: 1-based,
//!   `iter_face()` / `iter_edge()` order, never truncated — so the ids match `face_metadata` /
//!   `edge_metadata` / `export_snapshot` on the same handle version).
//! * [`resolve_edges`] evaluates an `Edges`-domain selector and returns cadrum `Edge::id()` values,
//!   which `apply_fillet` / `apply_chamfer` consume inside the **same** `with_solid` borrow
//!   (task T4.5). An empty result is an error (contract D15.5), never `Ok(vec![])`.
//!
//! # Variant mapping (12 variants, 10 decidable here)
//!
//! | `SemanticPredicateContract` | OCCT property | Result |
//! |---|---|---|
//! | `NormalParallel` | `Face::project(Face::center()).1` (outward normal), only when `Face::surface()` is `Plane` | decidable; **Err** on a curved/free-form face (a single face normal does not exist, contract D7.4) |
//! | `AxisExtreme` | post-filter over the candidate set, score = representative point projected on the axis (face: `Face::center()`, edge: polyline midpoint) | decidable; `top_k` greatest scores, ties broken by ascending dense id |
//! | `WithinSphere` | distance from the representative point (face: `Face::center()`, edge: midpoint) to the centre | decidable |
//! | `SurfaceKind` | `Face::surface()`; `None` maps to `NurbsFreeform`; `Any` does not filter | decidable |
//! | `EdgeConvexity` | — | **Err**, always: decision (a) of contract D7.5 (see below) |
//! | `EdgeParallel` | endpoint tangents/chord of a straight edge, compared **bidirectionally** like the analytic backend | decidable on straight edges; **Err** on a circular/curved edge (contract D7.7) |
//! | `FromFeature` | — | **Err**, always: cadrum has no feature provenance (contract D7.1) |
//! | `AdjacentToFaces` | face→edge via `Face::iter_edge()`, edge→face via a reverse index | decidable; the inner selector must be `Faces`-domain |
//! | `AreaRange` | `Face::area()` | decidable on faces; **Err** on edges (edges have no area) |
//! | `And` / `Or` / `Not` | recursive; all children are evaluated, so a child `Err` always aborts the query | decidable |
//! | `TopologyDomain::Vertices` | — | **Err** for the whole domain: cadrum exports no `TopoDS_Vertex` (contract D7.6) |
//!
//! # Design rules that the tests pin down
//!
//! 1. **"Undecidable" is `Err`, never `false` and never "selected nothing".** The analytic backend
//!    answers some of these cases with `Ok(false)`; the OCCT backend must not, because a caller
//!    cannot tell a wrong `false` from a decided one.
//! 2. **A predicate on a domain it is not defined on is an `Err`.** The analytic backend currently
//!    answers `false` (faces) / `true` (vertices) there; here it is reported as a caller error.
//! 3. **Combinators do not short-circuit.** `And`/`Or` evaluate every child, so an `Err` inside a
//!    combinator is never swallowed into a boolean (task requirement).
//! 4. **`EdgeConvexity` is an explicit `Err`** — decision (a) of contract D7.5. cadrum has no
//!    dihedral angle and no convexity flag; the `Solid::contains` probe recipe from
//!    `CADRUM_API_SURVEY.md` §3.3 cannot decide it: for both a convex and a concave edge the
//!    outward-normal bisector points into the void wedge, so the probe is outside the solid in
//!    both cases (and `Solid::contains` only reports `TopAbs_IN`, so on-surface probes are
//!    unreliable too). The trait also gives no place for the caller-supplied epsilon that the
//!    recipe demands. Guessing would be worse than saying "not supported".
//!
//! # Differences from the analytic backend (documented, deliberate)
//!
//! * **`AxisExtreme`**: the analytic backend evaluates it per element as `Ok(true)` and then
//!   post-filters the collected candidates (`aether-kernel/src/selector.rs`); this module does the
//!   same post-filter, so the *sets* agree, but the **tie-break** differs: the analytic backend
//!   breaks equal scores by face area / edge length, here it is the ascending dense `u32` id, which
//!   is deterministic and does not depend on tessellation (`CADRUM_API_SURVEY.md` §3.1 asks for an
//!   id tie-break precisely because tied scores are common on symmetric parts).
//! * **Midpoint of a curved edge**: the analytic backend's edges are straight tessellation
//!   segments, so its midpoint (endpoint average) equals the arc-length midpoint used here. For a
//!   curved OCCT edge the arc-length midpoint is a point *on* the curve, which is the honest
//!   representative point; the endpoint average would be the chord midpoint, which is not on the
//!   edge.
//! * **`AdjacentToFaces` inner domain**: only a `Faces`-domain inner selector is accepted (the
//!   predicate name says "adjacent to faces"). The analytic backend silently compares face ids
//!   against edge ids when the inner selector is `Edges`-domain; that is a bug, not a behaviour to
//!   copy.
//! * **Self-adjacency**: a face counts as adjacent to itself, exactly like the analytic backend
//!   (`evaluate_selector` checks `target_faces.contains(&face.face_id)` first).
//! * **Input validation**: a zero-length direction/axis, a non-finite centre/radius/area bound or a
//!   negative angle tolerance is an `Err` here; the analytic backend silently normalises to +Z or
//!   returns `false`.
//!
//! # Representative points and tolerances
//!
//! * Face representative point: `Face::center()` (area-weighted centroid, contract D9.2 — it may
//!   fall outside a concave face; that is the documented convention).
//! * Edge representative point: arc-length midpoint of `Edge::approximation_segments(
//!   Tessellation::default())`; falls back to the endpoint average only if tessellation yields
//!   fewer than two points. For a closed edge (circle) the polyline midpoint is still a point on
//!   the curve.
//! * "Is this edge a straight line?" tolerance: a sampled segment or endpoint tangent within
//!   `1e-9` (sin of the angle) of the chord is treated as collinear. A curve whose total turn is
//!   below that is indistinguishable from a line at the precision OCCT reports tangents in.
//! * `angle_tol_deg` comparisons are inclusive (`angle <= angle_tol_deg`), like the analytic
//!   backend.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use aether_contracts::{SemanticPredicateContract, SemanticSelectorContract, SurfaceTypeTag, TopologyDomain};
use cadrum::{DVec3, Edge, Face, Solid, SurfaceKind, Tessellation};

use crate::topology::{EdgeIndex, FaceIndex};
use crate::OcctKernel;

/// Sin-of-angle tolerance used to decide whether an edge is a straight line.
const COLLINEAR_TOL: f64 = 1e-9;
/// Below this length an edge is treated as degenerate (closed or collapsed).
const MIN_EDGE_LENGTH_MM: f64 = 1e-9;
/// Non-zero tolerance for direction vectors from the contract.
const MIN_DIRECTION_LENGTH: f64 = 1e-12;

/// The `EdgeConvexity` message (contract D7.5 decision (a)).
const EDGE_CONVEXITY_UNSUPPORTED: &str = "EdgeConvexity is not supported by the OCCT backend: cadrum exposes no convexity or dihedral-angle query, and the `Solid::contains` probe recipe cannot decide it — for a convex *and* a concave edge the outward-normal bisector points into the void wedge, so the probe is outside the solid in both cases (contract D7.5 decision (a); rationale in docs/evidence/T4.log)";

/// Evaluates `sel` against `solid` and returns the `Edge::id()` values, ready to be fed to
/// `fillet_edges` / `chamfer_edges` **within the same borrow**. An empty result is an error.
///
/// The returned `u64` values are cadrum `Edge::id()`s of `solid` itself (canonical addresses of
/// `TopoShape`s). They are only valid while `solid` is the same instance and version, so the caller
/// must evaluate and apply the feature inside one `with_solid` borrow (contract D7.2/D1).
///
/// Contract D15.5: a selector that matches no edge is an `Err` containing `"no edges"` — never
/// `Ok(vec![])`, because a fillet/chamfer on an empty selection would silently do nothing.
pub fn resolve_edges(solid: &Solid, sel: &SemanticSelectorContract) -> Result<Vec<u64>, String> {
    if sel.domain != TopologyDomain::Edges {
        return Err(format!(
            "resolve_edges requires an Edges-domain selector (fillet/chamfer consume edges), got TopologyDomain::{:?}",
            sel.domain
        ));
    }
    let context = EvalContext::new(solid, &sel.predicate);
    let elements = context.evaluate(sel)?;
    if elements.is_empty() {
        return Err(format!(
            "resolve_edges: the selector selected no edges on this solid (predicate={}), so there is nothing to fillet or chamfer (contract D15.5)",
            predicate_name(&sel.predicate)
        ));
    }
    Ok(elements.into_iter().map(|element| element.id).collect())
}

/// `GeometryKernelTrait::query_selector` for OCCT handles.
///
/// Returns the dense, 1-based `u32` ids of [`crate::topology::FaceIndex`] / `EdgeIndex`, built from
/// the same `&Solid` borrow that the evaluation walks (contract D7.3).
pub(crate) fn query_selector(
    kernel: &OcctKernel,
    handle: u64,
    selector: &SemanticSelectorContract,
) -> Result<Vec<u32>, String> {
    kernel.with_solid(handle, |solid| {
        let context = EvalContext::new(solid, &selector.predicate);
        let elements = context.evaluate(selector)?;
        Ok(elements.into_iter().map(|element| element.index).collect())
    })?
}

/// One matched topological element.
#[derive(Debug, Clone, Copy)]
struct Element {
    /// Dense 1-based id in `iter_face()` / `iter_edge()` order (contract D7.3).
    index: u32,
    /// cadrum `Face::id()` / `Edge::id()` (a `TopoShape` address, contract D7.2).
    id: u64,
    /// `AxisExtreme` projection score; `0.0` when the predicate is not an axis extreme.
    score: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Domain {
    Faces,
    Edges,
}

impl Domain {
    fn contract_name(self) -> &'static str {
        match self {
            Domain::Faces => "TopologyDomain::Faces",
            Domain::Edges => "TopologyDomain::Edges",
        }
    }
}

/// Evaluation context: the borrowed solid, the lazily-needed adjacency index and the memoised
/// `AdjacentToFaces` target sets (keyed by the inner selector's address inside this predicate tree).
struct EvalContext<'a> {
    solid: &'a Solid,
    edge_faces: Option<HashMap<u64, Vec<u64>>>,
    target_cache: RefCell<HashMap<usize, Result<HashSet<u64>, String>>>,
}

impl<'a> EvalContext<'a> {
    fn new(solid: &'a Solid, predicate: &SemanticPredicateContract) -> Self {
        // The reverse edge→face index is O(F·E) and only `AdjacentToFaces` needs it.
        let edge_faces = needs_face_adjacency(predicate).then(|| build_edge_faces(solid));
        Self {
            solid,
            edge_faces,
            target_cache: RefCell::new(HashMap::new()),
        }
    }

    fn evaluate(&self, selector: &SemanticSelectorContract) -> Result<Vec<Element>, String> {
        match selector.domain {
            TopologyDomain::Vertices => Err(VERTICES_UNSUPPORTED.to_string()),
            TopologyDomain::Faces => {
                validate_predicate(&selector.predicate, Domain::Faces)?;
                self.evaluate_faces(&selector.predicate)
            }
            TopologyDomain::Edges => {
                validate_predicate(&selector.predicate, Domain::Edges)?;
                self.evaluate_edges(&selector.predicate)
            }
        }
    }

    fn evaluate_faces(&self, predicate: &SemanticPredicateContract) -> Result<Vec<Element>, String> {
        let extreme = axis_extreme(predicate);
        // Contract D7.3: the returned u32 ids are T1's dense mapping, not a private re-numbering.
        let index = FaceIndex::from_solid(self.solid)?;
        let mut matched: Vec<Element> = Vec::new();
        for face in self.solid.iter_face() {
            if !self.eval_face(face, predicate)? {
                continue;
            }
            let dense = index
                .id_to_u32(face.id())
                .ok_or_else(|| missing_from_index("face", face.id()))?;
            let score = match extreme {
                Some((axis, _)) => projection(face.center(), axis)?,
                None => 0.0,
            };
            matched.push(Element {
                index: dense,
                id: face.id(),
                score,
            });
        }
        Ok(apply_extreme(matched, extreme))
    }

    fn evaluate_edges(&self, predicate: &SemanticPredicateContract) -> Result<Vec<Element>, String> {
        let extreme = axis_extreme(predicate);
        // Contract D7.3: the same dense mapping `edge_metadata` / `export_snapshot` will use.
        let index = EdgeIndex::from_solid(self.solid)?;
        let mut matched: Vec<Element> = Vec::new();
        for edge in self.solid.iter_edge() {
            if !self.eval_edge(edge, predicate)? {
                continue;
            }
            let dense = index
                .id_to_u32(edge.id())
                .ok_or_else(|| missing_from_index("edge", edge.id()))?;
            let score = match extreme {
                Some((axis, _)) => projection(edge_midpoint(edge)?, axis)?,
                None => 0.0,
            };
            matched.push(Element {
                index: dense,
                id: edge.id(),
                score,
            });
        }
        Ok(apply_extreme(matched, extreme))
    }

    fn eval_face(&self, face: &Face, predicate: &SemanticPredicateContract) -> Result<bool, String> {
        match predicate {
            SemanticPredicateContract::NormalParallel {
                dir,
                angle_tol_deg,
                bidirectional,
            } => normal_parallel(face, *dir, *angle_tol_deg, *bidirectional),
            // `AxisExtreme` is a global (top-k) predicate: it passes every element here and is
            // applied by `evaluate_faces` over the candidate set, like the analytic backend does.
            SemanticPredicateContract::AxisExtreme { .. } => Ok(true),
            SemanticPredicateContract::WithinSphere { center, radius_mm } => {
                within_sphere(face.center(), *center, *radius_mm)
            }
            SemanticPredicateContract::SurfaceKind(tag) => Ok(surface_matches(face, tag)),
            SemanticPredicateContract::AdjacentToFaces(inner) => self.face_is_adjacent_to(face, inner),
            SemanticPredicateContract::AreaRange { min_mm2, max_mm2 } => area_range(face.area(), *min_mm2, *max_mm2),
            SemanticPredicateContract::And(children) => {
                // No short-circuit: every child is evaluated, so a child `Err` is never swallowed.
                let mut all = true;
                for child in children {
                    if !self.eval_face(face, child)? {
                        all = false;
                    }
                }
                Ok(all)
            }
            SemanticPredicateContract::Or(children) => {
                let mut any = false;
                for child in children {
                    if self.eval_face(face, child)? {
                        any = true;
                    }
                }
                Ok(any)
            }
            SemanticPredicateContract::Not(inner) => Ok(!self.eval_face(face, inner)?),
            // `validate_predicate` rejects these before any element is evaluated; keep an explicit
            // error instead of an implicit `false` in case a future variant slips through.
            other => Err(format!(
                "{} is not defined on {}, so it cannot be evaluated (OCCT semantic selector)",
                predicate_name(other),
                Domain::Faces.contract_name()
            )),
        }
    }

    fn eval_edge(&self, edge: &Edge, predicate: &SemanticPredicateContract) -> Result<bool, String> {
        match predicate {
            SemanticPredicateContract::EdgeConvexity(_) => Err(EDGE_CONVEXITY_UNSUPPORTED.to_string()),
            SemanticPredicateContract::EdgeParallel { axis, angle_tol_deg } => {
                edge_parallel(edge, *axis, *angle_tol_deg)
            }
            SemanticPredicateContract::AxisExtreme { .. } => Ok(true),
            SemanticPredicateContract::WithinSphere { center, radius_mm } => {
                within_sphere(edge_midpoint(edge)?, *center, *radius_mm)
            }
            SemanticPredicateContract::AdjacentToFaces(inner) => self.edge_is_adjacent_to(edge, inner),
            SemanticPredicateContract::And(children) => {
                let mut all = true;
                for child in children {
                    if !self.eval_edge(edge, child)? {
                        all = false;
                    }
                }
                Ok(all)
            }
            SemanticPredicateContract::Or(children) => {
                let mut any = false;
                for child in children {
                    if self.eval_edge(edge, child)? {
                        any = true;
                    }
                }
                Ok(any)
            }
            SemanticPredicateContract::Not(inner) => Ok(!self.eval_edge(edge, inner)?),
            other => Err(format!(
                "{} is not defined on {}, so it cannot be evaluated (OCCT semantic selector)",
                predicate_name(other),
                Domain::Edges.contract_name()
            )),
        }
    }

    /// Face adjacency: the face itself (analytic-backend semantics) or a face sharing an edge with
    /// a target face.
    fn face_is_adjacent_to(&self, face: &Face, inner: &SemanticSelectorContract) -> Result<bool, String> {
        let targets = self.face_targets(inner)?;
        if targets.is_empty() {
            return Ok(false);
        }
        if targets.contains(&face.id()) {
            return Ok(true);
        }
        let index = self.edge_faces.as_ref().ok_or_else(adjacency_index_missing)?;
        for edge in face.iter_edge() {
            let Some(faces) = index.get(&edge.id()) else {
                continue;
            };
            if faces.iter().any(|face_id| targets.contains(face_id)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Edge adjacency: at least one adjacent face is a target face.
    fn edge_is_adjacent_to(&self, edge: &Edge, inner: &SemanticSelectorContract) -> Result<bool, String> {
        let targets = self.face_targets(inner)?;
        if targets.is_empty() {
            return Ok(false);
        }
        let index = self.edge_faces.as_ref().ok_or_else(adjacency_index_missing)?;
        Ok(index
            .get(&edge.id())
            .is_some_and(|faces| faces.iter().any(|face_id| targets.contains(face_id))))
    }

    /// Memoised target-face set of one `AdjacentToFaces` inner selector.
    fn face_targets(&self, inner: &SemanticSelectorContract) -> Result<HashSet<u64>, String> {
        if inner.domain != TopologyDomain::Faces {
            return Err(format!(
                "AdjacentToFaces requires a Faces-domain inner selector (it names the faces to be adjacent to), got TopologyDomain::{:?}",
                inner.domain
            ));
        }
        let key = inner as *const SemanticSelectorContract as usize;
        if let Some(cached) = self.target_cache.borrow().get(&key) {
            return cached.clone();
        }
        let computed = self
            .evaluate(inner)
            .map(|elements| elements.into_iter().map(|element| element.id).collect::<HashSet<u64>>());
        self.target_cache.borrow_mut().insert(key, computed.clone());
        computed
    }
}

const VERTICES_UNSUPPORTED: &str =
    "TopologyDomain::Vertices is not supported by the OCCT backend: cadrum exports no TopoDS_Vertex (contract D7.6), so no topological vertex can be enumerated or identified";

/// Rejects everything that cannot be decided at all — before any element is walked, so an
/// unsupported predicate is an error even on an empty topology.
fn validate_predicate(predicate: &SemanticPredicateContract, domain: Domain) -> Result<(), String> {
    match predicate {
        SemanticPredicateContract::FromFeature { feature_name } => Err(format!(
            "FromFeature is not supported by the OCCT backend: cadrum has no feature provenance (only a face-level [post, src] history), so the feature {feature_name:?} cannot be resolved (contract D7.1)"
        )),
        SemanticPredicateContract::NormalParallel { .. } => {
            require_domain(domain, Domain::Faces, "NormalParallel")
        }
        SemanticPredicateContract::SurfaceKind(_) => require_domain(domain, Domain::Faces, "SurfaceKind"),
        SemanticPredicateContract::AreaRange { .. } => require_domain(domain, Domain::Faces, "AreaRange"),
        SemanticPredicateContract::EdgeParallel { .. } => require_domain(domain, Domain::Edges, "EdgeParallel"),
        SemanticPredicateContract::EdgeConvexity(_) => {
            if domain == Domain::Edges {
                Err(EDGE_CONVEXITY_UNSUPPORTED.to_string())
            } else {
                require_domain(domain, Domain::Edges, "EdgeConvexity")
            }
        }
        SemanticPredicateContract::AxisExtreme { .. } | SemanticPredicateContract::WithinSphere { .. } => Ok(()),
        SemanticPredicateContract::AdjacentToFaces(inner) => {
            if inner.domain != TopologyDomain::Faces {
                return Err(format!(
                    "AdjacentToFaces requires a Faces-domain inner selector (it names the faces to be adjacent to), got TopologyDomain::{:?}",
                    inner.domain
                ));
            }
            validate_predicate(&inner.predicate, Domain::Faces)
        }
        SemanticPredicateContract::And(children) | SemanticPredicateContract::Or(children) => {
            for child in children {
                validate_predicate(child, domain)?;
            }
            Ok(())
        }
        SemanticPredicateContract::Not(inner) => validate_predicate(inner, domain),
    }
}

fn require_domain(actual: Domain, expected: Domain, predicate: &str) -> Result<(), String> {
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "{predicate} is not defined on {} (only on {}), so it is an error rather than an empty selection (OCCT semantic selector)",
            actual.contract_name(),
            expected.contract_name()
        ))
    }
}

fn predicate_name(predicate: &SemanticPredicateContract) -> &'static str {
    match predicate {
        SemanticPredicateContract::NormalParallel { .. } => "NormalParallel",
        SemanticPredicateContract::AxisExtreme { .. } => "AxisExtreme",
        SemanticPredicateContract::WithinSphere { .. } => "WithinSphere",
        SemanticPredicateContract::SurfaceKind(_) => "SurfaceKind",
        SemanticPredicateContract::EdgeConvexity(_) => "EdgeConvexity",
        SemanticPredicateContract::EdgeParallel { .. } => "EdgeParallel",
        SemanticPredicateContract::FromFeature { .. } => "FromFeature",
        SemanticPredicateContract::AdjacentToFaces(_) => "AdjacentToFaces",
        SemanticPredicateContract::AreaRange { .. } => "AreaRange",
        SemanticPredicateContract::And(_) => "And",
        SemanticPredicateContract::Or(_) => "Or",
        SemanticPredicateContract::Not(_) => "Not",
    }
}

// ============================================================================
// Leaf predicates
// ============================================================================

fn normal_parallel(face: &Face, dir: [f64; 3], angle_tol_deg: f64, bidirectional: bool) -> Result<bool, String> {
    let direction = unit_vector(dir, "NormalParallel: dir")?;
    validate_angle_tolerance(angle_tol_deg, "NormalParallel")?;
    match face.surface().map(|surface| surface.kind) {
        Some(SurfaceKind::Plane) => {}
        Some(kind) => {
            return Err(format!(
                "NormalParallel: face {} is curved ({kind:?}); its outward normal varies over the face, so a single face normal is undefined (contract D7.4) — the OCCT backend only decides this predicate on planar faces",
                face.id()
            ))
        }
        None => {
            return Err(format!(
                "NormalParallel: face {} is a free-form surface (no analytic `Surface`), so a single face normal is undefined (contract D7.4)",
                face.id()
            ))
        }
    }
    // `Face::project` is the only normal API cadrum has; on a planar face the normal is constant,
    // so sampling it at the (possibly off-face) centroid is exact.
    let (_, normal) = face.project(face.center());
    if !normal.is_finite() || normal.length() <= MIN_DIRECTION_LENGTH {
        return Err(format!(
            "NormalParallel: face {} reports a zero or non-finite normal at its centroid, so parallelity cannot be decided",
            face.id()
        ));
    }
    let angle = angle_between_deg(normal, direction, bidirectional);
    Ok(angle <= angle_tol_deg)
}

fn edge_parallel(edge: &Edge, axis: [f64; 3], angle_tol_deg: f64) -> Result<bool, String> {
    let direction = unit_vector(axis, "EdgeParallel: axis")?;
    validate_angle_tolerance(angle_tol_deg, "EdgeParallel")?;
    let edge_direction = straight_edge_direction(edge)?;
    // The contract has no `bidirectional` flag for `EdgeParallel`; the analytic backend compares
    // `|tangent . axis|`, i.e. it is bidirectional by definition. Keep that.
    let angle = angle_between_deg(edge_direction, direction, true);
    Ok(angle <= angle_tol_deg)
}

fn within_sphere(point: DVec3, center: [f64; 3], radius_mm: f64) -> Result<bool, String> {
    if !point.is_finite() {
        return Err(format!(
            "WithinSphere: the representative point {point:?} is not finite, so the distance cannot be decided"
        ));
    }
    let center = DVec3::new(center[0], center[1], center[2]);
    if !center.is_finite() {
        return Err("WithinSphere: center must be finite".to_string());
    }
    if !radius_mm.is_finite() {
        return Err(format!("WithinSphere: radius_mm must be finite, got {radius_mm}"));
    }
    // A negative radius is an empty ball, which is well defined: nothing matches.
    Ok((point - center).length() <= radius_mm)
}

fn area_range(area_mm2: f64, min_mm2: f64, max_mm2: f64) -> Result<bool, String> {
    if !area_mm2.is_finite() {
        return Err(format!(
            "AreaRange: the face area is not finite ({area_mm2}), so the range cannot be decided"
        ));
    }
    if !min_mm2.is_finite() || !max_mm2.is_finite() {
        return Err(format!("AreaRange: bounds must be finite, got [{min_mm2}, {max_mm2}]"));
    }
    // Inclusive on both ends, like the analytic backend; `min > max` is an empty interval.
    Ok(min_mm2 <= area_mm2 && area_mm2 <= max_mm2)
}

fn surface_matches(face: &Face, tag: &SurfaceTypeTag) -> bool {
    *tag == SurfaceTypeTag::Any || surface_tag(face) == *tag
}

fn surface_tag(face: &Face) -> SurfaceTypeTag {
    let Some(surface) = face.surface() else {
        // `None` is cadrum's bucket for non-analytic faces (B-spline/Bezier/offset), contract
        // D7 and `CADRUM_API_SURVEY.md` §1.5.
        return SurfaceTypeTag::NurbsFreeform;
    };
    match surface.kind {
        SurfaceKind::Plane => SurfaceTypeTag::Plane,
        SurfaceKind::Cylinder { .. } => SurfaceTypeTag::Cylinder,
        SurfaceKind::Cone { .. } => SurfaceTypeTag::Cone,
        SurfaceKind::Sphere { .. } => SurfaceTypeTag::Sphere,
        SurfaceKind::Torus { .. } => SurfaceTypeTag::Torus,
    }
}

// ============================================================================
// Geometry helpers
// ============================================================================

fn unit_vector(raw: [f64; 3], what: &str) -> Result<DVec3, String> {
    let vector = DVec3::new(raw[0], raw[1], raw[2]);
    if !vector.is_finite() {
        return Err(format!("{what} must be finite, got {raw:?}"));
    }
    if vector.length() <= MIN_DIRECTION_LENGTH {
        return Err(format!("{what} must be non-zero, got {raw:?}"));
    }
    Ok(vector.normalize())
}

fn validate_angle_tolerance(angle_tol_deg: f64, predicate: &str) -> Result<(), String> {
    if !angle_tol_deg.is_finite() || angle_tol_deg < 0.0 {
        return Err(format!(
            "{predicate}: angle_tol_deg must be finite and >= 0, got {angle_tol_deg}"
        ));
    }
    Ok(())
}

fn angle_between_deg(left: DVec3, right: DVec3, bidirectional: bool) -> f64 {
    let dot = left.dot(right);
    let aligned = if bidirectional { dot.abs() } else { dot };
    aligned.clamp(-1.0, 1.0).acos().to_degrees()
}

/// Arc-length midpoint of the edge's tessellated polyline.
///
/// For a straight edge this is exactly the endpoint average (which is the analytic backend's
/// midpoint); for a curved edge it is a point *on* the curve instead of the chord midpoint.
fn edge_midpoint(edge: &Edge) -> Result<DVec3, String> {
    let points = edge.approximation_segments(Tessellation::default());
    if points.len() < 2 {
        let (start, end) = (edge.start_point(), edge.end_point());
        if start.is_finite() && end.is_finite() {
            return Ok((start + end) * 0.5);
        }
        return Err(format!(
            "cannot locate the midpoint of edge {}: its curve produced no usable sampling",
            edge.id()
        ));
    }
    let mut total = 0.0_f64;
    for pair in points.windows(2) {
        total += (pair[1] - pair[0]).length();
    }
    if !total.is_finite() || total <= 0.0 {
        return Err(format!(
            "cannot locate the midpoint of edge {}: its sampling has zero length",
            edge.id()
        ));
    }
    let half = total * 0.5;
    let mut walked = 0.0_f64;
    for pair in points.windows(2) {
        let segment = (pair[1] - pair[0]).length();
        if segment > 0.0 && walked + segment >= half {
            let fraction = (half - walked) / segment;
            return Ok(pair[0] + (pair[1] - pair[0]) * fraction);
        }
        walked += segment;
    }
    points
        .last()
        .copied()
        .ok_or_else(|| format!("cannot locate the midpoint of edge {}", edge.id()))
}

/// Returns the unit direction of a **straight** edge, or an `Err` explaining why the edge has no
/// single direction (contract D7.7: a circular/curved edge must not answer `false`).
fn straight_edge_direction(edge: &Edge) -> Result<DVec3, String> {
    let (start, end) = (edge.start_point(), edge.end_point());
    if !start.is_finite() || !end.is_finite() {
        return Err(format!("EdgeParallel: edge {} has non-finite endpoints", edge.id()));
    }
    let chord = end - start;
    let chord_length = chord.length();
    if chord_length <= MIN_EDGE_LENGTH_MM {
        return Err(format!(
            "EdgeParallel: edge {} is closed or degenerate (its endpoints coincide) — a full circular edge is curved and has no single direction (contract D7.7)",
            edge.id()
        ));
    }
    let chord = chord / chord_length;
    let start_tangent = edge.start_tangent();
    let end_tangent = edge.end_tangent();
    if !start_tangent.is_finite()
        || !end_tangent.is_finite()
        || start_tangent.length() <= MIN_DIRECTION_LENGTH
        || end_tangent.length() <= MIN_DIRECTION_LENGTH
    {
        return Err(format!(
            "EdgeParallel: edge {} has a zero or non-finite tangent, so its direction is undefined (contract D7.7)",
            edge.id()
        ));
    }
    for (label, tangent) in [("start", start_tangent), ("end", end_tangent)] {
        if tangent.normalize().cross(chord).length() > COLLINEAR_TOL {
            return Err(format!(
                "EdgeParallel: edge {} is curved (its {label} tangent is not collinear with its chord), so it has no single direction (contract D7.7)",
                edge.id()
            ));
        }
    }
    // The endpoint tangents alone cannot separate a line from an S-shaped curve: sample the curve
    // and require every segment to run along the chord.
    let points = edge.approximation_segments(Tessellation::default());
    if points.len() < 2 {
        return Err(format!(
            "EdgeParallel: edge {} produced no usable curve sampling, so it cannot be shown to be a straight line",
            edge.id()
        ));
    }
    for pair in points.windows(2) {
        let segment = pair[1] - pair[0];
        let length = segment.length();
        if length <= MIN_DIRECTION_LENGTH {
            continue;
        }
        if (segment / length).cross(chord).length() > COLLINEAR_TOL {
            return Err(format!(
                "EdgeParallel: edge {} is curved (a sampled segment turns away from its chord), so it has no single direction (contract D7.7)",
                edge.id()
            ));
        }
    }
    Ok(chord)
}

/// `AxisExtreme` is a top-k predicate over the whole candidate set.
///
/// The analytic backend hoists it the same way (`find_axis_extreme`, which only descends through
/// `And`): the per-element evaluation treats it as "pass" and the collected candidates are sorted
/// and truncated. Descending only through `And` keeps the two backends' sets identical.
fn axis_extreme(predicate: &SemanticPredicateContract) -> Option<([f64; 3], usize)> {
    match predicate {
        SemanticPredicateContract::AxisExtreme { axis, top_k } => Some((*axis, *top_k)),
        SemanticPredicateContract::And(children) => children.iter().find_map(axis_extreme),
        _ => None,
    }
}

fn projection(point: DVec3, axis: [f64; 3]) -> Result<f64, String> {
    let unit = unit_vector(axis, "AxisExtreme: axis")?;
    if !point.is_finite() {
        return Err(format!(
            "AxisExtreme: the representative point {point:?} is not finite, so its projection cannot be decided"
        ));
    }
    Ok(point.dot(unit))
}

fn apply_extreme(mut matched: Vec<Element>, extreme: Option<([f64; 3], usize)>) -> Vec<Element> {
    if let Some((_, top_k)) = extreme {
        // Greatest score first; equal scores fall back to the ascending dense id so the result is
        // stable on symmetric parts (`CADRUM_API_SURVEY.md` §3.1 explicitly asks for an id
        // tie-break). The analytic backend breaks ties by area/length instead — documented
        // difference in the module docs.
        matched.sort_by(|left, right| {
            right
                .score
                .partial_cmp(&left.score)
                .unwrap_or(Ordering::Equal)
                .then_with(|| left.index.cmp(&right.index))
        });
        matched.truncate(top_k);
    }
    matched
}

// ============================================================================
// Adjacency index
// ============================================================================

fn needs_face_adjacency(predicate: &SemanticPredicateContract) -> bool {
    match predicate {
        SemanticPredicateContract::AdjacentToFaces(_) => true,
        SemanticPredicateContract::And(children) | SemanticPredicateContract::Or(children) => {
            children.iter().any(needs_face_adjacency)
        }
        SemanticPredicateContract::Not(inner) => needs_face_adjacency(inner),
        _ => false,
    }
}

/// Reverse edge→face index from `Face::iter_edge()` — the only face→edge direction cadrum exposes
/// (`CADRUM_API_SURVEY.md` §3.3(a)). Seam/degenerate edges end up with a single face; that does not
/// matter here (only `EdgeConvexity` would care, and it is not implemented).
fn build_edge_faces(solid: &Solid) -> HashMap<u64, Vec<u64>> {
    let mut index: HashMap<u64, Vec<u64>> = HashMap::new();
    for face in solid.iter_face() {
        let face_id = face.id();
        for edge in face.iter_edge() {
            let faces = index.entry(edge.id()).or_default();
            if !faces.contains(&face_id) {
                faces.push(face_id);
            }
        }
    }
    index
}

fn adjacency_index_missing() -> String {
    "internal error: the face-edge adjacency index was not built for a selector that needs it".to_string()
}

fn missing_from_index(element: &str, id: u64) -> String {
    format!(
        "internal error: {element} {id} is missing from T1's dense topology index; the solid changed during selector evaluation (contract D7.3)"
    )
}
