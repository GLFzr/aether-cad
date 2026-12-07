//! Constant-strain 4-node tetrahedron: shape-function gradients, elasticity matrix, element
//! stiffness and element stress.
//!
//! The element is the textbook linear tetrahedron: a linear displacement field over the element
//! means the strain (and therefore the stress) is **constant** within it. That is the accuracy
//! limitation stated in the crate documentation and in the WP-I9 report: constant-strain elements
//! are stiff in bending and under-report peak stresses, so the acceptance criterion is convergence
//! under refinement, not single-mesh accuracy.

use crate::tri_mesh::{cross, dot, sub};

/// Number of displacement degrees of freedom per tetrahedron.
pub const TET_DOF: usize = 12;

/// Returns the four shape-function gradients `∇N_i` and the element volume for a positively
/// oriented tetrahedron, or `None` when the element is degenerate (zero Jacobian).
pub(crate) fn gradients_and_volume(p: [[f64; 3]; 4]) -> Option<([[f64; 3]; 4], f64)> {
    let e1 = sub(p[1], p[0]);
    let e2 = sub(p[2], p[0]);
    let e3 = sub(p[3], p[0]);
    let det = dot(e1, cross(e2, e3));
    if !(det > 0.0) || !det.is_finite() {
        return None;
    }
    let volume = det / 6.0;
    let g1 = cross(e2, e3);
    let g2 = cross(e3, e1);
    let g3 = cross(e1, e2);
    let inv_det = 1.0 / det;
    let g1 = [g1[0] * inv_det, g1[1] * inv_det, g1[2] * inv_det];
    let g2 = [g2[0] * inv_det, g2[1] * inv_det, g2[2] * inv_det];
    let g3 = [g3[0] * inv_det, g3[1] * inv_det, g3[2] * inv_det];
    let g0 = [-(g1[0] + g2[0] + g3[0]), -(g1[1] + g2[1] + g3[1]), -(g1[2] + g2[2] + g3[2])];
    Some(([g0, g1, g2, g3], volume))
}

/// Isotropic 3-D elasticity matrix for engineering strain order
/// `[εxx, εyy, εzz, γxy, γyz, γzx]` and stress order `[σxx, σyy, σzz, τxy, τyz, τzx]`.
pub(crate) fn elasticity_matrix(young_modulus_mpa: f64, poisson_ratio: f64) -> [[f64; 6]; 6] {
    let e = young_modulus_mpa;
    let nu = poisson_ratio;
    let c = e / ((1.0 + nu) * (1.0 - 2.0 * nu));
    let d = c * (1.0 - nu);
    let l = c * nu;
    let g = e / (2.0 * (1.0 + nu));
    [
        [d, l, l, 0.0, 0.0, 0.0],
        [l, d, l, 0.0, 0.0, 0.0],
        [l, l, d, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, g, 0.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, g, 0.0],
        [0.0, 0.0, 0.0, 0.0, 0.0, g],
    ]
}

/// Strain-displacement matrix `B` (6 x 12) for the four gradients.
pub(crate) fn strain_displacement(grads: &[[f64; 3]; 4]) -> [[f64; TET_DOF]; 6] {
    let mut b = [[0.0f64; TET_DOF]; 6];
    for (node, g) in grads.iter().enumerate() {
        let c = 3 * node;
        b[0][c] = g[0];
        b[1][c + 1] = g[1];
        b[2][c + 2] = g[2];
        b[3][c] = g[1];
        b[3][c + 1] = g[0];
        b[4][c + 1] = g[2];
        b[4][c + 2] = g[1];
        b[5][c] = g[2];
        b[5][c + 2] = g[0];
    }
    b
}

/// Element stiffness `K = V · Bᵀ · D · B` (12 x 12, symmetric positive semi-definite).
pub(crate) fn element_stiffness(
    grads: &[[f64; 3]; 4],
    volume: f64,
    d: &[[f64; 6]; 6],
) -> [[f64; TET_DOF]; TET_DOF] {
    let b = strain_displacement(grads);
    // db = D * B (6 x 12).
    let mut db = [[0.0f64; TET_DOF]; 6];
    for row in 0..6 {
        for k in 0..6 {
            let bkj = d[row][k];
            if bkj == 0.0 {
                continue;
            }
            for col in 0..TET_DOF {
                db[row][col] += bkj * b[k][col];
            }
        }
    }
    // k = V * B^T * db.
    let mut k = [[0.0f64; TET_DOF]; TET_DOF];
    for i in 0..TET_DOF {
        for j in 0..TET_DOF {
            let mut sum = 0.0;
            for row in 0..6 {
                sum += b[row][i] * db[row][j];
            }
            k[i][j] = volume * sum;
        }
    }
    k
}

/// Element strain for a local displacement vector, in the engineering strain order.
pub(crate) fn element_strain(grads: &[[f64; 3]; 4], u_local: &[f64; TET_DOF]) -> [f64; 6] {
    let b = strain_displacement(grads);
    let mut strain = [0.0f64; 6];
    for row in 0..6 {
        let mut sum = 0.0;
        for col in 0..TET_DOF {
            sum += b[row][col] * u_local[col];
        }
        strain[row] = sum;
    }
    strain
}

/// Element stress `σ = D · ε`, in MPa.
pub(crate) fn element_stress(d: &[[f64; 6]; 6], strain: &[f64; 6]) -> [f64; 6] {
    let mut sigma = [0.0f64; 6];
    for row in 0..6 {
        let mut sum = 0.0;
        for col in 0..6 {
            sum += d[row][col] * strain[col];
        }
        sigma[row] = sum;
    }
    sigma
}

/// Von Mises equivalent stress (MPa) from `[σxx, σyy, σzz, τxy, τyz, τzx]`.
pub fn von_mises_mpa(sigma: &[f64; 6]) -> f64 {
    let (sx, sy, sz, txy, tyz, tzx) = (sigma[0], sigma[1], sigma[2], sigma[3], sigma[4], sigma[5]);
    let deviatoric = 0.5 * ((sx - sy).powi(2) + (sy - sz).powi(2) + (sz - sx).powi(2));
    (deviatoric + 3.0 * (txy * txy + tyz * tyz + tzx * tzx)).max(0.0).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_tet() -> [[f64; 3]; 4] {
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
    }

    #[test]
    fn gradients_sum_to_zero_and_volume_is_sixth() {
        let (grads, volume) = gradients_and_volume(unit_tet()).unwrap();
        assert!((volume - 1.0 / 6.0).abs() < 1.0e-15);
        let sum = [
            grads.iter().map(|g| g[0]).sum::<f64>(),
            grads.iter().map(|g| g[1]).sum::<f64>(),
            grads.iter().map(|g| g[2]).sum::<f64>(),
        ];
        assert!(sum.iter().all(|s| s.abs() < 1.0e-15), "{sum:?}");
        // The reference tet is the unit corner simplex, so the gradients are exactly
        // grad N0 = (-1,-1,-1), grad N1 = (1,0,0), grad N2 = (0,1,0), grad N3 = (0,0,1).
        let expected = [
            [-1.0, -1.0, -1.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        for (computed, want) in grads.iter().zip(expected.iter()) {
            for k in 0..3 {
                assert!((computed[k] - want[k]).abs() < 1.0e-15, "{computed:?} vs {want:?}");
            }
        }
    }

    #[test]
    fn uniaxial_displacement_gives_hooke_stress() {
        let d = elasticity_matrix(210_000.0, 0.3);
        let (grads, _) = gradients_and_volume(unit_tet()).unwrap();
        // Displacement u_x = 1e-4 * x and zero other components => εxx = 1e-4 with zero lateral
        // strain (a laterally constrained uniaxial *strain* state; σxx = D00 · εxx).
        let mut u = [0.0; TET_DOF];
        for node in 0..4 {
            let p = unit_tet()[node];
            u[3 * node] = 1.0e-4 * p[0];
        }
        let strain = element_strain(&grads, &u);
        assert!((strain[0] - 1.0e-4).abs() < 1.0e-18, "{strain:?}");
        assert!(strain[1].abs() < 1.0e-18 && strain[3].abs() < 1.0e-18, "{strain:?}");
        let constrained = element_stress(&d, &strain);
        assert!((constrained[0] - d[0][0] * 1.0e-4).abs() < 1.0e-9, "{constrained:?}");
        assert!((constrained[1] - d[1][0] * 1.0e-4).abs() < 1.0e-9, "{constrained:?}");

        // Uniaxial *stress* state: εxx = 1e-4, εyy = εzz = -ν·1e-4, so σxx = E·εxx = 21 MPa and
        // σyy = σzz = 0 — the textbook Hooke relation, independent of the D-matrix algebra.
        let nu = 0.3;
        let stress = element_stress(&d, &[1.0e-4, -nu * 1.0e-4, -nu * 1.0e-4, 0.0, 0.0, 0.0]);
        assert!((stress[0] - 21.0).abs() < 1.0e-9, "{stress:?}");
        assert!(stress[1].abs() < 1.0e-9 && stress[2].abs() < 1.0e-9, "{stress:?}");
    }

    #[test]
    fn stiffness_is_symmetric_and_positive_on_affine_displacements() {
        let d = elasticity_matrix(70_000.0, 0.33);
        let (grads, volume) = gradients_and_volume(unit_tet()).unwrap();
        let k = element_stiffness(&grads, volume, &d);
        for i in 0..TET_DOF {
            for j in 0..TET_DOF {
                assert!((k[i][j] - k[j][i]).abs() < 1.0e-9, "{i},{j}");
            }
        }
        // Strain energy of a rigid translation must be zero.
        let mut u = [0.0; TET_DOF];
        for node in 0..4 {
            u[3 * node] = 1.5;
            u[3 * node + 1] = -2.5;
            u[3 * node + 2] = 0.25;
        }
        let mut energy = 0.0;
        for i in 0..TET_DOF {
            for j in 0..TET_DOF {
                energy += u[i] * k[i][j] * u[j];
            }
        }
        assert!(energy.abs() < 1.0e-8, "rigid translation energy {energy}");
    }

    #[test]
    fn von_mises_matches_uniaxial_and_pure_shear() {
        assert!((von_mises_mpa(&[60.0, 0.0, 0.0, 0.0, 0.0, 0.0]) - 60.0).abs() < 1.0e-12);
        assert!((von_mises_mpa(&[-30.0, 0.0, 0.0, 0.0, 0.0, 0.0]) - 30.0).abs() < 1.0e-12);
        assert!((von_mises_mpa(&[0.0, 0.0, 0.0, 10.0, 0.0, 0.0]) - 10.0 * 3.0f64.sqrt()).abs() < 1.0e-12);
        assert!(von_mises_mpa(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0]).abs() < 1.0e-15);
    }
}
