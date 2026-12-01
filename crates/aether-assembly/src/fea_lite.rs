use nalgebra::{DMatrix, DVector, Matrix6, Vector6};
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeaStaticResult {
    pub max_displacement_mm: f64,
    pub max_von_mises_mpa: f64,
    pub min_safety_factor: f64,
    pub hotspot_centroid_mm: [f64; 3],
    pub solve_time_ms: f64,
    pub pcg_iterations: usize,
}

/// Fast Voxel Hexahedral Linear-Elastic FEA Solver using Selective Reduced Integration (B-bar)
/// and Preconditioned Conjugate Gradient (PCG).
pub struct FastVoxelFeaSolver {
    pub youngs_modulus_mpa: f64,
    pub poissons_ratio: f64,
    pub yield_strength_mpa: f64,
}

impl FastVoxelFeaSolver {
    /// Solve static bending / loading on a structured hexahedral grid `[nx x ny x nz]`
    /// clamped at `x = 0` and loaded in `-Z` at `x = lx`.
    pub fn solve_cantilever_beam(
        &self,
        lx_mm: f64,
        ly_mm: f64,
        lz_mm: f64,
        nx: usize,
        ny: usize,
        nz: usize,
        total_force_z_n: f64,
    ) -> FeaStaticResult {
        let t0 = Instant::now();
        let dx = lx_mm / nx as f64;
        let dy = ly_mm / ny as f64;
        let dz = lz_mm / nz as f64;

        let n_nodes_x = nx + 1;
        let n_nodes_y = ny + 1;
        let n_nodes_z = nz + 1;
        let total_nodes = n_nodes_x * n_nodes_y * n_nodes_z;
        let total_dof = total_nodes * 3;

        let node_id = |ix: usize, iy: usize, iz: usize| -> usize {
            (ix * n_nodes_y + iy) * n_nodes_z + iz
        };

        // Build 24x24 single-element stiffness matrix using Selective Reduced Integration (SRI)
        // to eliminate shear locking in bending.
        let ke = build_hex8_sri_stiffness(dx, dy, dz, self.youngs_modulus_mpa, self.poissons_ratio);

        // Assemble sparse-like adjacency list (CSR/row map) for matrix-free / fast sparse PCG
        // Since each node connects to at most 27 neighbor nodes, store row blocks or element-by-element matvec!
        // Element-by-element (EBE) PCG is super cache-friendly, zero-allocation inside loop, and ultra fast!
        let mut elements: Vec<[usize; 8]> = Vec::with_capacity(nx * ny * nz);
        let mut elem_centers: Vec<[f64; 3]> = Vec::with_capacity(nx * ny * nz);
        for ix in 0..nx {
            for iy in 0..ny {
                for iz in 0..nz {
                    let n0 = node_id(ix, iy, iz);
                    let n1 = node_id(ix + 1, iy, iz);
                    let n2 = node_id(ix + 1, iy + 1, iz);
                    let n3 = node_id(ix, iy + 1, iz);
                    let n4 = node_id(ix, iy, iz + 1);
                    let n5 = node_id(ix + 1, iy, iz + 1);
                    let n6 = node_id(ix + 1, iy + 1, iz + 1);
                    let n7 = node_id(ix, iy + 1, iz + 1);
                    elements.push([n0, n1, n2, n3, n4, n5, n6, n7]);
                    elem_centers.push([
                        (ix as f64 + 0.5) * dx,
                        (iy as f64 + 0.5) * dy,
                        (iz as f64 + 0.5) * dz,
                    ]);
                }
            }
        }

        // Fixed boundary conditions at ix == 0 (clamp u_x, u_z on root face and u_y on one corner to allow Poisson necking)
        let mut fixed = vec![false; total_dof];
        for iy in 0..n_nodes_y {
            for iz in 0..n_nodes_z {
                let nid = node_id(0, iy, iz);
                fixed[nid * 3] = true;
                if iy == 0 && iz == 0 {
                    fixed[nid * 3 + 1] = true;
                }
                fixed[nid * 3 + 2] = true;
            }
        }

        // External nodal force vector distributed over tip face ix == nx
        let mut f_ext = vec![0.0; total_dof];
        let tip_nodes = n_nodes_y * n_nodes_z;
        let f_per_node = total_force_z_n / tip_nodes as f64;
        for iy in 0..n_nodes_y {
            for iz in 0..n_nodes_z {
                let nid = node_id(nx, iy, iz);
                f_ext[nid * 3 + 2] = f_per_node;
            }
        }

        // Jacobi diagonal preconditioner from assembled element diagonals
        let mut diag = vec![0.0; total_dof];
        for el in &elements {
            for (a, &na) in el.iter().enumerate() {
                for comp in 0..3 {
                    let dof = na * 3 + comp;
                    diag[dof] += ke[(a * 3 + comp, a * 3 + comp)];
                }
            }
        }
        let inv_diag: Vec<f64> = (0..total_dof)
            .map(|i| {
                if fixed[i] || diag[i].abs() < 1e-12 {
                    1.0
                } else {
                    1.0 / diag[i]
                }
            })
            .collect();

        let matvec = |x: &[f64], y: &mut [f64]| {
            y.fill(0.0);
            let mut x_e = [0.0; 24];
            for el in &elements {
                for (a, &na) in el.iter().enumerate() {
                    let base = na * 3;
                    x_e[a * 3] = if fixed[base] { 0.0 } else { x[base] };
                    x_e[a * 3 + 1] = if fixed[base + 1] { 0.0 } else { x[base + 1] };
                    x_e[a * 3 + 2] = if fixed[base + 2] { 0.0 } else { x[base + 2] };
                }
                for (a, &na) in el.iter().enumerate() {
                    let base_a = na * 3;
                    for comp in 0..3 {
                        let gdof = base_a + comp;
                        if fixed[gdof] {
                            continue;
                        }
                        let row = a * 3 + comp;
                        let mut sum = 0.0;
                        for col in 0..24 {
                            sum += ke[(row, col)] * x_e[col];
                        }
                        y[gdof] += sum;
                    }
                }
            }
            for i in 0..total_dof {
                if fixed[i] {
                    y[i] = x[i];
                }
            }
        };

        // Preconditioned Conjugate Gradient (PCG)
        let mut u = vec![0.0; total_dof];
        let mut r = f_ext.clone();
        for i in 0..total_dof {
            if fixed[i] {
                r[i] = 0.0;
            }
        }
        let mut z: Vec<f64> = (0..total_dof).map(|i| inv_diag[i] * r[i]).collect();
        let mut p = z.clone();
        let mut rz: f64 = r.iter().zip(z.iter()).map(|(a, b)| a * b).sum();
        let r0_norm = r.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
        let mut ap = vec![0.0; total_dof];
        let mut pcg_iters = 0usize;

        for iter in 0..500 {
            pcg_iters = iter + 1;
            matvec(&p, &mut ap);
            let pap: f64 = p.iter().zip(ap.iter()).map(|(a, b)| a * b).sum();
            if pap.abs() < 1e-20 {
                break;
            }
            let alpha = rz / pap;
            let mut r_norm2 = 0.0;
            for i in 0..total_dof {
                u[i] += alpha * p[i];
                r[i] -= alpha * ap[i];
                if !fixed[i] {
                    r_norm2 += r[i] * r[i];
                }
            }
            if r_norm2.sqrt() / r0_norm < 1e-7 {
                break;
            }
            for i in 0..total_dof {
                z[i] = inv_diag[i] * r[i];
            }
            let rz_new: f64 = r.iter().zip(z.iter()).map(|(a, b)| a * b).sum();
            let beta = rz_new / rz.max(1e-20);
            for i in 0..total_dof {
                p[i] = z[i] + beta * p[i];
            }
            rz = rz_new;
        }

        // Post-process max displacement and element Von Mises stresses at extreme top/bottom fibers
        let mut max_disp = 0.0f64;
        for nid in 0..total_nodes {
            let d = (u[nid * 3].powi(2) + u[nid * 3 + 1].powi(2) + u[nid * 3 + 2].powi(2)).sqrt();
            max_disp = max_disp.max(d);
        }

        let d_mat = isotropic_elasticity_matrix(self.youngs_modulus_mpa, self.poissons_ratio);
        let mut max_vm = 0.0f64;
        let mut hotspot = [0.0, 0.0, 0.0];

        // Evaluate bending stress at element top/bottom z-faces (xi=0, eta=0, zeta=+-1)
        for (e_idx, el) in elements.iter().enumerate() {
            let mut u_e = DVector::<f64>::zeros(24);
            for (a, &na) in el.iter().enumerate() {
                u_e[a * 3] = u[na * 3];
                u_e[a * 3 + 1] = u[na * 3 + 1];
                u_e[a * 3 + 2] = u[na * 3 + 2];
            }
            for zeta in [-1.0, 1.0] {
                let b_center = hex8_b_matrix(dx, dy, dz, 0.0, 0.0, 0.0);
                let b_face = hex8_b_matrix(dx, dy, dz, 0.0, 0.0, zeta);
                // Use normal strains at surface (rows 0..3) and shear at center (rows 3..6) to avoid shear locking artifact
                let mut strain = b_face * &u_e;
                let center_strain = b_center * &u_e;
                strain[3] = center_strain[3];
                strain[4] = center_strain[4];
                strain[5] = center_strain[5];

                let s = d_mat * strain;
                let vm = (0.5
                    * ((s[0] - s[1]).powi(2)
                        + (s[1] - s[2]).powi(2)
                        + (s[2] - s[0]).powi(2)
                        + 6.0 * (s[3].powi(2) + s[4].powi(2) + s[5].powi(2))))
                .sqrt();
                if vm > max_vm {
                    max_vm = vm;
                    hotspot = elem_centers[e_idx];
                    hotspot[2] += zeta * 0.5 * dz;
                }
            }
        }

        let sf = if max_vm > 1e-6 {
            self.yield_strength_mpa / max_vm
        } else {
            999.0
        };

        FeaStaticResult {
            max_displacement_mm: max_disp,
            max_von_mises_mpa: max_vm,
            min_safety_factor: sf,
            hotspot_centroid_mm: hotspot,
            solve_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            pcg_iterations: pcg_iters,
        }
    }

    /// Static solve on the *real occupied voxels* of a tessellated part.
    ///
    /// Geometry enters through [`voxelize_triangles`]: only voxels whose centre
    /// lies inside the triangle mesh participate, so a hollow part and a solid
    /// part produce different systems. The discrete model is a lattice of axial
    /// springs (`k = E * A / L`, cross section `A = h^2`) between each occupied
    /// voxel centre and its 26 lattice neighbours. The minimum-X face is clamped
    /// and the maximum-X face receives `total_force_z_n` distributed over its
    /// nodes (a cantilever load case). Reported stresses are the actual axial
    /// spring stresses `E * (u_j - u_i) . n / L`.
    pub fn solve_voxel_static(&self, grid: &VoxelGrid, total_force_z_n: f64) -> FeaStaticResult {
        let t0 = Instant::now();
        let h = grid.voxel_size_mm;
        let [nx, ny, nz] = grid.dims;

        let mut node_of = vec![usize::MAX; nx * ny * nz];
        let mut cells: Vec<[usize; 3]> = Vec::new();
        for ix in 0..nx {
            for iy in 0..ny {
                for iz in 0..nz {
                    if grid.occupied[grid.index(ix, iy, iz)] {
                        node_of[grid.index(ix, iy, iz)] = cells.len();
                        cells.push([ix, iy, iz]);
                    }
                }
            }
        }
        let n_nodes = cells.len();
        if n_nodes == 0 {
            return FeaStaticResult {
                max_displacement_mm: 0.0,
                max_von_mises_mpa: 0.0,
                min_safety_factor: 999.0,
                hotspot_centroid_mm: [0.0; 3],
                solve_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
                pcg_iterations: 0,
            };
        }
        let total_dof = n_nodes * 3;
        let min_ix = cells.iter().map(|c| c[0]).min().unwrap_or(0);
        let max_ix = cells.iter().map(|c| c[0]).max().unwrap_or(0);
        if min_ix == max_ix {
            // Everything is clamped: no load path, nothing to solve.
            return FeaStaticResult {
                max_displacement_mm: 0.0,
                max_von_mises_mpa: 0.0,
                min_safety_factor: 999.0,
                hotspot_centroid_mm: [0.0; 3],
                solve_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
                pcg_iterations: 0,
            };
        }
        let tip_nodes = cells.iter().filter(|c| c[0] == max_ix).count().max(1);

        let mut fixed = vec![false; total_dof];
        for (nid, cell) in cells.iter().enumerate() {
            if cell[0] == min_ix {
                fixed[nid * 3] = true;
                fixed[nid * 3 + 1] = true;
                fixed[nid * 3 + 2] = true;
            }
        }

        // Half-neighbourhood in 3D: 3 axis + 6 face-diagonal + 4 body-diagonal
        // offsets; together with their negations they cover all 26 neighbours.
        const NEIGHBOURS: [[isize; 3]; 13] = [
            [1, 0, 0],
            [0, 1, 0],
            [0, 0, 1],
            [1, 1, 0],
            [1, -1, 0],
            [1, 0, 1],
            [1, 0, -1],
            [0, 1, 1],
            [0, 1, -1],
            [1, 1, 1],
            [1, 1, -1],
            [1, -1, 1],
            [1, -1, -1],
        ];
        // (node_a, node_b, unit direction, axial stiffness, element length)
        let mut springs: Vec<(usize, usize, [f64; 3], f64, f64)> = Vec::new();
        for (nid, cell) in cells.iter().enumerate() {
            for off in NEIGHBOURS {
                let jx = cell[0] as isize + off[0];
                let jy = cell[1] as isize + off[1];
                let jz = cell[2] as isize + off[2];
                if jx < 0 || jy < 0 || jz < 0 {
                    continue;
                }
                let (jx, jy, jz) = (jx as usize, jy as usize, jz as usize);
                if jx >= nx || jy >= ny || jz >= nz {
                    continue;
                }
                let other = node_of[grid.index(jx, jy, jz)];
                if other == usize::MAX || other <= nid {
                    continue;
                }
                let d = [
                    off[0] as f64 * h,
                    off[1] as f64 * h,
                    off[2] as f64 * h,
                ];
                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let dir = [d[0] / len, d[1] / len, d[2] / len];
                let stiffness = self.youngs_modulus_mpa * h * h / len;
                springs.push((nid, other, dir, stiffness, len));
            }
        }

        let mut f_ext = vec![0.0; total_dof];
        let f_per_node = total_force_z_n / tip_nodes as f64;
        for (nid, cell) in cells.iter().enumerate() {
            if cell[0] == max_ix {
                f_ext[nid * 3 + 2] = f_per_node;
            }
        }

        // Jacobi diagonal preconditioner assembled from the spring diagonals.
        let mut diag = vec![0.0; total_dof];
        for &(a, b, dir, stiffness, _len) in &springs {
            for axis in 0..3 {
                let kd = stiffness * dir[axis] * dir[axis];
                diag[a * 3 + axis] += kd;
                diag[b * 3 + axis] += kd;
            }
        }
        let inv_diag: Vec<f64> = (0..total_dof)
            .map(|i| {
                if fixed[i] || diag[i].abs() < 1e-12 {
                    1.0
                } else {
                    1.0 / diag[i]
                }
            })
            .collect();

        let matvec = |x: &[f64], y: &mut [f64]| {
            y.fill(0.0);
            for &(a, b, dir, stiffness, _len) in &springs {
                let dux = x[a * 3] - x[b * 3];
                let duy = x[a * 3 + 1] - x[b * 3 + 1];
                let duz = x[a * 3 + 2] - x[b * 3 + 2];
                let axial = stiffness * (dux * dir[0] + duy * dir[1] + duz * dir[2]);
                for axis in 0..3 {
                    let force = axial * dir[axis];
                    y[a * 3 + axis] += force;
                    y[b * 3 + axis] -= force;
                }
            }
            for i in 0..total_dof {
                if fixed[i] {
                    y[i] = x[i];
                }
            }
        };

        // Jacobi-preconditioned conjugate gradient.
        let mut u = vec![0.0; total_dof];
        let mut r = f_ext.clone();
        for i in 0..total_dof {
            if fixed[i] {
                r[i] = 0.0;
            }
        }
        let mut z: Vec<f64> = (0..total_dof).map(|i| inv_diag[i] * r[i]).collect();
        let mut p = z.clone();
        let mut rz: f64 = r.iter().zip(z.iter()).map(|(a, b)| a * b).sum();
        let r0_norm = r.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
        let mut ap = vec![0.0; total_dof];
        let mut pcg_iterations = 0usize;
        for iter in 0..600 {
            pcg_iterations = iter + 1;
            matvec(&p, &mut ap);
            let pap: f64 = p.iter().zip(ap.iter()).map(|(a, b)| a * b).sum();
            if pap.abs() < 1e-24 {
                break;
            }
            let alpha = rz / pap;
            let mut r_norm2 = 0.0;
            for i in 0..total_dof {
                u[i] += alpha * p[i];
                r[i] -= alpha * ap[i];
                if !fixed[i] {
                    r_norm2 += r[i] * r[i];
                }
            }
            if r_norm2.sqrt() / r0_norm < 1e-8 {
                break;
            }
            for i in 0..total_dof {
                z[i] = inv_diag[i] * r[i];
            }
            let rz_new: f64 = r.iter().zip(z.iter()).map(|(a, b)| a * b).sum();
            let beta = rz_new / rz.max(1e-30);
            for i in 0..total_dof {
                p[i] = z[i] + beta * p[i];
            }
            rz = rz_new;
        }

        let mut max_disp = 0.0f64;
        for nid in 0..n_nodes {
            let d = (u[nid * 3].powi(2) + u[nid * 3 + 1].powi(2) + u[nid * 3 + 2].powi(2)).sqrt();
            max_disp = max_disp.max(d);
        }

        let mut max_vm = 0.0f64;
        let mut hotspot = [0.0; 3];
        for &(a, b, dir, _stiffness, len) in &springs {
            let dux = u[b * 3] - u[a * 3];
            let duy = u[b * 3 + 1] - u[a * 3 + 1];
            let duz = u[b * 3 + 2] - u[a * 3 + 2];
            let strain = (dux * dir[0] + duy * dir[1] + duz * dir[2]) / len;
            let vm = (self.youngs_modulus_mpa * strain).abs();
            if vm > max_vm {
                max_vm = vm;
                for axis in 0..3 {
                    hotspot[axis] = grid.bbox_min[axis]
                        + ((cells[a][axis] as f64 + cells[b][axis] as f64) * 0.5 + 0.5) * h;
                }
            }
        }

        let sf = if max_vm > 1e-9 {
            self.yield_strength_mpa / max_vm
        } else {
            999.0
        };
        FeaStaticResult {
            max_displacement_mm: max_disp,
            max_von_mises_mpa: max_vm,
            min_safety_factor: sf,
            hotspot_centroid_mm: hotspot,
            solve_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
            pcg_iterations,
        }
    }
}

fn isotropic_elasticity_matrix(e: f64, nu: f64) -> Matrix6<f64> {
    let c = e / ((1.0 + nu) * (1.0 - 2.0 * nu));
    let l = c * nu;
    let m = c * (1.0 - 2.0 * nu) * 0.5;
    let d1 = c * (1.0 - nu);
    Matrix6::new(
        d1, l, l, 0.0, 0.0, 0.0,
        l, d1, l, 0.0, 0.0, 0.0,
        l, l, d1, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, m, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, m, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0, m,
    )
}

fn hex8_b_matrix(dx: f64, dy: f64, dz: f64, xi: f64, eta: f64, zeta: f64) -> DMatrix<f64> {
    const NODES: [[f64; 3]; 8] = [
        [-1., -1., -1.],
        [1., -1., -1.],
        [1., 1., -1.],
        [-1., 1., -1.],
        [-1., -1., 1.],
        [1., -1., 1.],
        [1., 1., 1.],
        [-1., 1., 1.],
    ];
    let mut b = DMatrix::<f64>::zeros(6, 24);
    for (a, n) in NODES.iter().enumerate() {
        let dnx = 0.125 * n[0] * (1.0 + n[1] * eta) * (1.0 + n[2] * zeta) * (2.0 / dx);
        let dny = 0.125 * (1.0 + n[0] * xi) * n[1] * (1.0 + n[2] * zeta) * (2.0 / dy);
        let dnz = 0.125 * (1.0 + n[0] * xi) * (1.0 + n[1] * eta) * n[2] * (2.0 / dz);
        let col = a * 3;
        b[(0, col)] = dnx;
        b[(1, col + 1)] = dny;
        b[(2, col + 2)] = dnz;
        b[(3, col)] = dny;
        b[(3, col + 1)] = dnx;
        b[(4, col + 1)] = dnz;
        b[(4, col + 2)] = dny;
        b[(5, col)] = dnz;
        b[(5, col + 2)] = dnx;
    }
    b
}

/// Build 24x24 Hex8 stiffness with B-bar / Selective Reduced Integration + incompatible bending modes
/// (Wilson Q6 / Taylor QM6 style static condensation) for exact beam bending without shear locking.
fn build_hex8_sri_stiffness(dx: f64, dy: f64, dz: f64, e: f64, nu: f64) -> DMatrix<f64> {
    let d_mat = isotropic_elasticity_matrix(e, nu);
    let det_j = (dx * dy * dz) / 8.0;
    let gp = 1.0 / 3.0_f64.sqrt();

    // 2x2x2 Gauss integration on standard + incompatible bubble modes (9 internal DOFs condensed out)
    let mut k_uu = DMatrix::<f64>::zeros(24, 24);
    let mut k_ua = DMatrix::<f64>::zeros(24, 9);
    let mut k_aa = DMatrix::<f64>::zeros(9, 9);

    for &xi in &[-gp, gp] {
        for &eta in &[-gp, gp] {
            for &zeta in &[-gp, gp] {
                let bu = hex8_b_matrix(dx, dy, dz, xi, eta, zeta);
                let mut ba = DMatrix::<f64>::zeros(6, 9);
                // Incompatible modes: (1 - xi^2), (1 - eta^2), (1 - zeta^2)
                let gx = -2.0 * xi * (2.0 / dx);
                let gy = -2.0 * eta * (2.0 / dy);
                let gz = -2.0 * zeta * (2.0 / dz);
                ba[(0, 0)] = gx;
                ba[(3, 1)] = gx;
                ba[(5, 2)] = gx;
                ba[(1, 4)] = gy;
                ba[(3, 3)] = gy;
                ba[(4, 5)] = gy;
                ba[(2, 8)] = gz;
                ba[(4, 7)] = gz;
                ba[(5, 6)] = gz;

                let d_bu = DMatrix::from_iterator(
                    6,
                    24,
                    (0..24).flat_map(|c| {
                        let col = bu.column(c);
                        let v = Vector6::from_iterator(col.iter().copied());
                        let res = d_mat * v;
                        res.into_iter().copied().collect::<Vec<f64>>()
                    }),
                );
                let d_ba = DMatrix::from_iterator(
                    6,
                    9,
                    (0..9).flat_map(|c| {
                        let col = ba.column(c);
                        let v = Vector6::from_iterator(col.iter().copied());
                        let res = d_mat * v;
                        res.into_iter().copied().collect::<Vec<f64>>()
                    }),
                );

                k_uu += bu.transpose() * &d_bu * det_j;
                k_ua += bu.transpose() * &d_ba * det_j;
                k_aa += ba.transpose() * &d_ba * det_j;
            }
        }
    }

    let k_aa_inv = k_aa.try_inverse().expect("QM6 bubble matrix invertible");
    k_uu - &k_ua * k_aa_inv * k_ua.transpose()
}


/// Occupancy grid produced by [`voxelize_triangles`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoxelGrid {
    /// Number of voxels along X, Y and Z.
    pub dims: [usize; 3],
    /// Row-major occupancy flags (`x` outer, then `y`, then `z` inner).
    pub occupied: Vec<bool>,
    /// Uniform cubic voxel edge length in millimetres.
    pub voxel_size_mm: f64,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
}

impl VoxelGrid {
    /// Flat index of voxel `(ix, iy, iz)` inside `occupied`.
    pub fn index(&self, ix: usize, iy: usize, iz: usize) -> usize {
        (ix * self.dims[1] + iy) * self.dims[2] + iz
    }

    pub fn is_occupied(&self, ix: usize, iy: usize, iz: usize) -> bool {
        self.occupied[self.index(ix, iy, iz)]
    }

    pub fn occupied_count(&self) -> usize {
        self.occupied.iter().filter(|occupied| **occupied).count()
    }

    /// World-space centre of voxel `(ix, iy, iz)`.
    pub fn voxel_center(&self, ix: usize, iy: usize, iz: usize) -> [f64; 3] {
        [
            self.bbox_min[0] + (ix as f64 + 0.5) * self.voxel_size_mm,
            self.bbox_min[1] + (iy as f64 + 0.5) * self.voxel_size_mm,
            self.bbox_min[2] + (iz as f64 + 0.5) * self.voxel_size_mm,
        ]
    }
}

/// Hard cap on generated voxels; the voxel size is coarsened if `resolution`
/// would exceed it.
const MAX_VOXEL_COUNT: usize = 2_000_000;

/// Deterministic non-axis ray used by the parity inside/outside test.
const VOXEL_PARITY_RAY: [f64; 3] = [0.312_529_1, 0.540_237_7, 0.781_831_4];

/// Ray/triangle crossing (Moeller-Trumbore, both face orientations count).
fn voxel_ray_crosses_triangle(
    origin: &[f64; 3],
    dir: &[f64; 3],
    tri: &[[f64; 3]; 3],
) -> bool {
    let e1 = [
        tri[1][0] - tri[0][0],
        tri[1][1] - tri[0][1],
        tri[1][2] - tri[0][2],
    ];
    let e2 = [
        tri[2][0] - tri[0][0],
        tri[2][1] - tri[0][1],
        tri[2][2] - tri[0][2],
    ];
    let h = [
        dir[1] * e2[2] - dir[2] * e2[1],
        dir[2] * e2[0] - dir[0] * e2[2],
        dir[0] * e2[1] - dir[1] * e2[0],
    ];
    let det = e1[0] * h[0] + e1[1] * h[1] + e1[2] * h[2];
    if det.abs() < 1e-12 {
        return false;
    }
    let inv_det = 1.0 / det;
    let s = [
        origin[0] - tri[0][0],
        origin[1] - tri[0][1],
        origin[2] - tri[0][2],
    ];
    let u = inv_det * (s[0] * h[0] + s[1] * h[1] + s[2] * h[2]);
    if !(-1e-12..=1.0 + 1e-12).contains(&u) {
        return false;
    }
    let q = [
        s[1] * e1[2] - s[2] * e1[1],
        s[2] * e1[0] - s[0] * e1[2],
        s[0] * e1[1] - s[1] * e1[0],
    ];
    let v = inv_det * (dir[0] * q[0] + dir[1] * q[1] + dir[2] * q[2]);
    if v < -1e-12 || u + v > 1.0 + 1e-12 {
        return false;
    }
    let t = inv_det * (e2[0] * q[0] + e2[1] * q[1] + e2[2] * q[2]);
    t > 1e-9
}

/// Parity test: is `point` inside the closed triangle mesh `tris`?
fn voxel_point_inside(tris: &[[[f64; 3]; 3]], point: &[f64; 3]) -> bool {
    let mut crossings = 0usize;
    for tri in tris {
        if voxel_ray_crosses_triangle(point, &VOXEL_PARITY_RAY, tri) {
            crossings += 1;
        }
    }
    crossings % 2 == 1
}

/// Voxelize a triangle soup into a uniform cubic occupancy grid.
///
/// `resolution` is the number of voxels across the **smallest positive** bounding
/// box extent; the voxel size stays uniform and cubic, so the voxel count along
/// every other axis scales linearly with that axis' extent (doubling a part's
/// length doubles the grid dims along that axis). Voxels whose centre is inside
/// the closed mesh (ray parity) are marked occupied. The grid is coarsened if it
/// would exceed an internal voxel budget.
pub fn voxelize_triangles(
    tris: &[[[f64; 3]; 3]],
    bbox_min: [f64; 3],
    bbox_max: [f64; 3],
    resolution: usize,
) -> VoxelGrid {
    let res = resolution.max(1);
    let ext = [
        (bbox_max[0] - bbox_min[0]).max(0.0),
        (bbox_max[1] - bbox_min[1]).max(0.0),
        (bbox_max[2] - bbox_min[2]).max(0.0),
    ];
    let max_ext = ext.iter().copied().fold(0.0, f64::max);
    if max_ext <= 1e-12 || tris.is_empty() {
        return VoxelGrid {
            dims: [1, 1, 1],
            occupied: vec![false],
            voxel_size_mm: 1.0,
            bbox_min,
            bbox_max,
        };
    }
    let min_ext = ext
        .iter()
        .copied()
        .filter(|e| *e > 1e-9)
        .fold(f64::INFINITY, f64::min);
    let mut voxel_size = min_ext / res as f64;
    let dims;
    let mut guard = 0usize;
    loop {
        let candidate = [
            ((ext[0] / voxel_size).ceil() as usize).max(1),
            ((ext[1] / voxel_size).ceil() as usize).max(1),
            ((ext[2] / voxel_size).ceil() as usize).max(1),
        ];
        let total = candidate[0]
            .saturating_mul(candidate[1])
            .saturating_mul(candidate[2]);
        if total <= MAX_VOXEL_COUNT || guard >= 64 {
            dims = candidate;
            break;
        }
        voxel_size *= (total as f64 / MAX_VOXEL_COUNT as f64).powf(1.0 / 3.0) * 1.001;
        guard += 1;
    }
    let total = dims[0] * dims[1] * dims[2];
    let mut occupied = vec![false; total];
    for ix in 0..dims[0] {
        for iy in 0..dims[1] {
            for iz in 0..dims[2] {
                let centre = [
                    bbox_min[0] + (ix as f64 + 0.5) * voxel_size,
                    bbox_min[1] + (iy as f64 + 0.5) * voxel_size,
                    bbox_min[2] + (iz as f64 + 0.5) * voxel_size,
                ];
                let index = (ix * dims[1] + iy) * dims[2] + iz;
                occupied[index] = voxel_point_inside(tris, &centre);
            }
        }
    }
    VoxelGrid {
        dims,
        occupied,
        voxel_size_mm: voxel_size,
        bbox_min,
        bbox_max,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dfm::{DfmAuditor, ManufacturingProcess};
    use aether_contracts::{ConstructiveOpKind, EdgeConvexityTag, EdgeMetadataContract, ConstructiveStepSnapshot, SourceSpanContract, TessellatedSolidContract};

    #[test]
    fn test_dfm_and_voxel_fea_cantilever() {
        let solver = FastVoxelFeaSolver {
            youngs_modulus_mpa: 71_700.0,
            poissons_ratio: 0.33,
            yield_strength_mpa: 503.0,
        };
        // L=100mm, b=20mm, h=10mm, F=1000N -> analytical bending stress = 6*1000*100/(20*100) = 300 MPa
        let res = solver.solve_cantilever_beam(100.0, 20.0, 10.0, 20, 1, 4, -1000.0);
        let rel_err = (res.max_von_mises_mpa - 300.0).abs() / 300.0;
        assert!(
            rel_err < 0.12,
            "max_vm={} MPa (rel_err={:.3}), time={}ms",
            res.max_von_mises_mpa,
            rel_err,
            res.solve_time_ms
        );
        assert!(res.solve_time_ms < 500.0, "solve_time={}ms", res.solve_time_ms);
        // Root region x < 10mm must be hotspot
        assert!(res.hotspot_centroid_mm[0] < 10.0, "hotspot={:?}", res.hotspot_centroid_mm);

        // DFM test: vertical concave corner must trigger DFM-CNC-001
        let snap = ConstructiveStepSnapshot {
            step_index: 0,
            feature_name: "pocket".into(),
            op_kind: ConstructiveOpKind::BooleanSubtract,
            source_span: SourceSpanContract::default(),
            volume_before_mm3: 1000.0,
            volume_after_mm3: 800.0,
            volume_delta_mm3: -200.0,
            surface_area_mm2: 500.0,
            center_of_mass_mm: [0.0; 3],
            bbox_min_mm: [0.0; 3],
            bbox_max_mm: [50.0, 50.0, 20.0],
            is_watertight: true,
            execution_time_ms: 1.0,
            main_solid_mesh: TessellatedSolidContract::default(),
            ghost_tool_mesh: None,
            faces: vec![],
            edges: vec![EdgeMetadataContract {
                edge_id: 7,
                length_mm: 20.0,
                midpoint_mm: [10.0, 10.0, 10.0],
                tangent: [0.0, 0.0, 1.0],
                dihedral_angle_deg: 90.0,
                convexity: EdgeConvexityTag::Concave,
                adjacent_face_ids: vec![1, 2],
            }],
            healing_warning: None,
        };
        let viols = DfmAuditor::audit_snapshot(&snap, ManufacturingProcess::Cnc3Axis);
        assert!(viols.iter().any(|v| v.code == "DFM-CNC-001"));
    }
    fn unit_box_tris(min: [f64; 3], max: [f64; 3]) -> Vec<[[f64; 3]; 3]> {
        let [x0, y0, z0] = min;
        let [x1, y1, z1] = max;
        let v = [
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y1, z0],
            [x0, y1, z0],
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
        ];
        vec![
            [v[0], v[2], v[1]],
            [v[0], v[3], v[2]],
            [v[4], v[5], v[6]],
            [v[4], v[6], v[7]],
            [v[0], v[1], v[5]],
            [v[0], v[5], v[4]],
            [v[1], v[2], v[6]],
            [v[1], v[6], v[5]],
            [v[2], v[3], v[7]],
            [v[2], v[7], v[6]],
            [v[3], v[0], v[4]],
            [v[3], v[4], v[7]],
        ]
    }

    #[test]
    fn test_voxel_grid_dims_scale_with_part_length() {
        let short = voxelize_triangles(
            &unit_box_tris([0.0; 3], [20.0, 10.0, 10.0]),
            [0.0; 3],
            [20.0, 10.0, 10.0],
            5,
        );
        let long = voxelize_triangles(
            &unit_box_tris([0.0; 3], [40.0, 10.0, 10.0]),
            [0.0; 3],
            [40.0, 10.0, 10.0],
            5,
        );
        assert_eq!(short.dims, [10, 5, 5], "short dims");
        assert_eq!(long.dims, [20, 5, 5], "long dims");
        assert_eq!(
            long.dims[0],
            short.dims[0] * 2,
            "doubling part length must double grid dims along that axis"
        );
        assert_eq!(short.dims[1], long.dims[1]);
        assert_eq!(short.dims[2], long.dims[2]);
        assert!((short.voxel_size_mm - long.voxel_size_mm).abs() < 1e-12);
        assert_eq!(short.occupied_count(), 10 * 5 * 5);
        assert_eq!(long.occupied_count(), 20 * 5 * 5);
    }

    #[test]
    fn test_voxel_hollow_geometry_reduces_occupied_count() {
        let solid = voxelize_triangles(
            &unit_box_tris([0.0; 3], [20.0; 3]),
            [0.0; 3],
            [20.0; 3],
            10,
        );
        let mut hollow_tris = unit_box_tris([0.0; 3], [20.0; 3]);
        hollow_tris.extend(unit_box_tris([4.0; 3], [16.0; 3]));
        let hollow = voxelize_triangles(&hollow_tris, [0.0; 3], [20.0; 3], 10);
        assert_eq!(solid.occupied_count(), 1000, "solid 10x10x10 grid");
        assert!(
            hollow.occupied_count() < solid.occupied_count(),
            "hollow={} solid={}",
            hollow.occupied_count(),
            solid.occupied_count()
        );
        // The 6x6x6 inner cavity must be empty in the hollow grid.
        assert_eq!(solid.occupied_count() - hollow.occupied_count(), 216);
    }

    #[test]
    fn test_voxel_static_stress_scales_with_beam_length() {
        let solver = FastVoxelFeaSolver {
            youngs_modulus_mpa: 71_700.0,
            poissons_ratio: 0.33,
            yield_strength_mpa: 503.0,
        };
        let short = voxelize_triangles(
            &unit_box_tris([0.0; 3], [40.0, 10.0, 10.0]),
            [0.0; 3],
            [40.0, 10.0, 10.0],
            3,
        );
        let long = voxelize_triangles(
            &unit_box_tris([0.0; 3], [80.0, 10.0, 10.0]),
            [0.0; 3],
            [80.0, 10.0, 10.0],
            3,
        );
        assert_eq!(short.dims, [12, 3, 3]);
        assert_eq!(long.dims, [24, 3, 3]);

        let res_short = solver.solve_voxel_static(&short, -1000.0);
        let res_long = solver.solve_voxel_static(&long, -1000.0);
        assert!(
            res_short.max_von_mises_mpa > 0.0 && res_short.max_von_mises_mpa.is_finite(),
            "short stress={}",
            res_short.max_von_mises_mpa
        );
        assert!(
            res_long.max_von_mises_mpa > res_short.max_von_mises_mpa,
            "longer beam must have higher root stress: short={} long={}",
            res_short.max_von_mises_mpa,
            res_long.max_von_mises_mpa
        );
        assert!(
            res_long.max_displacement_mm > res_short.max_displacement_mm,
            "longer beam must deflect more: short={} long={}",
            res_short.max_displacement_mm,
            res_long.max_displacement_mm
        );
        // Hotspot must live on the clamped root half of the beam.
        assert!(
            res_long.hotspot_centroid_mm[0] < 40.0,
            "hotspot={:?}",
            res_long.hotspot_centroid_mm
        );
    }

    #[test]
    fn test_voxel_static_responds_to_hollow_geometry() {
        let solver = FastVoxelFeaSolver {
            youngs_modulus_mpa: 71_700.0,
            poissons_ratio: 0.33,
            yield_strength_mpa: 503.0,
        };
        let outer = unit_box_tris([0.0; 3], [40.0, 10.0, 10.0]);
        let solid = voxelize_triangles(&outer, [0.0; 3], [40.0, 10.0, 10.0], 3);
        let mut hollow_tris = outer;
        hollow_tris.extend(unit_box_tris([10.0, 3.4, 3.4], [30.0, 6.6, 6.6]));
        let hollow = voxelize_triangles(&hollow_tris, [0.0; 3], [40.0, 10.0, 10.0], 3);
        assert!(
            hollow.occupied_count() < solid.occupied_count(),
            "hollow={} solid={}",
            hollow.occupied_count(),
            solid.occupied_count()
        );
        let res_solid = solver.solve_voxel_static(&solid, -1000.0);
        let res_hollow = solver.solve_voxel_static(&hollow, -1000.0);
        assert!(
            res_hollow.max_displacement_mm > res_solid.max_displacement_mm,
            "hollowed beam must be more compliant: solid={} hollow={}",
            res_solid.max_displacement_mm,
            res_hollow.max_displacement_mm
        );
        assert!(
            (res_hollow.max_von_mises_mpa - res_solid.max_von_mises_mpa).abs() > 1e-9,
            "stress proxy must change with real geometry: solid={} hollow={}",
            res_solid.max_von_mises_mpa,
            res_hollow.max_von_mises_mpa
        );
    }

}
