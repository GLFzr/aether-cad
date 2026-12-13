//! WP-20.2 — sketch evaluation, honest contour extraction and the JSON sketch-solve API.
//!
//! This module owns everything between "a `sketch { … }` block was parsed" and "a solid can be
//! built from it":
//!
//! 1. **Evaluation.** Every coordinate / radius / angle is an [`Expr`], folded against the module
//!    environment (`@param` values, design-table overrides), so a sketch is parametric like the rest
//!    of the model. Units are honoured (`1in` is 25.4 mm) and a unit whose physical dimension does
//!    not fit the slot is an explicit error.
//! 2. **Constraint mapping.** The DSL keyword table ([`crate::parser::sketch_constraint_entity_arity`])
//!    is resolved to `aether_math::sketch_solver::SketchConstraint` values positionally. An unknown
//!    entity name, a duplicate name, or an unsupported keyword is an error — never a dropped
//!    constraint.
//! 3. **Solver honesty.** `PlanarSketchSolver::try_solve` is called with the documented budget and
//!    the three failure modes stay **distinct**: [`SketchSolveStatus::OverConstrained`] (the
//!    constraints contradict each other), [`SketchSolveStatus::NotConverged`] (the budget ran out,
//!    nothing proves a conflict) and [`SketchSolveStatus::InvalidInput`] (the sketch itself is
//!    malformed). None of them is ever reported as a converged sketch.
//! 4. **Contour extraction.** Closed loops are recovered from lines **and** arcs (chained by
//!    endpoint coincidence), circles are exact loops, and the loops are nested into
//!    `outer + holes`. A ring section therefore yields an exact annulus instead of its bounding
//!    rectangle. When a partial arc has to be chorded the profile says so (`arc_chord_count`,
//!    `arc_sagitta_mm`); a sketch with no closed contour at all is an error — the audited
//!    "silently extrude a 100 x 80 mm rectangle instead" path is gone.
//! 5. **[`solve_sketch_json`]** — the pure-Rust, allocation-light entry point
//!    `POST /api/sketch/solve` calls (WP-19.1). Request and response shapes are documented on the
//!    function itself.

use std::collections::HashMap;

use aether_math::sketch_solver::{CurveRef, PlanarSketchSolver, SketchConstraint, SketchSolveStatus};

use crate::ast::{Expr, SketchDecl, SketchItemAst};
use crate::evaluator::eval_expr_scalar;

/// Iteration budget the DSL uses for every sketch (the value WP-20.1's solver is documented with).
pub const DEFAULT_MAX_ITERATIONS: usize = 30;
/// Residual tolerance the DSL uses for every sketch, in millimetres.
pub const DEFAULT_TOLERANCE: f64 = 1e-9;
/// Maximum chord sagitta, in millimetres, when a partial arc must be approximated by line segments.
pub const ARC_CHORD_SAGITTA_MM: f64 = 1e-3;
/// Chord sagitta of the **display** polygon of a contour ([`SketchLoop::polygon`]), in millimetres.
/// A circle contour stays analytic in the solid; this only bounds how many vertices the UI payload
/// and any drawing consumer receive.
pub const DRAWING_CHORD_SAGITTA_MM: f64 = 0.05;
/// Two contour endpoints closer than this are the same vertex (a chained loop closes here).
pub const CHAIN_TOLERANCE_MM: f64 = 1e-6;
/// Never chord an arc into more segments than this (bounds the work on a pathological input).
const MAX_ARC_CHORDS: usize = 4096;
/// `2π`, the full turn an arc's sweep is compared against.
const TAU: f64 = std::f64::consts::TAU;

// ============================================================================
// Public data model
// ============================================================================

/// One closed contour of a sketch profile.
#[derive(Debug, Clone, PartialEq)]
pub enum SketchLoop {
    /// A closed polyline (lines and, when present, chorded arcs). The first vertex is **not**
    /// repeated at the end.
    Polygon(Vec<[f64; 2]>),
    /// A circle, kept analytically: this is what makes an extruded ring exactly an annulus.
    Circle { center: [f64; 2], radius: f64 },
}

impl SketchLoop {
    /// Unsigned area in mm².
    pub fn area(&self) -> f64 {
        match self {
            Self::Circle { radius, .. } => std::f64::consts::PI * radius * radius,
            Self::Polygon(points) => polygon_area(points).abs(),
        }
    }

    /// True when `p` is inside the contour (boundary counts as inside within [`CHAIN_TOLERANCE_MM`]).
    pub fn contains(&self, p: [f64; 2]) -> bool {
        match self {
            Self::Circle { center, radius } => distance(*center, p) <= radius + CHAIN_TOLERANCE_MM,
            Self::Polygon(points) => point_in_polygon(p, points),
        }
    }

    /// A point that is strictly inside the contour, used for nesting tests.
    pub fn representative_point(&self) -> Option<[f64; 2]> {
        match self {
            Self::Circle { center, .. } => Some(*center),
            Self::Polygon(points) => {
                let centroid = polygon_centroid(points)?;
                if self.contains(centroid) {
                    return Some(centroid);
                }
                // A concave loop's centroid can sit outside it: fall back to the midpoint of the
                // first edge nudged towards the centroid.
                for pair in points.windows(2) {
                    let mid = [(pair[0][0] + pair[1][0]) * 0.5, (pair[0][1] + pair[1][1]) * 0.5];
                    let probe = [
                        mid[0] + (centroid[0] - mid[0]) * 1e-6,
                        mid[1] + (centroid[1] - mid[1]) * 1e-6,
                    ];
                    if self.contains(probe) {
                        return Some(probe);
                    }
                }
                None
            }
        }
    }

    /// Number of proper crossings between **non-adjacent** edges of this contour.
    ///
    /// A simple closed loop has zero. A bow-tie section (the audited degenerate profile) has one, and
    /// catching it here means the sketch is refused with a 2D diagnostic that names the crossing
    /// instead of being handed to the kernel as a zero-area outline.
    pub fn self_intersections(&self) -> usize {
        let points = self.polygon();
        let n = points.len();
        if n < 4 {
            return 0;
        }
        let mut crossings = 0usize;
        for i in 0..n {
            let a1 = points[i];
            let a2 = points[(i + 1) % n];
            for j in (i + 1)..n {
                // Skip the edge itself and the two edges that share a vertex with it.
                if j == i || (j + 1) % n == i || (i + 1) % n == j {
                    continue;
                }
                let b1 = points[j];
                let b2 = points[(j + 1) % n];
                if segments_intersect(a1, a2, b1, b2) {
                    crossings += 1;
                }
            }
        }
        crossings
    }

    /// True when the two contours cross each other (their boundaries intersect).
    ///
    /// Both contours are compared through their displayed polygons, so a circle/arc boundary is
    /// approximated here with [`DRAWING_CHORD_SAGITTA_MM`]; this is a topology question ("do they
    /// overlap at all"), not a measurement of the resulting solid.
    pub fn intersects(&self, other: &SketchLoop) -> bool {
        let a = self.polygon();
        let b = other.polygon();
        if a.len() < 3 || b.len() < 3 {
            return false;
        }
        for i in 0..a.len() {
            let a1 = a[i];
            let a2 = a[(i + 1) % a.len()];
            for j in 0..b.len() {
                let b1 = b[j];
                let b2 = b[(j + 1) % b.len()];
                if segments_intersect(a1, a2, b1, b2) {
                    return true;
                }
            }
        }
        false
    }

    /// The exact (analytic) form of the contour, or its polyline approximation when it carries arcs.
    pub fn polygon(&self) -> Vec<[f64; 2]> {
        match self {
            Self::Polygon(points) => points.clone(),
            Self::Circle { center, radius } => {
                // At least a triangle, however small the circle is: a display contour with two
                // vertices is not a polygon and would make the nesting tests meaningless.
                let n = chords_for(*radius, TAU, DRAWING_CHORD_SAGITTA_MM).max(3);
                (0..n)
                    .map(|k| {
                        let a = TAU * k as f64 / n as f64;
                        [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
                    })
                    .collect()
            }
        }
    }
}

/// One extrudable sketch section: an outer contour, the holes directly inside it and the accuracy
/// statement of the contour extraction.
#[derive(Debug, Clone, PartialEq)]
pub struct SketchProfile {
    /// The sketch's declared name.
    pub name: String,
    pub outer: SketchLoop,
    pub holes: Vec<SketchLoop>,
    /// How many partial arcs had to be chorded to close a loop (0 = the profile is exact).
    pub arc_chord_count: usize,
    /// Lines/arcs that are neither part of the section nor a closed loop on their own (a symmetry
    /// axis, a centre line). They are reported, never silently treated as a boundary.
    pub open_chain_count: usize,
    /// Holes whose boundary crosses the outer contour. The extruded solid is still exact (the cut is
    /// a boolean difference), but `outer − Σ holes` is then no longer the net area in closed form.
    pub crossing_holes: usize,
    /// Closed contours that lie completely outside the outer contour. Subtracting them removes the
    /// empty set, so they are **reported** rather than treated as a hole: the section is unchanged
    /// and the caller can see that the sketch declared geometry outside its own boundary.
    pub unused_contours: usize,
    /// The chord sagitta those arcs were chorded with, in millimetres (0 = exact).
    pub arc_sagitta_mm: f64,
}

impl SketchProfile {
    /// Signed-out net section area in mm²: outer minus every hole.
    pub fn net_area(&self) -> f64 {
        self.holes.iter().fold(self.outer.area(), |acc, hole| acc - hole.area())
    }

    /// True when every contour is analytic (lines and circles only), so an extrusion is exact.
    pub fn is_exact(&self) -> bool {
        self.arc_chord_count == 0
    }

    /// True when the section is exactly the geometry the sketch wrote: analytic contours and no
    /// geometry left over.
    pub fn is_verbatim(&self) -> bool {
        self.is_exact() && self.open_chain_count == 0 && self.crossing_holes == 0 && self.unused_contours == 0
    }

    /// True when `net_area` is the closed-form area of the section (no hole crosses the outer
    /// contour). When it is false the exact area is a property of the boolean result, not of the
    /// contour description.
    pub fn net_area_is_exact(&self) -> bool {
        self.crossing_holes == 0
    }
}

/// One solved sketch point, with its declared name for round-tripping to the UI.
#[derive(Debug, Clone, PartialEq)]
pub struct SolvedPoint {
    pub name: String,
    pub id: usize,
    pub x: f64,
    pub y: f64,
    pub fixed: bool,
}

/// The full outcome of evaluating one `sketch` block.
#[derive(Debug, Clone)]
pub struct SolvedSketch {
    pub name: String,
    pub status: SketchSolveStatus,
    pub dof: usize,
    pub max_residual: f64,
    pub iterations: usize,
    pub conflicting_constraints: Vec<usize>,
    pub redundant_constraints: Vec<usize>,
    pub points: Vec<SolvedPoint>,
    /// Present whenever the sketch converged **and** has at least one closed contour.
    pub profile: Option<SketchProfile>,
    /// Why `profile` is absent although the sketch converged (an open contour, for example).
    pub profile_error: Option<String>,
}

impl SolvedSketch {
    /// True when the sketch solved and yielded a usable section.
    pub fn is_usable(&self) -> bool {
        matches!(
            self.status,
            SketchSolveStatus::Converged | SketchSolveStatus::UnderConstrained
        ) && self.profile.is_some()
    }
}

// ============================================================================
// Evaluation
// ============================================================================

/// Evaluate one `sketch` block: fold its expressions against `env`, map its constraints, solve it and
/// extract the section.
///
/// The returned [`SolvedSketch`] distinguishes the four solver outcomes; use
/// [`solve_sketches`] when the caller needs the "refuse anything that is not a usable section"
/// policy the evaluator applies.
pub fn solve_sketch_decl(
    decl: &SketchDecl,
    env: &HashMap<String, f64>,
    max_iterations: usize,
    tolerance: f64,
) -> Result<SolvedSketch, String> {
    solve_sketch_items(&decl.name, &decl.items, env, max_iterations, tolerance)
}

/// Evaluate a **length** slot of a sketch (coordinate, radius).
///
/// `eval_expr_scalar` reads a `deg` literal as its raw magnitude (that is the right thing for an angle
/// argument and the wrong thing for a coordinate), so an angular literal in a length slot would become
/// a length. It is refused here instead: the sketch plane is in millimetres.
fn sketch_length(
    sketch: &str,
    entity: &str,
    what: &str,
    expr: &Expr,
    env: &HashMap<String, f64>,
) -> Result<f64, String> {
    if expr_has_angle_unit(expr) {
        return Err(format!(
            "sketch '{sketch}': {what} of '{entity}' is written in an angular unit; sketch \
             coordinates and radii are lengths (mm/cm/m/in)"
        ));
    }
    sketch_scalar(sketch, entity, what, expr, env)
}

/// True when the expression contains a `deg` / `rad` literal anywhere.
fn expr_has_angle_unit(expr: &Expr) -> bool {
    match expr {
        Expr::Number { unit, .. } => {
            matches!(
                unit,
                aether_contracts::PhysicalUnit::Degree | aether_contracts::PhysicalUnit::Radian
            )
        }
        Expr::UnaryNeg(inner, _) => expr_has_angle_unit(inner),
        Expr::Binary { left, right, .. } => expr_has_angle_unit(left) || expr_has_angle_unit(right),
        Expr::VecLit(items, _) => items.iter().any(expr_has_angle_unit),
        _ => false,
    }
}

/// The engine behind [`solve_sketch_decl`], also used by [`solve_sketch_json`].
pub fn solve_sketch_items(
    name: &str,
    items: &[SketchItemAst],
    env: &HashMap<String, f64>,
    max_iterations: usize,
    tolerance: f64,
) -> Result<SolvedSketch, String> {
    if items.is_empty() {
        return Err(format!(
            "sketch '{name}' is empty: a sketch block with no geometry cannot define a section"
        ));
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(format!(
            "sketch '{name}': tolerance must be a finite positive number, got {tolerance}"
        ));
    }

    let mut solver = PlanarSketchSolver::default();
    let mut names = EntityNames::default();
    let mut point_names: Vec<String> = Vec::new();

    for item in items {
        match item {
            SketchItemAst::Point {
                name: pname,
                x,
                y,
                fixed,
                ..
            } => {
                let px = sketch_length(name, pname, "x", x, env)?;
                let py = sketch_length(name, pname, "y", y, env)?;
                let id = solver.add_point(px, py, *fixed);
                names.insert_point(pname, id)?;
                point_names.push(pname.clone());
            }
            SketchItemAst::Line {
                name: lname, p1, p2, ..
            } => {
                let id1 = names.point(p1)?;
                let id2 = names.point(p2)?;
                let id = solver.add_line(id1, id2);
                names.insert_line(lname, id)?;
            }
            SketchItemAst::Circle {
                name: cname,
                center,
                radius,
                fixed_radius,
                ..
            } => {
                let center_id = names.point(center)?;
                let r = sketch_length(name, cname, "radius", radius, env)?;
                if !(r.is_finite() && r > 0.0) {
                    return Err(format!(
                        "sketch '{name}': circle '{cname}' needs a finite positive radius, got {r}"
                    ));
                }
                let id = solver.add_circle(center_id, r, *fixed_radius);
                names.insert_circle(cname, id)?;
            }
            SketchItemAst::Arc {
                name: aname,
                center,
                radius,
                start_angle_deg,
                end_angle_deg,
                fixed_radius,
                ..
            } => {
                let center_id = names.point(center)?;
                let r = sketch_length(name, aname, "radius", radius, env)?;
                if !(r.is_finite() && r > 0.0) {
                    return Err(format!(
                        "sketch '{name}': arc '{aname}' needs a finite positive radius, got {r}"
                    ));
                }
                let a0 = sketch_scalar(name, aname, "start_angle_deg", start_angle_deg, env)?;
                let a1 = sketch_scalar(name, aname, "end_angle_deg", end_angle_deg, env)?;
                let id = solver.add_arc_with_radius_flag(center_id, r, a0.to_radians(), a1.to_radians(), *fixed_radius);
                names.insert_arc(aname, id)?;
            }
            SketchItemAst::Constraint {
                kind,
                args,
                scalar,
                scalar_expr,
                ..
            } => {
                // WP-20.2: the numeric argument is folded against the live environment when it is an
                // expression (`distance(p0, p1, pitch)`), and the parser's constant fold is the
                // fallback. A constraint that needs a value but has none is an error, not a no-op.
                // An `angle` value is angular; every other value-taking constraint is a length, so a
                // `distance(…, 45deg)` cannot slip through as 45 mm.
                let value = match scalar_expr {
                    Some(expr) if kind == "angle" => Some(sketch_scalar(name, kind, "angle_deg", expr, env)?),
                    Some(expr) => Some(sketch_length(name, kind, "value", expr, env)?),
                    None => *scalar,
                };
                let constraint = constraint_from_args(name, kind, args, value, &names)?;
                solver.add_constraint(constraint);
            }
        }
    }

    let solved = solver
        .try_solve(max_iterations, tolerance)
        .map_err(|error| format!("sketch '{name}': malformed input: {error:?}"))?;

    let points = point_names
        .iter()
        .filter_map(|pname| names.points.get(pname).map(|id| (pname.clone(), *id)))
        .map(|(pname, id)| SolvedPoint {
            name: pname,
            id,
            x: solver.points[id].x,
            y: solver.points[id].y,
            fixed: solver.points[id].fixed,
        })
        .collect();

    let mut outcome = SolvedSketch {
        name: name.to_string(),
        status: solved.status,
        dof: solved.dof,
        max_residual: solved.max_residual,
        iterations: solved.iterations,
        conflicting_constraints: solved.conflicting_constraints,
        redundant_constraints: solved.redundant_constraints,
        points,
        profile: None,
        profile_error: None,
    };

    if matches!(
        outcome.status,
        SketchSolveStatus::Converged | SketchSolveStatus::UnderConstrained
    ) {
        match extract_profile(name, &solver, &names) {
            Ok(profile) => outcome.profile = Some(profile),
            Err(reason) => outcome.profile_error = Some(reason),
        }
    }
    Ok(outcome)
}

/// Every solved sketch of a module: the usable sections plus the reason a sketch is unusable.
///
/// Splitting the two is what keeps the model honest *and* local: a decorative sketch block that is
/// never extruded does not fail the whole model, while a feature that actually asks for a broken
/// sketch gets that sketch's own reason ("over-constrained", "did not converge", "no closed
/// contour") instead of a generic failure.
#[derive(Debug, Default, Clone)]
pub struct SketchSections {
    profiles: HashMap<String, SketchProfile>,
    problems: HashMap<String, String>,
}

impl SketchSections {
    /// The section of `name`, or the reason it cannot be used.
    pub fn get(&self, name: &str) -> Result<&SketchProfile, String> {
        if let Some(profile) = self.profiles.get(name) {
            return Ok(profile);
        }
        match self.problems.get(name) {
            Some(reason) => Err(reason.clone()),
            None => Err(format!(
                "'{name}' is not a `sketch` block of this module (declared sketches: {:?})",
                self.declared_names()
            )),
        }
    }

    /// True when `name` is a declared sketch, usable or not.
    pub fn is_declared(&self, name: &str) -> bool {
        self.profiles.contains_key(name) || self.problems.contains_key(name)
    }

    /// Every usable section, keyed by sketch name.
    pub fn profiles(&self) -> &HashMap<String, SketchProfile> {
        &self.profiles
    }

    fn declared_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self
            .profiles
            .keys()
            .chain(self.problems.keys())
            .map(String::as_str)
            .collect();
        names.sort_unstable();
        names
    }
}

/// Solve every sketch of a module and classify each one as usable or unusable.
///
/// The three solver failures stay **distinct** in the recorded reason, so a caller can tell "your
/// constraints contradict each other" ([`SketchSolveStatus::OverConstrained`]) from "the budget ran
/// out" ([`SketchSolveStatus::NotConverged`]) and from "the sketch is malformed"
/// ([`SketchSolveStatus::InvalidInput`]).
pub fn solve_sketches(decls: &[SketchDecl], env: &HashMap<String, f64>) -> SketchSections {
    let mut sections = SketchSections::default();
    for decl in decls {
        if decl.items.is_empty() {
            // `sketch s { line, arc }` — a declaration of entity kinds with no geometry. Nothing to
            // solve; asking to extrude it produces the explicit "no closed contour" error.
            sections.problems.insert(
                decl.name.clone(),
                format!(
                    "sketch '{}' declares no geometry (only entity kinds), so it has no closed \
                     contour to extrude",
                    decl.name
                ),
            );
            continue;
        }
        match solve_sketch_decl(decl, env, DEFAULT_MAX_ITERATIONS, DEFAULT_TOLERANCE) {
            Ok(solved) => match unusable_reason(&solved) {
                Some(reason) => {
                    sections.problems.insert(decl.name.clone(), reason);
                }
                None => {
                    if let Some(profile) = solved.profile.clone() {
                        sections.profiles.insert(decl.name.clone(), profile);
                    }
                }
            },
            Err(reason) => {
                sections.problems.insert(decl.name.clone(), reason);
            }
        }
    }
    sections
}

/// `None` when the solved sketch yields a usable section, otherwise the self-describing reason.
fn unusable_reason(solved: &SolvedSketch) -> Option<String> {
    match solved.status {
        SketchSolveStatus::Converged | SketchSolveStatus::UnderConstrained => match &solved.profile {
            Some(_) => None,
            None => Some(format!(
                "sketch '{}' has no closed contour: {}",
                solved.name,
                solved
                    .profile_error
                    .clone()
                    .unwrap_or_else(|| "the block defines no closed loop".to_string())
            )),
        },
        SketchSolveStatus::OverConstrained => Some(format!(
            "sketch '{}' is over-constrained: constraints {:?} contradict the rest of the sketch \
             (max residual {:.6e} mm). Remove or relax one of them; this is a constraint conflict, \
             not a slow solve.",
            solved.name, solved.conflicting_constraints, solved.max_residual
        )),
        SketchSolveStatus::NotConverged => Some(format!(
            "sketch '{}' did not converge in {} iterations (max residual {:.6e} mm, tolerance \
             {:.1e} mm). Nothing proves the constraints conflict, so this is a convergence budget \
             failure rather than an over-constrained sketch.",
            solved.name, solved.iterations, solved.max_residual, DEFAULT_TOLERANCE
        )),
        SketchSolveStatus::InvalidInput => Some(format!(
            "sketch '{}' is malformed and cannot be solved: {}",
            solved.name,
            solved
                .profile_error
                .clone()
                .unwrap_or_else(|| "invalid input".to_string())
        )),
    }
}

fn sketch_scalar(
    sketch: &str,
    entity: &str,
    what: &str,
    expr: &Expr,
    env: &HashMap<String, f64>,
) -> Result<f64, String> {
    let value = eval_expr_scalar(expr, env)
        .map_err(|error| format!("sketch '{sketch}': {what} of '{entity}' could not be evaluated: {error}"))?;
    if !value.is_finite() {
        return Err(format!(
            "sketch '{sketch}': {what} of '{entity}' is not a finite number ({value})"
        ));
    }
    Ok(value)
}

// ============================================================================
// Entity name registry and DSL -> solver constraint mapping
// ============================================================================

#[derive(Debug, Default)]
struct EntityNames {
    points: HashMap<String, usize>,
    lines: HashMap<String, usize>,
    circles: HashMap<String, usize>,
    arcs: HashMap<String, usize>,
}

impl EntityNames {
    fn insert_point(&mut self, name: &str, id: usize) -> Result<(), String> {
        insert_unique(&mut self.points, name, id, "point")
    }

    fn insert_line(&mut self, name: &str, id: usize) -> Result<(), String> {
        insert_unique(&mut self.lines, name, id, "line")
    }

    fn insert_circle(&mut self, name: &str, id: usize) -> Result<(), String> {
        insert_unique(&mut self.circles, name, id, "circle")
    }

    fn insert_arc(&mut self, name: &str, id: usize) -> Result<(), String> {
        insert_unique(&mut self.arcs, name, id, "arc")
    }

    fn point(&self, name: &str) -> Result<usize, String> {
        lookup(&self.points, name, "point")
    }

    fn line(&self, name: &str) -> Result<usize, String> {
        lookup(&self.lines, name, "line")
    }

    fn circle(&self, name: &str) -> Result<usize, String> {
        lookup(&self.circles, name, "circle")
    }

    fn arc(&self, name: &str) -> Result<usize, String> {
        lookup(&self.arcs, name, "arc")
    }

    /// A circle or an arc, addressed uniformly (the solver's `CurveRef`).
    fn curve(&self, name: &str) -> Result<CurveRef, String> {
        if let Some(id) = self.circles.get(name) {
            return Ok(CurveRef::Circle(*id));
        }
        if let Some(id) = self.arcs.get(name) {
            return Ok(CurveRef::Arc(*id));
        }
        Err(format!(
            "'{name}' is not a circle or an arc of this sketch (known curves: {:?})",
            self.curve_names()
        ))
    }

    fn curve_names(&self) -> Vec<&str> {
        self.circles
            .keys()
            .chain(self.arcs.keys())
            .map(String::as_str)
            .collect()
    }
}

/// The solver ids of one entity table, in ascending order.
///
/// `EntityNames` is keyed by *name* in a `HashMap`, and `RandomState` reseeds every map instance, so
/// `names.lines.values()` yields a different order in (almost) every process and even between two
/// evaluations in one run. That order used to decide the seed segment of the contour walk below and
/// therefore the **first vertex of the emitted polygon**: the same sketch produced the same triangle
/// rotated by 0, 1 or 2 corners. The rotation is geometrically invisible but shifts every downstream
/// vertex index, which changes the BSP cut order and the ear-clip anchors inside the kernel, and that
/// is enough to make a fillet accept or reject its last bevel — a 3.0 % vs 3.6 % volume removal from
/// one run to the next (DEBUG-S9).
///
/// Ascending id is the declaration order of the sketch (the solver hands ids out in source order), so
/// this both removes the degree of freedom and keeps the contour anchored where the user wrote it.
fn sorted_ids(table: &HashMap<String, usize>) -> Vec<usize> {
    let mut ids: Vec<usize> = table.values().copied().collect();
    ids.sort_unstable();
    ids
}

fn insert_unique(map: &mut HashMap<String, usize>, name: &str, id: usize, what: &str) -> Result<(), String> {
    if map.insert(name.to_string(), id).is_some() {
        return Err(format!("duplicate {what} name '{name}' inside one sketch"));
    }
    Ok(())
}

fn lookup(map: &HashMap<String, usize>, name: &str, what: &str) -> Result<usize, String> {
    map.get(name).copied().ok_or_else(|| {
        let mut known: Vec<&str> = map.keys().map(String::as_str).collect();
        known.sort_unstable();
        format!("'{name}' is not a {what} of this sketch (known: {known:?})")
    })
}

/// A length constraint carries a positive length.
///
/// WP-20.2: the parser used to drop the sign of a negative literal, so `distance(p0, p1, -30mm)`
/// silently became `+30`. The parser now keeps the sign; this is the second half of the fix — a
/// negative length is refused with a message that names the value instead of being solved as its
/// magnitude.
fn positive_length(sketch: &str, kind: &str, value: f64) -> Result<f64, String> {
    if !value.is_finite() || value <= 0.0 {
        return Err(format!(
            "sketch '{sketch}': constraint '{kind}' needs a finite positive length, got {value} mm; \
             the sign of the written literal is preserved, and a negative length is not a \
             constraint (write the magnitude if that is what you meant)"
        ));
    }
    Ok(value)
}

/// Map one DSL constraint (`kind`, positional entity names, optional value) to the solver's form.
///
/// The positional order is the documented one and matches
/// [`crate::parser::sketch_constraint_entity_arity`]; a value-taking constraint with no value is
/// rejected instead of being added as "whatever the default is".
fn constraint_from_args(
    sketch: &str,
    kind: &str,
    args: &[String],
    value: Option<f64>,
    names: &EntityNames,
) -> Result<SketchConstraint, String> {
    let need_value = || -> Result<f64, String> {
        value.ok_or_else(|| {
            format!("sketch '{sketch}': constraint '{kind}' needs a numeric value (e.g. `{kind}(a, b, 30.0mm)`)")
        })
    };
    let need = |index: usize| -> Result<&str, String> {
        args.get(index).map(String::as_str).ok_or_else(|| {
            format!(
                "sketch '{sketch}': constraint '{kind}' is missing argument #{} (got {:?})",
                index + 1,
                args
            )
        })
    };
    let reject_extra = || -> Result<(), String> {
        let expected = crate::parser::sketch_constraint_entity_arity(kind).unwrap_or(0);
        if args.len() > expected {
            return Err(format!(
                "sketch '{sketch}': constraint '{kind}' takes {expected} entity argument(s), got {} ({args:?})",
                args.len()
            ));
        }
        Ok(())
    };

    let constraint = match kind {
        "horizontal" => SketchConstraint::Horizontal {
            line: names.line(need(0)?)?,
        },
        "vertical" => SketchConstraint::Vertical {
            line: names.line(need(0)?)?,
        },
        "parallel" => SketchConstraint::Parallel {
            line1: names.line(need(0)?)?,
            line2: names.line(need(1)?)?,
        },
        "perpendicular" => SketchConstraint::Perpendicular {
            line1: names.line(need(0)?)?,
            line2: names.line(need(1)?)?,
        },
        "coincident" => SketchConstraint::Coincident {
            p1: names.point(need(0)?)?,
            p2: names.point(need(1)?)?,
        },
        "distance" => SketchConstraint::DistancePointPoint {
            p1: names.point(need(0)?)?,
            p2: names.point(need(1)?)?,
            dist: positive_length(sketch, kind, need_value()?)?,
        },
        "dist_line" => SketchConstraint::DistancePointLine {
            point: names.point(need(0)?)?,
            line: names.line(need(1)?)?,
            dist: positive_length(sketch, kind, need_value()?)?,
        },
        "tangent" => SketchConstraint::TangentLineCircle {
            line: names.line(need(0)?)?,
            circle: names.circle(need(1)?)?,
        },
        "symmetric" => SketchConstraint::SymmetricPointsAboutAxis {
            p1: names.point(need(0)?)?,
            p2: names.point(need(1)?)?,
            axis_line: names.line(need(2)?)?,
        },
        "angle" => SketchConstraint::Angle {
            line1: names.line(need(0)?)?,
            line2: names.line(need(1)?)?,
            angle_deg: need_value()?,
        },
        "equal_length" => SketchConstraint::EqualLength {
            line1: names.line(need(0)?)?,
            line2: names.line(need(1)?)?,
        },
        "equal_radius" => SketchConstraint::EqualRadius {
            c1: names.curve(need(0)?)?,
            c2: names.curve(need(1)?)?,
        },
        "concentric" => SketchConstraint::Concentric {
            c1: names.curve(need(0)?)?,
            c2: names.curve(need(1)?)?,
        },
        "midpoint" => SketchConstraint::Midpoint {
            point: names.point(need(0)?)?,
            line: names.line(need(1)?)?,
        },
        "point_on_circle" => SketchConstraint::PointOnCircle {
            point: names.point(need(0)?)?,
            curve: names.curve(need(1)?)?,
        },
        "point_on_line" => SketchConstraint::PointOnLine {
            point: names.point(need(0)?)?,
            line: names.line(need(1)?)?,
        },
        "fix_x" => SketchConstraint::FixX {
            point: names.point(need(0)?)?,
            x: need_value()?,
        },
        "fix_y" => SketchConstraint::FixY {
            point: names.point(need(0)?)?,
            y: need_value()?,
        },
        "tangent_arc_line" => SketchConstraint::TangentArcLine {
            arc: names.arc(need(0)?)?,
            line: names.line(need(1)?)?,
        },
        "tangent_arc_arc" => SketchConstraint::TangentArcArc {
            arc1: names.arc(need(0)?)?,
            arc2: names.arc(need(1)?)?,
        },
        other => {
            return Err(format!(
                "sketch '{sketch}': unknown constraint '{other}'; supported constraints are the ones \
                 listed by `aether_lang::parser::sketch_constraint_entity_arity`"
            ))
        }
    };
    reject_extra()?;
    Ok(constraint)
}

// ============================================================================
// Contour extraction
// ============================================================================

/// One chained-able piece of the sketch boundary.
#[derive(Debug, Clone, Copy)]
enum Segment {
    Line {
        a: [f64; 2],
        b: [f64; 2],
    },
    Arc {
        center: [f64; 2],
        radius: f64,
        /// Start angle in radians.
        a0: f64,
        /// End angle in radians, always greater than `a0`.
        a1: f64,
    },
}

impl Segment {
    fn start(&self) -> [f64; 2] {
        match *self {
            Self::Line { a, .. } => a,
            Self::Arc { center, radius, a0, .. } => [center[0] + radius * a0.cos(), center[1] + radius * a0.sin()],
        }
    }

    fn end(&self) -> [f64; 2] {
        match *self {
            Self::Line { b, .. } => b,
            Self::Arc { center, radius, a1, .. } => [center[0] + radius * a1.cos(), center[1] + radius * a1.sin()],
        }
    }

    fn reversed(&self) -> Self {
        match *self {
            Self::Line { a, b } => Self::Line { a: b, b: a },
            Self::Arc { center, radius, a0, a1 } => Self::Arc {
                center,
                radius,
                a0: a1,
                a1: a0 + TAU,
            },
        }
    }

    /// Append this segment's interior samples to `out` (its start point is already there).
    fn append_samples(&self, out: &mut Vec<[f64; 2]>) {
        match *self {
            Self::Line { b, .. } => out.push(b),
            Self::Arc { center, radius, a0, a1 } => {
                let sweep = a1 - a0;
                let n = arc_chord_count(radius, sweep);
                for k in 1..=n {
                    let a = a0 + sweep * k as f64 / n as f64;
                    out.push([center[0] + radius * a.cos(), center[1] + radius * a.sin()]);
                }
            }
        }
    }

    fn is_full_turn(&self) -> bool {
        match *self {
            Self::Line { .. } => false,
            Self::Arc { a0, a1, .. } => (a1 - a0 - TAU).abs() <= 1e-9,
        }
    }
}

/// Recover the section of a solved sketch: outer contour plus holes.
fn extract_profile(name: &str, solver: &PlanarSketchSolver, names: &EntityNames) -> Result<SketchProfile, String> {
    let mut loops: Vec<SketchLoop> = Vec::new();
    let mut arc_chord_count = 0usize;
    let mut arc_sagitta_mm = 0.0f64;
    let mut open_chain_count = 0usize;

    // ---- circles: standalone exact loops ------------------------------------------------
    for id in sorted_ids(&names.circles) {
        let circle = &solver.circles[id];
        if circle.construction {
            continue;
        }
        let center = &solver.points[circle.center_id];
        loops.push(SketchLoop::Circle {
            center: [center.x, center.y],
            radius: circle.radius,
        });
    }

    // ---- arcs: a full turn is an exact circle, anything else joins the chaining pool -----
    let mut segments: Vec<Segment> = Vec::new();
    for id in sorted_ids(&names.arcs) {
        let arc = &solver.arcs[id];
        if arc.construction {
            continue;
        }
        let center = &solver.points[arc.center_id];
        let c = [center.x, center.y];
        let sweep = arc.end_angle - arc.start_angle;
        if (sweep.abs() - TAU).abs() <= 1e-9 {
            loops.push(SketchLoop::Circle {
                center: c,
                radius: arc.radius,
            });
            continue;
        }
        let (a0, a1) = if sweep >= 0.0 {
            (arc.start_angle, arc.end_angle)
        } else {
            (arc.end_angle, arc.start_angle)
        };
        segments.push(Segment::Arc {
            center: c,
            radius: arc.radius,
            a0,
            a1,
        });
    }

    // ---- lines --------------------------------------------------------------------------
    for id in sorted_ids(&names.lines) {
        let line = &solver.lines[id];
        if line.construction {
            continue;
        }
        let p1 = &solver.points[line.p1_id];
        let p2 = &solver.points[line.p2_id];
        segments.push(Segment::Line {
            a: [p1.x, p1.y],
            b: [p2.x, p2.y],
        });
    }

    // ---- chain the segments into closed loops -------------------------------------------
    let mut used = vec![false; segments.len()];
    for seed in 0..segments.len() {
        if used[seed] {
            continue;
        }
        used[seed] = true;
        let first = segments[seed];
        let start = first.start();
        let mut chain = vec![first];
        let mut cursor = first.end();
        let closed = loop {
            if !chain.is_empty() && distance(cursor, start) <= CHAIN_TOLERANCE_MM {
                break true;
            }
            let mut advanced = false;
            for candidate in 0..segments.len() {
                if used[candidate] {
                    continue;
                }
                let segment = segments[candidate];
                if distance(segment.start(), cursor) <= CHAIN_TOLERANCE_MM {
                    used[candidate] = true;
                    cursor = segment.end();
                    chain.push(segment);
                    advanced = true;
                    break;
                }
                if distance(segment.end(), cursor) <= CHAIN_TOLERANCE_MM {
                    used[candidate] = true;
                    let reversed = segment.reversed();
                    cursor = reversed.end();
                    chain.push(reversed);
                    advanced = true;
                    break;
                }
            }
            if !advanced {
                break false;
            }
        };
        if !closed {
            // An open chain is reference geometry (a symmetry axis, a centre line) or an unfinished
            // contour. It is **counted and reported** in the profile instead of being extruded as
            // part of the boundary, and it never becomes the section on its own: with no closed loop
            // at all the sketch is refused below.
            open_chain_count += 1;
            continue;
        }
        if chain.len() == 1 && chain[0].is_full_turn() {
            if let Segment::Arc { center, radius, .. } = chain[0] {
                loops.push(SketchLoop::Circle { center, radius });
            }
            continue;
        }
        // Two (or more) concentric arcs that together sweep one full turn are also an exact circle:
        // this is how a section is drawn as `arc a0(c, r, 0deg, 180deg); arc a1(c, r, 180deg,
        // 360deg);`, and chording it would throw away an exact profile for no reason.
        if let Some((center, radius)) = concentric_full_turn(&chain) {
            loops.push(SketchLoop::Circle { center, radius });
            continue;
        }
        // Only the arcs that end up inside a chained polygon are chorded; a pair of concentric arcs
        // that forms a full circle is promoted above and stays exact.
        let chorded = chain
            .iter()
            .filter(|segment| matches!(segment, Segment::Arc { .. }))
            .count();
        if chorded > 0 {
            arc_chord_count += chorded;
            arc_sagitta_mm = arc_sagitta_mm.max(ARC_CHORD_SAGITTA_MM);
        }
        let mut points: Vec<[f64; 2]> = Vec::new();
        points.push(chain[0].start());
        for segment in &chain {
            let before = points.len();
            segment.append_samples(&mut points);
            debug_assert!(points.len() > before);
        }
        // Drop the closing duplicate and any repeated vertex left by the chaining tolerance.
        let mut cleaned: Vec<[f64; 2]> = Vec::with_capacity(points.len());
        for point in points {
            if cleaned
                .last()
                .is_none_or(|last| distance(*last, point) > CHAIN_TOLERANCE_MM)
            {
                cleaned.push(point);
            }
        }
        while cleaned.len() > 1 && distance(cleaned[0], *cleaned.last().unwrap()) <= CHAIN_TOLERANCE_MM {
            cleaned.pop();
        }
        if cleaned.len() < 3 {
            return Err(format!(
                "a closed contour degenerated to {} distinct vertex/vertices; a section needs at least 3",
                cleaned.len()
            ));
        }
        loops.push(SketchLoop::Polygon(cleaned));
    }

    // A self-intersecting contour has no well-defined inside: refuse it by name.
    for (index, loop_) in loops.iter().enumerate() {
        let crossings = loop_.self_intersections();
        if crossings > 0 {
            return Err(format!(
                "sketch '{name}': contour #{index} is self-intersecting ({crossings} crossing(s) \
                 between non-adjacent edges); a profile must be a simple closed loop"
            ));
        }
    }

    if loops.is_empty() {
        return Err(format!(
            "sketch '{name}' declares no closed contour (no circle, and no line/arc loop that closes \
             within {CHAIN_TOLERANCE_MM:.0e} mm)"
        ));
    }

    // ---- outer + holes ------------------------------------------------------------------
    // Deterministic order: `names` is a HashMap, so the loop list order is arbitrary. Sorting by
    // (area desc, representative point) first makes the chosen outer contour and the hole order
    // reproducible from run to run — the same sketch must produce byte-identical JSON and the same
    // boolean cut order.
    loops.sort_by(|a, b| {
        let area = b.area().total_cmp(&a.area());
        if area != std::cmp::Ordering::Equal {
            return area;
        }
        let pa = a.representative_point().unwrap_or([0.0, 0.0]);
        let pb = b.representative_point().unwrap_or([0.0, 0.0]);
        pa[0].total_cmp(&pb[0]).then(pa[1].total_cmp(&pb[1]))
    });
    let outer_index = (0..loops.len())
        .max_by(|a, b| {
            loops[*a]
                .area()
                .partial_cmp(&loops[*b].area())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .ok_or_else(|| format!("sketch '{name}': no contour found"))?;
    let outer = loops[outer_index].clone();
    if outer.area() <= 0.0 {
        return Err(format!(
            "sketch '{name}': the outer contour has zero area (a degenerate or self-intersecting \
             outline); a section cannot be extruded from it"
        ));
    }

    let mut holes: Vec<(usize, SketchLoop)> = Vec::new();
    let mut crossing = 0usize;
    let mut unused = 0usize;
    for (index, loop_) in loops.iter().enumerate() {
        if index == outer_index {
            continue;
        }
        let probe = loop_
            .representative_point()
            .ok_or_else(|| format!("sketch '{name}': contour #{index} has no interior point"))?;
        if !outer.contains(probe) {
            // Not inside: either the contour crosses the outer boundary — a legal section, the
            // kernel cuts exactly the overlap — or it is disjoint from it. A disjoint contour
            // subtracts the empty set, so the section is simply not affected by it; it is counted
            // and reported instead of being silently promoted to a hole that removes nothing.
            if outer.intersects(loop_) {
                crossing = crossing.saturating_add(1);
            } else {
                unused += 1;
                continue;
            }
        }
        holes.push((index, loop_.clone()));
    }

    // A hole may not contain another hole: that would be a material island inside a hole, which a
    // single section cannot express. Keeping this explicit is the difference between "refused" and
    // "silently built as something else".
    for (hole_index, hole) in &holes {
        let Some(hole_probe) = hole.representative_point() else {
            continue;
        };
        for (other_index, other) in &holes {
            if hole_index == other_index {
                continue;
            }
            if hole.area() > other.area() && hole.contains(other.representative_point().unwrap_or(hole_probe)) {
                return Err(format!(
                    "sketch '{name}': hole #{hole_index} contains hole #{other_index}, which would \
                     need a material island inside a hole; a single-section sketch cannot express that"
                ));
            }
        }
    }
    let holes: Vec<SketchLoop> = holes.into_iter().map(|(_, loop_)| loop_).collect();

    Ok(SketchProfile {
        name: name.to_string(),
        outer,
        holes,
        arc_chord_count,
        arc_sagitta_mm,
        open_chain_count,
        crossing_holes: crossing,
        unused_contours: unused,
    })
}

// ============================================================================
// Geometry helpers
// ============================================================================

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Number of chords that keep an arc's sagitta at or below [`ARC_CHORD_SAGITTA_MM`].
fn arc_chord_count(radius: f64, sweep_rad: f64) -> usize {
    chords_for(radius, sweep_rad, ARC_CHORD_SAGITTA_MM)
}

/// Smallest chord count whose sagitta `r (1 - cos(Δθ / 2))` stays at or below `sagitta_mm`.
fn chords_for(radius: f64, sweep_rad: f64, sagitta_mm: f64) -> usize {
    if radius <= 0.0 || sweep_rad <= 0.0 {
        return 1;
    }
    let ratio = 1.0 - sagitta_mm / radius;
    if ratio <= -1.0 {
        return 1;
    }
    let half_angle = ratio.clamp(-1.0, 1.0).acos();
    if half_angle <= 0.0 {
        return MAX_ARC_CHORDS;
    }
    let n = (sweep_rad / (2.0 * half_angle)).ceil();
    if !n.is_finite() || n < 1.0 {
        return 1;
    }
    if n > MAX_ARC_CHORDS as f64 {
        return MAX_ARC_CHORDS;
    }
    n as usize
}

/// `Some((center, radius))` when every segment of a closed chain is an arc with the same centre and
/// radius and the chain sweeps exactly one full turn.
fn concentric_full_turn(chain: &[Segment]) -> Option<([f64; 2], f64)> {
    if chain.len() < 2 {
        return None;
    }
    let (center0, radius0) = match chain[0] {
        Segment::Arc { center, radius, .. } => (center, radius),
        Segment::Line { .. } => return None,
    };
    let mut sweep = 0.0;
    for segment in chain {
        match *segment {
            Segment::Arc { center, radius, a0, a1 } => {
                if distance(center, center0) > CHAIN_TOLERANCE_MM || (radius - radius0).abs() > CHAIN_TOLERANCE_MM {
                    return None;
                }
                sweep += a1 - a0;
            }
            Segment::Line { .. } => return None,
        }
    }
    if (sweep - TAU).abs() <= 1e-9 {
        Some((center0, radius0))
    } else {
        None
    }
}

/// Signed area (shoelace); `+` for counter-clockwise vertex order.
fn polygon_area(points: &[[f64; 2]]) -> f64 {
    if points.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum * 0.5
}

fn polygon_centroid(points: &[[f64; 2]]) -> Option<[f64; 2]> {
    let area = polygon_area(points);
    if area.abs() <= f64::EPSILON {
        return None;
    }
    let mut cx = 0.0;
    let mut cy = 0.0;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        let cross = a[0] * b[1] - b[0] * a[1];
        cx += (a[0] + b[0]) * cross;
        cy += (a[1] + b[1]) * cross;
    }
    Some([cx / (6.0 * area), cy / (6.0 * area)])
}

/// Proper segment intersection (including touching endpoints within the chain tolerance).
fn segments_intersect(p1: [f64; 2], p2: [f64; 2], q1: [f64; 2], q2: [f64; 2]) -> bool {
    let r = [p2[0] - p1[0], p2[1] - p1[1]];
    let s_ = [q2[0] - q1[0], q2[1] - q1[1]];
    let denom = r[0] * s_[1] - r[1] * s_[0];
    let qp = [q1[0] - p1[0], q1[1] - p1[1]];
    if denom.abs() <= 1e-15 {
        // Parallel: treat a collinear overlap as an intersection.
        let cross = qp[0] * r[1] - qp[1] * r[0];
        if cross.abs() > CHAIN_TOLERANCE_MM {
            return false;
        }
        let rr = r[0] * r[0] + r[1] * r[1];
        if rr <= 0.0 {
            return distance(p1, q1) <= CHAIN_TOLERANCE_MM;
        }
        let t0 = (qp[0] * r[0] + qp[1] * r[1]) / rr;
        let t1 = t0 + (s_[0] * r[0] + s_[1] * r[1]) / rr;
        let (lo, hi) = if t0 <= t1 { (t0, t1) } else { (t1, t0) };
        return hi >= -CHAIN_TOLERANCE_MM && lo <= 1.0 + CHAIN_TOLERANCE_MM;
    }
    let t = (qp[0] * s_[1] - qp[1] * s_[0]) / denom;
    let u = (qp[0] * r[1] - qp[1] * r[0]) / denom;
    (-1e-12..=1.0 + 1e-12).contains(&t) && (-1e-12..=1.0 + 1e-12).contains(&u)
}

/// Even-odd ray casting.
fn point_in_polygon(p: [f64; 2], points: &[[f64; 2]]) -> bool {
    if points.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let pi = points[i];
        let pj = points[j];
        let crosses = (pi[1] > p[1]) != (pj[1] > p[1]);
        if crosses {
            let x = (pj[0] - pi[0]) * (p[1] - pi[1]) / (pj[1] - pi[1]) + pi[0];
            if p[0] < x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

// ============================================================================
// JSON sketch-solve API (WP-19.1's `POST /api/sketch/solve`)
// ============================================================================

/// Pure-Rust sketch solver endpoint: JSON in, JSON out, no allocation-heavy dependency.
///
/// # Request
///
/// ```json
/// {
///   "name": "ring",
///   "points":   [{"name": "c", "x": 0, "y": 0, "fixed": true}],
///   "lines":    [{"name": "l0", "p1": "a", "p2": "b"}],
///   "circles":  [{"name": "outer", "center": "c", "radius": 50, "fixed_radius": true}],
///   "arcs":     [{"name": "a0", "center": "c", "radius": 10,
///                 "start_angle_deg": 0, "end_angle_deg": 90}],
///   "constraints": [{"type": "distance", "args": ["a", "b"], "value": 30}],
///   "max_iterations": 30,
///   "tolerance": 1e-9
/// }
/// ```
///
/// * Every reference (`p1`, `p2`, `center`, `args`) accepts a **name** or a 0-based **index** into
///   the `points` array. A point without a name is reachable by index.
/// * `constraints[].args` uses the documented positional order (the same one the `.aether` DSL
///   accepts): `distance` = 2 points + `value`, `dist_line` = point + line + `value`,
///   `symmetric` = 2 points + axis line, `tangent` = line + circle, `angle` = 2 lines + `value`,
///   `equal_radius`/`concentric` = 2 circles-or-arcs, `midpoint`/`point_on_line` = point + line,
///   `point_on_circle` = point + circle-or-arc, `fix_x`/`fix_y` = point + `value`,
///   `tangent_arc_line` = arc + line, `tangent_arc_arc` = 2 arcs.
/// * `max_iterations` defaults to [`DEFAULT_MAX_ITERATIONS`], `tolerance` to [`DEFAULT_TOLERANCE`].
///
/// # Response
///
/// `{"ok":bool,"status":"converged|under_constrained|over_constrained|not_converged|invalid_input|invalid_request",
///   "dof":n,"max_residual":f64,"iterations":n,"conflicting_constraints":[..],
///   "redundant_constraints":[..],"error":null|"...","points":[{"name","x","y","fixed"}],
///   "profile":null|{"exact":bool,"arc_chord_count":n,"arc_sagitta_mm":f64,"net_area_mm2":f64,
///                   "outer":{"kind":"circle|polygon",...,"polygon":[[x,y],..]},
///                   "holes":[ … same shape … ]}}`
///
/// `ok` is true only for `converged` / `under_constrained`. The solver statuses are never merged:
/// `over_constrained` means the constraints contradict each other, `not_converged` means the budget
/// ran out with no proof of a conflict.
pub fn solve_sketch_json(request_json: &str) -> String {
    match parse_request(request_json) {
        Ok(request) => match solve_sketch_items(
            &request.name,
            &request.items,
            &request.env,
            request.max_iterations,
            request.tolerance,
        ) {
            Ok(solved) => solved.to_json(),
            Err(error) => error_json("invalid_input", &error),
        },
        Err(error) => error_json("invalid_request", &error),
    }
}

struct SketchRequest {
    name: String,
    items: Vec<SketchItemAst>,
    env: HashMap<String, f64>,
    max_iterations: usize,
    tolerance: f64,
}

impl SolvedSketch {
    fn to_json(&self) -> String {
        let status = status_str(self.status);
        let ok = matches!(
            self.status,
            SketchSolveStatus::Converged | SketchSolveStatus::UnderConstrained
        );
        let mut out = String::with_capacity(512);
        out.push_str("{\"ok\":");
        out.push_str(if ok { "true" } else { "false" });
        out.push_str(",\"status\":");
        push_json_string(&mut out, status);
        out.push_str(",\"dof\":");
        out.push_str(&self.dof.to_string());
        out.push_str(",\"max_residual\":");
        push_json_number(&mut out, self.max_residual);
        out.push_str(",\"iterations\":");
        out.push_str(&self.iterations.to_string());
        out.push_str(",\"conflicting_constraints\":");
        push_json_usize_array(&mut out, &self.conflicting_constraints);
        out.push_str(",\"redundant_constraints\":");
        push_json_usize_array(&mut out, &self.redundant_constraints);
        out.push_str(",\"error\":");
        match (ok, self.profile.is_some()) {
            // A section-less sketch is a real answer (the solver converged, there is nothing to
            // extrude), so the reason travels even though `ok` is true.
            (true, false) => push_json_string(&mut out, &self.status_explanation()),
            (true, true) => out.push_str("null"),
            (false, _) => push_json_string(&mut out, &self.status_explanation()),
        }
        out.push_str(",\"points\":[");
        for (index, point) in self.points.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str("{\"name\":");
            push_json_string(&mut out, &point.name);
            out.push_str(",\"x\":");
            push_json_number(&mut out, point.x);
            out.push_str(",\"y\":");
            push_json_number(&mut out, point.y);
            out.push_str(",\"fixed\":");
            out.push_str(if point.fixed { "true" } else { "false" });
            out.push('}');
        }
        out.push_str("],\"profile\":");
        match &self.profile {
            Some(profile) => profile.push_json(&mut out),
            None => out.push_str("null"),
        }
        out.push('}');
        out
    }
}

impl SketchProfile {
    fn push_json(&self, out: &mut String) {
        out.push_str("{\"exact\":");
        out.push_str(if self.is_exact() { "true" } else { "false" });
        out.push_str(",\"arc_chord_count\":");
        out.push_str(&self.arc_chord_count.to_string());
        out.push_str(",\"arc_sagitta_mm\":");
        push_json_number(out, self.arc_sagitta_mm);
        out.push_str(",\"open_chain_count\":");
        out.push_str(&self.open_chain_count.to_string());
        out.push_str(",\"crossing_holes\":");
        out.push_str(&self.crossing_holes.to_string());
        out.push_str(",\"unused_contours\":");
        out.push_str(&self.unused_contours.to_string());
        out.push_str(",\"net_area_is_exact\":");
        out.push_str(if self.net_area_is_exact() { "true" } else { "false" });
        out.push_str(",\"net_area_mm2\":");
        push_json_number(out, self.net_area());
        out.push_str(",\"outer\":");
        push_loop_json(out, &self.outer);
        out.push_str(",\"holes\":[");
        for (index, hole) in self.holes.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            push_loop_json(out, hole);
        }
        out.push_str("]}");
    }
}

fn push_loop_json(out: &mut String, loop_: &SketchLoop) {
    match loop_ {
        SketchLoop::Circle { center, radius } => {
            out.push_str("{\"kind\":\"circle\",\"center\":[");
            push_json_number(out, center[0]);
            out.push(',');
            push_json_number(out, center[1]);
            out.push_str("],\"radius\":");
            push_json_number(out, *radius);
        }
        SketchLoop::Polygon(points) => {
            out.push_str("{\"kind\":\"polygon\",\"vertex_count\":");
            out.push_str(&points.len().to_string());
        }
    }
    out.push_str(",\"area_mm2\":");
    push_json_number(out, loop_.area());
    out.push_str(",\"polygon\":[");
    for (index, point) in loop_.polygon().iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('[');
        push_json_number(out, point[0]);
        out.push(',');
        push_json_number(out, point[1]);
        out.push(']');
    }
    out.push_str("]}");
}

impl SolvedSketch {
    /// A self-describing explanation of a non-usable status, so a caller never has to know the
    /// solver's internals to understand why the request failed.
    fn status_explanation(&self) -> String {
        match self.status {
            SketchSolveStatus::OverConstrained => format!(
                "the sketch is over-constrained: constraints {:?} contradict the rest of the sketch \
                 (max residual {:.6e} mm)",
                self.conflicting_constraints, self.max_residual
            ),
            SketchSolveStatus::NotConverged => format!(
                "the sketch did not converge in {} iterations (max residual {:.6e} mm); nothing \
                 proves a conflict, so raise max_iterations",
                self.iterations, self.max_residual
            ),
            SketchSolveStatus::InvalidInput => self
                .profile_error
                .clone()
                .unwrap_or_else(|| "the sketch is malformed".to_string()),
            SketchSolveStatus::Converged | SketchSolveStatus::UnderConstrained => self
                .profile_error
                .clone()
                .unwrap_or_else(|| "the sketch has no closed contour".to_string()),
        }
    }
}

fn status_str(status: SketchSolveStatus) -> &'static str {
    match status {
        SketchSolveStatus::Converged => "converged",
        SketchSolveStatus::UnderConstrained => "under_constrained",
        SketchSolveStatus::OverConstrained => "over_constrained",
        SketchSolveStatus::NotConverged => "not_converged",
        SketchSolveStatus::InvalidInput => "invalid_input",
    }
}

fn error_json(status: &str, error: &str) -> String {
    let mut out = String::with_capacity(error.len() + 64);
    out.push_str("{\"ok\":false,\"status\":");
    push_json_string(&mut out, status);
    out.push_str(
        ",\"dof\":0,\"max_residual\":0,\"iterations\":0,\"conflicting_constraints\":[],\
                  \"redundant_constraints\":[],\"error\":",
    );
    push_json_string(&mut out, error);
    out.push_str(",\"points\":[],\"profile\":null}");
    out
}

fn push_json_usize_array(out: &mut String, values: &[usize]) {
    out.push('[');
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&value.to_string());
    }
    out.push(']');
}

fn push_json_number(out: &mut String, value: f64) {
    if value.is_finite() {
        // `Display` for f64 is shortest-round-trip and always JSON-legal for finite values.
        out.push_str(&format!("{value}"));
    } else {
        out.push_str("null");
    }
}

fn push_json_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

// ---- minimal JSON reader ----------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Self::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value.as_str()),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[Json]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    fn as_usize(&self) -> Option<usize> {
        self.as_f64()
            .filter(|v| *v >= 0.0 && v.fract() == 0.0)
            .map(|v| v as usize)
    }
}

struct JsonReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonReader<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r') {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(Json::String),
            Some(b't') if self.literal(b"true") => Ok(Json::Bool(true)),
            Some(b'f') if self.literal(b"false") => Ok(Json::Bool(false)),
            Some(b'n') if self.literal(b"null") => Ok(Json::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(other) => Err(format!(
                "unexpected byte '{}' at offset {} while reading JSON",
                other as char, self.pos
            )),
            None => Err("unexpected end of JSON input".to_string()),
        }
    }

    fn literal(&mut self, text: &[u8]) -> bool {
        if self.bytes.len() >= self.pos + text.len() && &self.bytes[self.pos..self.pos + text.len()] == text {
            self.pos += text.len();
            true
        } else {
            false
        }
    }

    fn parse_object(&mut self) -> Result<Json, String> {
        self.pos += 1; // '{'
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' after key '{key}' at offset {}", self.pos));
            }
            self.pos += 1;
            let value = self.parse_value()?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(entries));
                }
                _ => return Err(format!("expected ',' or '}}' at offset {}", self.pos)),
            }
        }
    }

    fn parse_array(&mut self) -> Result<Json, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(format!("expected ',' or ']' at offset {}", self.pos)),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("expected a string at offset {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let Some(byte) = self.peek() else {
                return Err("unterminated string in JSON input".to_string());
            };
            self.pos += 1;
            match byte {
                b'"' => return Ok(out),
                b'\\' => {
                    let Some(escape) = self.peek() else {
                        return Err("unterminated escape in JSON input".to_string());
                    };
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err("truncated \\u escape in JSON input".to_string());
                            }
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                                .map_err(|_| "invalid \\u escape in JSON input".to_string())?;
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| format!("invalid \\u escape '{hex}' in JSON input"))?;
                            self.pos += 4;
                            if let Some(ch) = char::from_u32(code) {
                                out.push(ch);
                            }
                        }
                        other => {
                            return Err(format!("unsupported escape '\\{}' in JSON input", other as char));
                        }
                    }
                }
                _ => {
                    // Multi-byte UTF-8: copy the whole sequence.
                    let start = self.pos - 1;
                    let width = utf8_width(byte);
                    let end = (start + width).min(self.bytes.len());
                    let text = std::str::from_utf8(&self.bytes[start..end])
                        .map_err(|_| "invalid UTF-8 inside a JSON string".to_string())?;
                    out.push_str(text);
                    self.pos = end;
                }
            }
        }
    }

    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "invalid number in JSON input".to_string())?;
        text.parse::<f64>()
            .map(Json::Number)
            .map_err(|_| format!("invalid number '{text}' in JSON input"))
    }
}

fn utf8_width(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first >> 5 == 0b110 {
        2
    } else if first >> 4 == 0b1110 {
        3
    } else if first >> 3 == 0b11110 {
        4
    } else {
        1
    }
}

/// Read the JSON request into the same [`SketchItemAst`] list the DSL parser produces, so both front
/// doors run exactly one implementation.
fn parse_request(request_json: &str) -> Result<SketchRequest, String> {
    let mut reader = JsonReader::new(request_json);
    let root = reader.parse_value()?;
    reader.skip_ws();
    if reader.pos < reader.bytes.len() {
        return Err(format!("trailing data after the JSON object at offset {}", reader.pos));
    }
    let Json::Object(_) = root else {
        return Err("the sketch request must be a JSON object".to_string());
    };

    let name = root.get("name").and_then(Json::as_str).unwrap_or("sketch").to_string();
    let max_iterations = match root.get("max_iterations") {
        None | Some(Json::Null) => DEFAULT_MAX_ITERATIONS,
        Some(value) => value
            .as_usize()
            .ok_or_else(|| "max_iterations must be a non-negative integer".to_string())?,
    };
    let tolerance = match root.get("tolerance") {
        None | Some(Json::Null) => DEFAULT_TOLERANCE,
        Some(value) => {
            let value = value.as_f64().ok_or_else(|| "tolerance must be a number".to_string())?;
            if !(value.is_finite() && value > 0.0) {
                return Err(format!("tolerance must be a finite positive number, got {value}"));
            }
            value
        }
    };

    let span = dummy_span();
    let mut items: Vec<SketchItemAst> = Vec::new();
    let mut point_names: Vec<String> = Vec::new();

    // ---- points ---------------------------------------------------------------------
    let empty = Vec::new();
    let points = root.get("points").and_then(Json::as_array).unwrap_or(empty.as_slice());
    for (index, point) in points.iter().enumerate() {
        let generated = format!("p{index}");
        let pname = point
            .get("name")
            .and_then(Json::as_str)
            .unwrap_or(&generated)
            .to_string();
        let x = point
            .get("x")
            .and_then(Json::as_f64)
            .ok_or_else(|| format!("points[{index}] needs a numeric 'x'"))?;
        let y = point
            .get("y")
            .and_then(Json::as_f64)
            .ok_or_else(|| format!("points[{index}] needs a numeric 'y'"))?;
        let fixed = point.get("fixed").and_then(Json::as_bool).unwrap_or(false);
        point_names.push(pname.clone());
        items.push(SketchItemAst::Point {
            name: pname,
            x: Expr::Number {
                value: x,
                unit: aether_contracts::PhysicalUnit::Millimeter,
                span,
            },
            y: Expr::Number {
                value: y,
                unit: aether_contracts::PhysicalUnit::Millimeter,
                span,
            },
            fixed,
            span,
        });
    }

    let reference = |value: &Json, index: usize, role: &str| -> Result<String, String> {
        if let Some(text) = value.as_str() {
            return Ok(text.to_string());
        }
        if let Some(number) = value.as_usize() {
            return point_names.get(number).cloned().ok_or_else(|| {
                format!(
                    "{role} #{index} references point {number}, but only {} points were given",
                    point_names.len()
                )
            });
        }
        Err(format!("{role} #{index} must be a name string or a point index"))
    };

    // ---- lines ----------------------------------------------------------------------
    if let Some(lines) = root.get("lines").and_then(Json::as_array) {
        for (index, line) in lines.iter().enumerate() {
            let lname = line
                .get("name")
                .and_then(Json::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("l{index}"));
            let p1 = line
                .get("p1")
                .ok_or_else(|| format!("lines[{index}] needs 'p1'"))
                .and_then(|v| reference(v, index, "lines.p1"))?;
            let p2 = line
                .get("p2")
                .ok_or_else(|| format!("lines[{index}] needs 'p2'"))
                .and_then(|v| reference(v, index, "lines.p2"))?;
            items.push(SketchItemAst::Line {
                name: lname,
                p1,
                p2,
                span,
            });
        }
    }

    // ---- circles --------------------------------------------------------------------
    if let Some(circles) = root.get("circles").and_then(Json::as_array) {
        for (index, circle) in circles.iter().enumerate() {
            let cname = circle
                .get("name")
                .and_then(Json::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("c{index}"));
            let center = circle
                .get("center")
                .ok_or_else(|| format!("circles[{index}] needs 'center'"))
                .and_then(|v| reference(v, index, "circles.center"))?;
            let radius = circle
                .get("radius")
                .and_then(Json::as_f64)
                .ok_or_else(|| format!("circles[{index}] needs a numeric 'radius'"))?;
            let fixed_radius = circle.get("fixed_radius").and_then(Json::as_bool).unwrap_or(false);
            items.push(SketchItemAst::Circle {
                name: cname,
                center,
                radius: number_expr(radius, span),
                fixed_radius,
                span,
            });
        }
    }

    // ---- arcs -----------------------------------------------------------------------
    if let Some(arcs) = root.get("arcs").and_then(Json::as_array) {
        for (index, arc) in arcs.iter().enumerate() {
            let aname = arc
                .get("name")
                .and_then(Json::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("a{index}"));
            let center = arc
                .get("center")
                .ok_or_else(|| format!("arcs[{index}] needs 'center'"))
                .and_then(|v| reference(v, index, "arcs.center"))?;
            let radius = arc
                .get("radius")
                .and_then(Json::as_f64)
                .ok_or_else(|| format!("arcs[{index}] needs a numeric 'radius'"))?;
            let start = arc
                .get("start_angle_deg")
                .and_then(Json::as_f64)
                .ok_or_else(|| format!("arcs[{index}] needs a numeric 'start_angle_deg'"))?;
            let end = arc
                .get("end_angle_deg")
                .and_then(Json::as_f64)
                .ok_or_else(|| format!("arcs[{index}] needs a numeric 'end_angle_deg'"))?;
            let fixed_radius = arc.get("fixed_radius").and_then(Json::as_bool).unwrap_or(false);
            items.push(SketchItemAst::Arc {
                name: aname,
                center,
                radius: number_expr(radius, span),
                start_angle_deg: number_expr(start, span),
                end_angle_deg: number_expr(end, span),
                fixed_radius,
                span,
            });
        }
    }

    // ---- constraints ----------------------------------------------------------------
    if let Some(constraints) = root.get("constraints").and_then(Json::as_array) {
        for (index, constraint) in constraints.iter().enumerate() {
            let kind = constraint
                .get("type")
                .and_then(Json::as_str)
                .ok_or_else(|| format!("constraints[{index}] needs a 'type'"))?
                .to_string();
            if crate::parser::sketch_constraint_entity_arity(&kind).is_none() {
                return Err(format!("constraints[{index}]: unsupported constraint type '{kind}'"));
            }
            let args = match constraint.get("args") {
                None | Some(Json::Null) => Vec::new(),
                Some(Json::Array(values)) => values
                    .iter()
                    .enumerate()
                    .map(|(arg_index, value)| reference(value, arg_index, "constraints.args"))
                    .collect::<Result<Vec<String>, String>>()?,
                Some(_) => return Err(format!("constraints[{index}]: 'args' must be an array")),
            };
            let value = match constraint.get("value") {
                None | Some(Json::Null) => None,
                Some(value) => Some(
                    value
                        .as_f64()
                        .ok_or_else(|| format!("constraints[{index}]: 'value' must be a number"))?,
                ),
            };
            items.push(SketchItemAst::Constraint {
                kind,
                args,
                scalar: value,
                scalar_unit: aether_contracts::PhysicalUnit::Millimeter,
                scalar_expr: value.map(|v| number_expr(v, span)),
                span,
            });
        }
    }

    Ok(SketchRequest {
        name,
        items,
        env: HashMap::new(),
        max_iterations,
        tolerance,
    })
}

fn number_expr(value: f64, span: aether_contracts::SourceSpanContract) -> Expr {
    Expr::Number {
        value,
        unit: aether_contracts::PhysicalUnit::Millimeter,
        span,
    }
}

fn dummy_span() -> aether_contracts::SourceSpanContract {
    aether_contracts::SourceSpanContract {
        start_byte: 0,
        end_byte: 0,
        start_line: 0,
        start_col: 0,
        end_line: 0,
        end_col: 0,
    }
}
