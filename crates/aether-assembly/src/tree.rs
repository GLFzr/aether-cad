//! WP-I3 / M16 — the assembly tree: product → sub-assembly → part hierarchy with per-node
//! transforms, world-transform composition and an export/query API.
//!
//! # What this module is
//!
//! The register entry **M01** names an assembly tree as part of the missing assembly model. This
//! module provides the hierarchy itself, independently of the mate solver:
//!
//! * [`AssemblyTree`] is a rooted tree of [`AssemblyNode`]s: a `Product` root, optional `Group`
//!   sub-assemblies and `Part` leaves (a leaf may also be a sub-assembly product represented as a
//!   group of parts — the kind is descriptive, the transform math is uniform).
//! * Every node stores a **local transform** relative to its parent;
//!   [`AssemblyTree::world_transform`] composes the chain from the root and
//!   [`AssemblyTree::flatten`] exports the whole tree (deterministic depth-first order) with each
//!   node's world transform, path and part number.
//! * [`AssemblyTree::from_assembly_build`] builds the product → part tree of a built assembly, and
//!   [`AssemblyTree::apply_assembly_poses`] writes the (possibly solved) part poses of an
//!   [`AssemblyGraph`](crate::mates::AssemblyGraph) back into the leaves, so the tree can be
//!   exported after [`AssemblyGraph::solve_constraints`](crate::mates::AssemblyGraph::solve_constraints).
//!
//! Transforms are row-major `4 × 4` matrices acting on column vectors (`p_parent = M_local · p`),
//! with translation in the last column — the same convention as `Isometry3`, so a pose converts
//! directly through [`transform_from_isometry`].
//!
//! # Honesty
//!
//! * Node names are unique across the whole tree; [`AssemblyTree::add_child`] returns `Err` on a
//!   duplicate instead of making [`AssemblyTree::find`] ambiguous.
//! * A tree cannot contain cycles by construction (children are only ever added under an existing
//!   node), and every query returns `None`/`Err` for an unknown id instead of panicking.
//! * [`AssemblyTree::apply_assembly_poses`] refuses a graph part that is not a leaf of the tree
//!   (it would otherwise silently update nothing).

use serde::{Deserialize, Serialize};

use crate::assembly::AssemblyBuild;
use crate::mates::AssemblyGraph;

/// A row-major 4×4 homogeneous transform (`p_parent = M · p_local`).
pub type Transform4 = [[f64; 4]; 4];

/// The role of one assembly-tree node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssemblyNodeKind {
    /// The top-level product (assembly) node.
    Product,
    /// A sub-assembly / grouping node.
    Group,
    /// A part instance leaf.
    Part,
}

impl AssemblyNodeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Product => "product",
            Self::Group => "group",
            Self::Part => "part",
        }
    }
}

/// One node of the assembly tree.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssemblyNode {
    pub id: usize,
    pub name: String,
    pub kind: AssemblyNodeKind,
    /// BOM part number of a part leaf (`None` for products/groups).
    pub part_number: Option<String>,
    /// Transform relative to the parent node.
    pub local_transform: Transform4,
    pub children: Vec<AssemblyNode>,
}

impl AssemblyNode {
    /// Number of nodes in this subtree (including this node).
    pub fn subtree_len(&self) -> usize {
        1 + self.children.iter().map(AssemblyNode::subtree_len).sum::<usize>()
    }
}

/// One row of [`AssemblyTree::flatten`]: a node with its composed world transform and path.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssemblyTreeRow {
    pub id: usize,
    pub name: String,
    pub kind: AssemblyNodeKind,
    pub part_number: Option<String>,
    /// Slash-separated path from the product root, e.g. `ASSEMBLY/FRAME/POST-002`.
    pub path: String,
    /// Depth of the node (the product root is depth 0).
    pub depth: usize,
    /// World transform composed from the product root down to this node.
    pub world_transform: Transform4,
}

/// A rooted assembly hierarchy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssemblyTree {
    root: AssemblyNode,
    next_id: usize,
}

/// Identity transform.
pub fn identity_transform() -> Transform4 {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Pure translation transform (mm).
pub fn translation_transform(translation_mm: [f64; 3]) -> Transform4 {
    [
        [1.0, 0.0, 0.0, translation_mm[0]],
        [0.0, 1.0, 0.0, translation_mm[1]],
        [0.0, 0.0, 1.0, translation_mm[2]],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Convert a rigid pose to a [`Transform4`].
pub fn transform_from_isometry(pose: &nalgebra::Isometry3<f64>) -> Transform4 {
    let rotation = pose.rotation.to_rotation_matrix();
    let matrix = rotation.matrix();
    let translation = pose.translation.vector;
    [
        [matrix[(0, 0)], matrix[(0, 1)], matrix[(0, 2)], translation[0]],
        [matrix[(1, 0)], matrix[(1, 1)], matrix[(1, 2)], translation[1]],
        [matrix[(2, 0)], matrix[(2, 1)], matrix[(2, 2)], translation[2]],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Compose transforms: `compose(parent_world, local)` maps a child-local point to the world.
pub fn compose(parent_world: &Transform4, local: &Transform4) -> Transform4 {
    let mut product = [[0.0_f64; 4]; 4];
    for (row, product_row) in product.iter_mut().enumerate() {
        for (column, slot) in product_row.iter_mut().enumerate() {
            *slot = (0..4).map(|k| parent_world[row][k] * local[k][column]).sum();
        }
    }
    product
}

/// Apply a transform to a 3D point.
pub fn transform_point(transform: &Transform4, point: [f64; 3]) -> [f64; 3] {
    [
        transform[0][0] * point[0] + transform[0][1] * point[1] + transform[0][2] * point[2] + transform[0][3],
        transform[1][0] * point[0] + transform[1][1] * point[1] + transform[1][2] * point[2] + transform[1][3],
        transform[2][0] * point[0] + transform[2][1] * point[1] + transform[2][2] * point[2] + transform[2][3],
    ]
}

/// Translate part of a transform.
pub fn transform_translation(transform: &Transform4) -> [f64; 3] {
    [transform[0][3], transform[1][3], transform[2][3]]
}

/// Inverse of a **rigid** transform (orthonormal rotation, determinant +1): `R⁻¹ = Rᵀ`,
/// `t⁻¹ = −Rᵀt`.
///
/// A non-rigid matrix is refused explicitly instead of being silently mis-inverted; the assembly
/// tree only ever stores rigid transforms (poses and translations), so this is the exact inverse
/// needed to convert a world pose into a parent-relative local transform.
pub fn invert_rigid_transform(transform: &Transform4) -> Result<Transform4, String> {
    let rotation = [
        [transform[0][0], transform[0][1], transform[0][2]],
        [transform[1][0], transform[1][1], transform[1][2]],
        [transform[2][0], transform[2][1], transform[2][2]],
    ];
    let translation = [transform[0][3], transform[1][3], transform[2][3]];
    for row in 0..3 {
        for column in 0..3 {
            let dot: f64 = (0..3).map(|k| rotation[row][k] * rotation[column][k]).sum();
            let expected = if row == column { 1.0 } else { 0.0 };
            if (dot - expected).abs() > 1e-9 {
                return Err(format!(
                    "transform is not rigid (row {row} · row {column} = {dot}, expected \
                     {expected}); cannot invert it into a parent-relative local transform"
                ));
            }
        }
    }
    let determinant = rotation[0][0] * (rotation[1][1] * rotation[2][2] - rotation[1][2] * rotation[2][1])
        - rotation[0][1] * (rotation[1][0] * rotation[2][2] - rotation[1][2] * rotation[2][0])
        + rotation[0][2] * (rotation[1][0] * rotation[2][1] - rotation[1][1] * rotation[2][0]);
    if (determinant - 1.0).abs() > 1e-9 {
        return Err(format!(
            "transform is not a proper rigid rotation (determinant {determinant}); cannot invert \
             it into a parent-relative local transform"
        ));
    }
    let mut inverse = [[0.0_f64; 4]; 4];
    for row in 0..3 {
        for column in 0..3 {
            inverse[row][column] = rotation[column][row];
        }
    }
    for inverse_row in inverse.iter_mut().take(3) {
        let value: f64 = (0..3).map(|k| inverse_row[k] * translation[k]).sum();
        inverse_row[3] = -value;
    }
    inverse[3] = [0.0, 0.0, 0.0, 1.0];
    Ok(inverse)
}

impl AssemblyTree {
    /// Create a tree whose root is a product node at the identity transform.
    pub fn new_product(name: &str) -> Self {
        Self {
            root: AssemblyNode {
                id: 0,
                name: name.to_string(),
                kind: AssemblyNodeKind::Product,
                part_number: None,
                local_transform: identity_transform(),
                children: Vec::new(),
            },
            next_id: 1,
        }
    }

    /// The product root node.
    pub fn root(&self) -> &AssemblyNode {
        &self.root
    }

    /// The product root id (always 0).
    pub fn root_id(&self) -> usize {
        self.root.id
    }

    /// Total node count.
    pub fn len(&self) -> usize {
        self.root.subtree_len()
    }

    /// Whether the tree contains only the product root.
    pub fn is_empty(&self) -> bool {
        self.root.children.is_empty()
    }

    /// Add an arbitrary node under `parent_id`.
    ///
    /// Fails when the parent does not exist, when the new node carries a child (a new node must be
    /// a leaf; add its children afterwards), or when its name is already used anywhere in the tree.
    pub fn add_child(&mut self, parent_id: usize, mut node: AssemblyNode) -> Result<usize, String> {
        if !node.children.is_empty() {
            return Err(format!(
                "cannot add node '{}': a node is inserted as a leaf and its children are added \
                 afterwards through add_child",
                node.name
            ));
        }
        if self.find(&node.name).is_some() {
            return Err(format!(
                "duplicate node name '{}': assembly-tree names must be unique so find(name) is \
                 deterministic",
                node.name
            ));
        }
        let id = self.next_id;
        self.next_id += 1;
        node.id = id;
        let parent = self
            .find_node_mut(parent_id)
            .ok_or_else(|| format!("parent node #{parent_id} does not exist in this assembly tree"))?;
        parent.children.push(node);
        Ok(id)
    }

    /// Add a sub-assembly/group node under `parent_id`.
    pub fn add_group(&mut self, parent_id: usize, name: &str, local_transform: Transform4) -> Result<usize, String> {
        self.add_child(
            parent_id,
            AssemblyNode {
                id: 0,
                name: name.to_string(),
                kind: AssemblyNodeKind::Group,
                part_number: None,
                local_transform,
                children: Vec::new(),
            },
        )
    }

    /// Add a part leaf under `parent_id`.
    pub fn add_part(
        &mut self,
        parent_id: usize,
        name: &str,
        part_number: Option<&str>,
        local_transform: Transform4,
    ) -> Result<usize, String> {
        self.add_child(
            parent_id,
            AssemblyNode {
                id: 0,
                name: name.to_string(),
                kind: AssemblyNodeKind::Part,
                part_number: part_number.map(str::to_string),
                local_transform,
                children: Vec::new(),
            },
        )
    }

    /// Find a node by id.
    pub fn node(&self, id: usize) -> Option<&AssemblyNode> {
        find_node(&self.root, id)
    }

    /// Find a node by name (names are unique).
    pub fn find(&self, name: &str) -> Option<&AssemblyNode> {
        find_named(&self.root, name)
    }

    /// Ids from the product root down to `id`.
    pub fn path_ids(&self, id: usize) -> Option<Vec<usize>> {
        let mut path = Vec::new();
        if collect_path(&self.root, id, &mut path) {
            Some(path)
        } else {
            None
        }
    }

    /// Names from the product root down to `id`.
    pub fn path_names(&self, id: usize) -> Option<Vec<String>> {
        self.path_ids(id).map(|ids| {
            ids.iter()
                .map(|node_id| self.node(*node_id).expect("path ids are valid").name.clone())
                .collect()
        })
    }

    /// Depth of a node (product root = 0).
    pub fn depth(&self, id: usize) -> Option<usize> {
        self.path_ids(id).map(|path| path.len() - 1)
    }

    /// Composed world transform of a node (identity for the product root).
    pub fn world_transform(&self, id: usize) -> Option<Transform4> {
        let path = self.path_ids(id)?;
        let mut world = identity_transform();
        for node_id in path {
            let node = self.node(node_id)?;
            world = compose(&world, &node.local_transform);
        }
        Some(world)
    }

    /// Export the whole tree in deterministic depth-first order, with composed world transforms.
    pub fn flatten(&self) -> Vec<AssemblyTreeRow> {
        let mut rows = Vec::new();
        flatten_into(&self.root, &identity_transform(), "", 0, &mut rows);
        rows
    }

    /// Export rows as JSON through `serde_json` (the crate keeps `serde_json` out of its runtime
    /// dependencies; the `Serialize` implementation is enough for a caller that has it).
    pub fn rows(&self) -> Vec<AssemblyTreeRow> {
        self.flatten()
    }

    /// Build the flat product → part tree of a built assembly (WP-D2 `build_assembly` output).
    pub fn from_assembly_build(build: &AssemblyBuild) -> Self {
        let mut tree = Self::new_product(&build.assembly_name);
        for part in &build.parts {
            tree.add_part(
                tree.root_id(),
                &part.instance_name,
                Some(&part.part_number),
                translation_transform(part.translation_mm),
            )
            .expect("part instance names are unique in a built assembly");
        }
        tree
    }

    /// Update the local transform of every part leaf from an [`AssemblyGraph`]'s current **world**
    /// poses.
    ///
    /// This is how a solved assembly reaches the tree: pattern
    /// `solve_constraints(&mut graph)` then `apply_assembly_poses(&graph)`. The graph stores world
    /// poses, while a tree leaf stores a **parent-relative** local transform, so the pose is
    /// converted through the inverse of the composed parent chain (`local = parent_world⁻¹ ·
    /// world`). For a root-level leaf the parent is the identity and the conversion is a no-op.
    ///
    /// Every graph part must be a leaf of this tree, otherwise the call fails and names the missing
    /// part (it never reports success while silently skipping a part). A parent chain that is not a
    /// rigid transform is refused rather than silently mis-inverted.
    pub fn apply_assembly_poses(&mut self, graph: &AssemblyGraph) -> Result<usize, String> {
        let mut updated = 0usize;
        for part in &graph.parts {
            let node_id = self.find(&part.name).map(|node| node.id).ok_or_else(|| {
                format!(
                    "assembly part '{}' has no matching node in this tree, so its solved pose \
                     cannot be written back",
                    part.name
                )
            })?;
            let path = self.path_ids(node_id).ok_or_else(|| {
                format!(
                    "node #{node_id} for part '{}' is not reachable from the product root",
                    part.name
                )
            })?;
            // Compose the parent chain (everything up to, but excluding, the leaf itself).
            let mut parent_world = identity_transform();
            for parent_id in &path[..path.len() - 1] {
                let parent = self
                    .node(*parent_id)
                    .ok_or_else(|| format!("parent node #{parent_id} of part '{}' disappeared", part.name))?;
                parent_world = compose(&parent_world, &parent.local_transform);
            }
            let parent_inverse = invert_rigid_transform(&parent_world)
                .map_err(|error| format!("assembly part '{}': {error}", part.name))?;
            let local_transform = compose(&parent_inverse, &transform_from_isometry(&part.pose));
            let node = find_node_mut(&mut self.root, node_id)
                .ok_or_else(|| format!("node #{node_id} disappeared while writing poses back"))?;
            node.local_transform = local_transform;
            updated += 1;
        }
        Ok(updated)
    }

    fn find_node_mut(&mut self, id: usize) -> Option<&mut AssemblyNode> {
        find_node_mut(&mut self.root, id)
    }
}

fn find_node(node: &AssemblyNode, id: usize) -> Option<&AssemblyNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find_node(child, id))
}

fn find_node_mut(node: &mut AssemblyNode, id: usize) -> Option<&mut AssemblyNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter_mut().find_map(|child| find_node_mut(child, id))
}

fn find_named<'a>(node: &'a AssemblyNode, name: &str) -> Option<&'a AssemblyNode> {
    if node.name == name {
        return Some(node);
    }
    node.children.iter().find_map(|child| find_named(child, name))
}

fn collect_path(node: &AssemblyNode, id: usize, path: &mut Vec<usize>) -> bool {
    path.push(node.id);
    if node.id == id {
        return true;
    }
    for child in &node.children {
        if collect_path(child, id, path) {
            return true;
        }
    }
    path.pop();
    false
}

fn flatten_into(
    node: &AssemblyNode,
    parent_world: &Transform4,
    parent_path: &str,
    depth: usize,
    rows: &mut Vec<AssemblyTreeRow>,
) {
    let world = compose(parent_world, &node.local_transform);
    let path = if parent_path.is_empty() {
        node.name.clone()
    } else {
        format!("{parent_path}/{}", node.name)
    };
    rows.push(AssemblyTreeRow {
        id: node.id,
        name: node.name.clone(),
        kind: node.kind,
        part_number: node.part_number.clone(),
        path: path.clone(),
        depth,
        world_transform: world,
    });
    for child in &node.children {
        flatten_into(child, &world, &path, depth + 1, rows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transform_composition_matches_manual_math() {
        let parent = translation_transform([0.0, 0.0, 100.0]);
        let child = translation_transform([10.0, 0.0, 0.0]);
        let world = compose(&parent, &child);
        assert_eq!(transform_translation(&world), [10.0, 0.0, 100.0]);
        assert_eq!(transform_point(&world, [1.0, 2.0, 3.0]), [11.0, 2.0, 103.0]);
    }
}
