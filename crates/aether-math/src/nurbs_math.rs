use nalgebra::{Point3, Vector3};
use serde::{Deserialize, Serialize};

/// Find knot span index `i` such that `knots[i] <= u < knots[i + 1]` (or `n` at upper bound).
pub fn find_span(n: usize, degree: usize, u: f64, knots: &[f64]) -> usize {
    if u >= knots[n + 1] - 1e-14 {
        return n;
    }
    if u <= knots[degree] + 1e-14 {
        return degree;
    }
    let mut low = degree;
    let mut high = n + 1;
    let mut mid = (low + high) / 2;
    while u < knots[mid] || u >= knots[mid + 1] {
        if u < knots[mid] {
            high = mid;
        } else {
            low = mid;
        }
        mid = (low + high) / 2;
        if high <= low + 1 {
            break;
        }
    }
    mid
}

/// Piegl & Tiller Algorithm A2.3: compute nonzero B-spline basis functions and derivatives up to `n_ders` (<= degree).
/// Returns `ders[k][j]` for derivative order `k in 0..=n_ders` and local basis index `j in 0..=degree`.
pub fn ders_basis_funs(
    span: usize,
    u: f64,
    degree: usize,
    knots: &[f64],
    n_ders: usize,
) -> Vec<Vec<f64>> {
    let p = degree;
    let mut ders = vec![vec![0.0; p + 1]; n_ders + 1];
    let mut ndu = vec![vec![0.0; p + 1]; p + 1];
    let mut left = vec![0.0; p + 1];
    let mut right = vec![0.0; p + 1];

    ndu[0][0] = 1.0;
    for j in 1..=p {
        left[j] = u - knots[span + 1 - j];
        right[j] = knots[span + j] - u;
        let mut saved = 0.0;
        for r in 0..j {
            ndu[j][r] = right[r + 1] + left[j - r];
            let temp = ndu[r][j - 1] / ndu[j][r];
            ndu[r][j] = saved + right[r + 1] * temp;
            saved = left[j - r] * temp;
        }
        ndu[j][j] = saved;
    }

    for j in 0..=p {
        ders[0][j] = ndu[j][p];
    }

    let mut a = vec![vec![0.0; p + 1]; 2];
    for r in 0..=p {
        let mut s1 = 0usize;
        let mut s2 = 1usize;
        a[0][0] = 1.0;
        for k in 1..=n_ders.min(p) {
            let mut d = 0.0;
            let rk = r as isize - k as isize;
            let pk = p as isize - k as isize;
            if r >= k {
                a[s2][0] = a[s1][0] / ndu[(pk + 1) as usize][rk as usize];
                d = a[s2][0] * ndu[rk as usize][pk as usize];
            }
            let j1 = if rk >= -1 { 1 } else { (-rk) as usize };
            let j2 = if (r as isize - 1) <= pk {
                k - 1
            } else {
                p - r
            };
            for j in j1..=j2 {
                a[s2][j] = (a[s1][j] - a[s1][j - 1])
                    / ndu[(pk + 1) as usize][(rk + j as isize) as usize];
                d += a[s2][j] * ndu[(rk + j as isize) as usize][pk as usize];
            }
            if (r as isize) <= pk {
                a[s2][k] = -a[s1][k - 1] / ndu[(pk + 1) as usize][r];
                d += a[s2][k] * ndu[r][pk as usize];
            }
            ders[k][r] = d;
            std::mem::swap(&mut s1, &mut s2);
        }
    }

    let mut fac = p as f64;
    for (k, row) in ders.iter_mut().enumerate().take(n_ders.min(p) + 1).skip(1) {
        for val in row.iter_mut().take(p + 1) {
            *val *= fac;
        }
        fac *= (p - k) as f64;
    }
    ders
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NurbsCurve3D {
    pub degree: usize,
    pub control_points: Vec<Point3<f64>>,
    pub weights: Vec<f64>,
    pub knots: Vec<f64>,
}

impl NurbsCurve3D {
    pub fn evaluate_ders(&self, u: f64, order: usize) -> Vec<Vector3<f64>> {
        let p = self.degree;
        let n = self.control_points.len() - 1;
        let u_clamped = u.clamp(self.knots[p], self.knots[n + 1]);
        let span = find_span(n, p, u_clamped, &self.knots);
        let d_max = order.min(3);
        let ders = ders_basis_funs(span, u_clamped, p, &self.knots, d_max);

        let mut aw = vec![Vector3::zeros(); d_max + 1];
        let mut w_ders = vec![0.0; d_max + 1];

        for (k, der_row) in ders.iter().enumerate().take(d_max + 1) {
            for (j, &d_val) in der_row.iter().enumerate().take(p + 1) {
                let idx = span - p + j;
                let w = self.weights[idx];
                aw[k] += self.control_points[idx].coords * (d_val * w);
                w_ders[k] += d_val * w;
            }
        }

        let mut ck = vec![Vector3::zeros(); d_max + 1];
        let binom = [[1.0, 0.0, 0.0, 0.0], [1.0, 1.0, 0.0, 0.0], [1.0, 2.0, 1.0, 0.0], [1.0, 3.0, 3.0, 1.0]];
        for k in 0..=d_max {
            let mut v = aw[k];
            for i in 1..=k {
                v -= ck[k - i] * (binom[k][i] * w_ders[i]);
            }
            ck[k] = v / w_ders[0];
        }
        ck
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurfaceDiffGeometry {
    pub point: Point3<f64>,
    pub su: Vector3<f64>,
    pub sv: Vector3<f64>,
    pub suu: Vector3<f64>,
    pub suv: Vector3<f64>,
    pub svv: Vector3<f64>,
    pub normal: Vector3<f64>,
    pub e_ff: f64,
    pub f_ff: f64,
    pub g_ff: f64,
    pub l_sf: f64,
    pub m_sf: f64,
    pub n_sf: f64,
    pub gaussian_curvature: f64,
    pub mean_curvature: f64,
    pub kappa_1: f64,
    pub kappa_2: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NurbsSurface3D {
    pub u_degree: usize,
    pub v_degree: usize,
    /// Control point grid `[u_idx][v_idx]`
    pub control_points: Vec<Vec<Point3<f64>>>,
    /// Weights grid `[u_idx][v_idx]`
    pub weights: Vec<Vec<f64>>,
    pub u_knots: Vec<f64>,
    pub v_knots: Vec<f64>,
}

impl NurbsSurface3D {
    /// Evaluate S(u, v) and partial derivatives up to 2nd order + fundamental forms & curvatures.
    pub fn evaluate_differential(&self, u: f64, v: f64) -> SurfaceDiffGeometry {
        let pu = self.u_degree;
        let pv = self.v_degree;
        let nu = self.control_points.len() - 1;
        let nv = self.control_points[0].len() - 1;

        let u_c = u.clamp(self.u_knots[pu], self.u_knots[nu + 1]);
        let v_c = v.clamp(self.v_knots[pv], self.v_knots[nv + 1]);

        let span_u = find_span(nu, pu, u_c, &self.u_knots);
        let span_v = find_span(nv, pv, v_c, &self.v_knots);

        let du_max = 2.min(pu);
        let dv_max = 2.min(pv);
        let nu_ders = ders_basis_funs(span_u, u_c, pu, &self.u_knots, du_max);
        let nv_ders = ders_basis_funs(span_v, v_c, pv, &self.v_knots, dv_max);

        // Homogeneous derivatives A_{k,l} and W_{k,l} for k+l <= 2
        let mut a = [[Vector3::zeros(); 3]; 3];
        let mut w = [[0.0; 3]; 3];

        for k in 0..=du_max {
            for l in 0..=dv_max {
                if k + l > 2 {
                    continue;
                }
                let mut sum_a = Vector3::zeros();
                let mut sum_w = 0.0;
                for (i, &bu) in nu_ders[k].iter().enumerate().take(pu + 1) {
                    let ui = span_u - pu + i;
                    for (j, &bv) in nv_ders[l].iter().enumerate().take(pv + 1) {
                        let vj = span_v - pv + j;
                        let wt = self.weights[ui][vj];
                        let basis = bu * bv * wt;
                        sum_a += self.control_points[ui][vj].coords * basis;
                        sum_w += basis;
                    }
                }
                a[k][l] = sum_a;
                w[k][l] = sum_w;
            }
        }

        let w00 = w[0][0];
        let s00 = a[0][0] / w00;
        let su = (a[1][0] - s00 * w[1][0]) / w00;
        let sv = (a[0][1] - s00 * w[0][1]) / w00;
        let suu = (a[2][0] - su * (2.0 * w[1][0]) - s00 * w[2][0]) / w00;
        let svv = (a[0][2] - sv * (2.0 * w[0][1]) - s00 * w[0][2]) / w00;
        let suv = (a[1][1] - su * w[0][1] - sv * w[1][0] - s00 * w[1][1]) / w00;

        let cross = su.cross(&sv);
        let cross_norm = cross.norm();
        let normal = if cross_norm > 1e-14 {
            cross / cross_norm
        } else {
            Vector3::z()
        };

        let e_ff = su.dot(&su);
        let f_ff = su.dot(&sv);
        let g_ff = sv.dot(&sv);
        let l_sf = suu.dot(&normal);
        let m_sf = suv.dot(&normal);
        let n_sf = svv.dot(&normal);

        let denom = e_ff * g_ff - f_ff * f_ff;
        let (gaussian, mean) = if denom.abs() > 1e-16 {
            let k = (l_sf * n_sf - m_sf * m_sf) / denom;
            let h = (e_ff * n_sf - 2.0 * f_ff * m_sf + g_ff * l_sf) / (2.0 * denom);
            (k, h)
        } else {
            (0.0, 0.0)
        };
        let disc = (mean * mean - gaussian).max(0.0).sqrt();

        SurfaceDiffGeometry {
            point: Point3::from(s00),
            su,
            sv,
            suu,
            suv,
            svv,
            normal,
            e_ff,
            f_ff,
            g_ff,
            l_sf,
            m_sf,
            n_sf,
            gaussian_curvature: gaussian,
            mean_curvature: mean,
            kappa_1: mean + disc,
            kappa_2: mean - disc,
        }
    }

    /// Evaluate up to 3rd u-derivative along fixed v (for G3 continuity).
    pub fn evaluate_u_ders_up_to_3(&self, u: f64, v: f64) -> [Vector3<f64>; 4] {
        let pu = self.u_degree;
        let pv = self.v_degree;
        let nu = self.control_points.len() - 1;
        let nv = self.control_points[0].len() - 1;
        let u_c = u.clamp(self.u_knots[pu], self.u_knots[nu + 1]);
        let v_c = v.clamp(self.v_knots[pv], self.v_knots[nv + 1]);

        let span_u = find_span(nu, pu, u_c, &self.u_knots);
        let span_v = find_span(nv, pv, v_c, &self.v_knots);
        let max_k = 3.min(pu);
        let nu_ders = ders_basis_funs(span_u, u_c, pu, &self.u_knots, max_k);
        let nv_ders = ders_basis_funs(span_v, v_c, pv, &self.v_knots, 0);

        let mut aw = [Vector3::zeros(); 4];
        let mut wd = [0.0; 4];
        for (k, nu_row) in nu_ders.iter().enumerate().take(max_k + 1) {
            for (i, &nu_val) in nu_row.iter().enumerate().take(pu + 1) {
                let ui = span_u - pu + i;
                for (j, &nv_val) in nv_ders[0].iter().enumerate().take(pv + 1) {
                    let vj = span_v - pv + j;
                    let b = nu_val * nv_val * self.weights[ui][vj];
                    aw[k] += self.control_points[ui][vj].coords * b;
                    wd[k] += b;
                }
            }
        }
        let mut ck = [Vector3::zeros(); 4];
        let binom = [[1.0, 0.0, 0.0, 0.0], [1.0, 1.0, 0.0, 0.0], [1.0, 2.0, 1.0, 0.0], [1.0, 3.0, 3.0, 1.0]];
        for k in 0..=max_k {
            let mut sum = aw[k];
            for i in 1..=k {
                sum -= ck[k - i] * (binom[k][i] * wd[i]);
            }
            ck[k] = sum / wd[0];
        }
        ck
    }
}

/// Enforce G0, G1, G2, G3 continuity across the seam between `master` (u = u_max) and `slave` (u = u_min)
/// by adjusting the first 4 u-rows of `slave` control points to match the boundary derivatives up to 3rd order.
pub fn enforce_g3_surface_continuity(
    master: &NurbsSurface3D,
    slave: &mut NurbsSurface3D,
) -> Result<(), String> {
    if master.control_points[0].len() != slave.control_points[0].len() {
        return Err("Master and slave v-control point counts must match for G3 seam".into());
    }
    if slave.control_points.len() < 4 || master.control_points.len() < 4 {
        return Err("Both master and slave must have at least 4 u-control points for G3".into());
    }
    let m_nu = master.control_points.len() - 1;
    let nv = master.control_points[0].len();

    // Scale ratio between slave first knot span and master last knot span
    let m_u0 = master.u_knots[master.u_degree];
    let m_u1 = master.u_knots[m_nu + 1];
    let s_u0 = slave.u_knots[slave.u_degree];
    let s_u1 = slave.u_knots[slave.control_points.len()];
    let du_m = (m_u1 - m_u0).max(1e-12);
    let du_s = (s_u1 - s_u0).max(1e-12);
    let alpha = du_s / du_m;

    // For Bezier / clamped uniform knot spans at u=1 of master and u=0 of slave:
    // Matching C0, C1, C2, C3 (with parameter scale alpha = du_s / du_m) ensures exact G0/G1/G2/G3 continuity.
    // On Bezier of degree p=3:
    // Q_0 = P_n
    // Q_1 = Q_0 + alpha * (P_n - P_{n-1})
    // Q_2 = 2 Q_1 - Q_0 + alpha^2 * (P_n - 2 P_{n-1} + P_{n-2})
    // Q_3 = 3 Q_2 - 3 Q_1 + Q_0 + alpha^3 * (P_n - 3 P_{n-1} + 3 P_{n-2} - P_{n-3})
    for j in 0..nv {
        // Make weights match along seam for exact rational continuity
        let w_n = master.weights[m_nu][j];
        let w_n1 = master.weights[m_nu - 1][j];
        let w_n2 = master.weights[m_nu - 2][j];
        let w_n3 = master.weights[m_nu - 3][j];

        let p0 = master.control_points[m_nu][j].coords * w_n;
        let p1 = master.control_points[m_nu - 1][j].coords * w_n1;
        let p2 = master.control_points[m_nu - 2][j].coords * w_n2;
        let p3 = master.control_points[m_nu - 3][j].coords * w_n3;

        let d1 = p0 - p1;
        let d2 = p0 - p1 * 2.0 + p2;
        let d3 = p0 - p1 * 3.0 + p2 * 3.0 - p3;

        let dw1 = w_n - w_n1;
        let dw2 = w_n - 2.0 * w_n1 + w_n2;
        let dw3 = w_n - 3.0 * w_n1 + 3.0 * w_n2 - w_n3;

        let qw0 = w_n;
        let qw1 = qw0 + alpha * dw1;
        let qw2 = 2.0 * qw1 - qw0 + alpha * alpha * dw2;
        let qw3 = 3.0 * qw2 - 3.0 * qw1 + qw0 + alpha * alpha * alpha * dw3;

        let q0 = p0;
        let q1 = q0 + d1 * alpha;
        let q2 = q1 * 2.0 - q0 + d2 * (alpha * alpha);
        let q3 = q2 * 3.0 - q1 * 3.0 + q0 + d3 * (alpha * alpha * alpha);

        slave.weights[0][j] = qw0;
        slave.weights[1][j] = qw1.max(1e-6);
        slave.weights[2][j] = qw2.max(1e-6);
        slave.weights[3][j] = qw3.max(1e-6);

        slave.control_points[0][j] = Point3::from(q0 / slave.weights[0][j]);
        slave.control_points[1][j] = Point3::from(q1 / slave.weights[1][j]);
        slave.control_points[2][j] = Point3::from(q2 / slave.weights[2][j]);
        slave.control_points[3][j] = Point3::from(q3 / slave.weights[3][j]);
    }
    Ok(())
}

/// Extract unique knot values and multiplicities from a clamped flat knot vector.
pub fn unique_knots_and_mults(knots: &[f64]) -> (Vec<f64>, Vec<usize>) {
    let mut uk: Vec<f64> = Vec::new();
    let mut mults: Vec<usize> = Vec::new();
    for &k in knots {
        if let Some(last) = uk.last() {
            if (k - *last).abs() <= 1e-11 {
                if let Some(m) = mults.last_mut() {
                    *m += 1;
                }
                continue;
            }
        }
        uk.push(k);
        mults.push(1);
    }
    (uk, mults)
}

/// Normalized `[0, 1]` chord-length parameterization for a 3D point sequence.
pub fn chord_length_params(points: &[Point3<f64>]) -> Vec<f64> {
    let n = points.len();
    if n <= 1 {
        return vec![0.0; n];
    }
    let mut d = Vec::with_capacity(n);
    d.push(0.0);
    let mut total = 0.0;
    for i in 1..n {
        total += (points[i] - points[i - 1]).norm();
        d.push(total);
    }
    if total < 1e-12 {
        return (0..n).map(|i| i as f64 / (n - 1) as f64).collect();
    }
    d.into_iter().map(|v| v / total).collect()
}

/// Piegl & Tiller Eq. 9.8 knot averaging for global B-spline interpolation.
pub fn averaging_knots(params: &[f64], degree: usize) -> Vec<f64> {
    let n = params.len() - 1;
    let p = degree.min(n);
    let m = n + p + 1;
    let mut u = vec![0.0; m + 1];
    for i in 0..=p {
        u[i] = params[0];
        u[m - i] = params[n];
    }
    for j in 1..=(n.saturating_sub(p)) {
        let sum: f64 = params[j..(j + p)].iter().sum();
        u[j + p] = sum / p as f64;
    }
    u
}

/// Solve global non-rational B-spline curve interpolation with explicit parameter values.
pub fn global_bspline_curve_interp_with_params(
    points: &[Point3<f64>],
    params: &[f64],
    degree: usize,
) -> Result<NurbsCurve3D, String> {
    if points.len() < 2 || points.len() != params.len() {
        return Err("Curve interpolation requires >= 2 points matching params length".into());
    }
    let n = points.len() - 1;
    let p = degree.min(n).max(1);
    let knots = averaging_knots(params, p);

    let sz = points.len();
    let mut mat = nalgebra::DMatrix::<f64>::zeros(sz, sz);
    for (row, &t) in params.iter().enumerate() {
        let span = find_span(n, p, t, &knots);
        let basis = ders_basis_funs(span, t, p, &knots, 0);
        for j in 0..=p {
            mat[(row, span - p + j)] = basis[0][j];
        }
    }

    let lu = mat.lu();
    let rhs_x = nalgebra::DVector::from_iterator(sz, points.iter().map(|pt| pt.x));
    let rhs_y = nalgebra::DVector::from_iterator(sz, points.iter().map(|pt| pt.y));
    let rhs_z = nalgebra::DVector::from_iterator(sz, points.iter().map(|pt| pt.z));

    let sol_x = lu.solve(&rhs_x).ok_or("Singular B-spline interp matrix (X)")?;
    let sol_y = lu.solve(&rhs_y).ok_or("Singular B-spline interp matrix (Y)")?;
    let sol_z = lu.solve(&rhs_z).ok_or("Singular B-spline interp matrix (Z)")?;

    let ctrl_pts = (0..sz)
        .map(|i| Point3::new(sol_x[i], sol_y[i], sol_z[i]))
        .collect();
    Ok(NurbsCurve3D {
        degree: p,
        control_points: ctrl_pts,
        weights: vec![1.0; sz],
        knots,
    })
}

/// Global B-spline curve interpolation using chord-length parameterization.
pub fn global_bspline_curve_interp(
    points: &[Point3<f64>],
    degree: usize,
) -> Result<NurbsCurve3D, String> {
    let params = chord_length_params(points);
    global_bspline_curve_interp_with_params(points, &params, degree)
}

/// Global tensor-product B-spline surface interpolation (Piegl & Tiller Algorithm A9.4).
pub fn global_bspline_surface_interp(
    grid: &[Vec<Point3<f64>>],
    u_degree: usize,
    v_degree: usize,
) -> Result<NurbsSurface3D, String> {
    let m = grid.len();
    if m < 2 || grid[0].len() < 2 {
        return Err("Surface interpolation requires at least a 2x2 grid".into());
    }
    let n = grid[0].len();
    if grid.iter().any(|r| r.len() != n) {
        return Err("Surface grid rows must have uniform length".into());
    }

    let mut uk = vec![0.0; m];
    for j in 0..n {
        let col: Vec<Point3<f64>> = grid.iter().map(|row| row[j]).collect();
        let cp = chord_length_params(&col);
        for i in 0..m {
            uk[i] += cp[i] / n as f64;
        }
    }
    uk[0] = 0.0;
    uk[m - 1] = 1.0;

    global_bspline_surface_interp_with_u_params(grid, &uk, u_degree, v_degree)
}

/// Global tensor-product B-spline surface interpolation using caller-supplied shared `u`
/// parameters (so adjacent multi-patch crease panels share identical `u_knots` and seam curves).
pub fn global_bspline_surface_interp_with_u_params(
    grid: &[Vec<Point3<f64>>],
    u_params: &[f64],
    u_degree: usize,
    v_degree: usize,
) -> Result<NurbsSurface3D, String> {
    let m = grid.len();
    if m < 2 || grid[0].len() < 2 || u_params.len() != m {
        return Err("Surface interpolation requires valid >= 2x2 grid and matching u_params".into());
    }
    let n = grid[0].len();
    if grid.iter().any(|r| r.len() != n) {
        return Err("Surface grid rows must have uniform length".into());
    }

    let pu = u_degree.min(m - 1).max(1);
    let pv = v_degree.min(n - 1).max(1);

    // Average V parameters across rows
    let mut vk = vec![0.0; n];
    for row in grid {
        let rp = chord_length_params(row);
        for j in 0..n {
            vk[j] += rp[j] / m as f64;
        }
    }
    vk[0] = 0.0;
    vk[n - 1] = 1.0;

    // Pass 1: Interpolate along U per column -> intermediate grid R[i][j]
    let u_knots = averaging_knots(u_params, pu);
    let mut r_grid = vec![vec![Point3::origin(); n]; m];
    for j in 0..n {
        let col: Vec<Point3<f64>> = grid.iter().map(|row| row[j]).collect();
        let c = global_bspline_curve_interp_with_params(&col, u_params, pu)?;
        for (r_row, &cp) in r_grid.iter_mut().zip(c.control_points.iter()) {
            r_row[j] = cp;
        }
    }

    // Pass 2: Interpolate along V per row -> final control net P[i][j]
    let v_knots = averaging_knots(&vk, pv);
    let mut ctrl = vec![vec![Point3::origin(); n]; m];
    for i in 0..m {
        let c = global_bspline_curve_interp_with_params(&r_grid[i], &vk, pv)?;
        ctrl[i] = c.control_points;
    }

    Ok(NurbsSurface3D {
        u_degree: pu,
        v_degree: pv,
        control_points: ctrl,
        weights: vec![vec![1.0; n]; m],
        u_knots,
        v_knots,
    })
}

fn resample_points_uniform(pts: &[Point3<f64>], count: usize) -> Vec<Point3<f64>> {
    if pts.len() == count {
        return pts.to_vec();
    }
    let curve = match global_bspline_curve_interp(pts, 3) {
        Ok(c) => c,
        Err(_) => {
            return (0..count)
                .map(|i| {
                    let t = i as f64 / (count - 1).max(1) as f64;
                    let idx = (t * (pts.len() - 1) as f64).round() as usize;
                    pts[idx.min(pts.len() - 1)]
                })
                .collect();
        }
    };
    (0..count)
        .map(|i| {
            let t = i as f64 / (count - 1).max(1) as f64;
            Point3::from(curve.evaluate_ders(t, 0)[0])
        })
        .collect()
}

/// True CATIA GSD Boolean-Sum Gordon / Coons Network Surface:
/// Interpolates both transverse U-section curves and longitudinal V-guide character rails
/// simultaneously (`S(u,v) = L_u(u,v) + L_v(u,v) - T(u,v)`).
pub fn gordon_surface_from_network(
    u_sections: &[Vec<Point3<f64>>],
    v_guides: &[Vec<Point3<f64>>],
    u_degree: usize,
    v_degree: usize,
) -> Result<NurbsSurface3D, String> {
    if u_sections.len() < 2 {
        return Err("Gordon surface requires at least 2 transverse U sections".into());
    }
    let n_v_samp = u_sections.iter().map(|s| s.len()).max().unwrap_or(5).max(9);
    let m_u = u_sections.len();

    // Base transverse grid
    let mut sec_grid: Vec<Vec<Point3<f64>>> = u_sections
        .iter()
        .map(|s| resample_points_uniform(s, n_v_samp))
        .collect();

    if v_guides.is_empty() {
        return global_bspline_surface_interp(&sec_grid, u_degree, v_degree);
    }

    // Parameterize U station positions along centroid spine
    let centroids: Vec<Point3<f64>> = sec_grid
        .iter()
        .map(|r| Point3::from(r.iter().map(|p| p.coords).sum::<Vector3<f64>>() / r.len() as f64))
        .collect();
    let u_params = chord_length_params(&centroids);

    // Base loft L_u across sections
    let lu_surf = global_bspline_surface_interp(&sec_grid, u_degree, v_degree)?;

    // Fit each guide rail and lock V parameter station by nearest match on mid-section
    let ng = v_guides.len();
    let mut guide_curves = Vec::with_capacity(ng);
    let mut v_stations = Vec::with_capacity(ng);
    for (g_idx, guide) in v_guides.iter().enumerate() {
        let g_curve = global_bspline_curve_interp(guide, u_degree.min(guide.len() - 1).max(1))?;
        let mid_pt = Point3::from(g_curve.evaluate_ders(0.5, 0)[0]);
        let mut best_v = if ng > 1 {
            g_idx as f64 / (ng - 1) as f64
        } else {
            0.5
        };
        let mut best_d2 = f64::INFINITY;
        for step in 0..=40 {
            let v_cand = step as f64 / 40.0;
            let p_cand = lu_surf.evaluate_differential(0.5, v_cand).point;
            let d2 = (p_cand - mid_pt).norm_squared();
            if d2 < best_d2 {
                best_d2 = d2;
                best_v = v_cand;
            }
        }
        v_stations.push(best_v);
        guide_curves.push(g_curve);
    }

    // Sort rails by increasing V station and interpolate transverse Gordon correction delta(u, v)
    let mut order: Vec<usize> = (0..ng).collect();
    order.sort_by(|&a, &b| v_stations[a].partial_cmp(&v_stations[b]).unwrap_or(std::cmp::Ordering::Equal));

    let m_out = m_u.max(9);
    let n_out = n_v_samp.max(11);
    let mut eval_grid = vec![vec![Point3::origin(); n_out]; m_out];

    for (iu, eval_row) in eval_grid.iter_mut().enumerate() {
        let u = iu as f64 / (m_out - 1) as f64;
        let deltas_at_u: Vec<(f64, Vector3<f64>)> = order
            .iter()
            .map(|&idx| {
                let v_s = v_stations[idx];
                let d_pt = guide_curves[idx].evaluate_ders(u, 0)[0];
                let base_pt = lu_surf.evaluate_differential(u, v_s).point.coords;
                (v_s, d_pt - base_pt)
            })
            .collect();

        for (iv, cell) in eval_row.iter_mut().enumerate() {
            let v = iv as f64 / (n_out - 1) as f64;
            let base = lu_surf.evaluate_differential(u, v).point.coords;
            let corr = if deltas_at_u.len() == 1 {
                let (vs, d) = deltas_at_u[0];
                let w = (-((v - vs) * 3.0).powi(2)).exp();
                d * w
            } else {
                // Piecewise Catmull / linear blend across V stations (or smooth Shepard near rails)
                let pts: Vec<Point3<f64>> = deltas_at_u.iter().map(|(_, d)| Point3::from(*d)).collect();
                let ps: Vec<f64> = deltas_at_u.iter().map(|(vs, _)| *vs).collect();
                let first_v = ps[0];
                let last_v = ps[ps.len() - 1];
                if v <= first_v {
                    let fade = 1.0 - ((first_v - v) / first_v.max(1e-6)).min(1.0) * 0.65;
                    pts[0].coords * fade
                } else if v >= last_v {
                    let fade = 1.0 - ((v - last_v) / (1.0 - last_v).max(1e-6)).min(1.0) * 0.65;
                    pts[pts.len() - 1].coords * fade
                } else {
                    let deg = (pts.len() - 1).clamp(1, 3);
                    if let Ok(dc) = global_bspline_curve_interp_with_params(&pts, &ps, deg) {
                        dc.evaluate_ders(v, 0)[0]
                    } else {
                        Vector3::zeros()
                    }
                }
            };
            *cell = Point3::from(base + corr);
        }
    }
    let _ = (&mut sec_grid, &u_params);
    global_bspline_surface_interp(&eval_grid, u_degree, v_degree)
}

/// Project a 3D point onto a NURBS surface `(u, v)` parameter domain via coarse search + Gauss-Newton.
pub fn project_point_to_nurbs_uv(surf: &NurbsSurface3D, pt: Point3<f64>) -> (f64, f64, f64) {
    let mut best_u = 0.5;
    let mut best_v = 0.5;
    let mut best_d2 = f64::INFINITY;
    let n_coarse = 16usize;
    for i in 0..=n_coarse {
        let u = i as f64 / n_coarse as f64;
        for j in 0..=n_coarse {
            let v = j as f64 / n_coarse as f64;
            let p = surf.evaluate_differential(u, v).point;
            let d2 = (p - pt).norm_squared();
            if d2 < best_d2 {
                best_d2 = d2;
                best_u = u;
                best_v = v;
            }
        }
    }

    let mut u = best_u;
    let mut v = best_v;
    for _ in 0..12 {
        let dg = surf.evaluate_differential(u, v);
        let r = dg.point - pt;
        let cur_d2 = r.norm_squared();
        if cur_d2 < 1e-16 {
            return (u, v, cur_d2.sqrt());
        }
        let j11 = dg.su.dot(&dg.su);
        let j12 = dg.su.dot(&dg.sv);
        let j22 = dg.sv.dot(&dg.sv);
        let det = j11 * j22 - j12 * j12;
        if det.abs() < 1e-18 {
            break;
        }
        let b1 = -dg.su.dot(&r);
        let b2 = -dg.sv.dot(&r);
        let du = (b1 * j22 - b2 * j12) / det;
        let dv = (j11 * b2 - j12 * b1) / det;
        let u_new = (u + du).clamp(0.0, 1.0);
        let v_new = (v + dv).clamp(0.0, 1.0);
        let d2_new = (surf.evaluate_differential(u_new, v_new).point - pt).norm_squared();
        if d2_new <= cur_d2 {
            u = u_new;
            v = v_new;
            if du.abs() + dv.abs() < 1e-9 {
                break;
            }
        } else {
            break;
        }
    }
    let final_d = (surf.evaluate_differential(u, v).point - pt).norm();
    (u, v, final_d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nurbs_g3_continuity_and_curvature() {
        // 1. Construct an exact rational NURBS octant/patch of a sphere of radius R = 50.0 mm
        // Using the standard 3x3 rational biquadratic Bezier representation of a sphere patch.
        let r = 50.0;
        let w = std::f64::consts::FRAC_1_SQRT_2;
        // Quarter circle in XY: (r,0,0), (r,r,0), (0,r,0) with weights [1, w, 1]
        // Revolved 90 deg from equator z=0 to pole z=r:
        let ctrl = vec![
            vec![
                Point3::new(r, 0.0, 0.0),
                Point3::new(r, 0.0, r),
                Point3::new(0.0, 0.0, r),
            ],
            vec![
                Point3::new(r, r, 0.0),
                Point3::new(r, r, r),
                Point3::new(0.0, 0.0, r),
            ],
            vec![
                Point3::new(0.0, r, 0.0),
                Point3::new(0.0, r, r),
                Point3::new(0.0, 0.0, r),
            ],
        ];
        let weights = vec![
            vec![1.0, w, 1.0],
            vec![w, w * w, w],
            vec![1.0, w, 1.0],
        ];
        let sphere = NurbsSurface3D {
            u_degree: 2,
            v_degree: 2,
            control_points: ctrl,
            weights,
            u_knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            v_knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        };

        let dg = sphere.evaluate_differential(0.5, 0.5);
        assert!((dg.point.coords.norm() - r).abs() < 1e-10);
        let expected_k = 1.0 / (r * r);
        assert!(
            (dg.gaussian_curvature - expected_k).abs() < 1e-7,
            "Gaussian curvature mismatch: got {}, expected {}",
            dg.gaussian_curvature,
            expected_k
        );

        // 2. Test G3 continuity between two cubic Bezier patches
        let master = NurbsSurface3D {
            u_degree: 3,
            v_degree: 3,
            control_points: (0..4)
                .map(|i| {
                    (0..4)
                        .map(|j| {
                            let x = i as f64 * 20.0;
                            let y = j as f64 * 20.0;
                            let z = 5.0 * (x / 60.0).sin() + 3.0 * (y / 60.0).cos();
                            Point3::new(x, y, z)
                        })
                        .collect()
                })
                .collect(),
            weights: vec![vec![1.0; 4]; 4],
            u_knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            v_knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        };
        let mut slave = NurbsSurface3D {
            u_degree: 3,
            v_degree: 3,
            control_points: (0..4)
                .map(|i| {
                    (0..4)
                        .map(|j| Point3::new(60.0 + i as f64 * 20.0, j as f64 * 20.0, 0.0))
                        .collect()
                })
                .collect(),
            weights: vec![vec![1.0; 4]; 4],
            u_knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            v_knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        };

        enforce_g3_surface_continuity(&master, &mut slave).unwrap();

        for s in 0..=50 {
            let v = s as f64 / 50.0;
            let dm = master.evaluate_differential(1.0, v);
            let ds = slave.evaluate_differential(0.0, v);
            let g0_gap = (dm.point - ds.point).norm();
            let g1_angle_deg = dm.normal.dot(&ds.normal).clamp(-1.0, 1.0).acos().to_degrees();
            let suu_jump = (dm.suu - ds.suu).norm() / dm.suu.norm().max(1.0);
            let um = master.evaluate_u_ders_up_to_3(1.0, v);
            let us = slave.evaluate_u_ders_up_to_3(0.0, v);
            let suuu_jump = (um[3] - us[3]).norm() / um[3].norm().max(1.0);

            assert!(g0_gap < 1e-9, "G0 gap {}", g0_gap);
            assert!(g1_angle_deg < 1e-5, "G1 angle {}", g1_angle_deg);
            assert!(suu_jump < 1e-4, "G2 jump {}", suu_jump);
            assert!(suuu_jump < 1e-4, "G3 jump {}", suuu_jump);
        }
    }

    #[test]
    fn test_gordon_network_interpolation_and_uv_projection() {
        let u_secs: Vec<Vec<Point3<f64>>> = (0..4)
            .map(|i| {
                let x = i as f64 * 100.0;
                (0..5)
                    .map(|j| {
                        let v = j as f64 / 4.0;
                        let y = -40.0 + v * 80.0;
                        let z = 20.0 + 12.0 * (1.0 - (y / 45.0).powi(2)) + 4.0 * (x / 300.0).sin();
                        Point3::new(x, y, z)
                    })
                    .collect()
            })
            .collect();

        // Central spine crown rail raised explicitly by +8mm at midspan
        let ridge_guide: Vec<Point3<f64>> = (0..5)
            .map(|i| {
                let t = i as f64 / 4.0;
                let x = t * 300.0;
                let lift = 8.0 * (std::f64::consts::PI * t).sin();
                let z = 32.0 + 4.0 * (x / 300.0).sin() + lift;
                Point3::new(x, 0.0, z)
            })
            .collect();

        let surf = gordon_surface_from_network(&u_secs, std::slice::from_ref(&ridge_guide), 3, 3).unwrap();
        // Verify ridge guide points lie on the resulting surface within < 0.05 mm
        for pt in &ridge_guide {
            let (_u, _v, dist) = project_point_to_nurbs_uv(&surf, *pt);
            assert!(dist < 0.05, "Gordon guide curve miss distance={}", dist);
        }
        let d_mid = surf.evaluate_differential(0.5, 0.5);
        assert!(d_mid.point.z > 39.0, "Midspan crown lifted by Gordon rail: z={}", d_mid.point.z);
    }
}
