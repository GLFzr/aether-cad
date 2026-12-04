//! Dense `u64 -> u32` topology id remapping (contract D7.3).
//!
//! cadrum exposes each topological element's `TopoShape` heap address as a `u64`. Those values
//! are only meaningful while the same solid instance lives — `Solid::clone`, `scale` and `mirror`
//! rebuild the topology and a released address can be reused. The trait and every metadata
//! contract however speak `u32`.
//!
//! The rule implemented here: **build a dense, 1-based `u32` in `iter_face()` / `iter_edge()`
//! order, and never truncate.** The resulting index is shared by `query_selector`,
//! `face_metadata`, `edge_metadata` and `export_snapshot` for as long as the handle keeps the
//! same geometry version; it is invalidated by any operation that replaces the handle.

use std::collections::HashMap;

use cadrum::{Solid, Tessellation};

#[derive(Debug, Clone, Default)]
struct DenseIdMap {
    /// `order[i]` is the `u64` id that owns the `u32` value `i + 1`.
    order: Vec<u64>,
    positions: HashMap<u64, u32>,
}

impl DenseIdMap {
    fn from_ids(ids: impl Iterator<Item = u64>) -> Result<Self, String> {
        let mut order: Vec<u64> = Vec::new();
        let mut positions: HashMap<u64, u32> = HashMap::new();
        for id in ids {
            if positions.contains_key(&id) {
                // `TopExp::MapShapes` already de-duplicates; keep the first occurrence if a
                // future cadrum build ever repeats one.
                continue;
            }
            let index = u32::try_from(order.len() + 1)
                .map_err(|_| "topology has more than u32::MAX elements; the contract id space is u32".to_string())?;
            order.push(id);
            positions.insert(id, index);
        }
        Ok(Self { order, positions })
    }

    fn id_to_u32(&self, id: u64) -> Option<u32> {
        self.positions.get(&id).copied()
    }

    fn u32_to_id(&self, index: u32) -> Option<u64> {
        if index == 0 {
            return None; // ids are 1-based; 0 is never a valid id
        }
        self.order.get((index - 1) as usize).copied()
    }

    fn len(&self) -> usize {
        self.order.len()
    }

    fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    fn ids(&self) -> &[u64] {
        &self.order
    }
}

macro_rules! dense_index {
    ($name:ident, $build:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Default)]
        pub struct $name(DenseIdMap);

        impl $name {
            /// Builds the map by walking the solid in its natural iteration order.
            pub fn from_solid(solid: &Solid) -> Result<Self, String> {
                let build: fn(&Solid) -> Result<DenseIdMap, String> = $build;
                Ok(Self(build(solid)?))
            }

            /// `u64` cadrum id -> dense 1-based `u32` id, if that element belongs to this version.
            pub fn id_to_u32(&self, id: u64) -> Option<u32> {
                self.0.id_to_u32(id)
            }

            /// Dense 1-based `u32` id -> `u64` cadrum id. `0` always maps to `None`.
            pub fn u32_to_id(&self, index: u32) -> Option<u64> {
                self.0.u32_to_id(index)
            }

            /// Number of elements in the map (equals the highest dense id).
            pub fn len(&self) -> usize {
                self.0.len()
            }

            pub fn is_empty(&self) -> bool {
                self.0.is_empty()
            }

            /// The `u64` ids in iteration order: `ids()[i]` owns dense id `i + 1`.
            pub fn ids(&self) -> &[u64] {
                self.0.ids()
            }
        }
    };
}

dense_index!(
    FaceIndex,
    |solid: &Solid| DenseIdMap::from_ids(solid.iter_face().map(|f| f.id())),
    "Dense face-id remapping for one solid version (contract D7.3)."
);

dense_index!(
    EdgeIndex,
    |solid: &Solid| DenseIdMap::from_ids(solid.iter_edge().map(|e| e.id())),
    "Dense edge-id remapping for one solid version (contract D7.3)."
);

/// Returns the `u64` id of the edge with the greatest approximate length, if the solid has edges.
///
/// **Temporary helper for T3** (fillet/chamfer need *some* edge before T4's selector exists).
/// T4.5 deletes it once `selector::resolve_edges` is available.
///
/// Length comes from `Edge::approximation_segments` (cadrum has no `Edge::length()`), so it is a
/// polyline estimate — good enough to pick the longest edge, not good enough to report a length.
pub fn longest_top_edge_id(solid: &Solid) -> Option<u64> {
    let tessellation = Tessellation::default();
    let mut best: Option<(u64, f64)> = None;
    for edge in solid.iter_edge() {
        let points = edge.approximation_segments(tessellation);
        let mut length = 0.0_f64;
        for pair in points.windows(2) {
            length += (pair[1] - pair[0]).length();
        }
        // `GCPnts_TangentialDeflection` may omit the closing vertex of a periodic edge; add it so
        // a full circle is not underestimated relative to a line of similar extent.
        if points.len() > 2 {
            let closing = (points[0] - points[points.len() - 1]).length();
            if closing > 0.0 {
                length += closing;
            }
        }
        if !length.is_finite() {
            continue;
        }
        match best {
            Some((_, best_len)) if length <= best_len => {}
            _ => best = Some((edge.id(), length)),
        }
    }
    best.map(|(id, _)| id)
}
