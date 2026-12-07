//! Sparse block assembly of the global linear-elastic stiffness matrix.
//!
//! The matrix is stored as a **block CSR** over mesh nodes: row `i` holds one dense `3×3` block for
//! every node `j` that shares a tetrahedron with `i` (and for `j = i`). This is the natural layout
//! for a 3-DOF-per-node displacement field: it stores each nonzero exactly once, the diagonal
//! blocks give the Jacobi preconditioner for free, and the matrix-vector product is a tight
//! triple-loop with no indirection inside the inner block.

use crate::error::{FeaError, FeaResult};
use crate::fem::element::{elasticity_matrix, element_stiffness, gradients_and_volume};
use crate::tet_mesh::TetMesh;

/// Global block-sparse stiffness matrix and the node adjacency it is built on.
pub(crate) struct BlockSparseMatrix {
    node_count: usize,
    neighbors: Vec<Vec<u32>>,
    row_ptr: Vec<u32>,
    blocks: Vec<[[f64; 3]; 3]>,
    diagonal: Vec<f64>,
    nonzeros: usize,
}

impl BlockSparseMatrix {
    /// Assembles `K = Σ_e V_e B_eᵀ D B_e` for the given material matrix `d`.
    pub fn build(mesh: &TetMesh, d: &[[f64; 6]; 6]) -> FeaResult<Self> {
        let node_count = mesh.node_count();
        let mut neighbors: Vec<Vec<u32>> = vec![Vec::new(); node_count];
        for t in mesh.tets() {
            for a in 0..4 {
                for b in 0..4 {
                    if a != b {
                        neighbors[t[a] as usize].push(t[b]);
                    }
                }
            }
        }
        for list in neighbors.iter_mut() {
            // Every node must appear in its own row (the diagonal block).
            list.push(0); // placeholder overwritten below (keeps the sort cheap for empty lists)
            list.pop();
            list.sort_unstable();
            list.dedup();
        }
        for (i, list) in neighbors.iter_mut().enumerate() {
            match list.binary_search(&(i as u32)) {
                Ok(_) => {}
                Err(pos) => list.insert(pos, i as u32),
            }
        }
        let mut row_ptr = vec![0u32; node_count + 1];
        for i in 0..node_count {
            row_ptr[i + 1] = row_ptr[i] + neighbors[i].len() as u32;
        }
        let nonzeros = row_ptr[node_count] as usize;
        let mut blocks = vec![[[0.0f64; 3]; 3]; nonzeros];
        for (element_index, t) in mesh.tets().iter().enumerate() {
            let nodes = mesh.nodes();
            let p = [
                nodes[t[0] as usize],
                nodes[t[1] as usize],
                nodes[t[2] as usize],
                nodes[t[3] as usize],
            ];
            let Some((grads, volume)) = gradients_and_volume(p) else {
                return Err(FeaError::DegenerateMesh(format!(
                    "element {element_index} has a non-positive Jacobian during stiffness assembly"
                )));
            };
            let k = element_stiffness(&grads, volume, d);
            for local_a in 0..4 {
                let global_a = t[local_a] as usize;
                for local_b in 0..4 {
                    let global_b = t[local_b] as usize;
                    let block_index = block_position(&neighbors, &row_ptr, global_a, global_b).ok_or_else(|| {
                        FeaError::DegenerateMesh(format!(
                            "node-pair ({global_a}, {global_b}) of element {element_index} has no \
                             adjacency block; the tetrahedral mesh is not conforming"
                        ))
                    })?;
                    let block = &mut blocks[block_index];
                    for r in 0..3 {
                        for c in 0..3 {
                            block[r][c] += k[3 * local_a + r][3 * local_b + c];
                        }
                    }
                }
            }
        }
        Ok(Self::from_parts(node_count, neighbors, blocks))
    }

    /// Builds the matrix from a completed node-adjacency list and block values.
    ///
    /// `neighbors[i]` must be sorted and contain `i` itself with one block per neighbour; this is
    /// the layout both the linear-tet and the quadratic-tet assembly produce.
    pub(crate) fn from_parts(node_count: usize, neighbors: Vec<Vec<u32>>, blocks: Vec<[[f64; 3]; 3]>) -> Self {
        let mut row_ptr = vec![0u32; node_count + 1];
        for i in 0..node_count {
            row_ptr[i + 1] = row_ptr[i] + neighbors[i].len() as u32;
        }
        let nonzeros = row_ptr[node_count] as usize;
        debug_assert_eq!(nonzeros, blocks.len());
        let mut diagonal = vec![0.0f64; 3 * node_count];
        for i in 0..node_count {
            if let Some(pos) = block_position(&neighbors, &row_ptr, i, i) {
                let block = blocks[pos];
                diagonal[3 * i] = block[0][0];
                diagonal[3 * i + 1] = block[1][1];
                diagonal[3 * i + 2] = block[2][2];
            }
        }
        Self {
            node_count,
            neighbors,
            row_ptr,
            blocks,
            diagonal,
            nonzeros,
        }
    }

    /// Number of scalar nonzeros (`9 × block_nonzeros`).
    pub fn scalar_nonzeros(&self) -> usize {
        self.nonzeros * 9
    }

    /// Diagonal of the assembled matrix (`3 × node_count` entries).
    pub fn diagonal(&self) -> &[f64] {
        &self.diagonal
    }

    /// Computes `y = A · x`.
    pub fn matvec(&self, x: &[f64], y: &mut [f64]) {
        debug_assert_eq!(x.len(), 3 * self.node_count);
        debug_assert_eq!(y.len(), 3 * self.node_count);
        y.fill(0.0);
        for i in 0..self.node_count {
            let row_start = self.row_ptr[i] as usize;
            let row_end = self.row_ptr[i + 1] as usize;
            let mut acc = [0.0f64; 3];
            for (block_index, &j) in self.neighbors[i].iter().enumerate() {
                let block = &self.blocks[row_start + block_index];
                let j3 = 3 * j as usize;
                let x0 = x[j3];
                let x1 = x[j3 + 1];
                let x2 = x[j3 + 2];
                acc[0] += block[0][0] * x0 + block[0][1] * x1 + block[0][2] * x2;
                acc[1] += block[1][0] * x0 + block[1][1] * x1 + block[1][2] * x2;
                acc[2] += block[2][0] * x0 + block[2][1] * x1 + block[2][2] * x2;
            }
            debug_assert!(row_end > row_start);
            let i3 = 3 * i;
            y[i3] += acc[0];
            y[i3 + 1] += acc[1];
            y[i3 + 2] += acc[2];
        }
    }

    /// Convenience: assembles the material matrix from `(E, ν)` and builds the stiffness matrix.
    pub fn build_isotropic(mesh: &TetMesh, young_modulus_mpa: f64, poisson_ratio: f64) -> FeaResult<Self> {
        let d = elasticity_matrix(young_modulus_mpa, poisson_ratio);
        Self::build(mesh, &d)
    }
}

pub(crate) fn block_position(neighbors: &[Vec<u32>], row_ptr: &[u32], row: usize, col: usize) -> Option<usize> {
    let list = &neighbors[row];
    let local = list.binary_search(&(col as u32)).ok()?;
    Some(row_ptr[row] as usize + local)
}
