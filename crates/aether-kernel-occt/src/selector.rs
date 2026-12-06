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
//! # Variant mapping (12 variants, 11 implemented; `FromFeature` and the `Vertices` domain are `Err`)
//!
//! | `SemanticPredicateContract` | OCCT property | Result |
//! |---|---|---|
//! | `NormalParallel` | `Face::project(Face::center()).1` (outward normal), only when `Face::surface()` is `Plane` | decidable; **Err** on a curved/free-form face (a single face normal does not exist, contract D7.4) |
//! | `AxisExtreme` | post-filter over the candidate set, score = representative point projected on the axis (face: `Face::center()`, edge: polyline midpoint) | decidable; `top_k` greatest scores, ties broken by **face area / edge length descending**, then ascending dense id — the same tie-break the analytic backend uses, so the two top-k sets agree (WP-K1, register A10). `top_k = 0` is the DSL's **extreme-set sentinel** (WP-K2): keep every element tied with the maximum score, so `faces(axis_max(+Z))` is the one top face of a bored plate instead of the top face + three side faces |
//! | `WithinSphere` | distance from the representative point (face: `Face::center()`, edge: midpoint) to the centre | decidable; a non-finite centre or a **non-positive** radius is a caller error (WP-K2 alignment with the analytic backend: a zero/negative ball would silently select nothing) |
//! | `WithinBox` | representative-point containment in the closed axis-aligned box `min <= p <= max` (face: `Face::center()`, edge: midpoint) | decidable; contract v3.3 (Lead D-025, additive): all six bounds finite and `min[i] <= max[i]` on every axis, otherwise **Err** (an inverted/non-finite box would silently select nothing); same containment table as the analytic backend |
//! | `SurfaceKind` | `Face::surface()`; `None` maps to `NurbsFreeform`; `Any` does not filter | decidable |
//! | `EdgeConvexity` | two adjacent faces' outward normals at the edge midpoint, then the two-sided `Solid::contains` probe below | decidable: both probes outside → `Convex`, both inside → `Concave`, equal normals → `SmoothTangent`; a **seam/boundary edge (exactly one adjacent face) is classified `SmoothTangent`** (matching the analytic backend, errata #7); **Err** for a non-manifold edge, a degenerate normal, or probes that disagree | contract D7.5 decision (b); recipe and ε formula in the next section |
//! | `EdgeParallel` | edge straightness class from the chord, endpoint tangents and the tessellated samples, then the frozen D7.7/v3 decision table; the angle is compared **bidirectionally** like the analytic backend | decidable: `Ok(angle <= tol)` on a straight edge, **`Ok(false)`** on a valid curved edge (closed rim / arc / spline), **`Err`** only on a degenerate (zero-length / zero-tangent) edge — contract D7.7/v3 |
//! | `FromFeature` | — | **Err**, always: cadrum has no feature provenance (contract D7.1) |
//! | `AdjacentToFaces` | face→edge via `Face::iter_edge()`, edge→face via a reverse index | decidable; the inner selector must be `Faces`-domain |
//! | `AreaRange` | `Face::area()` | decidable on faces; **Err** on edges (edges have no area) |
//! | `And` / `Or` / `Not` | recursive; all children are evaluated, so a child `Err` always aborts the query | decidable |
//! | `TopologyDomain::Vertices` | — | **Err** for the whole domain: cadrum exports no `TopoDS_Vertex` (contract D7.6) |
//!
//! # Design rules that the tests pin down
//!
//! 1. **"Undecidable" is `Err`, never `false` and never "selected nothing".** A *decidable* answer is
//!    a different thing: `EdgeParallel` on a valid curved edge is decidably `false` — "this edge is
//!    not a straight line parallel to the axis" — so it returns `Ok(false)` (contract D7.7/v3,
//!    which supersedes the v2 sentence that made one closed rim abort a whole query). Only invalid
//!    geometry (a zero-length / zero-tangent edge) keeps the `Err` escape hatch, because silently
//!    dropping it would hide a modelling defect.
//! 2. **A predicate on a domain it is not defined on is an `Err`.** The analytic backend currently
//!    answers `false` (faces) / `true` (vertices) there; here it is reported as a caller error.
//! 3. **Combinators do not short-circuit.** `And`/`Or` evaluate every child, so an `Err` inside a
//!    combinator is never swallowed into a boolean (task requirement).
//! 4. **`EdgeConvexity` is derived from a two-sided `contains` probe** — decision (b) of contract
//!    D7.5, and it is what the DSL's default `fillet`/`chamfer` selector needs
//!    (`EdgeConvexity(Convex)` in `aether-lang`), so returning `Err` for it would silently push
//!    every default fillet back to the faceted analytic backend (contract D16).
//!    cadrum has no dihedral-angle query, so the sign is measured with two point-in-solid probes
//!    placed perpendicular to the *void-wedge bisector* (details below). A **seam/boundary edge
//!    (exactly one adjacent face) is classified `SmoothTangent`** without probing — that is the
//!    analytic backend's own convention (`crates/aether-kernel/src/brep.rs:829`) and keeps the two
//!    backends consistent (errata #7). A non-manifold edge (0 or ≥3 faces), a degenerate normal,
//!    a dihedral angle too shallow for the probe offset, or probes that disagree are still an
//!    `Err` — never a guess.
//!
//! # `EdgeConvexity`: the two-sided `contains` probe (contract D7.5 (b))
//!
//! Cross-section perpendicular to the edge at its midpoint `m`; `n1`, `n2` are the two adjacent
//! faces' **outward** normals (`Face::project(m).1`). Both are unit and ⟂ the edge direction.
//!
//! * `normalize(n1 + n2)` always bisects the **void** wedge: for material angle θ, the outward
//!   normals sit at −90° and θ+90°, so their sum points at θ/2+180°, the middle of the void wedge
//!   (θ…360°).
//! * `d = normalize(n1 − n2)` is ⟂ `(n1 + n2)` (because `|n1|=|n2|`), i.e. **±90° from the void
//!   bisector**. So the two probe rays `m ± ε·d` go into the two sectors adjacent to the void
//!   wedge: they are in the **material** iff the void wedge is narrower than 180°, i.e. iff the
//!   material angle θ > 180° (concave).
//!
//! | edge | `contains(m + ε·d)` | `contains(m − ε·d)` | verdict |
//! |---|---|---|---|
//! | convex (θ < 180°) | false | false | `Convex` |
//! | concave/reflex (θ > 180°) | true | true | `Concave` |
//! | any mixture (numerically undecidable) | — | — | **Err** |
//!
//! Sanity check on the two 90° cross-sections (the same arithmetic as `CADRUM_API_SURVEY.md`
//! §3.3, but with `n1 − n2` instead of `n1 + n2`, which is the vector that is *not* the void
//! bisector):
//!
//! * convex 90° (box edge, material `x>0 ∧ y>0`): `n1=−x, n2=−y`,
//!   `d=normalize(−x+y)`; the probes land at `(−ε,+ε)` and `(+ε,−ε)` — both quadrants are void →
//!   `false/false` → `Convex`.
//! * concave 270° (L-shape inner corner, material `x≥0 ∨ y≥0`): `n1=−y, n2=−x`,
//!   `d=normalize(y−x)`; the probes land at `(+ε,−ε)` and `(−ε,+ε)` — both are material
//!   (`x>0 ∨ y>0`) → `true/true` → `Concave`.
//!
//! **Probe offset ε** (the trait has no ε parameter, so it is derived internally from the local
//! size and documented here):
//!
//! ```text
//! edge_extent  = diagonal of the bbox of Edge::approximation_segments(Tessellation::default())
//! scale        = min(edge_extent, sqrt(min adjacent Face::area()))
//! ε            = (1e-3 * scale).clamp(1e-5, 1e-2)          [mm]
//! clearance    = ε * |n1 − n2| / 2                          (distance of each probe from its face plane)
//! require clearance > 1e-6 mm  (10× Precision::Confusion() = 1e-7), else Err
//! ```
//!
//! The lower clamp keeps `ε` ≥ 100× the OCCT classification tolerance; the upper clamp keeps the
//! probe local on large parts. **Smooth/tangent edges** (`|n1−n2| ≤ 1e-9` or `n1·n2 > 1−1e-9`) are
//! reported as `SmoothTangent` without probing (`d` would be degenerate). **Seam edges** and
//! **boundary/open edges** (one adjacent face) are classified `SmoothTangent` as well — convexity is
//! not defined there, and the analytic backend stores exactly those edges as `SmoothTangent`
//! (errata #7), so `Convex`/`Concave` simply do not select them. A non-manifold edge (≥3 faces) is
//! still `Err`. Known resolution limit: on extremely thin walls a
//! probe can cross the wall, so the probe is only authoritative for parts whose wall thickness is
//! well above `ε`; such parts are outside this fixture's resolution and the kernel does not pretend
//! otherwise (the same `ε` scale is documented in `T4.log`).
//!
//! # Differences from the analytic backend (documented, deliberate)
//!
//! * **`AxisExtreme`**: the analytic backend evaluates it per element as `Ok(true)` and then
//!   post-filters the collected candidates (`aether-kernel/src/selector.rs`); this module does the
//!   same post-filter **and the same tie-break**: equal projection scores (within `1e-3`) are broken
//!   by face area / edge length descending, exactly like the analytic backend, so
//!   `faces(axis_max(+Z)) top_k = 2..5` selects the same faces on both backends (WP-K1, register
//!   A10 — this used to be an ascending-dense-id tie-break, which selected a different face set).
//!   Only perfectly symmetric duplicates (same score *and* same area/length) fall back to the
//!   ascending dense `u32` id here, so the result stays deterministic without depending on
//!   tessellation (`CADRUM_API_SURVEY.md` §3.1); on a symmetric part those duplicates are
//!   geometrically interchangeable.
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
//! * **Input validation**: a zero-length direction/axis, a non-finite centre/radius/area bound, a
//!   non-positive `WithinSphere` radius or a negative angle tolerance is an `Err` here. WP-K1 aligned
//!   the analytic backend for `EdgeParallel` / `NormalParallel` (a zero axis/dir/normal is a caller
//!   error there too now); WP-K2 aligned `WithinSphere`'s non-positive radius (both backends reject
//!   it) and the `AxisExtreme` extreme-set sentinel. The remaining permissive answers of the
//!   analytic backend for the other predicates are still deliberate differences, not behaviour to
//!   copy.
//!
//! # Representative points and tolerances
//!
//! * Face representative point: `Face::center()` (area-weighted centroid, contract D9.2 — it may
//!   fall outside a concave face; that is the documented convention).
//! * Edge representative point: the arc-length midpoint of `Edge::approximation_segments(
//!   Tessellation::default())`, **snapped onto the true curve with `Edge::project`** (the polyline's
//!   chord midpoint can lie ~0.1 mm inside the material on a curved edge, which would break the
//!   convexity probe); falls back to the endpoint average only if tessellation yields fewer than two
//!   points.
//! * "Is this edge a straight line?" (`EdgeParallel` class): a sampled segment or endpoint tangent
//!   within `1e-9` (sin of the angle) of the chord is treated as collinear. A curve whose total turn
//!   is below that is indistinguishable from a line at the precision OCCT reports tangents in.
//!   `EdgeStraightness::Degenerate` is decided first from the tessellated curve length / the end
//!   tangents, so a collapsed edge (sphere pole, cone apex) is never reported as merely curved.
//! * `angle_tol_deg` comparisons are inclusive (`angle <= angle_tol_deg`), like the analytic
//!   backend; the D7.7/v3 class is decided **before** the angle, so a curved edge does not become an
//!   `Err` just because the caller's tolerance is out of range.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use aether_contracts::{
    evaluate_edge_parallel, EdgeConvexityTag, EdgeStraightness, SemanticPredicateContract, SemanticSelectorContract,
    SurfaceTypeTag, TopologyDomain,
};
use cadrum::{DVec3, Edge, Face, Solid, SurfaceKind, Tessellation};

use crate::topology::{EdgeIndex, FaceIndex};
use crate::OcctKernel;

/// Sin-of-angle tolerance used to decide whether an edge is a straight line.
const COLLINEAR_TOL: f64 = 1e-9;
/// Below this length an edge is treated as degenerate (closed or collapsed).
const MIN_EDGE_LENGTH_MM: f64 = 1e-9;
/// Non-zero tolerance for direction vectors from the contract.
const MIN_DIRECTION_LENGTH: f64 = 1e-12;
/// Absolute projection-score difference below which two `AxisExtreme` scores count as a tie. Equal
/// to the analytic backend's `1e-3` threshold, so both backends break the same ties by size.
const AXIS_EXTREME_SCORE_TIE_TOL: f64 = 1e-3;

// --- EdgeConvexity two-sided `contains` probe (contract D7.5 decision (b)) -------------------
/// Two outer normals closer than this (either `|n1-n2|` or `1-n1·n2`) are treated as tangent.
const SMOOTH_NORMAL_TOL: f64 = 1e-9;
/// `ε = (PROBE_EPS_RELATIVE * scale).clamp(PROBE_EPS_MIN, PROBE_EPS_MAX)`; the lower clamp keeps the
/// probe ≥100× `Precision::Confusion()` (1e-7 mm), the upper keeps it local on large parts.
const PROBE_EPS_RELATIVE: f64 = 1e-3;
const PROBE_EPS_MIN: f64 = 1e-5;
const PROBE_EPS_MAX: f64 = 1e-2;
/// Minimum distance of a probe point from the adjacent face planes (10× `Precision::Confusion()`).
const PROBE_CLEARANCE_MIN: f64 = 1e-6;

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

/// Diagnostic view of the two-sided `Solid::contains` probe behind `EdgeConvexity` (contract D7.5
/// decision (b)).
///
/// The kernel evaluates the predicate with this same probe; the type exists so tests and logs can
/// report the **raw** probe values (`ε`, both booleans, the normals) instead of only the verdict.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeConvexityProbe {
    /// Measured classification. `None` means the two probes disagree, which the selector turns into
    /// an `Err`; `Some(SmoothTangent)` means the edge has equal adjacent normals and was not probed.
    pub measured: Option<EdgeConvexityTag>,
    /// Edge midpoint used as the probe origin, in mm.
    pub midpoint_mm: [f64; 3],
    /// First adjacent face's outward normal at the midpoint (unit).
    pub first_normal: [f64; 3],
    /// Second adjacent face's outward normal at the midpoint (unit).
    pub second_normal: [f64; 3],
    /// `normalize(n1 - n2)`; the zero vector on a smooth edge (no probe).
    pub probe_direction: [f64; 3],
    /// Adaptive probe offset ε in mm; `0.0` on a smooth edge (no probe).
    pub epsilon_mm: f64,
    /// `Solid::contains(midpoint + ε·direction)`; `None` on a smooth edge (no probe).
    pub plus_inside: Option<bool>,
    /// `Solid::contains(midpoint − ε·direction)`; `None` on a smooth edge (no probe).
    pub minus_inside: Option<bool>,
}

/// Runs the `EdgeConvexity` two-sided probe on one edge of `solid` and returns its raw inputs.
///
/// This is a **diagnostic** entry point (tests and evidence logs); the trait path is
/// `query_selector`. `edge_id` is an `Edge::id()` of this exact `solid` instance (contract D7.2 —
/// ids are instance-local and a released address may be reused).
///
/// Errors exactly like the predicate does: `Err` for an unknown edge id, a non-manifold edge (0 or
/// ≥3 adjacent faces), a degenerate normal, a dihedral angle too shallow for the probe offset, or an
/// edge whose two probes disagree (`probe.measured == None` is returned, not an error, so callers
/// can log it). A seam/boundary edge (exactly one adjacent face) is **not** an error here: the probe
/// reports it as `SmoothTangent`, matching the selector's classification (errata #7).
pub fn probe_edge_convexity(solid: &Solid, edge_id: u64) -> Result<EdgeConvexityProbe, String> {
    let adjacency = Adjacency::build(solid);
    let edge = solid
        .iter_edge()
        .find(|edge| edge.id() == edge_id)
        .ok_or_else(|| {
            format!(
                "probe_edge_convexity: edge {edge_id:#x} is not part of this solid instance (ids are instance-local, contract D7.2)"
            )
        })?;
    probe_edge(solid, &adjacency, edge)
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
    /// Tie-break size for `AxisExtreme` (face area in mm², edge length in mm) — the analytic backend
    /// breaks equal scores by this same quantity, which is what makes the two top-k sets agree
    /// (WP-K1, register A10). `0.0` when the predicate is not an axis extreme.
    size: f64,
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
    adjacency: Option<Adjacency<'a>>,
    target_cache: RefCell<HashMap<usize, Result<HashSet<u64>, String>>>,
}

impl<'a> EvalContext<'a> {
    fn new(solid: &'a Solid, predicate: &SemanticPredicateContract) -> Self {
        // O(F·E); only the adjacency predicates need it.
        let adjacency = needs_adjacency(predicate).then(|| Adjacency::build(solid));
        Self {
            solid,
            adjacency,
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
            let size = if extreme.is_some() { face.area() } else { 0.0 };
            matched.push(Element {
                index: dense,
                id: face.id(),
                score,
                size,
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
            let size = if extreme.is_some() { edge_length(edge) } else { 0.0 };
            matched.push(Element {
                index: dense,
                id: edge.id(),
                score,
                size,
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
            SemanticPredicateContract::WithinBox { min, max } => Ok(within_box(face.center(), *min, *max)),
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
            SemanticPredicateContract::EdgeConvexity(tag) => self.eval_edge_convexity(edge, *tag),
            SemanticPredicateContract::EdgeParallel { axis, angle_tol_deg } => {
                edge_parallel(edge, *axis, *angle_tol_deg)
            }
            SemanticPredicateContract::AxisExtreme { .. } => Ok(true),
            SemanticPredicateContract::WithinSphere { center, radius_mm } => {
                within_sphere(edge_midpoint(edge)?, *center, *radius_mm)
            }
            SemanticPredicateContract::WithinBox { min, max } => Ok(within_box(edge_midpoint(edge)?, *min, *max)),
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
        let adjacency = self.adjacency.as_ref().ok_or_else(adjacency_index_missing)?;
        for edge in face.iter_edge() {
            for &index in adjacency.faces_of_edge(edge.id()) {
                if targets.contains(&adjacency.face(index).id()) {
                    return Ok(true);
                }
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
        let adjacency = self.adjacency.as_ref().ok_or_else(adjacency_index_missing)?;
        Ok(adjacency
            .faces_of_edge(edge.id())
            .iter()
            .any(|&index| targets.contains(&adjacency.face(index).id())))
    }

    /// `EdgeConvexity`: see the module docs for the two-sided probe and its ε formula.
    ///
    /// `Any` never filters (contract D7: it is the "no constraint" tag) and needs no adjacency, so it
    /// also succeeds on solids with seam edges. `SmoothTangent` also selects seam/boundary edges
    /// (one adjacent face); every other tag needs exactly two adjacent faces (non-manifold → `Err`).
    fn eval_edge_convexity(&self, edge: &Edge, tag: EdgeConvexityTag) -> Result<bool, String> {
        if tag == EdgeConvexityTag::Any {
            return Ok(true);
        }
        let adjacency = self.adjacency.as_ref().ok_or_else(adjacency_index_missing)?;
        // A seam or boundary edge (fewer than two adjacent faces) has no dihedral angle to measure.
        // The **analytic backend already classifies exactly these edges as `SmoothTangent`**
        // (`crates/aether-kernel/src/brep.rs:829` sets `convexity: SmoothTangent`,
        // `dihedral_angle_deg: 180.0` for its single-adjacent-face edges), and so does this crate's
        // own `edge_metadata` channel. Treating them as an *error* instead made any query over a
        // body with a seam fail outright — including the DSL's default fillet selector, which then
        // fell back to the faceted analytic fillet (the very defect Phase 15A exists to remove).
        // Classifying them as smooth keeps the two backends consistent: `Convex`/`Concave` simply
        // do not select a seam edge, while `SmoothTangent` does.
        // (This is errata #7 over contract D7.5 (b), whose "return Err for edges that are not
        // exactly two-face adjacent" conflicts with the analytic backend's existing behaviour and
        // with D9.2's edge-metadata convention. Recorded in docs/PHASE15_HANDOVER.md §12b.)
        let adjacent_faces = adjacency.faces_of_edge(edge.id()).len();
        if adjacent_faces == 1 {
            // A seam/boundary edge: exactly the case the analytic backend stores as
            // `SmoothTangent` (see the comment above), so it is classified the same way here.
            return Ok(tag == EdgeConvexityTag::SmoothTangent);
        }
        if adjacent_faces != 2 {
            // A non-manifold edge (three or more faces, or none at all) has no single dihedral
            // angle and is genuinely undecidable — that stays an error.
            return Err(format!(
                "EdgeConvexity: edge {:#x} is shared by {adjacent_faces} faces; convexity is only defined for a manifold edge with exactly two adjacent faces (contract D7.5)",
                edge.id()
            ));
        }
        if tag == EdgeConvexityTag::SmoothTangent {
            // Only the normal comparison is needed; the probe direction is degenerate on a tangent
            // edge, so do not run it.
            let (_, first, second) = adjacent_face_normals(adjacency, edge)?;
            return Ok(is_smooth(first, second));
        }
        let probe = probe_edge(self.solid, adjacency, edge)?;
        let measured = probe.measured.ok_or_else(|| {
            format!(
                "EdgeConvexity: the two `Solid::contains` probes disagree at edge {:#x} (plus_inside={:?}, minus_inside={:?}); refusing to guess (contract D7.5)",
                edge.id(),
                probe.plus_inside,
                probe.minus_inside
            )
        })?;
        Ok(measured == tag)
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
        SemanticPredicateContract::EdgeConvexity(_) => require_domain(domain, Domain::Edges, "EdgeConvexity"),
        SemanticPredicateContract::AxisExtreme { axis, .. } => {
            // Lead review round (rev-k2): pin the zero / non-finite axis rejection before any
            // element is walked, so the answer does not depend on the topology being non-empty.
            unit_vector(*axis, "AxisExtreme: axis")?;
            Ok(())
        }
        SemanticPredicateContract::WithinSphere { .. } => Ok(()),
        SemanticPredicateContract::WithinBox { min, max } => validate_within_box(min, max),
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
        SemanticPredicateContract::WithinBox { .. } => "WithinBox",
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

/// `EdgeParallel` through the frozen D7.7/v3 decision table: classify the edge first, compare the
/// angle only for a straight edge, and let the contract map the class to `Ok(bool)` / `Err`.
fn edge_parallel(edge: &Edge, axis: [f64; 3], angle_tol_deg: f64) -> Result<bool, String> {
    let direction = unit_vector(axis, "EdgeParallel: axis")?;
    let straightness = classify_edge_straightness(edge)?;
    let bidirectional_angle_deg = match straightness {
        EdgeStraightness::Straight => {
            // The contract has no `bidirectional` flag for `EdgeParallel`; the analytic backend
            // compares `|tangent . axis|`, i.e. it is bidirectional by definition. Keep that.
            angle_between_deg(straight_edge_direction(edge)?, direction, true)
        }
        // A curved / degenerate edge has no single direction; the contract decides on the class and
        // ignores the (meaningless) angle for those classes.
        EdgeStraightness::NonStraight | EdgeStraightness::Degenerate => 0.0,
    };
    evaluate_edge_parallel(straightness, bidirectional_angle_deg, angle_tol_deg)
        .map_err(|error| format!("EdgeParallel: edge {}: {error}", edge.id()))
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
    // WP-K2 semantic alignment with the analytic backend: a zero/negative radius is a **caller
    // error**, not "an empty ball". A ball that selects nothing would make a model's local
    // fillet/shell silently do nothing while reporting success (register S10).
    if radius_mm <= 0.0 {
        return Err(format!(
            "WithinSphere: radius_mm must be a finite positive length, got {radius_mm}; a \
             zero/negative ball selects nothing, so accepting it would silently make the selector \
             a no-op (register S10)"
        ));
    }
    Ok((point - center).length() <= radius_mm)
}

/// Closed-box containment of a representative point (contract v3.3 / Lead D-025): `min <= p <= max`
/// on every axis, bounds inclusive. Parameter validity is checked once by
/// [`validate_within_box`] before any element is walked, so this is a pure comparison.
fn within_box(point: DVec3, min: [f64; 3], max: [f64; 3]) -> bool {
    let point = [point.x, point.y, point.z];
    (0..3).all(|axis| point[axis] >= min[axis] && point[axis] <= max[axis])
}

/// Contract v3.3 / D-025 parameter rule: all six bounds finite and `min[i] <= max[i]` on every axis.
/// `min > max` (an inverted box that can never match) and any non-finite bound are caller errors —
/// never an empty selection, because that would silently turn a local selector into a no-op.
fn validate_within_box(min: &[f64; 3], max: &[f64; 3]) -> Result<(), String> {
    if !min.iter().chain(max.iter()).all(|component| component.is_finite()) {
        return Err(format!(
            "WithinBox: bounds must be finite, got min={min:?} max={max:?} (a non-finite box cannot be decided)"
        ));
    }
    for axis in 0..3 {
        if min[axis] > max[axis] {
            return Err(format!(
                "WithinBox: min must be <= max on every axis, got min={min:?} max={max:?} (axis {axis}: {} > {}); an inverted box selects nothing, so accepting it would silently make the selector a no-op (register S10)",
                min[axis], max[axis]
            ));
        }
    }
    Ok(())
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

/// Representative point of an edge: the arc-length midpoint of its tessellated polyline, **snapped
/// onto the true curve** with `Edge::project`.
///
/// The polyline is a chord approximation: on a curved edge its midpoint can lie a hundredth of a
/// millimetre (or more) *inside* the solid, which would put the `EdgeConvexity` probes on the wrong
/// side of the surface. `Edge::project` returns the nearest point on the true curve, so the
/// representative point really is on the edge. For a straight edge the two are identical (and equal
/// to the endpoint average, which is the analytic backend's midpoint).
fn edge_midpoint(edge: &Edge) -> Result<DVec3, String> {
    let candidate = polyline_midpoint(edge)?;
    let (on_curve, _) = edge.project(candidate);
    if !on_curve.is_finite() {
        return Err(format!(
            "cannot locate the midpoint of edge {}: projecting onto the curve gave a non-finite point",
            edge.id()
        ));
    }
    Ok(on_curve)
}

/// Arc-length midpoint of the tessellated polyline (chord approximation of the curve).
fn polyline_midpoint(edge: &Edge) -> Result<DVec3, String> {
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

/// D7.7 (v3) classification of one OCCT edge — the input to the frozen contract decision table.
///
/// * `Straight`: a line segment — non-degenerate chord, and both endpoint tangents and every sampled
///   segment collinear with the chord (sin of the angle `<= COLLINEAR_TOL`).
/// * `NonStraight`: a valid curve with no single direction — a closed circular rim (zero chord,
///   non-zero curve length), an arc/spline (tangent or samples turn away from the chord), or a seam
///   edge whose samples leave the chord. The predicate can decide "not a straight line parallel to
///   the axis", so this class answers `Ok(false)` (contract D7.7/v3; the v2 text made it an `Err`,
///   which let one rim abort a whole selector query — register R05).
/// * `Degenerate`: zero curve length or zero end tangents. OCCT represents a sphere pole or a cone
///   apex as an edge collapsed to a point; that geometry is invalid and has no direction, so the
///   predicate must `Err` instead of silently excluding it (the degenerate row is not revised).
fn classify_edge_straightness(edge: &Edge) -> Result<EdgeStraightness, String> {
    let (start, end) = (edge.start_point(), edge.end_point());
    if !start.is_finite() || !end.is_finite() {
        return Err(format!(
            "EdgeParallel: edge {} has non-finite endpoints, so neither its straightness nor its direction can be decided (contract D7.7/v3)",
            edge.id()
        ));
    }
    let start_tangent = edge.start_tangent();
    let end_tangent = edge.end_tangent();
    let samples = edge.approximation_segments(Tessellation::default());
    let curve_length = polyline_length(&samples);
    if !curve_length.is_finite() {
        return Err(format!(
            "EdgeParallel: edge {} has a non-finite tessellated length, so its straightness cannot be decided (contract D7.7/v3)",
            edge.id()
        ));
    }
    // The degenerate class is decided first: a collapsed edge has no direction *and* is invalid
    // geometry (contract D7.7/v3 keeps the degenerate row as Err).
    if curve_length <= MIN_EDGE_LENGTH_MM
        || !start_tangent.is_finite()
        || !end_tangent.is_finite()
        || start_tangent.length() <= MIN_DIRECTION_LENGTH
        || end_tangent.length() <= MIN_DIRECTION_LENGTH
    {
        return Ok(EdgeStraightness::Degenerate);
    }

    let chord = end - start;
    let chord_length = chord.length();
    if chord_length <= MIN_EDGE_LENGTH_MM {
        // A valid closed curve (full circle / closed spline): non-zero length, zero chord.
        return Ok(EdgeStraightness::NonStraight);
    }
    let chord = chord / chord_length;
    for tangent in [start_tangent, end_tangent] {
        if tangent.normalize().cross(chord).length() > COLLINEAR_TOL {
            return Ok(EdgeStraightness::NonStraight);
        }
    }
    // The endpoint tangents alone cannot separate a line from an S-shaped curve: sample the curve
    // and require every segment to run along the chord.
    if samples.len() < 2 {
        return Err(format!(
            "EdgeParallel: edge {} produced no usable curve sampling, so it cannot be shown to be a straight line (contract D7.7/v3)",
            edge.id()
        ));
    }
    for pair in samples.windows(2) {
        let segment = pair[1] - pair[0];
        let length = segment.length();
        if length <= MIN_DIRECTION_LENGTH {
            continue;
        }
        if (segment / length).cross(chord).length() > COLLINEAR_TOL {
            return Ok(EdgeStraightness::NonStraight);
        }
    }
    Ok(EdgeStraightness::Straight)
}

/// Direction of an edge already classified [`EdgeStraightness::Straight`]: its chord (the sampled
/// segments and the endpoint tangents agree with it to `COLLINEAR_TOL`).
fn straight_edge_direction(edge: &Edge) -> Result<DVec3, String> {
    let (start, end) = (edge.start_point(), edge.end_point());
    let chord = end - start;
    let length = chord.length();
    if !chord.is_finite() || length <= MIN_EDGE_LENGTH_MM {
        return Err(format!(
            "EdgeParallel: internal error: edge {} was classified straight but has no chord direction",
            edge.id()
        ));
    }
    Ok(chord / length)
}

/// Total length of a sampled polyline (mm).
fn polyline_length(points: &[DVec3]) -> f64 {
    points.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum()
}

/// Edge length used as the `AxisExtreme` tie-break, matching the analytic backend's `length_mm`.
fn edge_length(edge: &Edge) -> f64 {
    let samples = edge.approximation_segments(Tessellation::default());
    if samples.len() < 2 {
        let (start, end) = (edge.start_point(), edge.end_point());
        if start.is_finite() && end.is_finite() {
            return (end - start).length();
        }
        return 0.0;
    }
    polyline_length(&samples)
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
        // Greatest score first. Equal scores (within the analytic backend's `1e-3` absolute
        // threshold, replicated here so the two backends agree bit for bit on which elements tie)
        // are broken by **size descending** — face area / edge length, exactly like
        // `aether-kernel/src/selector.rs` — and only then by the ascending dense id, which keeps
        // perfectly symmetric duplicates deterministic (WP-K1, register A10: before this the id
        // tie-break made `faces(axis_max(+Z))` select a different face set here than in the
        // analytic backend).
        matched.sort_by(|left, right| {
            let ordering = if (right.score - left.score).abs() > AXIS_EXTREME_SCORE_TIE_TOL {
                right.score.partial_cmp(&left.score)
            } else {
                right.size.partial_cmp(&left.size)
            };
            ordering
                .unwrap_or(Ordering::Equal)
                .then_with(|| left.index.cmp(&right.index))
        });
        if top_k == 0 {
            // WP-K2 / register A10: `top_k = 0` is the DSL's extreme-set sentinel ("every element
            // tied with the maximum score"), not "keep zero elements". The sorted list starts at
            // the maximum score, so keep the prefix that still ties with it. This matches
            // `aether-kernel/src/selector.rs::apply_extreme` exactly, so `faces(axis_max(+Z))` is
            // one top face on both backends and `edges(convex && axis_max(+Z))` keeps all four
            // tied top edges.
            if let Some(first) = matched.first().copied() {
                matched.retain(|element| (first.score - element.score).abs() <= AXIS_EXTREME_SCORE_TIE_TOL);
            }
        } else {
            matched.truncate(top_k);
        }
    }
    matched
}

// ============================================================================
// Adjacency index (face ↔ edge)
// ============================================================================

/// Face↔edge adjacency built from `Face::iter_edge()` — the only face→edge direction cadrum
/// exposes (`CADRUM_API_SURVEY.md` §3.3(a)).
///
/// `faces` keeps the solid's cached `Face` handles indexable (a `Face` has no `Clone`, so they are
/// borrowed, never copied); `edge_faces` maps an `Edge::id()` to the indices of its adjacent faces.
/// A seam (or otherwise boundary) edge ends up with a single index; `EdgeConvexity` classifies it
/// as `SmoothTangent` (errata #7), so it is never probed.
struct Adjacency<'a> {
    faces: Vec<&'a Face>,
    edge_faces: HashMap<u64, Vec<usize>>,
}

impl<'a> Adjacency<'a> {
    fn build(solid: &'a Solid) -> Self {
        let faces: Vec<&Face> = solid.iter_face().collect();
        let mut edge_faces: HashMap<u64, Vec<usize>> = HashMap::new();
        for (index, face) in faces.iter().enumerate() {
            for edge in face.iter_edge() {
                let adjacent = edge_faces.entry(edge.id()).or_default();
                if !adjacent.contains(&index) {
                    adjacent.push(index);
                }
            }
        }
        Self { faces, edge_faces }
    }

    fn faces_of_edge(&self, edge_id: u64) -> &[usize] {
        match self.edge_faces.get(&edge_id) {
            Some(indices) => indices.as_slice(),
            None => &[],
        }
    }

    fn face(&self, index: usize) -> &'a Face {
        self.faces[index]
    }
}

fn needs_adjacency(predicate: &SemanticPredicateContract) -> bool {
    match predicate {
        SemanticPredicateContract::AdjacentToFaces(_) => true,
        SemanticPredicateContract::EdgeConvexity(tag) => *tag != EdgeConvexityTag::Any,
        SemanticPredicateContract::And(children) | SemanticPredicateContract::Or(children) => {
            children.iter().any(needs_adjacency)
        }
        SemanticPredicateContract::Not(inner) => needs_adjacency(inner),
        _ => false,
    }
}

fn adjacency_index_missing() -> String {
    "internal error: the face-edge adjacency index was not built for a selector that needs it".to_string()
}

// ============================================================================
// EdgeConvexity: two-sided `Solid::contains` probe (contract D7.5 decision (b))
// ============================================================================

fn is_smooth(first: DVec3, second: DVec3) -> bool {
    (first - second).length() <= SMOOTH_NORMAL_TOL || first.dot(second) > 1.0 - SMOOTH_NORMAL_TOL
}

/// Edge midpoint plus the outward normals of its two adjacent faces at that point.
fn adjacent_face_normals(adjacency: &Adjacency<'_>, edge: &Edge) -> Result<(DVec3, DVec3, DVec3), String> {
    let adjacent = adjacency.faces_of_edge(edge.id());
    if adjacent.len() != 2 {
        return Err(format!(
            "EdgeConvexity: edge {:#x} is shared by {} face(s); convexity is only defined for a              manifold edge with exactly two adjacent faces (contract D7.5)",
            edge.id(),
            adjacent.len()
        ));
    }
    let midpoint = edge_midpoint(edge)?;
    let mut normals = [DVec3::ZERO; 2];
    for (slot, &index) in adjacent.iter().enumerate() {
        let face = adjacency.face(index);
        let (_, normal) = face.project(midpoint);
        if !normal.is_finite() || normal.length() <= MIN_DIRECTION_LENGTH {
            return Err(format!(
                "EdgeConvexity: face {:#x} reports a zero or non-finite outward normal at edge {:#x}, so convexity cannot be decided",
                face.id(),
                edge.id()
            ));
        }
        normals[slot] = normal.normalize();
    }
    Ok((midpoint, normals[0], normals[1]))
}

/// Local size for the probe offset: the smaller of the edge's own extent and the characteristic
/// size (`sqrt(area)`) of its adjacent faces.
fn probe_scale(adjacency: &Adjacency<'_>, edge: &Edge) -> Result<f64, String> {
    let mut scale = edge_extent(edge)?;
    for &index in adjacency.faces_of_edge(edge.id()) {
        let area = adjacency.face(index).area();
        if area.is_finite() && area > 0.0 {
            scale = scale.min(area.sqrt());
        }
    }
    if !scale.is_finite() || scale <= 0.0 {
        return Err(format!(
            "EdgeConvexity: edge {:#x} has no finite local size for the probe offset",
            edge.id()
        ));
    }
    Ok(scale)
}

/// Bounding-box diagonal of the edge's tessellated polyline (the chord for a straight edge, the
/// diameter for a circle).
fn edge_extent(edge: &Edge) -> Result<f64, String> {
    let points = edge.approximation_segments(Tessellation::default());
    if points.len() < 2 {
        let (start, end) = (edge.start_point(), edge.end_point());
        if start.is_finite() && end.is_finite() {
            return Ok((end - start).length());
        }
        return Err(format!(
            "EdgeConvexity: edge {:#x} produced no usable sampling, so its local size is unknown",
            edge.id()
        ));
    }
    let mut minimum = points[0];
    let mut maximum = points[0];
    for point in &points {
        minimum = minimum.min(*point);
        maximum = maximum.max(*point);
    }
    Ok((maximum - minimum).length())
}

fn probe_epsilon(scale: f64) -> f64 {
    (PROBE_EPS_RELATIVE * scale).clamp(PROBE_EPS_MIN, PROBE_EPS_MAX)
}

/// Runs the two-sided probe. `measured` is `None` when the two booleans disagree; the caller decides
/// whether that is an error (it is, for the predicate).
fn probe_edge(solid: &Solid, adjacency: &Adjacency<'_>, edge: &Edge) -> Result<EdgeConvexityProbe, String> {
    let (midpoint, first, second) = adjacent_face_normals(adjacency, edge)?;
    let normal_delta = first - second;
    if is_smooth(first, second) {
        return Ok(EdgeConvexityProbe {
            measured: Some(EdgeConvexityTag::SmoothTangent),
            midpoint_mm: midpoint.to_array(),
            first_normal: first.to_array(),
            second_normal: second.to_array(),
            probe_direction: [0.0; 3],
            epsilon_mm: 0.0,
            plus_inside: None,
            minus_inside: None,
        });
    }
    let direction = normal_delta.normalize();
    let epsilon = probe_epsilon(probe_scale(adjacency, edge)?);
    // The probe ray is at angle arcsin(|n1−n2|/2) to each adjacent face plane, so the distance of a
    // probe point from those planes is ε·|n1−n2|/2. Below the classifier tolerance the boolean is
    // meaningless; refuse instead of guessing.
    let clearance = epsilon * normal_delta.length() * 0.5;
    if clearance <= PROBE_CLEARANCE_MIN {
        return Err(format!(
            "EdgeConvexity: the dihedral angle at edge {:#x} is too shallow for the contains probe (clearance {clearance:.3e} mm <= {PROBE_CLEARANCE_MIN:.1e} mm); refusing to guess (contract D7.5)",
            edge.id()
        ));
    }
    let plus_inside = solid.contains(midpoint + direction * epsilon);
    let minus_inside = solid.contains(midpoint - direction * epsilon);
    let measured = match (plus_inside, minus_inside) {
        (false, false) => Some(EdgeConvexityTag::Convex),
        (true, true) => Some(EdgeConvexityTag::Concave),
        _ => None,
    };
    Ok(EdgeConvexityProbe {
        measured,
        midpoint_mm: midpoint.to_array(),
        first_normal: first.to_array(),
        second_normal: second.to_array(),
        probe_direction: direction.to_array(),
        epsilon_mm: epsilon,
        plus_inside: Some(plus_inside),
        minus_inside: Some(minus_inside),
    })
}

fn missing_from_index(element: &str, id: u64) -> String {
    format!(
        "internal error: {element} {id} is missing from T1's dense topology index; the solid changed during selector evaluation (contract D7.3)"
    )
}
