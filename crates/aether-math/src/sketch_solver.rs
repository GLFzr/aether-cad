//! Planar 2D sketch constraint solver (industrialised in WP-20.1).
//!
//! The solver minimises the constraint residual vector with a Levenberg-Marquardt step computed
//! from a thin SVD of the analytic Jacobian. Every variable is one coordinate of a free point, one
//! free circle radius or one free arc radius; fixed geometry contributes no column.
//!
//! WP-20.1 changes:
//!
//! * `Arc2D` is no longer dead data: a non-fixed arc radius is a solver variable and arcs take part
//!   in `EqualRadius`, `Concentric`, `PointOnCircle`, `TangentArcLine` and `TangentArcArc`.
//! * New constraints: `Angle`, `EqualLength`, `EqualRadius`, `Concentric`, `Midpoint`,
//!   `PointOnCircle`, `PointOnLine`, `FixX`, `FixY`, `TangentArcLine`, `TangentArcArc`.
//! * Lines, circles and arcs carry a `construction` flag (reference geometry that can be
//!   constrained but is never part of the profile), and `Spline2D` exists as validated free-form
//!   geometry driven by its control points.
//! * **No identifier is ever used as a raw slice index.** Every reference is bounds-checked and
//!   reported as a [`SketchSolveError`]; [`PlanarSketchSolver::solve`] never panics and reports
//!   [`SketchSolveStatus::InvalidInput`] instead.
//! * Over-definition is reported explicitly: [`SketchSolveResult::conflicting_constraints`] lists
//!   the constraints whose residual cannot be satisfied, and
//!   [`SketchSolveResult::redundant_constraints`] lists constraints that add no rank (duplicates).
//!   A least-squares compromise is never reported as `Converged`.

use std::fmt;

use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};

/// Floor used whenever a length would otherwise divide by zero.
const GEOM_EPS: f64 = 1e-12;
/// Singular values at or below this are treated as numerically dependent.
const RANK_EPS: f64 = 1e-8;
/// A Jacobian row whose component orthogonal to the earlier rows is below this relative norm is
/// flagged as redundant.
const DEPENDENCY_EPS: f64 = 1e-7;
/// Absolute residual floor for reporting a violated constraint, independent of the user tolerance.
const CONFLICT_RESIDUAL_FLOOR: f64 = 1e-9;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Point2D {
    pub id: usize,
    pub x: f64,
    pub y: f64,
    pub fixed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineSegment2D {
    pub id: usize,
    pub p1_id: usize,
    pub p2_id: usize,
    /// Reference geometry: constrained like any other line, but never part of a profile loop.
    #[serde(default)]
    pub construction: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Circle2D {
    pub id: usize,
    pub center_id: usize,
    pub radius: f64,
    pub fixed_radius: bool,
    /// Reference geometry (never part of a profile loop).
    #[serde(default)]
    pub construction: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Arc2D {
    pub id: usize,
    pub center_id: usize,
    pub radius: f64,
    /// When false the radius is a solver variable (WP-20.1: arcs are live geometry).
    #[serde(default)]
    pub fixed_radius: bool,
    /// Reference geometry (never part of a profile loop).
    #[serde(default)]
    pub construction: bool,
    pub start_angle: f64,
    pub end_angle: f64,
}

/// A planar B-spline-ish curve driven by control points. Every control point is a
/// [`Point2D`] and therefore participates in the variable system exactly like any other point.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Spline2D {
    pub id: usize,
    pub control_point_ids: Vec<usize>,
    pub degree: usize,
    pub closed: bool,
    /// Reference geometry (never part of a profile loop).
    #[serde(default)]
    pub construction: bool,
}

/// Reference to a radius-bearing curve, so constraints can accept circles and arcs uniformly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CurveRef {
    Circle(usize),
    Arc(usize),
}

impl CurveRef {
    pub fn id(self) -> usize {
        match self {
            CurveRef::Circle(id) | CurveRef::Arc(id) => id,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SketchConstraint {
    Coincident {
        p1: usize,
        p2: usize,
    },
    Horizontal {
        line: usize,
    },
    Vertical {
        line: usize,
    },
    Parallel {
        line1: usize,
        line2: usize,
    },
    Perpendicular {
        line1: usize,
        line2: usize,
    },
    DistancePointPoint {
        p1: usize,
        p2: usize,
        dist: f64,
    },
    DistancePointLine {
        point: usize,
        line: usize,
        dist: f64,
    },
    TangentLineCircle {
        line: usize,
        circle: usize,
    },
    SymmetricPointsAboutAxis {
        p1: usize,
        p2: usize,
        axis_line: usize,
    },
    /// Signed angle from `line1` to `line2` in **degrees**, wrapped to `(-180, 180]`.
    Angle {
        line1: usize,
        line2: usize,
        angle_deg: f64,
    },
    /// `|line1| == |line2|`.
    EqualLength {
        line1: usize,
        line2: usize,
    },
    /// `radius(c1) == radius(c2)`.
    EqualRadius {
        c1: CurveRef,
        c2: CurveRef,
    },
    /// `center(c1) == center(c2)` (two equations).
    Concentric {
        c1: CurveRef,
        c2: CurveRef,
    },
    /// `point` is the midpoint of `line` (two equations).
    Midpoint {
        point: usize,
        line: usize,
    },
    /// `|point - center(curve)| == radius(curve)`.
    PointOnCircle {
        point: usize,
        curve: CurveRef,
    },
    /// `point` lies on the infinite line through `line` (signed distance = 0).
    PointOnLine {
        point: usize,
        line: usize,
    },
    FixX {
        point: usize,
        x: f64,
    },
    FixY {
        point: usize,
        y: f64,
    },
    /// Externally tangent: `assert arc` touches `line`.
    TangentArcLine {
        arc: usize,
        line: usize,
    },
    /// Externally tangent: `distance(center1, center2) == radius1 + radius2`.
    TangentArcArc {
        arc1: usize,
        arc2: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SketchSolveStatus {
    Converged,
    OverConstrained,
    UnderConstrained,
    /// The iteration budget ran out while the residual was still above tolerance, and nothing
    /// proves the constraints contradict each other. Raise `max_iters`; this is **not** a conflict.
    NotConverged,
    /// The sketch itself is malformed (out-of-range identifier, non-finite parameter, bad spline).
    InvalidInput,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SketchSolveError {
    PointOutOfRange {
        point: usize,
        count: usize,
        constraint: Option<usize>,
    },
    LineOutOfRange {
        line: usize,
        count: usize,
        constraint: Option<usize>,
    },
    CircleOutOfRange {
        circle: usize,
        count: usize,
        constraint: Option<usize>,
    },
    ArcOutOfRange {
        arc: usize,
        count: usize,
        constraint: Option<usize>,
    },
    SplineOutOfRange {
        spline: usize,
        count: usize,
    },
    /// Malformed user input that is not attributable to a stored entity index
    /// (for example a spline degree that would overflow `usize`).
    InvalidInput {
        reason: String,
    },
    NonFiniteValue {
        subject: String,
    },
    NonFiniteParameter {
        constraint: usize,
        field: String,
    },
    InvalidTolerance {
        tol: f64,
    },
    LinearAlgebra {
        reason: String,
    },
    InternalVariableOutOfRange {
        index: usize,
        count: usize,
    },
}

impl SketchSolveError {
    /// Constraint that produced the error, when the failure is attributable to one.
    pub fn constraint_index(&self) -> Option<usize> {
        match self {
            SketchSolveError::PointOutOfRange { constraint, .. }
            | SketchSolveError::LineOutOfRange { constraint, .. }
            | SketchSolveError::CircleOutOfRange { constraint, .. }
            | SketchSolveError::ArcOutOfRange { constraint, .. } => *constraint,
            SketchSolveError::NonFiniteParameter { constraint, .. } => Some(*constraint),
            SketchSolveError::SplineOutOfRange { .. }
            | SketchSolveError::InvalidInput { .. }
            | SketchSolveError::NonFiniteValue { .. }
            | SketchSolveError::InvalidTolerance { .. }
            | SketchSolveError::LinearAlgebra { .. }
            | SketchSolveError::InternalVariableOutOfRange { .. } => None,
        }
    }

    fn with_constraint(self, c_idx: usize) -> Self {
        match self {
            SketchSolveError::PointOutOfRange { point, count, .. } => SketchSolveError::PointOutOfRange {
                point,
                count,
                constraint: Some(c_idx),
            },
            SketchSolveError::LineOutOfRange { line, count, .. } => SketchSolveError::LineOutOfRange {
                line,
                count,
                constraint: Some(c_idx),
            },
            SketchSolveError::CircleOutOfRange { circle, count, .. } => SketchSolveError::CircleOutOfRange {
                circle,
                count,
                constraint: Some(c_idx),
            },
            SketchSolveError::ArcOutOfRange { arc, count, .. } => SketchSolveError::ArcOutOfRange {
                arc,
                count,
                constraint: Some(c_idx),
            },
            other => other,
        }
    }
}

impl fmt::Display for SketchSolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SketchSolveError::PointOutOfRange {
                point,
                count,
                constraint,
            } => match constraint {
                Some(c) => write!(
                    f,
                    "constraint #{c} references point #{point} but only {count} point(s) exist"
                ),
                None => write!(f, "point #{point} is out of range (only {count} point(s) exist)"),
            },
            SketchSolveError::LineOutOfRange {
                line,
                count,
                constraint,
            } => match constraint {
                Some(c) => write!(
                    f,
                    "constraint #{c} references line #{line} but only {count} line(s) exist"
                ),
                None => write!(f, "line #{line} is out of range (only {count} line(s) exist)"),
            },
            SketchSolveError::CircleOutOfRange {
                circle,
                count,
                constraint,
            } => match constraint {
                Some(c) => write!(
                    f,
                    "constraint #{c} references circle #{circle} but only {count} circle(s) exist"
                ),
                None => write!(f, "circle #{circle} is out of range (only {count} circle(s) exist)"),
            },
            SketchSolveError::ArcOutOfRange { arc, count, constraint } => match constraint {
                Some(c) => write!(f, "constraint #{c} references arc #{arc} but only {count} arc(s) exist"),
                None => write!(f, "arc #{arc} is out of range (only {count} arc(s) exist)"),
            },
            SketchSolveError::SplineOutOfRange { spline, count } => {
                write!(f, "spline #{spline} is out of range (only {count} spline(s) exist)")
            }
            SketchSolveError::InvalidInput { reason } => write!(f, "invalid input: {reason}"),
            SketchSolveError::NonFiniteValue { subject } => write!(f, "{subject} is not finite"),
            SketchSolveError::NonFiniteParameter { constraint, field } => {
                write!(f, "constraint #{constraint} has a non-finite parameter '{field}'")
            }
            SketchSolveError::InvalidTolerance { tol } => {
                write!(f, "tolerance must be finite and positive, got {tol}")
            }
            SketchSolveError::LinearAlgebra { reason } => write!(f, "linear algebra failure: {reason}"),
            SketchSolveError::InternalVariableOutOfRange { index, count } => {
                write!(f, "internal variable #{index} is out of range (count {count})")
            }
        }
    }
}

impl std::error::Error for SketchSolveError {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SketchSolveResult {
    pub status: SketchSolveStatus,
    pub dof: usize,
    pub max_residual: f64,
    pub iterations: usize,
    /// Constraints whose residual stayed above tolerance (a genuine conflict).
    pub conflicting_constraints: Vec<usize>,
    /// Constraints that added no rank to the Jacobian (duplicates / self-satisfied rows).
    #[serde(default)]
    pub redundant_constraints: Vec<usize>,
    /// Human readable reason when `status == InvalidInput`.
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct PlanarSketchSolver {
    pub points: Vec<Point2D>,
    pub lines: Vec<LineSegment2D>,
    pub circles: Vec<Circle2D>,
    pub arcs: Vec<Arc2D>,
    pub splines: Vec<Spline2D>,
    pub constraints: Vec<SketchConstraint>,
}

/// Immutable view of the packed variable vector and the per-entity column maps.
struct EvalCtx<'a> {
    x: &'a DVector<f64>,
    p_var: &'a [Option<usize>],
    c_var: &'a [Option<usize>],
    a_var: &'a [Option<usize>],
    n_vars: usize,
}

/// Accumulates residual rows together with the constraint that produced each row.
struct Rows {
    n: usize,
    residuals: Vec<f64>,
    rows: Vec<Vec<f64>>,
    owners: Vec<usize>,
}

impl Rows {
    fn new(n: usize) -> Self {
        Rows {
            n,
            residuals: Vec::new(),
            rows: Vec::new(),
            owners: Vec::new(),
        }
    }

    fn zero_row(&self) -> Vec<f64> {
        vec![0.0; self.n]
    }

    fn push(&mut self, owner: usize, residual: f64, row: Vec<f64>) {
        self.owners.push(owner);
        self.residuals.push(residual);
        self.rows.push(row);
    }
}

/// Bounds-checked Jacobian contribution of a point coordinate pair.
fn grad_point(row: &mut [f64], p_var: &[Option<usize>], id: usize, gx: f64, gy: f64) {
    if let Some(Some(idx)) = p_var.get(id).copied() {
        if idx + 1 < row.len() {
            row[idx] += gx;
            row[idx + 1] += gy;
        }
    }
}

/// Bounds-checked Jacobian contribution of a scalar (radius) variable.
fn grad_scalar(row: &mut [f64], var: Option<usize>, g: f64) {
    if let Some(idx) = var {
        if idx < row.len() {
            row[idx] += g;
        }
    }
}

/// Rows whose orthogonal component against all earlier rows is negligible.
fn dependent_rows(j: &DMatrix<f64>) -> Vec<usize> {
    let m = j.nrows();
    let n = j.ncols();
    let mut basis: Vec<Vec<f64>> = Vec::new();
    let mut dependent = Vec::new();
    for row in 0..m {
        let mut v: Vec<f64> = (0..n).map(|col| j[(row, col)]).collect();
        let norm0 = v.iter().map(|value| value * value).sum::<f64>().sqrt();
        if norm0 < GEOM_EPS {
            dependent.push(row);
            continue;
        }
        for axis in &basis {
            let projection: f64 = v.iter().zip(axis.iter()).map(|(a, b)| a * b).sum();
            for (component, base) in v.iter_mut().zip(axis.iter()) {
                *component -= projection * base;
            }
        }
        let norm = v.iter().map(|value| value * value).sum::<f64>().sqrt();
        if norm <= DEPENDENCY_EPS * norm0 {
            dependent.push(row);
        } else {
            for component in v.iter_mut() {
                *component /= norm;
            }
            basis.push(v);
        }
    }
    dependent
}

impl PlanarSketchSolver {
    pub fn add_point(&mut self, x: f64, y: f64, fixed: bool) -> usize {
        let id = self.points.len();
        self.points.push(Point2D { id, x, y, fixed });
        id
    }

    pub fn add_line(&mut self, p1_id: usize, p2_id: usize) -> usize {
        let id = self.lines.len();
        self.lines.push(LineSegment2D {
            id,
            p1_id,
            p2_id,
            construction: false,
        });
        id
    }

    /// A line that participates in constraints but is flagged as reference geometry.
    pub fn add_construction_line(&mut self, p1_id: usize, p2_id: usize) -> usize {
        let id = self.add_line(p1_id, p2_id);
        if let Some(line) = self.lines.last_mut() {
            line.construction = true;
        }
        id
    }

    pub fn add_circle(&mut self, center_id: usize, radius: f64, fixed_radius: bool) -> usize {
        let id = self.circles.len();
        self.circles.push(Circle2D {
            id,
            center_id,
            radius,
            fixed_radius,
            construction: false,
        });
        id
    }

    pub fn add_construction_circle(&mut self, center_id: usize, radius: f64, fixed_radius: bool) -> usize {
        let id = self.add_circle(center_id, radius, fixed_radius);
        if let Some(circle) = self.circles.last_mut() {
            circle.construction = true;
        }
        id
    }

    /// Adds an arc whose radius is a solver variable.
    pub fn add_arc(&mut self, center_id: usize, radius: f64, start_angle: f64, end_angle: f64) -> usize {
        self.add_arc_with_radius_flag(center_id, radius, start_angle, end_angle, false)
    }

    pub fn add_arc_with_radius_flag(
        &mut self,
        center_id: usize,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        fixed_radius: bool,
    ) -> usize {
        let id = self.arcs.len();
        self.arcs.push(Arc2D {
            id,
            center_id,
            radius,
            fixed_radius,
            construction: false,
            start_angle,
            end_angle,
        });
        id
    }

    pub fn add_construction_arc(&mut self, center_id: usize, radius: f64, start_angle: f64, end_angle: f64) -> usize {
        let id = self.add_arc(center_id, radius, start_angle, end_angle);
        if let Some(arc) = self.arcs.last_mut() {
            arc.construction = true;
        }
        id
    }

    /// Adds a spline driven by existing control points. Identifiers are validated immediately.
    pub fn add_spline(
        &mut self,
        control_point_ids: Vec<usize>,
        degree: usize,
        closed: bool,
    ) -> Result<usize, SketchSolveError> {
        if degree == 0 {
            return Err(SketchSolveError::InvalidInput {
                reason: "spline degree must be at least 1".to_string(),
            });
        }
        // `degree + 1` would overflow for absurd degrees; compare without adding.
        let required = match degree.checked_add(1) {
            Some(required) => required,
            None => {
                return Err(SketchSolveError::InvalidInput {
                    reason: format!("spline degree {degree} is too large to represent"),
                });
            }
        };
        if control_point_ids.len() < required {
            return Err(SketchSolveError::InvalidInput {
                reason: format!(
                    "degree {degree} needs at least {required} control points, got {}",
                    control_point_ids.len()
                ),
            });
        }
        for &pid in &control_point_ids {
            self.point_at(pid, None)?;
        }
        let id = self.splines.len();
        self.splines.push(Spline2D {
            id,
            control_point_ids,
            degree,
            closed,
            construction: false,
        });
        Ok(id)
    }

    pub fn add_constraint(&mut self, c: SketchConstraint) -> usize {
        let id = self.constraints.len();
        self.constraints.push(c);
        id
    }

    fn point_at(&self, id: usize, constraint: Option<usize>) -> Result<&Point2D, SketchSolveError> {
        self.points.get(id).ok_or(SketchSolveError::PointOutOfRange {
            point: id,
            count: self.points.len(),
            constraint,
        })
    }

    fn line_at(&self, id: usize, constraint: Option<usize>) -> Result<&LineSegment2D, SketchSolveError> {
        self.lines.get(id).ok_or(SketchSolveError::LineOutOfRange {
            line: id,
            count: self.lines.len(),
            constraint,
        })
    }

    fn circle_at(&self, id: usize, constraint: Option<usize>) -> Result<&Circle2D, SketchSolveError> {
        self.circles.get(id).ok_or(SketchSolveError::CircleOutOfRange {
            circle: id,
            count: self.circles.len(),
            constraint,
        })
    }

    fn arc_at(&self, id: usize, constraint: Option<usize>) -> Result<&Arc2D, SketchSolveError> {
        self.arcs.get(id).ok_or(SketchSolveError::ArcOutOfRange {
            arc: id,
            count: self.arcs.len(),
            constraint,
        })
    }

    fn curve_center_id(&self, curve: CurveRef, constraint: Option<usize>) -> Result<usize, SketchSolveError> {
        match curve {
            CurveRef::Circle(id) => Ok(self.circle_at(id, constraint)?.center_id),
            CurveRef::Arc(id) => Ok(self.arc_at(id, constraint)?.center_id),
        }
    }

    /// Validates every identifier and every numeric parameter before any solving happens.
    pub fn validate(&self) -> Result<(), SketchSolveError> {
        for line in &self.lines {
            self.point_at(line.p1_id, None)?;
            self.point_at(line.p2_id, None)?;
        }
        for circle in &self.circles {
            self.point_at(circle.center_id, None)?;
            if !circle.radius.is_finite() {
                return Err(SketchSolveError::NonFiniteValue {
                    subject: format!("circle #{} radius", circle.id),
                });
            }
        }
        for arc in &self.arcs {
            self.point_at(arc.center_id, None)?;
            if !arc.radius.is_finite() {
                return Err(SketchSolveError::NonFiniteValue {
                    subject: format!("arc #{} radius", arc.id),
                });
            }
            if !arc.start_angle.is_finite() || !arc.end_angle.is_finite() {
                return Err(SketchSolveError::NonFiniteValue {
                    subject: format!("arc #{} angle", arc.id),
                });
            }
        }
        for spline in &self.splines {
            let required = spline
                .degree
                .checked_add(1)
                .ok_or_else(|| SketchSolveError::InvalidInput {
                    reason: format!(
                        "spline #{} degree {} is too large to represent",
                        spline.id, spline.degree
                    ),
                })?;
            if spline.degree == 0 || spline.control_point_ids.len() < required {
                return Err(SketchSolveError::InvalidInput {
                    reason: format!(
                        "spline #{} has {} control point(s) but degree {} needs {required}",
                        spline.id,
                        spline.control_point_ids.len(),
                        spline.degree
                    ),
                });
            }
            for &pid in &spline.control_point_ids {
                self.point_at(pid, None)?;
            }
        }
        for (idx, constraint) in self.constraints.iter().enumerate() {
            self.validate_constraint(idx, constraint)?;
        }
        Ok(())
    }

    fn validate_constraint(&self, c_idx: usize, constraint: &SketchConstraint) -> Result<(), SketchSolveError> {
        use SketchConstraint::*;
        match constraint {
            Coincident { p1, p2 } => {
                self.point_at(*p1, None).map_err(|err| err.with_constraint(c_idx))?;
                self.point_at(*p2, None).map_err(|err| err.with_constraint(c_idx))?;
            }
            Horizontal { line } | Vertical { line } => {
                self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
            }
            Parallel { line1, line2 } | Perpendicular { line1, line2 } | EqualLength { line1, line2 } => {
                self.line_at(*line1, None).map_err(|err| err.with_constraint(c_idx))?;
                self.line_at(*line2, None).map_err(|err| err.with_constraint(c_idx))?;
            }
            DistancePointPoint { p1, p2, dist } => {
                self.point_at(*p1, None).map_err(|err| err.with_constraint(c_idx))?;
                self.point_at(*p2, None).map_err(|err| err.with_constraint(c_idx))?;
                finite_parameter(c_idx, "dist", *dist)?;
            }
            DistancePointLine { point, line, dist } => {
                self.point_at(*point, None).map_err(|err| err.with_constraint(c_idx))?;
                self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
                finite_parameter(c_idx, "dist", *dist)?;
            }
            TangentLineCircle { line, circle } => {
                self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
                self.circle_at(*circle, None)
                    .map_err(|err| err.with_constraint(c_idx))?;
            }
            SymmetricPointsAboutAxis { p1, p2, axis_line } => {
                self.point_at(*p1, None).map_err(|err| err.with_constraint(c_idx))?;
                self.point_at(*p2, None).map_err(|err| err.with_constraint(c_idx))?;
                self.line_at(*axis_line, None)
                    .map_err(|err| err.with_constraint(c_idx))?;
            }
            Angle {
                line1,
                line2,
                angle_deg,
            } => {
                self.line_at(*line1, None).map_err(|err| err.with_constraint(c_idx))?;
                self.line_at(*line2, None).map_err(|err| err.with_constraint(c_idx))?;
                finite_parameter(c_idx, "angle_deg", *angle_deg)?;
            }
            EqualRadius { c1, c2 } | Concentric { c1, c2 } => {
                self.curve_center_id(*c1, Some(c_idx))?;
                self.curve_center_id(*c2, Some(c_idx))?;
            }
            Midpoint { point, line } => {
                self.point_at(*point, None).map_err(|err| err.with_constraint(c_idx))?;
                self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
            }
            PointOnCircle { point, curve } => {
                self.point_at(*point, None).map_err(|err| err.with_constraint(c_idx))?;
                self.curve_center_id(*curve, Some(c_idx))?;
            }
            PointOnLine { point, line } => {
                self.point_at(*point, None).map_err(|err| err.with_constraint(c_idx))?;
                self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
            }
            FixX { point, x } => {
                self.point_at(*point, None).map_err(|err| err.with_constraint(c_idx))?;
                finite_parameter(c_idx, "x", *x)?;
            }
            FixY { point, y } => {
                self.point_at(*point, None).map_err(|err| err.with_constraint(c_idx))?;
                finite_parameter(c_idx, "y", *y)?;
            }
            TangentArcLine { arc, line } => {
                self.arc_at(*arc, None).map_err(|err| err.with_constraint(c_idx))?;
                self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
            }
            TangentArcArc { arc1, arc2 } => {
                self.arc_at(*arc1, None).map_err(|err| err.with_constraint(c_idx))?;
                self.arc_at(*arc2, None).map_err(|err| err.with_constraint(c_idx))?;
            }
        }
        Ok(())
    }

    fn build_var_map(&self) -> (Vec<Option<usize>>, Vec<Option<usize>>, Vec<Option<usize>>, usize) {
        let mut p_var = vec![None; self.points.len()];
        let mut c_var = vec![None; self.circles.len()];
        let mut a_var = vec![None; self.arcs.len()];
        let mut n_vars = 0;
        for (i, p) in self.points.iter().enumerate() {
            if !p.fixed {
                p_var[i] = Some(n_vars);
                n_vars += 2;
            }
        }
        for (i, c) in self.circles.iter().enumerate() {
            if !c.fixed_radius {
                c_var[i] = Some(n_vars);
                n_vars += 1;
            }
        }
        for (i, a) in self.arcs.iter().enumerate() {
            if !a.fixed_radius {
                a_var[i] = Some(n_vars);
                n_vars += 1;
            }
        }
        (p_var, c_var, a_var, n_vars)
    }

    /// Clamps every free radius variable in place so downstream reporting sees the same values
    /// that `unpack_vars` stores (radii are positive magnitudes, floor 1e-6).
    fn clamp_radius_vars(
        &self,
        x: &mut DVector<f64>,
        c_var: &[Option<usize>],
        a_var: &[Option<usize>],
    ) -> Result<(), SketchSolveError> {
        let values = x.as_mut_slice();
        for idx in c_var.iter().chain(a_var.iter()).flatten() {
            if let Some(slot) = values.get_mut(*idx) {
                *slot = slot.abs().max(1e-6);
            }
        }
        Ok(())
    }

    fn pack_vars(
        &self,
        p_var: &[Option<usize>],
        c_var: &[Option<usize>],
        a_var: &[Option<usize>],
        n_vars: usize,
    ) -> Result<DVector<f64>, SketchSolveError> {
        let mut x = DVector::zeros(n_vars);
        {
            let values = x.as_mut_slice();
            for (i, v) in p_var.iter().enumerate() {
                if let Some(idx) = v {
                    *slot_mut(values, *idx, n_vars)? = self.points[i].x;
                    *slot_mut(values, *idx + 1, n_vars)? = self.points[i].y;
                }
            }
            for (i, v) in c_var.iter().enumerate() {
                if let Some(idx) = v {
                    *slot_mut(values, *idx, n_vars)? = self.circles[i].radius;
                }
            }
            for (i, v) in a_var.iter().enumerate() {
                if let Some(idx) = v {
                    *slot_mut(values, *idx, n_vars)? = self.arcs[i].radius;
                }
            }
        }
        Ok(x)
    }

    fn unpack_vars(&mut self, ctx: &EvalCtx) -> Result<(), SketchSolveError> {
        let values = ctx.x.as_slice();
        for (i, v) in ctx.p_var.iter().enumerate() {
            if let Some(idx) = v {
                let x = *values.get(*idx).ok_or(SketchSolveError::InternalVariableOutOfRange {
                    index: *idx,
                    count: values.len(),
                })?;
                let y = *values
                    .get(*idx + 1)
                    .ok_or(SketchSolveError::InternalVariableOutOfRange {
                        index: *idx + 1,
                        count: values.len(),
                    })?;
                self.points[i].x = x;
                self.points[i].y = y;
            }
        }
        for (i, v) in ctx.c_var.iter().enumerate() {
            if let Some(idx) = v {
                let value = *values.get(*idx).ok_or(SketchSolveError::InternalVariableOutOfRange {
                    index: *idx,
                    count: values.len(),
                })?;
                self.circles[i].radius = value.abs().max(1e-6);
            }
        }
        for (i, v) in ctx.a_var.iter().enumerate() {
            if let Some(idx) = v {
                let value = *values.get(*idx).ok_or(SketchSolveError::InternalVariableOutOfRange {
                    index: *idx,
                    count: values.len(),
                })?;
                self.arcs[i].radius = value.abs().max(1e-6);
            }
        }
        Ok(())
    }

    fn var_value(&self, ctx: &EvalCtx, idx: Option<usize>) -> Result<Option<f64>, SketchSolveError> {
        match idx {
            None => Ok(None),
            Some(idx) => {
                let value = *ctx
                    .x
                    .as_slice()
                    .get(idx)
                    .ok_or(SketchSolveError::InternalVariableOutOfRange {
                        index: idx,
                        count: ctx.n_vars,
                    })?;
                Ok(Some(value))
            }
        }
    }

    fn point_xy(&self, id: usize, ctx: &EvalCtx) -> Result<(f64, f64), SketchSolveError> {
        let point = self.point_at(id, None)?;
        match ctx.p_var.get(id).copied().flatten() {
            Some(idx) => {
                let x = *ctx
                    .x
                    .as_slice()
                    .get(idx)
                    .ok_or(SketchSolveError::InternalVariableOutOfRange {
                        index: idx,
                        count: ctx.n_vars,
                    })?;
                let y = *ctx
                    .x
                    .as_slice()
                    .get(idx + 1)
                    .ok_or(SketchSolveError::InternalVariableOutOfRange {
                        index: idx + 1,
                        count: ctx.n_vars,
                    })?;
                Ok((x, y))
            }
            None => Ok((point.x, point.y)),
        }
    }

    fn circle_radius(&self, id: usize, ctx: &EvalCtx) -> Result<f64, SketchSolveError> {
        let circle = self.circle_at(id, None)?;
        match self.var_value(ctx, ctx.c_var.get(id).copied().flatten())? {
            Some(value) => Ok(value),
            None => Ok(circle.radius),
        }
    }

    fn arc_radius(&self, id: usize, ctx: &EvalCtx) -> Result<f64, SketchSolveError> {
        let arc = self.arc_at(id, None)?;
        match self.var_value(ctx, ctx.a_var.get(id).copied().flatten())? {
            Some(value) => Ok(value),
            None => Ok(arc.radius),
        }
    }

    fn curve_radius(&self, curve: CurveRef, ctx: &EvalCtx) -> Result<f64, SketchSolveError> {
        match curve {
            CurveRef::Circle(id) => self.circle_radius(id, ctx),
            CurveRef::Arc(id) => self.arc_radius(id, ctx),
        }
    }

    fn curve_radius_var(&self, curve: CurveRef, ctx: &EvalCtx) -> Option<usize> {
        match curve {
            CurveRef::Circle(id) => ctx.c_var.get(id).copied().flatten(),
            CurveRef::Arc(id) => ctx.a_var.get(id).copied().flatten(),
        }
    }

    fn eval_residual_and_jacobian(
        &self,
        ctx: &EvalCtx,
    ) -> Result<(DVector<f64>, DMatrix<f64>, Vec<usize>), SketchSolveError> {
        use SketchConstraint::*;
        let mut rows = Rows::new(ctx.n_vars);

        for (c_idx, constraint) in self.constraints.iter().enumerate() {
            match constraint {
                Coincident { p1, p2 } => {
                    let (x1, y1) = self.point_xy(*p1, ctx)?;
                    let (x2, y2) = self.point_xy(*p2, ctx)?;
                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, *p1, 1.0, 0.0);
                    grad_point(&mut row, ctx.p_var, *p2, -1.0, 0.0);
                    rows.push(c_idx, x1 - x2, row);

                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, *p1, 0.0, 1.0);
                    grad_point(&mut row, ctx.p_var, *p2, 0.0, -1.0);
                    rows.push(c_idx, y1 - y2, row);
                }
                Horizontal { line } => {
                    let l = self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
                    let (_, y1) = self.point_xy(l.p1_id, ctx)?;
                    let (_, y2) = self.point_xy(l.p2_id, ctx)?;
                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, l.p1_id, 0.0, -1.0);
                    grad_point(&mut row, ctx.p_var, l.p2_id, 0.0, 1.0);
                    rows.push(c_idx, y2 - y1, row);
                }
                Vertical { line } => {
                    let l = self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
                    let (x1, _) = self.point_xy(l.p1_id, ctx)?;
                    let (x2, _) = self.point_xy(l.p2_id, ctx)?;
                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, l.p1_id, -1.0, 0.0);
                    grad_point(&mut row, ctx.p_var, l.p2_id, 1.0, 0.0);
                    rows.push(c_idx, x2 - x1, row);
                }
                Parallel { line1, line2 } => {
                    let l1 = self.line_at(*line1, None).map_err(|err| err.with_constraint(c_idx))?;
                    let l2 = self.line_at(*line2, None).map_err(|err| err.with_constraint(c_idx))?;
                    let (x1, y1) = self.point_xy(l1.p1_id, ctx)?;
                    let (x2, y2) = self.point_xy(l1.p2_id, ctx)?;
                    let (x3, y3) = self.point_xy(l2.p1_id, ctx)?;
                    let (x4, y4) = self.point_xy(l2.p2_id, ctx)?;
                    let dx1 = x2 - x1;
                    let dy1 = y2 - y1;
                    let dx2 = x4 - x3;
                    let dy2 = y4 - y3;
                    let n1 = (dx1 * dx1 + dy1 * dy1).sqrt().max(GEOM_EPS);
                    let n2 = (dx2 * dx2 + dy2 * dy2).sqrt().max(GEOM_EPS);
                    let cross = dx1 * dy2 - dy1 * dx2;
                    let val = cross / (n1 * n2);

                    let d_dx1 = (dy2 * n1 * n2 - cross * n2 * (dx1 / n1)) / (n1 * n1 * n2 * n2);
                    let d_dy1 = (-dx2 * n1 * n2 - cross * n2 * (dy1 / n1)) / (n1 * n1 * n2 * n2);
                    let d_dx2 = (-dy1 * n1 * n2 - cross * n1 * (dx2 / n2)) / (n1 * n1 * n2 * n2);
                    let d_dy2 = (dx1 * n1 * n2 - cross * n1 * (dy2 / n2)) / (n1 * n1 * n2 * n2);

                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, l1.p1_id, -d_dx1, -d_dy1);
                    grad_point(&mut row, ctx.p_var, l1.p2_id, d_dx1, d_dy1);
                    grad_point(&mut row, ctx.p_var, l2.p1_id, -d_dx2, -d_dy2);
                    grad_point(&mut row, ctx.p_var, l2.p2_id, d_dx2, d_dy2);
                    rows.push(c_idx, val, row);
                }
                Perpendicular { line1, line2 } => {
                    let l1 = self.line_at(*line1, None).map_err(|err| err.with_constraint(c_idx))?;
                    let l2 = self.line_at(*line2, None).map_err(|err| err.with_constraint(c_idx))?;
                    let (x1, y1) = self.point_xy(l1.p1_id, ctx)?;
                    let (x2, y2) = self.point_xy(l1.p2_id, ctx)?;
                    let (x3, y3) = self.point_xy(l2.p1_id, ctx)?;
                    let (x4, y4) = self.point_xy(l2.p2_id, ctx)?;
                    let dx1 = x2 - x1;
                    let dy1 = y2 - y1;
                    let dx2 = x4 - x3;
                    let dy2 = y4 - y3;
                    let n1 = (dx1 * dx1 + dy1 * dy1).sqrt().max(GEOM_EPS);
                    let n2 = (dx2 * dx2 + dy2 * dy2).sqrt().max(GEOM_EPS);
                    let dot = dx1 * dx2 + dy1 * dy2;
                    let val = dot / (n1 * n2);

                    let d_dx1 = (dx2 * n1 * n2 - dot * n2 * (dx1 / n1)) / (n1 * n1 * n2 * n2);
                    let d_dy1 = (dy2 * n1 * n2 - dot * n2 * (dy1 / n1)) / (n1 * n1 * n2 * n2);
                    let d_dx2 = (dx1 * n1 * n2 - dot * n1 * (dx2 / n2)) / (n1 * n1 * n2 * n2);
                    let d_dy2 = (dy1 * n1 * n2 - dot * n1 * (dy2 / n2)) / (n1 * n1 * n2 * n2);

                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, l1.p1_id, -d_dx1, -d_dy1);
                    grad_point(&mut row, ctx.p_var, l1.p2_id, d_dx1, d_dy1);
                    grad_point(&mut row, ctx.p_var, l2.p1_id, -d_dx2, -d_dy2);
                    grad_point(&mut row, ctx.p_var, l2.p2_id, d_dx2, d_dy2);
                    rows.push(c_idx, val, row);
                }
                DistancePointPoint { p1, p2, dist } => {
                    let (x1, y1) = self.point_xy(*p1, ctx)?;
                    let (x2, y2) = self.point_xy(*p2, ctx)?;
                    let dx = x1 - x2;
                    let dy = y1 - y2;
                    let len = (dx * dx + dy * dy).sqrt().max(GEOM_EPS);
                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, *p1, dx / len, dy / len);
                    grad_point(&mut row, ctx.p_var, *p2, -dx / len, -dy / len);
                    rows.push(c_idx, len - dist, row);
                }
                DistancePointLine { point, line, dist } => {
                    let l = self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
                    let (xp, yp) = self.point_xy(*point, ctx)?;
                    let (x1, y1) = self.point_xy(l.p1_id, ctx)?;
                    let (x2, y2) = self.point_xy(l.p2_id, ctx)?;
                    let dx = x2 - x1;
                    let dy = y2 - y1;
                    let len = (dx * dx + dy * dy).sqrt().max(GEOM_EPS);
                    let num = dx * (yp - y1) - dy * (xp - x1);
                    let signed_d = num / len;

                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, *point, -dy / len, dx / len);
                    let d_x1 = (-(yp - y1) + dy) / len + num * dx / (len * len * len);
                    let d_y1 = ((xp - x1) - dx) / len + num * dy / (len * len * len);
                    let d_x2 = (yp - y1) / len - num * dx / (len * len * len);
                    let d_y2 = -(xp - x1) / len - num * dy / (len * len * len);
                    grad_point(&mut row, ctx.p_var, l.p1_id, d_x1, d_y1);
                    grad_point(&mut row, ctx.p_var, l.p2_id, d_x2, d_y2);
                    rows.push(c_idx, signed_d - dist, row);
                }
                TangentLineCircle { line, circle } => {
                    let l = self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
                    let circ = self
                        .circle_at(*circle, None)
                        .map_err(|err| err.with_constraint(c_idx))?;
                    let (xc, yc) = self.point_xy(circ.center_id, ctx)?;
                    let r = self.circle_radius(*circle, ctx)?;
                    let (x1, y1) = self.point_xy(l.p1_id, ctx)?;
                    let (x2, y2) = self.point_xy(l.p2_id, ctx)?;
                    let dx = x2 - x1;
                    let dy = y2 - y1;
                    let len = (dx * dx + dy * dy).sqrt().max(GEOM_EPS);
                    let num = dx * (yc - y1) - dy * (xc - x1);
                    let sign = if num >= 0.0 { 1.0 } else { -1.0 };
                    let abs_d = num.abs() / len;

                    let mut row = rows.zero_row();
                    grad_point(
                        &mut row,
                        ctx.p_var,
                        circ.center_id,
                        sign * (-dy / len),
                        sign * (dx / len),
                    );
                    let d_x1 = sign * ((-(yc - y1) + dy) / len + num * dx / (len * len * len));
                    let d_y1 = sign * (((xc - x1) - dx) / len + num * dy / (len * len * len));
                    let d_x2 = sign * ((yc - y1) / len - num * dx / (len * len * len));
                    let d_y2 = sign * (-(xc - x1) / len - num * dy / (len * len * len));
                    grad_point(&mut row, ctx.p_var, l.p1_id, d_x1, d_y1);
                    grad_point(&mut row, ctx.p_var, l.p2_id, d_x2, d_y2);
                    grad_scalar(&mut row, ctx.c_var.get(*circle).copied().flatten(), -1.0);
                    rows.push(c_idx, abs_d - r, row);
                }
                SymmetricPointsAboutAxis { p1, p2, axis_line } => {
                    let l = self
                        .line_at(*axis_line, None)
                        .map_err(|err| err.with_constraint(c_idx))?;
                    let (x1, y1) = self.point_xy(*p1, ctx)?;
                    let (x2, y2) = self.point_xy(*p2, ctx)?;
                    let (ax1, ay1) = self.point_xy(l.p1_id, ctx)?;
                    let (ax2, ay2) = self.point_xy(l.p2_id, ctx)?;
                    let dx = ax2 - ax1;
                    let dy = ay2 - ay1;
                    let len = (dx * dx + dy * dy).sqrt().max(GEOM_EPS);

                    let mx = 0.5 * (x1 + x2);
                    let my = 0.5 * (y1 + y2);

                    // Eq 1: midpoint lies on axis line: (dx*(my - ay1) - dy*(mx - ax1)) / len = 0
                    let num1 = dx * (my - ay1) - dy * (mx - ax1);
                    let mut r1 = rows.zero_row();
                    grad_point(&mut r1, ctx.p_var, *p1, -0.5 * dy / len, 0.5 * dx / len);
                    grad_point(&mut r1, ctx.p_var, *p2, -0.5 * dy / len, 0.5 * dx / len);
                    let d_ax1 = (-(my - ay1) + dy) / len + num1 * dx / (len * len * len);
                    let d_ay1 = ((mx - ax1) - dx) / len + num1 * dy / (len * len * len);
                    let d_ax2 = (my - ay1) / len - num1 * dx / (len * len * len);
                    let d_ay2 = -(mx - ax1) / len - num1 * dy / (len * len * len);
                    grad_point(&mut r1, ctx.p_var, l.p1_id, d_ax1, d_ay1);
                    grad_point(&mut r1, ctx.p_var, l.p2_id, d_ax2, d_ay2);
                    rows.push(c_idx, num1 / len, r1);

                    // Eq 2: segment p1-p2 is perpendicular to axis: ((x2-x1)*dx + (y2-y1)*dy) / len = 0
                    let num2 = (x2 - x1) * dx + (y2 - y1) * dy;
                    let mut r2 = rows.zero_row();
                    grad_point(&mut r2, ctx.p_var, *p1, -dx / len, -dy / len);
                    grad_point(&mut r2, ctx.p_var, *p2, dx / len, dy / len);
                    grad_point(
                        &mut r2,
                        ctx.p_var,
                        l.p1_id,
                        -(x2 - x1) / len + num2 * dx / (len * len * len),
                        -(y2 - y1) / len + num2 * dy / (len * len * len),
                    );
                    grad_point(
                        &mut r2,
                        ctx.p_var,
                        l.p2_id,
                        (x2 - x1) / len - num2 * dx / (len * len * len),
                        (y2 - y1) / len - num2 * dy / (len * len * len),
                    );
                    rows.push(c_idx, num2 / len, r2);
                }
                Angle {
                    line1,
                    line2,
                    angle_deg,
                } => {
                    let l1 = self.line_at(*line1, None).map_err(|err| err.with_constraint(c_idx))?;
                    let l2 = self.line_at(*line2, None).map_err(|err| err.with_constraint(c_idx))?;
                    let (x1, y1) = self.point_xy(l1.p1_id, ctx)?;
                    let (x2, y2) = self.point_xy(l1.p2_id, ctx)?;
                    let (x3, y3) = self.point_xy(l2.p1_id, ctx)?;
                    let (x4, y4) = self.point_xy(l2.p2_id, ctx)?;
                    let ax = x2 - x1;
                    let ay = y2 - y1;
                    let bx = x4 - x3;
                    let by = y4 - y3;
                    let cross = ax * by - ay * bx;
                    let dot = ax * bx + ay * by;
                    let theta = cross.atan2(dot);
                    let target = angle_deg.to_radians();
                    let diff = (theta - target + std::f64::consts::PI).rem_euclid(2.0 * std::f64::consts::PI)
                        - std::f64::consts::PI;
                    let denom = (cross * cross + dot * dot).max(GEOM_EPS);
                    let d_ax = (dot * by - cross * bx) / denom;
                    let d_ay = -(dot * bx + cross * by) / denom;
                    let d_bx = -(dot * ay + cross * ax) / denom;
                    let d_by = (dot * ax - cross * ay) / denom;

                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, l1.p1_id, -d_ax, -d_ay);
                    grad_point(&mut row, ctx.p_var, l1.p2_id, d_ax, d_ay);
                    grad_point(&mut row, ctx.p_var, l2.p1_id, -d_bx, -d_by);
                    grad_point(&mut row, ctx.p_var, l2.p2_id, d_bx, d_by);
                    rows.push(c_idx, diff, row);
                }
                EqualLength { line1, line2 } => {
                    let l1 = self.line_at(*line1, None).map_err(|err| err.with_constraint(c_idx))?;
                    let l2 = self.line_at(*line2, None).map_err(|err| err.with_constraint(c_idx))?;
                    let (x1, y1) = self.point_xy(l1.p1_id, ctx)?;
                    let (x2, y2) = self.point_xy(l1.p2_id, ctx)?;
                    let (x3, y3) = self.point_xy(l2.p1_id, ctx)?;
                    let (x4, y4) = self.point_xy(l2.p2_id, ctx)?;
                    let ax = x2 - x1;
                    let ay = y2 - y1;
                    let bx = x4 - x3;
                    let by = y4 - y3;
                    let len_a = (ax * ax + ay * ay).sqrt().max(GEOM_EPS);
                    let len_b = (bx * bx + by * by).sqrt().max(GEOM_EPS);

                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, l1.p1_id, -ax / len_a, -ay / len_a);
                    grad_point(&mut row, ctx.p_var, l1.p2_id, ax / len_a, ay / len_a);
                    grad_point(&mut row, ctx.p_var, l2.p1_id, bx / len_b, by / len_b);
                    grad_point(&mut row, ctx.p_var, l2.p2_id, -bx / len_b, -by / len_b);
                    rows.push(c_idx, len_a - len_b, row);
                }
                EqualRadius { c1, c2 } => {
                    let r1 = self.curve_radius(*c1, ctx)?;
                    let r2 = self.curve_radius(*c2, ctx)?;
                    let mut row = rows.zero_row();
                    grad_scalar(&mut row, self.curve_radius_var(*c1, ctx), 1.0);
                    grad_scalar(&mut row, self.curve_radius_var(*c2, ctx), -1.0);
                    rows.push(c_idx, r1 - r2, row);
                }
                Concentric { c1, c2 } => {
                    let center1 = self.curve_center_id(*c1, Some(c_idx))?;
                    let center2 = self.curve_center_id(*c2, Some(c_idx))?;
                    let (x1, y1) = self.point_xy(center1, ctx)?;
                    let (x2, y2) = self.point_xy(center2, ctx)?;
                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, center1, 1.0, 0.0);
                    grad_point(&mut row, ctx.p_var, center2, -1.0, 0.0);
                    rows.push(c_idx, x1 - x2, row);

                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, center1, 0.0, 1.0);
                    grad_point(&mut row, ctx.p_var, center2, 0.0, -1.0);
                    rows.push(c_idx, y1 - y2, row);
                }
                Midpoint { point, line } => {
                    let l = self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
                    let (xp, yp) = self.point_xy(*point, ctx)?;
                    let (x1, y1) = self.point_xy(l.p1_id, ctx)?;
                    let (x2, y2) = self.point_xy(l.p2_id, ctx)?;
                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, *point, 1.0, 0.0);
                    grad_point(&mut row, ctx.p_var, l.p1_id, -0.5, 0.0);
                    grad_point(&mut row, ctx.p_var, l.p2_id, -0.5, 0.0);
                    rows.push(c_idx, xp - 0.5 * (x1 + x2), row);

                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, *point, 0.0, 1.0);
                    grad_point(&mut row, ctx.p_var, l.p1_id, 0.0, -0.5);
                    grad_point(&mut row, ctx.p_var, l.p2_id, 0.0, -0.5);
                    rows.push(c_idx, yp - 0.5 * (y1 + y2), row);
                }
                PointOnCircle { point, curve } => {
                    let center = self.curve_center_id(*curve, Some(c_idx))?;
                    let radius = self.curve_radius(*curve, ctx)?;
                    let (xp, yp) = self.point_xy(*point, ctx)?;
                    let (xc, yc) = self.point_xy(center, ctx)?;
                    let dx = xp - xc;
                    let dy = yp - yc;
                    let len = (dx * dx + dy * dy).sqrt().max(GEOM_EPS);
                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, *point, dx / len, dy / len);
                    grad_point(&mut row, ctx.p_var, center, -dx / len, -dy / len);
                    grad_scalar(&mut row, self.curve_radius_var(*curve, ctx), -1.0);
                    rows.push(c_idx, len - radius, row);
                }
                PointOnLine { point, line } => {
                    let l = self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
                    let (xp, yp) = self.point_xy(*point, ctx)?;
                    let (x1, y1) = self.point_xy(l.p1_id, ctx)?;
                    let (x2, y2) = self.point_xy(l.p2_id, ctx)?;
                    let dx = x2 - x1;
                    let dy = y2 - y1;
                    let len = (dx * dx + dy * dy).sqrt().max(GEOM_EPS);
                    let num = dx * (yp - y1) - dy * (xp - x1);

                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, *point, -dy / len, dx / len);
                    let d_x1 = (-(yp - y1) + dy) / len + num * dx / (len * len * len);
                    let d_y1 = ((xp - x1) - dx) / len + num * dy / (len * len * len);
                    let d_x2 = (yp - y1) / len - num * dx / (len * len * len);
                    let d_y2 = -(xp - x1) / len - num * dy / (len * len * len);
                    grad_point(&mut row, ctx.p_var, l.p1_id, d_x1, d_y1);
                    grad_point(&mut row, ctx.p_var, l.p2_id, d_x2, d_y2);
                    rows.push(c_idx, num / len, row);
                }
                FixX { point, x } => {
                    let (px, _) = self.point_xy(*point, ctx)?;
                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, *point, 1.0, 0.0);
                    rows.push(c_idx, px - x, row);
                }
                FixY { point, y } => {
                    let (_, py) = self.point_xy(*point, ctx)?;
                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, *point, 0.0, 1.0);
                    rows.push(c_idx, py - y, row);
                }
                TangentArcLine { arc, line } => {
                    let a = self.arc_at(*arc, None).map_err(|err| err.with_constraint(c_idx))?;
                    let l = self.line_at(*line, None).map_err(|err| err.with_constraint(c_idx))?;
                    let (xc, yc) = self.point_xy(a.center_id, ctx)?;
                    let r = self.arc_radius(*arc, ctx)?;
                    let (x1, y1) = self.point_xy(l.p1_id, ctx)?;
                    let (x2, y2) = self.point_xy(l.p2_id, ctx)?;
                    let dx = x2 - x1;
                    let dy = y2 - y1;
                    let len = (dx * dx + dy * dy).sqrt().max(GEOM_EPS);
                    let num = dx * (yc - y1) - dy * (xc - x1);
                    let sign = if num >= 0.0 { 1.0 } else { -1.0 };
                    let abs_d = num.abs() / len;

                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, a.center_id, sign * (-dy / len), sign * (dx / len));
                    let d_x1 = sign * ((-(yc - y1) + dy) / len + num * dx / (len * len * len));
                    let d_y1 = sign * (((xc - x1) - dx) / len + num * dy / (len * len * len));
                    let d_x2 = sign * ((yc - y1) / len - num * dx / (len * len * len));
                    let d_y2 = sign * (-(xc - x1) / len - num * dy / (len * len * len));
                    grad_point(&mut row, ctx.p_var, l.p1_id, d_x1, d_y1);
                    grad_point(&mut row, ctx.p_var, l.p2_id, d_x2, d_y2);
                    grad_scalar(&mut row, ctx.a_var.get(*arc).copied().flatten(), -1.0);
                    rows.push(c_idx, abs_d - r, row);
                }
                TangentArcArc { arc1, arc2 } => {
                    let a1 = self.arc_at(*arc1, None).map_err(|err| err.with_constraint(c_idx))?;
                    let a2 = self.arc_at(*arc2, None).map_err(|err| err.with_constraint(c_idx))?;
                    let r1 = self.arc_radius(*arc1, ctx)?;
                    let r2 = self.arc_radius(*arc2, ctx)?;
                    let (x1, y1) = self.point_xy(a1.center_id, ctx)?;
                    let (x2, y2) = self.point_xy(a2.center_id, ctx)?;
                    let dx = x1 - x2;
                    let dy = y1 - y2;
                    let len = (dx * dx + dy * dy).sqrt().max(GEOM_EPS);

                    let mut row = rows.zero_row();
                    grad_point(&mut row, ctx.p_var, a1.center_id, dx / len, dy / len);
                    grad_point(&mut row, ctx.p_var, a2.center_id, -dx / len, -dy / len);
                    grad_scalar(&mut row, ctx.a_var.get(*arc1).copied().flatten(), -1.0);
                    grad_scalar(&mut row, ctx.a_var.get(*arc2).copied().flatten(), -1.0);
                    rows.push(c_idx, len - (r1 + r2), row);
                }
            }
        }

        let m = rows.residuals.len();
        let mut jac = DMatrix::zeros(m, ctx.n_vars);
        for (i, row) in rows.rows.iter().enumerate() {
            for (j, value) in row.iter().enumerate() {
                jac[(i, j)] = *value;
            }
        }
        Ok((DVector::from_vec(rows.residuals), jac, rows.owners))
    }

    /// Solves with explicit error reporting for malformed sketches.
    ///
    /// Over-definition is **not** an error: it is reported through
    /// [`SketchSolveResult::status`], [`SketchSolveResult::conflicting_constraints`] and
    /// [`SketchSolveResult::redundant_constraints`].
    pub fn try_solve(&mut self, max_iters: usize, tol: f64) -> Result<SketchSolveResult, SketchSolveError> {
        if !tol.is_finite() || tol <= 0.0 {
            return Err(SketchSolveError::InvalidTolerance { tol });
        }
        self.validate()?;

        let (p_var, c_var, a_var, n_vars) = self.build_var_map();

        if self.constraints.is_empty() {
            return Ok(SketchSolveResult {
                status: if n_vars == 0 {
                    SketchSolveStatus::Converged
                } else {
                    SketchSolveStatus::UnderConstrained
                },
                dof: n_vars,
                max_residual: 0.0,
                iterations: 0,
                conflicting_constraints: vec![],
                redundant_constraints: vec![],
                error: None,
            });
        }

        if n_vars == 0 {
            // Every entity is fixed: there is nothing to solve, but the constraints can still be
            // violated. Report that instead of claiming a converged sketch.
            let empty = DVector::zeros(0);
            let fixed_ctx = EvalCtx {
                x: &empty,
                p_var: &p_var,
                c_var: &c_var,
                a_var: &a_var,
                n_vars: 0,
            };
            let (r, _, owners) = self.eval_residual_and_jacobian(&fixed_ctx)?;
            let mut conflicting: Vec<usize> = Vec::new();
            let conflict_tol = tol.max(CONFLICT_RESIDUAL_FLOOR);
            for (row, residual) in r.iter().enumerate() {
                if residual.abs() > conflict_tol {
                    if let Some(&owner) = owners.get(row) {
                        if !conflicting.contains(&owner) {
                            conflicting.push(owner);
                        }
                    }
                }
            }
            conflicting.sort_unstable();
            let status = if conflicting.is_empty() {
                SketchSolveStatus::Converged
            } else {
                SketchSolveStatus::OverConstrained
            };
            return Ok(SketchSolveResult {
                status,
                dof: 0,
                max_residual: r.iter().map(|v| v.abs()).fold(0.0, f64::max),
                iterations: 0,
                conflicting_constraints: conflicting,
                redundant_constraints: vec![],
                error: None,
            });
        }

        let mut x = self.pack_vars(&p_var, &c_var, &a_var, n_vars)?;
        let mut lambda = 1e-6;
        let mut iters = 0;

        for iter in 0..max_iters {
            iters = iter + 1;
            let current = EvalCtx {
                x: &x,
                p_var: &p_var,
                c_var: &c_var,
                a_var: &a_var,
                n_vars,
            };
            let (r, j, _) = self.eval_residual_and_jacobian(&current)?;
            let max_res = r.iter().map(|v| v.abs()).fold(0.0, f64::max);
            if max_res < tol {
                break;
            }

            let svd = j.clone().svd(true, true);
            let (Some(u), Some(vt)) = (svd.u.as_ref(), svd.v_t.as_ref()) else {
                return Err(SketchSolveError::LinearAlgebra {
                    reason: "SVD returned no left/right singular vectors".to_string(),
                });
            };
            let mut delta = DVector::zeros(n_vars);
            for (i, &s) in svd.singular_values.iter().enumerate() {
                if s > RANK_EPS {
                    let coeff = (s / (s * s + lambda)) * u.column(i).dot(&r);
                    delta -= vt.row(i).transpose() * coeff;
                }
            }

            if delta.iter().any(|v| !v.is_finite()) {
                lambda *= 10.0;
                continue;
            }

            let candidate = &x + &delta;
            let candidate_ctx = EvalCtx {
                x: &candidate,
                p_var: &p_var,
                c_var: &c_var,
                a_var: &a_var,
                n_vars,
            };
            let (r_cand, _, _) = self.eval_residual_and_jacobian(&candidate_ctx)?;
            if r_cand.norm_squared() <= r.norm_squared() + 1e-18 {
                x = candidate;
                lambda = (lambda * 0.3).max(1e-12);
                let candidate_max = r_cand.iter().map(|v| v.abs()).fold(0.0, f64::max);
                if candidate_max < tol {
                    break;
                }
            } else {
                lambda = (lambda * 5.0).min(1e6);
            }
        }

        // FIX-4: clamp free radii *before* the reporting residual, so the reported residual always
        // describes the geometry that is actually stored on the sketch.
        self.clamp_radius_vars(&mut x, &c_var, &a_var)?;

        // Report against the final geometry, not against a rejected trial step.
        let final_ctx = EvalCtx {
            x: &x,
            p_var: &p_var,
            c_var: &c_var,
            a_var: &a_var,
            n_vars,
        };
        let (r_final, j_final, owners_final) = self.eval_residual_and_jacobian(&final_ctx)?;
        self.unpack_vars(&final_ctx)?;

        let max_res = r_final.iter().map(|v| v.abs()).fold(0.0, f64::max);
        let svd = j_final.clone().svd(true, false);
        let rank = svd.singular_values.iter().filter(|&&s| s > RANK_EPS).count();
        let dof = n_vars.saturating_sub(rank);

        // FIX-2/FIX-3: a residual that cannot be removed by *any* step of the Jacobian is a real
        // conflict; a residual that lies inside the range of J is merely "not converged yet".
        // `unavoidable` is the norm of the residual projected onto the orthogonal complement of
        // range(J): ||r||^2 - sum_{i < rank} (u_i . r)^2.
        let total: f64 = r_final.iter().map(|v| v * v).sum();
        let mut removable = 0.0;
        if let Some(u) = svd.u.as_ref() {
            for column in 0..rank {
                let projection = u.column(column).dot(&r_final);
                removable += projection * projection;
            }
        }
        let unavoidable = (total - removable).max(0.0).sqrt();

        let conflict_tol = tol.max(CONFLICT_RESIDUAL_FLOOR);
        let mut conflicting: Vec<usize> = Vec::new();
        if unavoidable > conflict_tol {
            for (row, residual) in r_final.iter().enumerate() {
                if residual.abs() > conflict_tol {
                    if let Some(&owner) = owners_final.get(row) {
                        if !conflicting.contains(&owner) {
                            conflicting.push(owner);
                        }
                    }
                }
            }
            if conflicting.is_empty() {
                // Degenerate case: the conflict is spread over rows that are individually small.
                // Still name the worst row so `OverConstrained` is never anonymous.
                if let Some((row, _)) = r_final
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                {
                    if let Some(&owner) = owners_final.get(row) {
                        conflicting.push(owner);
                    }
                }
            }
        }
        conflicting.sort_unstable();

        let dependent = dependent_rows(&j_final);
        let mut redundant: Vec<usize> = Vec::new();
        for row in dependent {
            if let Some(&owner) = owners_final.get(row) {
                if !conflicting.contains(&owner) && !redundant.contains(&owner) {
                    redundant.push(owner);
                }
            }
        }
        redundant.sort_unstable();

        // Satisfied redundancy is reported but never fatal (FIX-3); only a provable conflict is
        // `OverConstrained`, and a merely unfinished iteration budget is `NotConverged` (FIX-2).
        let status = if !conflicting.is_empty() {
            SketchSolveStatus::OverConstrained
        } else if max_res > conflict_tol {
            SketchSolveStatus::NotConverged
        } else if dof > 0 {
            SketchSolveStatus::UnderConstrained
        } else {
            SketchSolveStatus::Converged
        };

        Ok(SketchSolveResult {
            status,
            dof,
            max_residual: max_res,
            iterations: iters,
            conflicting_constraints: conflicting,
            redundant_constraints: redundant,
            error: None,
        })
    }

    /// Backwards compatible entry point: never panics. Malformed sketches are reported as
    /// [`SketchSolveStatus::InvalidInput`] with the reason in [`SketchSolveResult::error`].
    pub fn solve(&mut self, max_iters: usize, tol: f64) -> SketchSolveResult {
        match self.try_solve(max_iters, tol) {
            Ok(result) => result,
            Err(err) => SketchSolveResult {
                status: SketchSolveStatus::InvalidInput,
                dof: 0,
                max_residual: f64::INFINITY,
                iterations: 0,
                conflicting_constraints: err.constraint_index().into_iter().collect(),
                redundant_constraints: vec![],
                error: Some(err.to_string()),
            },
        }
    }
}

/// Bounds-checked mutable access to one packed variable slot.
fn slot_mut(values: &mut [f64], index: usize, count: usize) -> Result<&mut f64, SketchSolveError> {
    values
        .get_mut(index)
        .ok_or(SketchSolveError::InternalVariableOutOfRange { index, count })
}

fn finite_parameter(constraint: usize, field: &str, value: f64) -> Result<(), SketchSolveError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(SketchSolveError::NonFiniteParameter {
            constraint,
            field: field.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn test_sketch_solver_convergence_and_rank_deficiency() {
        // Flange sketch: central rectangle + two symmetric tangent semicircular lug circles
        // Let's construct an 18-DOF, 18-equation fully constrained sketch:
        // 4 corner points (p0..p3, 1 fixed origin p0 -> 3 free points = 6 vars) +
        // 2 lug centers (p4, p5 = 4 vars) + 2 lug radii (r0, r1 = 2 vars) +
        // 2 extra helper points on lug top/bottom (p6, p7 = 4 vars) + 1 symmetry ref point (p8 = 2 vars) -> 18 free vars!
        let mut solver = PlanarSketchSolver::default();
        // Fixed origin p0 and horizontal axis ref p_ref
        let p0 = solver.add_point(0.0, 0.0, true);
        let p1 = solver.add_point(95.0, 2.0, false); // should converge to (100, 0)
        let p2 = solver.add_point(102.0, 58.0, false); // -> (100, 60)
        let p3 = solver.add_point(-3.0, 61.0, false); // -> (0, 60)
        let p4 = solver.add_point(101.0, 29.0, false); // right lug center -> (100, 30)
        let p5 = solver.add_point(-2.0, 31.0, false); // left lug center -> (0, 30)
        let p6 = solver.add_point(50.0, 31.0, false); // midpoint ref -> (50, 30)
        let p7 = solver.add_point(50.0, 0.0, false); // axis end -> (50, 0)
        let p8 = solver.add_point(50.0, 60.0, false); // axis top -> (50, 60)
        let p9 = solver.add_point(129.0, 30.0, false); // right lug tip -> (130, 30)

        let l_bot = solver.add_line(p0, p1);
        let l_right = solver.add_line(p1, p2);
        let l_top = solver.add_line(p2, p3);
        let l_left = solver.add_line(p3, p0);
        let l_axis_v = solver.add_line(p7, p8);
        let l_right_tan = solver.add_line(p1, p9); // tangent check helper

        let c_right = solver.add_circle(p4, 28.0, false); // -> r = 30
        let c_left = solver.add_circle(p5, 29.0, false); // -> r = 30

        // Free variables:
        // p1,p2,p3,p4,p5,p6,p7,p8,p9 = 9 * 2 = 18 vars? Wait: + 2 circle radii = 20 vars.
        // Let's fix circle radii OR fix p9? Wait: let's fix c_right and c_left radii to 30.0?
        // Actually let's check: 9 free points * 2 = 18 vars if radii are fixed, OR 8 free points + 2 free radii = 18 vars!
        solver.points[p9].fixed = true;
        solver.points[p9].x = 130.0;
        solver.points[p9].y = 30.0;
        // Now 8 free points (p1..p8 => 16 vars) + 2 free circle radii (c_right, c_left => 2 vars) = 18 free vars!

        // Add 18 independent constraint equations:
        solver.add_constraint(SketchConstraint::Horizontal { line: l_bot }); // 1
        solver.add_constraint(SketchConstraint::Vertical { line: l_right }); // 2
        solver.add_constraint(SketchConstraint::Horizontal { line: l_top }); // 3
        solver.add_constraint(SketchConstraint::Vertical { line: l_left }); // 4
        solver.add_constraint(SketchConstraint::DistancePointPoint {
            p1: p0,
            p2: p1,
            dist: 100.0,
        }); // 5
        solver.add_constraint(SketchConstraint::DistancePointPoint { p1, p2, dist: 60.0 }); // 6
        solver.add_constraint(SketchConstraint::DistancePointPoint {
            p1: p0,
            p2: p7,
            dist: 50.0,
        }); // 7
        solver.add_constraint(SketchConstraint::DistancePointLine {
            point: p7,
            line: l_bot,
            dist: 0.0,
        }); // 8
        solver.add_constraint(SketchConstraint::Vertical { line: l_axis_v }); // 9
        solver.add_constraint(SketchConstraint::DistancePointLine {
            point: p8,
            line: l_top,
            dist: 0.0,
        }); // 10
        solver.add_constraint(SketchConstraint::SymmetricPointsAboutAxis {
            p1: p4,
            p2: p5,
            axis_line: l_axis_v,
        }); // 11, 12 (2 eqs)
        solver.add_constraint(SketchConstraint::DistancePointLine {
            point: p4,
            line: l_right,
            dist: 0.0,
        }); // 13
        solver.add_constraint(SketchConstraint::DistancePointPoint {
            p1: p4,
            p2: p1,
            dist: 30.0,
        }); // 14
        solver.add_constraint(SketchConstraint::TangentLineCircle {
            line: l_top,
            circle: c_right,
        }); // 15
        solver.add_constraint(SketchConstraint::TangentLineCircle {
            line: l_top,
            circle: c_left,
        }); // 16
        solver.add_constraint(SketchConstraint::Coincident { p1: p6, p2: p7 }); // 17, 18 (2 eqs) -> total 18 eqs!
        let _ = l_right_tan;

        let t0 = Instant::now();
        let res = solver.solve(30, 1e-11);
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

        assert_eq!(res.status, SketchSolveStatus::Converged, "res={:?}", res);
        assert_eq!(res.dof, 0);
        assert!(res.max_residual < 1e-10, "max_residual={}", res.max_residual);
        assert!(res.iterations <= 15, "iterations={}", res.iterations);
        assert!(elapsed_ms < 20.0, "elapsed={}ms", elapsed_ms);
        assert!((solver.circles[c_right].radius - 30.0).abs() < 1e-9);
        assert!((solver.circles[c_left].radius - 30.0).abs() < 1e-9);

        // Now add a conflicting 19th constraint on p0-p1 distance = 125.0 (conflicts with 100.0)
        solver.add_constraint(SketchConstraint::DistancePointPoint {
            p1: p0,
            p2: p1,
            dist: 125.0,
        });
        let over_res = solver.solve(25, 1e-10);
        assert_eq!(over_res.status, SketchSolveStatus::OverConstrained);
        assert!(!over_res.max_residual.is_nan());
        assert!(!over_res.conflicting_constraints.is_empty());
    }
}
