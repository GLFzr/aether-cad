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
}
