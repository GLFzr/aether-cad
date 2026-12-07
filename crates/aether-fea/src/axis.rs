//! Principal-axis helpers shared by the mesher, the boundary conditions and the benchmarks.
//!
//! A [`Axis`] is the directed world axis the mesher extrudes along, the axis a Dirichlet plane is
//! normal to, and the axis a traction plane is normal to. Keeping one type means a caller cannot
//! accidentally mix "axis 1" conventions between the mesher and the solver.

use serde::{Deserialize, Serialize};
use std::fmt;

/// One of the three world axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Axis {
    /// World +X.
    X,
    /// World +Y.
    Y,
    /// World +Z.
    Z,
}

impl Axis {
    /// Index of this axis (`0 = X`, `1 = Y`, `2 = Z`).
    pub fn index(self) -> usize {
        match self {
            Axis::X => 0,
            Axis::Y => 1,
            Axis::Z => 2,
        }
    }

    /// The two remaining axes in ascending index order — the 2-D coordinates of a cross-section.
    pub fn other_indices(self) -> (usize, usize) {
        match self {
            Axis::X => (1, 2),
            Axis::Y => (0, 2),
            Axis::Z => (0, 1),
        }
    }

    /// All three axes in the canonical order.
    pub fn all() -> [Axis; 3] {
        [Axis::X, Axis::Y, Axis::Z]
    }

    /// Unit vector of this axis.
    pub fn unit(self) -> [f64; 3] {
        match self {
            Axis::X => [1.0, 0.0, 0.0],
            Axis::Y => [0.0, 1.0, 0.0],
            Axis::Z => [0.0, 0.0, 1.0],
        }
    }

    /// Coordinate of `p` along this axis.
    pub fn axial(self, p: [f64; 3]) -> f64 {
        p[self.index()]
    }

    /// The 2-D cross-section coordinates of `p` (the two non-axis components).
    pub fn uv(self, p: [f64; 3]) -> [f64; 2] {
        let (u, v) = self.other_indices();
        [p[u], p[v]]
    }

    /// Embeds an axial coordinate and a 2-D cross-section coordinate into 3-D.
    pub fn embed(self, axial: f64, uv: [f64; 2]) -> [f64; 3] {
        let (u, v) = self.other_indices();
        let mut p = [0.0; 3];
        p[self.index()] = axial;
        p[u] = uv[0];
        p[v] = uv[1];
        p
    }
}

impl fmt::Display for Axis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Axis::X => f.write_str("+X"),
            Axis::Y => f.write_str("+Y"),
            Axis::Z => f.write_str("+Z"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embed_and_project_round_trip() {
        for axis in Axis::all() {
            let p = axis.embed(3.5, [1.25, -2.75]);
            assert_eq!(axis.axial(p), 3.5);
            assert_eq!(axis.uv(p), [1.25, -2.75]);
            let u = axis.unit();
            let expected = match axis {
                Axis::X => [3.5, 1.25, -2.75],
                Axis::Y => [1.25, 3.5, -2.75],
                Axis::Z => [1.25, -2.75, 3.5],
            };
            assert_eq!(p, expected);
            assert_eq!(u.iter().filter(|c| **c == 1.0).count(), 1);
        }
    }
}
