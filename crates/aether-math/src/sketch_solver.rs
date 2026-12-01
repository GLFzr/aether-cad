use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};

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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Circle2D {
    pub id: usize,
    pub center_id: usize,
    pub radius: f64,
    pub fixed_radius: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Arc2D {
    pub id: usize,
    pub center_id: usize,
    pub radius: f64,
    pub start_angle: f64,
    pub end_angle: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SketchConstraint {
    Coincident { p1: usize, p2: usize },
    Horizontal { line: usize },
    Vertical { line: usize },
    Parallel { line1: usize, line2: usize },
    Perpendicular { line1: usize, line2: usize },
    DistancePointPoint { p1: usize, p2: usize, dist: f64 },
    DistancePointLine { point: usize, line: usize, dist: f64 },
    TangentLineCircle { line: usize, circle: usize },
    SymmetricPointsAboutAxis { p1: usize, p2: usize, axis_line: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SketchSolveStatus {
    Converged,
    OverConstrained,
    UnderConstrained,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SketchSolveResult {
    pub status: SketchSolveStatus,
    pub dof: usize,
    pub max_residual: f64,
    pub iterations: usize,
    pub conflicting_constraints: Vec<usize>,
}

#[derive(Debug, Default, Clone)]
pub struct PlanarSketchSolver {
    pub points: Vec<Point2D>,
    pub lines: Vec<LineSegment2D>,
    pub circles: Vec<Circle2D>,
    pub arcs: Vec<Arc2D>,
    pub constraints: Vec<SketchConstraint>,
}

impl PlanarSketchSolver {
    pub fn add_point(&mut self, x: f64, y: f64, fixed: bool) -> usize {
        let id = self.points.len();
        self.points.push(Point2D { id, x, y, fixed });
        id
    }

    pub fn add_line(&mut self, p1_id: usize, p2_id: usize) -> usize {
        let id = self.lines.len();
        self.lines.push(LineSegment2D { id, p1_id, p2_id });
        id
    }

    pub fn add_circle(&mut self, center_id: usize, radius: f64, fixed_radius: bool) -> usize {
        let id = self.circles.len();
        self.circles.push(Circle2D {
            id,
            center_id,
            radius,
            fixed_radius,
        });
        id
    }

    pub fn add_arc(
        &mut self,
        center_id: usize,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
    ) -> usize {
        let id = self.arcs.len();
        self.arcs.push(Arc2D {
            id,
            center_id,
            radius,
            start_angle,
            end_angle,
        });
        id
    }

    pub fn add_constraint(&mut self, c: SketchConstraint) -> usize {
        let id = self.constraints.len();
        self.constraints.push(c);
        id
    }

    fn build_var_map(&self) -> (Vec<Option<usize>>, Vec<Option<usize>>, usize) {
        let mut p_var = vec![None; self.points.len()];
        let mut c_var = vec![None; self.circles.len()];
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
        (p_var, c_var, n_vars)
    }

    fn pack_vars(&self, p_var: &[Option<usize>], c_var: &[Option<usize>], n_vars: usize) -> DVector<f64> {
        let mut x = DVector::zeros(n_vars);
        for (i, v) in p_var.iter().enumerate() {
            if let Some(idx) = v {
                x[*idx] = self.points[i].x;
                x[*idx + 1] = self.points[i].y;
            }
        }
        for (i, v) in c_var.iter().enumerate() {
            if let Some(idx) = v {
                x[*idx] = self.circles[i].radius;
            }
        }
        x
    }

    fn unpack_vars(&mut self, x: &DVector<f64>, p_var: &[Option<usize>], c_var: &[Option<usize>]) {
        for (i, v) in p_var.iter().enumerate() {
            if let Some(idx) = v {
                self.points[i].x = x[*idx];
                self.points[i].y = x[*idx + 1];
            }
        }
        for (i, v) in c_var.iter().enumerate() {
            if let Some(idx) = v {
                self.circles[i].radius = x[*idx].abs().max(1e-6);
            }
        }
    }

    fn pt_xy(&self, id: usize, x: &DVector<f64>, p_var: &[Option<usize>]) -> (f64, f64) {
        if let Some(idx) = p_var[id] {
            (x[idx], x[idx + 1])
        } else {
            (self.points[id].x, self.points[id].y)
        }
    }

    fn circle_r(&self, id: usize, x: &DVector<f64>, c_var: &[Option<usize>]) -> f64 {
        if let Some(idx) = c_var[id] {
            x[idx]
        } else {
            self.circles[id].radius
        }
    }

    fn eval_residual_and_jacobian(
        &self,
        x: &DVector<f64>,
        p_var: &[Option<usize>],
        c_var: &[Option<usize>],
        n_vars: usize,
    ) -> (DVector<f64>, DMatrix<f64>, Vec<usize>) {
        let mut residuals = Vec::new();
        let mut jac_rows: Vec<Vec<f64>> = Vec::new();
        let mut row_to_constraint = Vec::new();

        let mut push_row = |c_idx: usize, r: f64, row: Vec<f64>| {
            residuals.push(r);
            jac_rows.push(row);
            row_to_constraint.push(c_idx);
        };

        let set_pt_grad = |row: &mut [f64], pt_id: usize, gx: f64, gy: f64| {
            if let Some(idx) = p_var[pt_id] {
                row[idx] += gx;
                row[idx + 1] += gy;
            }
        };

        for (c_idx, c) in self.constraints.iter().enumerate() {
            match *c {
                SketchConstraint::Coincident { p1, p2 } => {
                    let (x1, y1) = self.pt_xy(p1, x, p_var);
                    let (x2, y2) = self.pt_xy(p2, x, p_var);
                    let mut r1 = vec![0.0; n_vars];
                    set_pt_grad(&mut r1, p1, 1.0, 0.0);
                    set_pt_grad(&mut r1, p2, -1.0, 0.0);
                    push_row(c_idx, x1 - x2, r1);

                    let mut r2 = vec![0.0; n_vars];
                    set_pt_grad(&mut r2, p1, 0.0, 1.0);
                    set_pt_grad(&mut r2, p2, 0.0, -1.0);
                    push_row(c_idx, y1 - y2, r2);
                }
                SketchConstraint::Horizontal { line } => {
                    let l = &self.lines[line];
                    let (_, y1) = self.pt_xy(l.p1_id, x, p_var);
                    let (_, y2) = self.pt_xy(l.p2_id, x, p_var);
                    let mut row = vec![0.0; n_vars];
                    set_pt_grad(&mut row, l.p1_id, 0.0, -1.0);
                    set_pt_grad(&mut row, l.p2_id, 0.0, 1.0);
                    push_row(c_idx, y2 - y1, row);
                }
                SketchConstraint::Vertical { line } => {
                    let l = &self.lines[line];
                    let (x1, _) = self.pt_xy(l.p1_id, x, p_var);
                    let (x2, _) = self.pt_xy(l.p2_id, x, p_var);
                    let mut row = vec![0.0; n_vars];
                    set_pt_grad(&mut row, l.p1_id, -1.0, 0.0);
                    set_pt_grad(&mut row, l.p2_id, 1.0, 0.0);
                    push_row(c_idx, x2 - x1, row);
                }
                SketchConstraint::Parallel { line1, line2 } => {
                    let l1 = &self.lines[line1];
                    let l2 = &self.lines[line2];
                    let (x1, y1) = self.pt_xy(l1.p1_id, x, p_var);
                    let (x2, y2) = self.pt_xy(l1.p2_id, x, p_var);
                    let (x3, y3) = self.pt_xy(l2.p1_id, x, p_var);
                    let (x4, y4) = self.pt_xy(l2.p2_id, x, p_var);
                    let dx1 = x2 - x1;
                    let dy1 = y2 - y1;
                    let dx2 = x4 - x3;
                    let dy2 = y4 - y3;
                    let n1 = (dx1 * dx1 + dy1 * dy1).sqrt().max(1e-12);
                    let n2 = (dx2 * dx2 + dy2 * dy2).sqrt().max(1e-12);
                    let cross = dx1 * dy2 - dy1 * dx2;
                    let val = cross / (n1 * n2);

                    let d_dx1 = (dy2 * n1 * n2 - cross * n2 * (dx1 / n1)) / (n1 * n1 * n2 * n2);
                    let d_dy1 = (-dx2 * n1 * n2 - cross * n2 * (dy1 / n1)) / (n1 * n1 * n2 * n2);
                    let d_dx2 = (-dy1 * n1 * n2 - cross * n1 * (dx2 / n2)) / (n1 * n1 * n2 * n2);
                    let d_dy2 = (dx1 * n1 * n2 - cross * n1 * (dy2 / n2)) / (n1 * n1 * n2 * n2);

                    let mut row = vec![0.0; n_vars];
                    set_pt_grad(&mut row, l1.p1_id, -d_dx1, -d_dy1);
                    set_pt_grad(&mut row, l1.p2_id, d_dx1, d_dy1);
                    set_pt_grad(&mut row, l2.p1_id, -d_dx2, -d_dy2);
                    set_pt_grad(&mut row, l2.p2_id, d_dx2, d_dy2);
                    push_row(c_idx, val, row);
                }
                SketchConstraint::Perpendicular { line1, line2 } => {
                    let l1 = &self.lines[line1];
                    let l2 = &self.lines[line2];
                    let (x1, y1) = self.pt_xy(l1.p1_id, x, p_var);
                    let (x2, y2) = self.pt_xy(l1.p2_id, x, p_var);
                    let (x3, y3) = self.pt_xy(l2.p1_id, x, p_var);
                    let (x4, y4) = self.pt_xy(l2.p2_id, x, p_var);
                    let dx1 = x2 - x1;
                    let dy1 = y2 - y1;
                    let dx2 = x4 - x3;
                    let dy2 = y4 - y3;
                    let n1 = (dx1 * dx1 + dy1 * dy1).sqrt().max(1e-12);
                    let n2 = (dx2 * dx2 + dy2 * dy2).sqrt().max(1e-12);
                    let dot = dx1 * dx2 + dy1 * dy2;
                    let val = dot / (n1 * n2);

                    let d_dx1 = (dx2 * n1 * n2 - dot * n2 * (dx1 / n1)) / (n1 * n1 * n2 * n2);
                    let d_dy1 = (dy2 * n1 * n2 - dot * n2 * (dy1 / n1)) / (n1 * n1 * n2 * n2);
                    let d_dx2 = (dx1 * n1 * n2 - dot * n1 * (dx2 / n2)) / (n1 * n1 * n2 * n2);
                    let d_dy2 = (dy1 * n1 * n2 - dot * n1 * (dy2 / n2)) / (n1 * n1 * n2 * n2);

                    let mut row = vec![0.0; n_vars];
                    set_pt_grad(&mut row, l1.p1_id, -d_dx1, -d_dy1);
                    set_pt_grad(&mut row, l1.p2_id, d_dx1, d_dy1);
                    set_pt_grad(&mut row, l2.p1_id, -d_dx2, -d_dy2);
                    set_pt_grad(&mut row, l2.p2_id, d_dx2, d_dy2);
                    push_row(c_idx, val, row);
                }
                SketchConstraint::DistancePointPoint { p1, p2, dist } => {
                    let (x1, y1) = self.pt_xy(p1, x, p_var);
                    let (x2, y2) = self.pt_xy(p2, x, p_var);
                    let dx = x1 - x2;
                    let dy = y1 - y2;
                    let len = (dx * dx + dy * dy).sqrt().max(1e-12);
                    let mut row = vec![0.0; n_vars];
                    set_pt_grad(&mut row, p1, dx / len, dy / len);
                    set_pt_grad(&mut row, p2, -dx / len, -dy / len);
                    push_row(c_idx, len - dist, row);
                }
                SketchConstraint::DistancePointLine { point, line, dist } => {
                    let l = &self.lines[line];
                    let (xp, yp) = self.pt_xy(point, x, p_var);
                    let (x1, y1) = self.pt_xy(l.p1_id, x, p_var);
                    let (x2, y2) = self.pt_xy(l.p2_id, x, p_var);
                    let dx = x2 - x1;
                    let dy = y2 - y1;
                    let len = (dx * dx + dy * dy).sqrt().max(1e-12);
                    let num = dx * (yp - y1) - dy * (xp - x1);
                    let signed_d = num / len;

                    let mut row = vec![0.0; n_vars];
                    set_pt_grad(&mut row, point, -dy / len, dx / len);
                    let d_x1 = (-(yp - y1) + dy) / len + num * dx / (len * len * len);
                    let d_y1 = ((xp - x1) - dx) / len + num * dy / (len * len * len);
                    let d_x2 = (yp - y1) / len - num * dx / (len * len * len);
                    let d_y2 = -(xp - x1) / len - num * dy / (len * len * len);
                    set_pt_grad(&mut row, l.p1_id, d_x1, d_y1);
                    set_pt_grad(&mut row, l.p2_id, d_x2, d_y2);
                    push_row(c_idx, signed_d - dist, row);
                }
                SketchConstraint::TangentLineCircle { line, circle } => {
                    let l = &self.lines[line];
                    let circ = &self.circles[circle];
                    let (xc, yc) = self.pt_xy(circ.center_id, x, p_var);
                    let r = self.circle_r(circle, x, c_var);
                    let (x1, y1) = self.pt_xy(l.p1_id, x, p_var);
                    let (x2, y2) = self.pt_xy(l.p2_id, x, p_var);
                    let dx = x2 - x1;
                    let dy = y2 - y1;
                    let len = (dx * dx + dy * dy).sqrt().max(1e-12);
                    let num = dx * (yc - y1) - dy * (xc - x1);
                    let sign = if num >= 0.0 { 1.0 } else { -1.0 };
                    let abs_d = num.abs() / len;

                    let mut row = vec![0.0; n_vars];
                    set_pt_grad(&mut row, circ.center_id, sign * (-dy / len), sign * (dx / len));
                    let d_x1 = sign * ((-(yc - y1) + dy) / len + num * dx / (len * len * len));
                    let d_y1 = sign * (((xc - x1) - dx) / len + num * dy / (len * len * len));
                    let d_x2 = sign * ((yc - y1) / len - num * dx / (len * len * len));
                    let d_y2 = sign * (-(xc - x1) / len - num * dy / (len * len * len));
                    set_pt_grad(&mut row, l.p1_id, d_x1, d_y1);
                    set_pt_grad(&mut row, l.p2_id, d_x2, d_y2);
                    if let Some(r_idx) = c_var[circle] {
                        row[r_idx] -= 1.0;
                    }
                    push_row(c_idx, abs_d - r, row);
                }
                SketchConstraint::SymmetricPointsAboutAxis { p1, p2, axis_line } => {
                    let l = &self.lines[axis_line];
                    let (x1, y1) = self.pt_xy(p1, x, p_var);
                    let (x2, y2) = self.pt_xy(p2, x, p_var);
                    let (ax1, ay1) = self.pt_xy(l.p1_id, x, p_var);
                    let (ax2, ay2) = self.pt_xy(l.p2_id, x, p_var);
                    let dx = ax2 - ax1;
                    let dy = ay2 - ay1;
                    let len = (dx * dx + dy * dy).sqrt().max(1e-12);

                    let mx = 0.5 * (x1 + x2);
                    let my = 0.5 * (y1 + y2);

                    // Eq 1: midpoint lies on axis line: (dx*(my - ay1) - dy*(mx - ax1)) / len = 0
                    let num1 = dx * (my - ay1) - dy * (mx - ax1);
                    let mut r1 = vec![0.0; n_vars];
                    set_pt_grad(&mut r1, p1, -0.5 * dy / len, 0.5 * dx / len);
                    set_pt_grad(&mut r1, p2, -0.5 * dy / len, 0.5 * dx / len);
                    let d_ax1 = (-(my - ay1) + dy) / len + num1 * dx / (len * len * len);
                    let d_ay1 = ((mx - ax1) - dx) / len + num1 * dy / (len * len * len);
                    let d_ax2 = (my - ay1) / len - num1 * dx / (len * len * len);
                    let d_ay2 = -(mx - ax1) / len - num1 * dy / (len * len * len);
                    set_pt_grad(&mut r1, l.p1_id, d_ax1, d_ay1);
                    set_pt_grad(&mut r1, l.p2_id, d_ax2, d_ay2);
                    push_row(c_idx, num1 / len, r1);

                    // Eq 2: segment p1-p2 is perpendicular to axis: ((x2-x1)*dx + (y2-y1)*dy) / len = 0
                    let num2 = (x2 - x1) * dx + (y2 - y1) * dy;
                    let mut r2 = vec![0.0; n_vars];
                    set_pt_grad(&mut r2, p1, -dx / len, -dy / len);
                    set_pt_grad(&mut r2, p2, dx / len, dy / len);
                    set_pt_grad(
                        &mut r2,
                        l.p1_id,
                        -(x2 - x1) / len + num2 * dx / (len * len * len),
                        -(y2 - y1) / len + num2 * dy / (len * len * len),
                    );
                    set_pt_grad(
                        &mut r2,
                        l.p2_id,
                        (x2 - x1) / len - num2 * dx / (len * len * len),
                        (y2 - y1) / len - num2 * dy / (len * len * len),
                    );
                    push_row(c_idx, num2 / len, r2);
                }
            }
        }

        let m = residuals.len();
        let r_vec = DVector::from_vec(residuals);
        let mut j_mat = DMatrix::zeros(m, n_vars);
        for (i, row) in jac_rows.iter().enumerate() {
            for (j, &val) in row.iter().enumerate() {
                j_mat[(i, j)] = val;
            }
        }
        (r_vec, j_mat, row_to_constraint)
    }

    /// Solve sketch constraints using SVD-regularized Levenberg-Marquardt damping.
    pub fn solve(&mut self, max_iters: usize, tol: f64) -> SketchSolveResult {
        let (p_var, c_var, n_vars) = self.build_var_map();
        if n_vars == 0 || self.constraints.is_empty() {
            return SketchSolveResult {
                status: if n_vars == 0 {
                    SketchSolveStatus::Converged
                } else {
                    SketchSolveStatus::UnderConstrained
                },
                dof: n_vars,
                max_residual: 0.0,
                iterations: 0,
                conflicting_constraints: vec![],
            };
        }

        let mut x = self.pack_vars(&p_var, &c_var, n_vars);
        let mut lambda = 1e-6;
        let mut iters = 0;
        let svd_cutoff = 1e-8;
        let mut last_rank = 0usize;
        let mut max_res = 0.0;
        let mut row_to_constraint = Vec::new();
        let mut last_r = DVector::zeros(0);

        for iter in 0..max_iters {
            iters = iter + 1;
            let (r, j, rtc) = self.eval_residual_and_jacobian(&x, &p_var, &c_var, n_vars);
            row_to_constraint = rtc;
            max_res = r.iter().map(|v| v.abs()).fold(0.0, f64::max);

            let svd = j.clone().svd(true, true);
            last_rank = svd.singular_values.iter().filter(|&&s| s > svd_cutoff).count();

            if max_res < tol {
                last_r = r;
                break;
            }

            // SVD-filtered Levenberg-Marquardt step: delta = - sum_i (s_i / (s_i^2 + lambda)) * (u_i^T r) * v_i
            let u = svd.u.as_ref().expect("SVD U requested");
            let vt = svd.v_t.as_ref().expect("SVD Vt requested");
            let mut delta = DVector::zeros(n_vars);
            for (i, &s) in svd.singular_values.iter().enumerate() {
                if s > svd_cutoff {
                    let coeff = (s / (s * s + lambda)) * u.column(i).dot(&r);
                    delta -= vt.row(i).transpose() * coeff;
                }
            }

            if delta.iter().any(|v| !v.is_finite()) {
                lambda *= 10.0;
                continue;
            }

            let candidate = &x + &delta;
            let (r_cand, _, _) = self.eval_residual_and_jacobian(&candidate, &p_var, &c_var, n_vars);
            if r_cand.norm_squared() <= r.norm_squared() + 1e-18 {
                x = candidate;
                lambda = (lambda * 0.3).max(1e-12);
                last_r = r_cand;
                max_res = last_r.iter().map(|v| v.abs()).fold(0.0, f64::max);
                if max_res < tol {
                    break;
                }
            } else {
                lambda = (lambda * 5.0).min(1e6);
                last_r = r;
            }
        }

        self.unpack_vars(&x, &p_var, &c_var);
        let dof = n_vars.saturating_sub(last_rank);
        let mut conflicting = Vec::new();
        let m = last_r.len();

        let status = if m > last_rank && max_res > tol {
            for (row_idx, &val) in last_r.iter().enumerate() {
                if val.abs() > tol.max(1e-6) {
                    let cid = row_to_constraint[row_idx];
                    if !conflicting.contains(&cid) {
                        conflicting.push(cid);
                    }
                }
            }
            SketchSolveStatus::OverConstrained
        } else if dof > 0 {
            SketchSolveStatus::UnderConstrained
        } else {
            SketchSolveStatus::Converged
        };

        SketchSolveResult {
            status,
            dof,
            max_residual: max_res,
            iterations: iters,
            conflicting_constraints: conflicting,
        }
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
        solver.add_constraint(SketchConstraint::DistancePointPoint {
            p1,
            p2,
            dist: 60.0,
        }); // 6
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
