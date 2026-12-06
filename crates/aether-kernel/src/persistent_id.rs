//! TNP (topological naming persistence): stable identifiers for faces and edges, and the
//! rematch / selector-rebind layer built on top of them (register M08, R55; WP-I1).
//!
//! # Why a second identifier
//!
//! The analytic B-Rep keeps two *ordinal* identifiers: [`crate::brep::BRepFace::face_id`] and
//! [`crate::brep::BRepEdge::edge_id`]. They are assigned from the deterministic construction order
//! of one particular build — the polygonal boolean path numbers faces by the order of
//! `stable_group_key` (which mixes the **plane offset** / cylinder origin / radius into the key), and
//! the exact-B-Rep path copies the exact solid's construction-order ids. Consequently the very same
//! feature face gets a **different** `face_id` when a dimension changes: on a `100 x 80 x 50` plate
//! the top face is `Face.5`, on the same plate `50` tall it can be another ordinal. Stored selections
//! (a saved fillet target, a mating face, a drawing reference) therefore dangle after a rebuild.
//!
//! This module adds a **persistent** identifier beside those ordinals; it does **not** change the
//! `u64` solid-handle semantics nor the `u32` face/edge ordinals — every existing consumer keeps
//! working. A [`PersistentId`] is derived from a coarse, parameter-invariant *signature* of the
//! entity (surface/curve type, outward direction, adjacency topology, inner-cavity flag, and — for
//! collision groups — a stable rank of the normalized relative position), so it survives a
//! dimension change while the ordinal does not. `persistent_ids_survive_param_change` measures the
//! survival rate and `selector_rebinds_after_rebuild` proves a selector result re-resolves onto the
//! correct new entities.
//!
//! # Signature design (what is "stable", what is not)
//!
//! A fingerprint deliberately contains **only** quantities that a pure parameter change does not
//! move in a topological sense:
//!
//! | part | example (plate with a through bore) | why it is parameter-invariant |
//! |---|---|---|
//! | kind | plane / cylinder / line / closed circle | a dimension change does not change the surface or curve type |
//! | direction | outward plane normal `+Z` / bore axis (canonicalised sign) | translating or resizing does not rotate a face |
//! | adjacency multiset | `+Z` face: 4 line `convex` edges + 2 closed-circle `convex` rims | the topology of the part is unchanged |
//! | inner cavity | bore wall `true`, outer skin `false` | a hole stays a hole |
//! | edge convexity | `convex` / `concave` / smooth | a dimension change does not flip the dihedral sign |
//!
//! Quantities that *do* change with a parameter are deliberately **not** hashed into the id: face
//! area (scales), absolute position (moves), plane offset `d` (moves), radii (change when the
//! driving diameter parameter changes). They are only used as *tie-breakers inside a collision
//! group*, in an order that is invariant under the affine map `t = (p - bbox_min) / (bbox_max -
//! bbox_min)` that a bbox resize induces: provenance tag, then the normalized relative position
//! lexicographically, then size. A dimension change applies the **same** monotone map per axis to
//! every entity, so the lexicographic order of normalized positions is preserved and the tie index
//! stays stable.
//!
//! # Comparison rule: names are only comparable inside a population of the same size
//!
//! A tie rank (and therefore an id) is an index inside the *collision group* of one signature. The
//! group's **cardinality is hashed into the id**, so a name can only ever match another build in
//! which the same signature class has the same number of members. Concretely: a plate with one bore
//! wall cannot produce the id of a plate with two bore walls, because the old id carried
//! `group_size = 1` while the rebuilt population has size 2 — the old id is reported **missing**.
//! Witness: `hole_count_change_reports_lost_not_misbound`.
//!
//! # Honest limitations
//!
//! * The signature is **geometric**, not a full history-based naming scheme (as in commercial
//!   kernels). A change that *alters topology itself* (a pocket breaking through, a feature
//!   reordered/renamed, a face split, a pattern count change) changes the signature or the
//!   population size, so the affected entities are reported **lost** (missing / unverified) rather
//!   than matched: [`rematch`] never guesses, and [`BoundSelection::rebind`] refuses a partial or
//!   aliased result with `Err`. Correctness first: losing a selection is recoverable (the caller
//!   re-selects), silently binding a feature to the wrong face is not.
//! * Even inside an unchanged population the geometric name is **verified** on rebind, not trusted
//!   blindly: the rebuilt entity must still have the same signature class and population size, a
//!   normalized relative position within [`REBIND_POSITION_TOL`], a dimensionless size within
//!   [`REBIND_SIZE_RATIO_MAX`], and it must be the *unique nearest* member of its signature class to
//!   the recorded anchor. A failure is reported as unverified and fails the rebind.
//! * A change that *rotates* a face (e.g. a draft angle that crosses 45°, the threshold used to
//!   classify a direction sign) can move a face between signature bins; that is a disclosed limit,
//!   measured by the WP-I1 regression, and — per the rule above — it surfaces as a lost id, not as a
//!   silent alias.
//! * Vertices are not part of this layer (register M08/R55 name faces and edges); selecting the
//!   `Vertices` domain through [`BoundSelection::bind`] is an explicit `Err`.
//! * One persistent id space is per solid. Matching is deliberately *within* the rebuilt solid of
//!   the same model; it is not a global namespace across documents.
//!
//! # API map
//!
//! * [`SolidPersistentIds::build`] — signature/id map for one solid.
//! * [`rematch`] — old → rebuilt survival report (counts, per-kind survival rate, and a disclosed
//!   relative-position continuity check that flags suspicious pairings).
//! * [`BoundSelection::bind`] / [`BoundSelection::rebind`] — freeze a `faces(...)` / `edges(...)`
//!   selection onto persistent ids and re-resolve it on the rebuilt solid.
//! * [`HybridGeometryKernel::persistent_ids`] / [`HybridGeometryKernel::bind_selector`] /
//!   [`HybridGeometryKernel::rebind_selection`] — handle-level entry points (in `tessellator.rs`).

use std::collections::{BTreeMap, HashMap};

use aether_contracts::{EdgeConvexityTag, SemanticSelectorContract, TopologyDomain};
use serde::{Deserialize, Serialize};

use crate::brep::{AnalyticalSurface, BRepEdge, BRepFace, BRepSolid};
use crate::selector::evaluate_selector;

/// Version salt of the fingerprint format: bump it whenever the signature definition changes, so
/// ids persisted by an older build cannot silently alias onto a new definition.
pub const PERSISTENT_ID_VERSION: u32 = 2;

/// Relative tolerance used to decide that an edge is closed (`start == end`): a full bore rim has a
/// zero chord but a positive length, unlike the degenerate zero-length edge rejected by D7.7.
const CLOSED_EDGE_REL_TOL: f64 = 1e-9;
/// Absolute floor of the closed-edge chord test, in mm.
const CLOSED_EDGE_ABS_TOL_MM: f64 = 1e-6;
/// Relative tolerance of the `length == 2*pi*r` test that classifies a closed edge as a circle.
const CIRCLE_LENGTH_REL_TOL: f64 = 1e-6;
/// Components whose absolute value exceeds this are classified into a direction sign bin. A normal
/// component exactly at `0.5` is *not* part of the robust classification: axis-aligned faces (the
/// overwhelming majority of a prismatic B-Rep) are far away from the 45° boundary.
const DIRECTION_SIGN_TOL: f64 = 0.5;
/// Disclosed heuristic for the rematch report: when a matched pair's normalized relative position
/// moves by more than this many bbox fractions on any axis, the pairing is reported as
/// *position-inconsistent* so a caller can inspect it. It is deliberately a report, not an
/// acceptance rule — the criterion tests use a fixture-specific oracle instead.
pub const POSITION_CONTINUITY_TOL: f64 = 0.2;
/// Acceptance tolerance used by [`BoundSelection::rebind`]'s identity verification: the rebuilt
/// entity's normalized relative position (bbox fraction per axis) may move by at most this much from
/// the position recorded when the selection was bound.
///
/// This is deliberately conservative: **legitimate non-proportional parameter changes can be
/// rejected**. E.g. a plate resized `L = 100 -> 200 mm` with a bore whose absolute centre stays at
/// `x = 90 mm` keeps its `PersistentId` (the signature does not contain absolute positions) but the
/// bore's normalized x moves from 0.90 to 0.45 (delta 0.45 > 0.2), so `rebind` refuses it and the
/// caller must re-select. That trade-off is intended: losing a selection is recoverable, silently
/// applying a feature to a different entity is not. See `REPORT.md` §5-3 and the test
/// `nonproportional_resize_is_rejected_not_misbound`.
pub const REBIND_POSITION_TOL: f64 = 0.2;
/// Acceptance ratio used by [`BoundSelection::rebind`]'s identity verification: the rebuilt entity's
/// dimensionless size (face area / bbox-diagonal^2, edge length / bbox-diagonal) may change by at
/// most this factor from the bound value. A parameter change that resizes one entity by more than
/// 4x relative to the whole part is treated as a different entity and must be re-confirmed by the
/// user, never silently accepted. Like [`REBIND_POSITION_TOL`] this can reject a legitimate >4x
/// size change (over-rejection, acceptable: lose rather than mis-bind).
pub const REBIND_SIZE_RATIO_MAX: f64 = 4.0;

/// A persistent identifier of one topological entity (face or edge) of one solid.
///
/// It is a pure function of the entity's parameter-invariant signature (see the module docs), so the
/// same feature face keeps its id across rebuilds; it is deliberately **not** the `u32` ordinal
/// (`face_id` / `edge_id`) and does not replace it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PersistentId(pub u64);

impl PersistentId {
    /// The raw 64-bit value (stable FNV-1a/SplitMix64 hash of version + signature + tie index).
    pub fn as_u64(self) -> u64 {
        self.0
    }

    /// Hexadecimal rendering used in the WP-I1 evidence tables.
    pub fn to_hex(self) -> String {
        format!("{:016x}", self.0)
    }
}

impl std::fmt::Display for PersistentId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

/// Which topology domain a persistent entry belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TopologyEntityKind {
    Face,
    Edge,
}

/// Coarse, parameter-invariant signature of one entity (documented in the module docs).
///
/// Two entities with the same fingerprint are genuinely indistinguishable from the signature alone
/// (typically a symmetric pattern: the 4 vertical edges of a box, the 48 bore walls of a circular
/// pattern). They are separated by a stable tie index (see [`PersistentEntry::tie_index`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EntityFingerprint {
    /// `1` for a face, `2` for an edge (also keeps the two hash domains disjoint).
    pub domain: u8,
    /// Face: [`AnalyticalSurface`] kind tag (0 plane, 1 cylinder, 2 cone, 3 sphere, 4 torus, 5
    /// NURBS). Edge: 0 line, 1 closed circle, 2 closed non-circular curve, 3 open curve.
    pub kind: u8,
    /// Canonical outward direction class, one of `-1 / 0 / 1` per axis.
    ///
    /// Planes use the raw outward normal sign (so `+Z` and `-Z` faces differ); cylinders / cones /
    /// toruses use a sign-canonicalised axis (first significant component positive); lines use a
    /// canonicalised chord direction; closed curves use the canonicalised circle-plane normal. The
    /// sign canonicalisation is required because the exact B-Rep's curve parameter direction is
    /// arbitrary while the *line* / *plane* it describes is not.
    pub direction: [i8; 3],
    /// Bumped when the surface lies on the cavity side of a shell / bore (faces; `false` for edges).
    pub inner_cavity: bool,
    /// Edge dihedral class (`0` unknown/smooth, `1` convex, `2` concave). `0` for faces.
    pub convexity: u8,
    /// Sorted multiset of adjacency tags: for a face, one tag per adjacent edge; for an edge, one
    /// tag per adjacent face. Multiset (not set) because a face adjacent to the same neighbour
    /// twice through two distinct edges is different topology from a single shared edge.
    pub adjacency: Vec<AdjacencyTag>,
}

/// One adjacency entry of an [`EntityFingerprint`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AdjacencyTag {
    /// Kind tag of the neighbour (face surface kind / edge curve kind, same numbering as
    /// [`EntityFingerprint::kind`]).
    pub neighbor_kind: u8,
    /// Canonical direction class of the neighbour (same convention as
    /// [`EntityFingerprint::direction`]).
    pub neighbor_direction: [i8; 3],
    /// Convexity of the shared edge (`0` unknown/smooth, `1` convex, `2` concave); `0` for a face
    /// looking at its adjacent edges' own tag is carried by the fingerprint's `convexity` field
    /// instead, so this field is the shared-edge class.
    pub shared_edge_convexity: u8,
}

/// One resolved persistent entry: the stable id, the ordinal id of the build it was computed on,
/// and the audit data behind the id.
#[derive(Clone, Debug)]
pub struct PersistentEntry {
    pub id: PersistentId,
    pub kind: TopologyEntityKind,
    /// `face_id` (faces) or `edge_id` (edges) **of the solid this map was built for**.
    pub entity_id: u32,
    pub fingerprint: EntityFingerprint,
    /// Rank inside the fingerprint collision group, decided by the parameter-invariant tie-break
    /// order (provenance tag, normalized relative position, size). Unique per group.
    pub collision_group_size: u32,
    pub tie_index: u32,
    /// Normalized representative point inside the solid bbox, in `[0, 1]^3` (audit / continuity).
    pub normalized_position: [f64; 3],
    /// Face area (`mm^2`) or edge length (`mm`), for the audit table only — never hashed into the
    /// id (it scales with the parameters).
    pub size_mm2_or_mm: f64,
    /// Dimensionless size used by the rebind identity verification: face area / bbox-diagonal^2,
    /// edge length / bbox-diagonal. Also never hashed into the id.
    pub normalized_size: f64,
    /// Hash of the whole signature (fingerprint) without the tie rank / population size; the
    /// structural group key used by the rebind identity verification.
    pub structural_hash: u64,
    /// `provenance_feature` of the owning face (faces) / of the first adjacent face (edges).
    pub provenance: String,
}

/// One audit row of a [`SolidPersistentIds`] map (see [`SolidPersistentIds::evidence_rows`]).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistentIdEvidenceRow {
    pub persistent_id: String,
    pub kind: String,
    pub entity_id: u32,
    pub kind_tag: u8,
    pub direction: [i8; 3],
    pub inner_cavity: bool,
    pub convexity: u8,
    pub collision_group_size: u32,
    pub tie_index: u32,
    pub normalized_position: [f64; 3],
    pub size_mm2_or_mm: f64,
    pub normalized_size: f64,
    pub structural_hash: String,
    pub provenance: String,
}

/// Persistent-id namespace of one [`BRepSolid`].
#[derive(Clone, Debug, Default)]
pub struct SolidPersistentIds {
    entries: Vec<PersistentEntry>,
    /// `PersistentId -> index in entries` (O(1) lookups for rematch / rebind).
    by_id: HashMap<PersistentId, usize>,
    /// Structural fingerprint hash -> indices of the entities that share it (the population a
    /// tie-rank name is comparable inside).
    structural_groups: HashMap<u64, Vec<usize>>,
    face_by_entity: HashMap<u32, PersistentId>,
    edge_by_entity: HashMap<u32, PersistentId>,
    face_by_id: HashMap<PersistentId, u32>,
    edge_by_id: HashMap<PersistentId, u32>,
}

impl SolidPersistentIds {
    /// Build the signature/id map of one solid. Deterministic: the same solid always yields the same
    /// ids (the tie-break order is a total order over signature-invariant quantities).
    pub fn build(solid: &BRepSolid) -> Self {
        let bbox_min = solid.bbox_min;
        let span = [
            (solid.bbox_max[0] - solid.bbox_min[0]).max(0.0),
            (solid.bbox_max[1] - solid.bbox_min[1]).max(0.0),
            (solid.bbox_max[2] - solid.bbox_min[2]).max(0.0),
        ];
        // The bbox diagonal is the length scale used to make sizes dimensionless; a zero-length
        // solid cannot provide one, so the normalized size stays 0 (and the rebind size check is
        // then skipped for it).
        let diagonal = (span[0] * span[0] + span[1] * span[1] + span[2] * span[2]).sqrt();

        // Pass 1: per-entity canonical direction + kind, needed by both the entity's own fingerprint
        // and its neighbours' adjacency tags.
        let face_dirs: Vec<[i8; 3]> = solid.faces.iter().map(face_canonical_direction).collect();
        let face_kinds: Vec<u8> = solid.faces.iter().map(face_kind_tag).collect();
        let edge_dirs: Vec<[i8; 3]> = solid.edges.iter().map(edge_canonical_direction).collect();
        let edge_info: Vec<EdgeClass> = solid.edges.iter().map(classify_edge).collect();

        // Edge adjacency per face id, and face adjacency per edge.
        let face_index: HashMap<u32, usize> = solid
            .faces
            .iter()
            .enumerate()
            .map(|(idx, f)| (f.face_id, idx))
            .collect();
        let mut face_adjacency: Vec<Vec<AdjacencyTag>> = vec![Vec::new(); solid.faces.len()];
        let mut edge_adjacency: Vec<Vec<AdjacencyTag>> = vec![Vec::new(); solid.edges.len()];

        for (eidx, edge) in solid.edges.iter().enumerate() {
            let convexity = convexity_code(edge.convexity);
            // Faces on the other side of this edge, with stable order (adjacent_face_ids is built
            // in face order, but sort defensively so the multiset is independent of that).
            let mut adj_faces: Vec<usize> = Vec::new();
            for fid in &edge.adjacent_face_ids {
                if let Some(&idx) = face_index.get(fid) {
                    if !adj_faces.contains(&idx) {
                        adj_faces.push(idx);
                    }
                }
            }
            adj_faces.sort_unstable();

            for &fidx in &adj_faces {
                // For an edge: tag each adjacent face.
                edge_adjacency[eidx].push(AdjacencyTag {
                    neighbor_kind: face_kinds[fidx],
                    neighbor_direction: face_dirs[fidx],
                    shared_edge_convexity: convexity,
                });
                // For a face: tag each *other* adjacent face through this edge.
                for &gidx in &adj_faces {
                    if gidx == fidx {
                        continue;
                    }
                    face_adjacency[fidx].push(AdjacencyTag {
                        neighbor_kind: face_kinds[gidx],
                        neighbor_direction: face_dirs[gidx],
                        shared_edge_convexity: convexity,
                    });
                }
            }
            if adj_faces.is_empty() {
                // A boundary edge with no adjacent face still has a well-defined location; it is
                // kept as its own group (non-manifold input) instead of being silently dropped.
            }
        }
        for adjacency in face_adjacency.iter_mut().chain(edge_adjacency.iter_mut()) {
            adjacency.sort_unstable();
        }

        // Pass 2: fingerprints + tie-break keys.
        let mut groups: BTreeMap<FingerprintKey, Vec<TieBreakCandidate>> = BTreeMap::new();
        for (fidx, face) in solid.faces.iter().enumerate() {
            let fingerprint = EntityFingerprint {
                domain: 1,
                kind: face_kinds[fidx],
                direction: face_dirs[fidx],
                inner_cavity: face.is_inner_cavity,
                convexity: 0,
                adjacency: face_adjacency[fidx].clone(),
            };
            let normalized = normalize_point(face.centroid, bbox_min, span);
            groups
                .entry(FingerprintKey::from(&fingerprint))
                .or_default()
                .push(TieBreakCandidate {
                    entity_id: face.face_id,
                    provenance: face.provenance_feature.clone(),
                    normalized_position: normalized,
                    size: face.area_mm2,
                    fingerprint,
                });
        }
        for (eidx, edge) in solid.edges.iter().enumerate() {
            let fingerprint = EntityFingerprint {
                domain: 2,
                kind: edge_info[eidx].kind,
                direction: edge_dirs[eidx],
                inner_cavity: false,
                convexity: convexity_code(edge.convexity),
                adjacency: edge_adjacency[eidx].clone(),
            };
            let normalized = normalize_point(edge.midpoint, bbox_min, span);
            let provenance = edge_provenance(edge, solid);
            groups
                .entry(FingerprintKey::from(&fingerprint))
                .or_default()
                .push(TieBreakCandidate {
                    entity_id: edge.edge_id,
                    provenance,
                    normalized_position: normalized,
                    size: edge.length_mm,
                    fingerprint,
                });
        }

        let mut entries: Vec<PersistentEntry> = Vec::new();
        for (_key, mut group) in groups {
            let group_size = group.len() as u32;
            // Parameter-invariant total order: provenance tag, then the normalized relative
            // position lexicographically (affine-invariant under a bbox resize), then size, then a
            // position-derived fallback that is stable for non-degenerate geometry.
            group.sort_by(tie_break_compare);
            let structural_hash = fingerprint_structural_hash(&group[0].fingerprint);
            for (tie_index, candidate) in group.into_iter().enumerate() {
                // The collision-group cardinality is part of the name: a tie rank is only
                // comparable inside a population of the same size, so a population change (e.g.
                // one bore wall becoming two) cannot alias an old name onto a different member.
                let id = fingerprint_id(&candidate.fingerprint, group_size, tie_index as u32);
                let kind = if candidate.fingerprint.domain == 1 {
                    TopologyEntityKind::Face
                } else {
                    TopologyEntityKind::Edge
                };
                let normalized_size = if diagonal > 1e-12 {
                    match kind {
                        TopologyEntityKind::Face => candidate.size / (diagonal * diagonal),
                        TopologyEntityKind::Edge => candidate.size / diagonal,
                    }
                } else {
                    0.0
                };
                entries.push(PersistentEntry {
                    id,
                    kind,
                    entity_id: candidate.entity_id,
                    fingerprint: candidate.fingerprint,
                    collision_group_size: group_size,
                    tie_index: tie_index as u32,
                    normalized_position: candidate.normalized_position,
                    size_mm2_or_mm: candidate.size,
                    normalized_size,
                    structural_hash,
                    provenance: candidate.provenance,
                });
            }
        }

        let mut map = SolidPersistentIds {
            entries,
            by_id: HashMap::new(),
            structural_groups: HashMap::new(),
            face_by_entity: HashMap::new(),
            edge_by_entity: HashMap::new(),
            face_by_id: HashMap::new(),
            edge_by_id: HashMap::new(),
        };
        for (index, entry) in map.entries.iter().enumerate() {
            map.by_id.insert(entry.id, index);
            map.structural_groups
                .entry(entry.structural_hash)
                .or_default()
                .push(index);
            match entry.kind {
                TopologyEntityKind::Face => {
                    debug_assert!(
                        map.face_by_entity.insert(entry.entity_id, entry.id).is_none(),
                        "duplicate face ordinal in one solid"
                    );
                    map.face_by_id.insert(entry.id, entry.entity_id);
                }
                TopologyEntityKind::Edge => {
                    debug_assert!(
                        map.edge_by_entity.insert(entry.entity_id, entry.id).is_none(),
                        "duplicate edge ordinal in one solid"
                    );
                    map.edge_by_id.insert(entry.id, entry.entity_id);
                }
            }
        }
        debug_assert_eq!(
            map.by_id.len(),
            map.entries.len(),
            "persistent ids must be unique inside one solid"
        );
        map
    }

    /// All entries (faces and edges), sorted by kind then entity id.
    pub fn entries(&self) -> &[PersistentEntry] {
        &self.entries
    }

    /// The entry behind a persistent id, when this build contains it (O(1)).
    pub fn entry(&self, id: PersistentId) -> Option<&PersistentEntry> {
        self.by_id.get(&id).map(|index| &self.entries[*index])
    }

    /// Persistent ids of all faces, in entity-id order.
    pub fn face_ids(&self) -> Vec<PersistentId> {
        let mut ids: Vec<PersistentId> = self.face_by_entity.values().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// Persistent ids of all edges, in entity-id order.
    pub fn edge_ids(&self) -> Vec<PersistentId> {
        let mut ids: Vec<PersistentId> = self.edge_by_entity.values().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// The stable id of a face ordinal, when the ordinal belongs to this map.
    pub fn face_persistent_id(&self, face_id: u32) -> Option<PersistentId> {
        self.face_by_entity.get(&face_id).copied()
    }

    /// The stable id of an edge ordinal, when the ordinal belongs to this map.
    pub fn edge_persistent_id(&self, edge_id: u32) -> Option<PersistentId> {
        self.edge_by_entity.get(&edge_id).copied()
    }

    /// The face ordinal this persistent id resolves to in this build, when present.
    pub fn resolve_face(&self, id: PersistentId) -> Option<u32> {
        self.face_by_id.get(&id).copied()
    }

    /// The edge ordinal this persistent id resolves to in this build, when present.
    pub fn resolve_edge(&self, id: PersistentId) -> Option<u32> {
        self.edge_by_id.get(&id).copied()
    }

    /// Number of distinct face ids / edge ids.
    pub fn counts(&self) -> (usize, usize) {
        (self.face_by_id.len(), self.edge_by_id.len())
    }

    /// Audit rows for evidence bundles: id / kind / ordinal / signature fields / tie index /
    /// normalized position / size. Stable ordering (kind, entity id). Returned as a dedicated struct
    /// (not `serde_json::Value`) so the crate needs no JSON dependency.
    pub fn evidence_rows(&self) -> Vec<PersistentIdEvidenceRow> {
        let mut entries = self.entries.clone();
        entries.sort_by_key(|entry| (entry.kind, entry.entity_id));
        entries
            .into_iter()
            .map(|entry| PersistentIdEvidenceRow {
                persistent_id: entry.id.to_hex(),
                kind: match entry.kind {
                    TopologyEntityKind::Face => "face".to_string(),
                    TopologyEntityKind::Edge => "edge".to_string(),
                },
                entity_id: entry.entity_id,
                kind_tag: entry.fingerprint.kind,
                direction: entry.fingerprint.direction,
                inner_cavity: entry.fingerprint.inner_cavity,
                convexity: entry.fingerprint.convexity,
                collision_group_size: entry.collision_group_size,
                tie_index: entry.tie_index,
                normalized_position: entry.normalized_position,
                size_mm2_or_mm: entry.size_mm2_or_mm,
                normalized_size: entry.normalized_size,
                structural_hash: format!("{:016x}", entry.structural_hash),
                provenance: entry.provenance,
            })
            .collect()
    }
}

/// A matched old/new pair found by [`rematch`].
#[derive(Clone, Debug)]
pub struct RematchedEntity {
    pub id: PersistentId,
    pub kind: TopologyEntityKind,
    /// Ordinal in the `old` solid (`face_id` / `edge_id`).
    pub old_entity_id: u32,
    /// Ordinal in the rebuilt solid.
    pub new_entity_id: u32,
    /// Largest per-axis movement of the normalized relative position between the two builds.
    pub normalized_position_delta: f64,
    /// `true` when `normalized_position_delta <= POSITION_CONTINUITY_TOL`; otherwise the pair is
    /// flagged for human inspection (disclosed heuristic, see the module docs).
    pub position_consistent: bool,
}

/// Old → rebuilt survival report produced by [`rematch`].
#[derive(Clone, Debug)]
pub struct RematchReport {
    pub old_face_count: usize,
    pub new_face_count: usize,
    pub old_edge_count: usize,
    pub new_edge_count: usize,
    /// Old faces whose persistent id is present in the rebuilt solid.
    pub matched_faces: Vec<RematchedEntity>,
    /// Old edges whose persistent id is present in the rebuilt solid.
    pub matched_edges: Vec<RematchedEntity>,
    /// Old face ids with no counterpart in the rebuilt solid.
    pub missing_face_ids: Vec<PersistentId>,
    /// Old edge ids with no counterpart in the rebuilt solid.
    pub missing_edge_ids: Vec<PersistentId>,
    /// Rebuilt faces/edges that did not exist before (new topology from the parameter change).
    pub new_face_ids: Vec<PersistentId>,
    pub new_edge_ids: Vec<PersistentId>,
    /// Disclosed continuity audit: matched pairs whose normalized relative position moved more than
    /// [`POSITION_CONTINUITY_TOL`] on some axis.
    pub position_inconsistent: Vec<RematchedEntity>,
}

impl RematchReport {
    /// Fraction of the old faces that survived the rebuild (`matched / old`, `1.0` when empty).
    pub fn face_survival(&self) -> f64 {
        survival(self.matched_faces.len(), self.old_face_count)
    }

    /// Fraction of the old edges that survived the rebuild.
    pub fn edge_survival(&self) -> f64 {
        survival(self.matched_edges.len(), self.old_edge_count)
    }

    /// Fraction of all old entities that survived the rebuild.
    pub fn total_survival(&self) -> f64 {
        survival(
            self.matched_faces.len() + self.matched_edges.len(),
            self.old_face_count + self.old_edge_count,
        )
    }

    /// Number of matched pairs flagged by the relative-position continuity audit.
    pub fn position_inconsistent_count(&self) -> usize {
        self.position_inconsistent.len()
    }

    /// One-line summary for logs and reports.
    pub fn summary(&self) -> String {
        format!(
            "faces {}/{} ({:.1}%) edges {}/{} ({:.1}%) total {:.1}% missing f={} e={} new f={} e={} position_inconsistent={}",
            self.matched_faces.len(),
            self.old_face_count,
            self.face_survival() * 100.0,
            self.matched_edges.len(),
            self.old_edge_count,
            self.edge_survival() * 100.0,
            self.total_survival() * 100.0,
            self.missing_face_ids.len(),
            self.missing_edge_ids.len(),
            self.new_face_ids.len(),
            self.new_edge_ids.len(),
            self.position_inconsistent_count(),
        )
    }
}

fn survival(matched: usize, old: usize) -> f64 {
    if old == 0 {
        1.0
    } else {
        matched as f64 / old as f64
    }
}

/// Match the persistent ids of `old` against the rebuilt solid.
///
/// Matching is **id equality**, not nearest-neighbour guessing: an old entity is reported as matched
/// only when the rebuilt solid contains the same signature class at the same tie rank *inside a
/// population of the same size*. Missing ids are reported, never silently dropped.
///
/// **`matched` means "the name survived", not "the identity was verified".** Identity verification
/// (position/size/nearest-candidate) is the job of [`BoundSelection::rebind`]; a rank swap can make a
/// name resolve to a different entity, which `rematch` still reports as matched while `rebind`
/// refuses it as unverified. Do not use `RematchReport` alone as a correctness gate for a stored
/// selection.
pub fn rematch(old: &BRepSolid, rebuilt: &BRepSolid) -> RematchReport {
    let old_map = SolidPersistentIds::build(old);
    let new_map = SolidPersistentIds::build(rebuilt);

    let mut matched_faces = Vec::new();
    let mut matched_edges = Vec::new();
    let mut missing_face_ids = Vec::new();
    let mut missing_edge_ids = Vec::new();
    let mut position_inconsistent = Vec::new();
    let mut new_face_ids = Vec::new();
    let mut new_edge_ids = Vec::new();

    for entry in old_map.entries() {
        // O(1) lookup: matching is *id equality*, and the id carries the signature class, the
        // population size and the tie rank (see the module docs), so an old name either exists in
        // the rebuilt map or it is genuinely lost.
        let Some(new_entry) = new_map.entry(entry.id) else {
            match entry.kind {
                TopologyEntityKind::Face => missing_face_ids.push(entry.id),
                TopologyEntityKind::Edge => missing_edge_ids.push(entry.id),
            }
            continue;
        };
        debug_assert_eq!(
            new_entry.kind, entry.kind,
            "an id match must not cross the face/edge domain"
        );
        let delta = normalized_position_delta(entry.normalized_position, new_entry.normalized_position);
        let pair = RematchedEntity {
            id: entry.id,
            kind: entry.kind,
            old_entity_id: entry.entity_id,
            new_entity_id: new_entry.entity_id,
            normalized_position_delta: delta,
            position_consistent: delta <= POSITION_CONTINUITY_TOL,
        };
        if !pair.position_consistent {
            position_inconsistent.push(pair.clone());
        }
        match entry.kind {
            TopologyEntityKind::Face => matched_faces.push(pair),
            TopologyEntityKind::Edge => matched_edges.push(pair),
        }
    }

    let old_face_ids: std::collections::HashSet<PersistentId> = old_map.face_ids().into_iter().collect();
    let old_edge_ids: std::collections::HashSet<PersistentId> = old_map.edge_ids().into_iter().collect();
    new_face_ids.extend(new_map.face_ids().into_iter().filter(|id| !old_face_ids.contains(id)));
    new_edge_ids.extend(new_map.edge_ids().into_iter().filter(|id| !old_edge_ids.contains(id)));

    let (old_face_count, old_edge_count) = (old_map.face_ids().len(), old_map.edge_ids().len());
    let (new_face_count, new_edge_count) = (new_map.face_ids().len(), new_map.edge_ids().len());

    RematchReport {
        old_face_count,
        new_face_count,
        old_edge_count,
        new_edge_count,
        matched_faces,
        matched_edges,
        missing_face_ids,
        missing_edge_ids,
        new_face_ids,
        new_edge_ids,
        position_inconsistent,
    }
}

/// Largest per-axis movement between two normalized relative positions (the metric shared by the
/// rematch continuity audit and the rebind identity verification).
fn normalized_position_delta(a: [f64; 3], b: [f64; 3]) -> f64 {
    let mut delta = 0.0_f64;
    for axis in 0..3 {
        delta = delta.max((a[axis] - b[axis]).abs());
    }
    delta
}

/// Geometric anchor recorded when a selection is bound, so that re-resolving it can verify
/// **identity**, not merely the existence of a name.
///
/// Every field is parameter-invariant in the same sense as the signature: the normalized relative
/// position and the normalized size move only by the (small) amount a legitimate resize causes, and
/// the structural hash / population size are topological.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EntityAnchor {
    /// Normalized relative position (bbox fraction per axis) of the entity's representative point.
    pub normalized_position: [f64; 3],
    /// Dimensionless size: face area / bbox-diagonal^2, edge length / bbox-diagonal.
    pub normalized_size: f64,
    /// Hash of the whole signature (structural class) the entity belonged to.
    pub structural_hash: u64,
    /// Population size of that signature class when the entity was bound.
    pub collision_group_size: u32,
    pub kind: TopologyEntityKind,
}

/// One entity of a bound selection: its persistent name and the anchor used to verify identity.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoundEntity {
    pub persistent_id: PersistentId,
    pub anchor: EntityAnchor,
}

/// A `faces(...)` / `edges(...)` selection frozen onto persistent ids.
///
/// This is the stored-selection half of TNP: instead of remembering ordinal ids (`Face.5`,
/// `Edge.17`) that dangle on the next rebuild, the caller stores the persistent ids (plus the
/// geometric anchors) of the selected entities and re-resolves them against the rebuilt solid with
/// [`Self::rebind`].
#[derive(Clone, Debug)]
pub struct BoundSelection {
    /// The selector that produced the selection (kept for diagnostics / audit).
    pub selector: SemanticSelectorContract,
    pub domain: TopologyDomain,
    /// Persistent ids in the original selection order.
    pub persistent_ids: Vec<PersistentId>,
    /// Identity anchors aligned with `persistent_ids`.
    pub anchors: Vec<EntityAnchor>,
}

/// One bound entity that resolved by name but failed identity verification.
#[derive(Clone, Debug)]
pub struct UnverifiedBinding {
    pub persistent_id: PersistentId,
    pub reason: String,
}

/// Result of re-resolving a [`BoundSelection`] on a rebuilt solid.
#[derive(Clone, Debug)]
pub struct RebindReport {
    /// Ordinal ids (`face_id` / `edge_id`) in the rebuilt solid, in the original selection order.
    pub resolved: Vec<u32>,
    /// Persistent ids that the rebuilt solid does not contain, in the original selection order.
    pub missing_ids: Vec<PersistentId>,
    /// Persistent ids that exist in the rebuilt solid but whose identity could not be verified.
    pub unverified: Vec<UnverifiedBinding>,
}

impl RebindReport {
    /// Every selected entity re-resolved *and* passed identity verification.
    pub fn is_complete(&self) -> bool {
        self.missing_ids.is_empty() && self.unverified.is_empty()
    }

    /// Number of selected entities that were lost (missing or unverified).
    pub fn lost_count(&self) -> usize {
        self.missing_ids.len() + self.unverified.len()
    }
}

/// Why one bound entity could not be accepted.
enum VerifyFailure {
    Missing,
    Unverified(String),
}

/// Identity verification for one resolved persistent id (see the module docs, "Comparison rule").
///
/// The name alone is not trusted: a match is accepted only when the rebuilt entity still has the
/// same structural class and population size (defensive: both are already hashed into the id), a
/// normalized relative position within [`REBIND_POSITION_TOL`], a dimensionless size within
/// [`REBIND_SIZE_RATIO_MAX`], and it is the *unique nearest* member of its structural class to the
/// anchor point. Anything else is returned as unverified — the caller must lose the selection rather
/// than apply a feature to a different entity.
fn verify_anchor(map: &SolidPersistentIds, id: PersistentId, anchor: &EntityAnchor) -> Result<u32, VerifyFailure> {
    let Some(entry) = map.entry(id) else {
        return Err(VerifyFailure::Missing);
    };
    if entry.kind != anchor.kind {
        return Err(VerifyFailure::Unverified(format!(
            "kind changed from {:?} to {:?}",
            anchor.kind, entry.kind
        )));
    }
    if entry.structural_hash != anchor.structural_hash {
        return Err(VerifyFailure::Unverified(
            "signature class changed (structural hash mismatch)".to_string(),
        ));
    }
    if entry.collision_group_size != anchor.collision_group_size {
        return Err(VerifyFailure::Unverified(format!(
            "signature population changed from {} to {} (a tie rank is not comparable across              population sizes)",
            anchor.collision_group_size, entry.collision_group_size
        )));
    }
    let position_delta = normalized_position_delta(entry.normalized_position, anchor.normalized_position);
    if !position_delta.is_finite() || position_delta > REBIND_POSITION_TOL {
        return Err(VerifyFailure::Unverified(format!(
            "normalized position moved by {position_delta:.6} > REBIND_POSITION_TOL =              {REBIND_POSITION_TOL:.3}"
        )));
    }
    match (anchor.normalized_size, entry.normalized_size) {
        (a, e) if a > 1e-12 && e > 1e-12 => {
            let ratio = e / a;
            if ratio > REBIND_SIZE_RATIO_MAX || ratio < 1.0 / REBIND_SIZE_RATIO_MAX {
                return Err(VerifyFailure::Unverified(format!(
                    "dimensionless size changed by x{ratio:.3} (allowed x1/{REBIND_SIZE_RATIO_MAX} ..                      x{REBIND_SIZE_RATIO_MAX})"
                )));
            }
        }
        _ => {}
    }
    // Distinguishability: inside the structural class, the resolved entity must be the unique
    // nearest candidate to the recorded anchor. A tie or a closer alternative means the ranking
    // cannot be trusted for this binding.
    let Some(group) = map.structural_groups.get(&entry.structural_hash) else {
        return Err(VerifyFailure::Unverified(
            "internal: structural group missing for a resolved id".to_string(),
        ));
    };
    let mut best_distance = f64::INFINITY;
    let mut best_index: Option<usize> = None;
    let mut tied = false;
    for &index in group {
        let candidate = &map.entries[index];
        let distance = normalized_position_delta(candidate.normalized_position, anchor.normalized_position);
        if distance < best_distance - 1e-12 {
            best_distance = distance;
            best_index = Some(index);
            tied = false;
        } else if (distance - best_distance).abs() <= 1e-12 && Some(index) != best_index {
            tied = true;
        }
    }
    let resolved_index = map.by_id[&id];
    match best_index {
        Some(index) if index == resolved_index && !tied => {}
        Some(_) => {
            return Err(VerifyFailure::Unverified(format!(
                "ambiguous: the resolved member is not the unique nearest candidate of its signature                  class (its distance to the bound position is {position_delta:.6}, the class best is                  {best_distance:.6})"
            )));
        }
        None => {
            return Err(VerifyFailure::Unverified(
                "internal: empty structural group for a resolved id".to_string(),
            ));
        }
    }
    Ok(entry.entity_id)
}

impl BoundSelection {
    /// Evaluate `selector` on `solid` and freeze the result onto persistent ids + identity anchors.
    ///
    /// * An empty selection is kept as an empty [`BoundSelection`] (the selector legitimately
    ///   matched nothing; it is the caller's decision whether that is an error).
    /// * A selector error is propagated as `Err` — a failed selector must never become an empty
    ///   binding (register S10's failure mode).
    /// * `TopologyDomain::Vertices` is an explicit `Err`: this layer persists faces and edges only.
    pub fn bind(solid: &BRepSolid, selector: &SemanticSelectorContract) -> Result<Self, String> {
        let ids = evaluate_selector(solid, selector)?;
        SolidPersistentIds::bind_selector_result(solid, selector, &ids)
    }

    /// Freeze an *already evaluated* selector result onto persistent ids + identity anchors. Used by
    /// the handle-level kernel entry point where the ids were resolved from another build/snapshot.
    pub fn bind_ids(
        solid: &BRepSolid,
        selector: &SemanticSelectorContract,
        domain: TopologyDomain,
        entity_ids: &[u32],
    ) -> Result<Self, String> {
        if domain == TopologyDomain::Vertices {
            return Err(
                "TNP: the PersistentId layer covers faces and edges, not vertices (register M08/R55)".to_string(),
            );
        }
        let map = SolidPersistentIds::build(solid);
        let mut persistent_ids = Vec::with_capacity(entity_ids.len());
        let mut anchors = Vec::with_capacity(entity_ids.len());
        for &entity_id in entity_ids {
            let found = match domain {
                TopologyDomain::Faces => map.face_persistent_id(entity_id),
                TopologyDomain::Edges => map.edge_persistent_id(entity_id),
                TopologyDomain::Vertices => None,
            };
            let Some(id) = found else {
                return Err(format!(
                    "TNP: {} id {} is not present in the solid the selection was bound on",
                    match domain {
                        TopologyDomain::Faces => "face",
                        TopologyDomain::Edges => "edge",
                        TopologyDomain::Vertices => "vertex",
                    },
                    entity_id
                ));
            };
            let Some(entry) = map.entry(id) else {
                return Err(format!(
                    "TNP: internal error — persistent id {id} of entity {entity_id} has no entry"
                ));
            };
            anchors.push(EntityAnchor {
                normalized_position: entry.normalized_position,
                normalized_size: entry.normalized_size,
                structural_hash: entry.structural_hash,
                collision_group_size: entry.collision_group_size,
                kind: entry.kind,
            });
            persistent_ids.push(id);
        }
        Ok(Self {
            selector: selector.clone(),
            domain,
            persistent_ids,
            anchors,
        })
    }

    /// Re-resolve the frozen selection on the rebuilt solid and **verify the identity** of every
    /// resolved entity.
    ///
    /// Returns `Err` when any persistent id is absent from the rebuilt solid *or* cannot be verified
    /// as the same entity: applying a feature to a partially re-resolved or aliased selection would
    /// silently change which faces/edges the feature hits — exactly the silent-wrong-answer class
    /// this work package exists to remove. Losing a selection is recoverable; binding the wrong
    /// face is not. Use [`Self::rebind_report`] to inspect the missing / unverified ids instead.
    pub fn rebind(&self, rebuilt: &BRepSolid) -> Result<Vec<u32>, String> {
        let report = self.rebind_report(rebuilt);
        if !report.is_complete() {
            let noun = match self.domain {
                TopologyDomain::Faces => "faces",
                TopologyDomain::Edges => "edges",
                TopologyDomain::Vertices => "vertices",
            };
            let missing: Vec<String> = report.missing_ids.iter().take(8).map(|id| id.to_hex()).collect();
            let unverified: Vec<String> = report
                .unverified
                .iter()
                .take(8)
                .map(|binding| format!("{} ({})", binding.persistent_id.to_hex(), binding.reason))
                .collect();
            return Err(format!(
                "TNP: {} of {} selected {} did not survive the rebuild or could not be verified                  (missing PersistentIds: {}; unverified: {}); refusing a partial or aliased rebind",
                report.lost_count(),
                self.persistent_ids.len(),
                noun,
                if missing.is_empty() { "none".to_string() } else { missing.join(", ") },
                if unverified.is_empty() { "none".to_string() } else { unverified.join(", ") },
            ));
        }
        Ok(report.resolved)
    }

    /// Re-resolve the frozen selection on the rebuilt solid, reporting missing / unverified entities
    /// instead of failing.
    pub fn rebind_report(&self, rebuilt: &BRepSolid) -> RebindReport {
        let map = SolidPersistentIds::build(rebuilt);
        let mut resolved = Vec::new();
        let mut missing_ids = Vec::new();
        let mut unverified = Vec::new();
        // `persistent_ids` and `anchors` are public; a hand-built `BoundSelection` can desynchronise
        // them. Never let that silently shorten the selection: an id without an anchor cannot be
        // identity-verified, so it is reported as unverified instead of being skipped.
        for (index, id) in self.persistent_ids.iter().enumerate() {
            let Some(anchor) = self.anchors.get(index) else {
                unverified.push(UnverifiedBinding {
                    persistent_id: *id,
                    reason: "bound selection is malformed: no identity anchor for this id".to_string(),
                });
                continue;
            };
            match verify_anchor(&map, *id, anchor) {
                Ok(entity_id) => resolved.push(entity_id),
                Err(VerifyFailure::Missing) => missing_ids.push(*id),
                Err(VerifyFailure::Unverified(reason)) => unverified.push(UnverifiedBinding {
                    persistent_id: *id,
                    reason,
                }),
            }
        }
        RebindReport {
            resolved,
            missing_ids,
            unverified,
        }
    }
}

impl SolidPersistentIds {
    fn bind_selector_result(
        solid: &BRepSolid,
        selector: &SemanticSelectorContract,
        entity_ids: &[u32],
    ) -> Result<BoundSelection, String> {
        BoundSelection::bind_ids(solid, selector, selector.domain, entity_ids)
    }
}

// ============================================================================
// Signature internals
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct FingerprintKey {
    domain: u8,
    kind: u8,
    direction: [i8; 3],
    inner_cavity: bool,
    convexity: u8,
    adjacency: Vec<AdjacencyTag>,
}

impl From<&EntityFingerprint> for FingerprintKey {
    fn from(fingerprint: &EntityFingerprint) -> Self {
        Self {
            domain: fingerprint.domain,
            kind: fingerprint.kind,
            direction: fingerprint.direction,
            inner_cavity: fingerprint.inner_cavity,
            convexity: fingerprint.convexity,
            adjacency: fingerprint.adjacency.clone(),
        }
    }
}

#[derive(Clone, Debug)]
struct TieBreakCandidate {
    entity_id: u32,
    provenance: String,
    normalized_position: [f64; 3],
    size: f64,
    fingerprint: EntityFingerprint,
}

/// Parameter-invariant total order inside a collision group: provenance tag (a feature keeps its
/// name across a dimension change), then the normalized relative position lexicographically, then
/// size, then the quantized position again as an absolute tie-break.
fn tie_break_compare(a: &TieBreakCandidate, b: &TieBreakCandidate) -> std::cmp::Ordering {
    a.provenance
        .cmp(&b.provenance)
        .then_with(|| compare_f64(a.normalized_position[0], b.normalized_position[0]))
        .then_with(|| compare_f64(a.normalized_position[1], b.normalized_position[1]))
        .then_with(|| compare_f64(a.normalized_position[2], b.normalized_position[2]))
        .then_with(|| compare_f64(a.size, b.size))
        .then_with(|| {
            // Last resort: a full-precision lexicographic comparison of the representative points.
            // Two truly coincident entities are geometrically impossible inside one watertight
            // solid, so this only makes the order total.
            for axis in 0..3 {
                let cmp = compare_f64(
                    quantize(a.normalized_position[axis]),
                    quantize(b.normalized_position[axis]),
                );
                if cmp != std::cmp::Ordering::Equal {
                    return cmp;
                }
            }
            std::cmp::Ordering::Equal
        })
}

/// Total, NaN-safe float compare: `partial_cmp` with a deterministic fallback.
fn compare_f64(a: f64, b: f64) -> std::cmp::Ordering {
    a.partial_cmp(&b).unwrap_or_else(|| {
        if a.is_nan() && b.is_nan() {
            std::cmp::Ordering::Equal
        } else if a.is_nan() {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        }
    })
}

fn quantize(value: f64) -> f64 {
    if !value.is_finite() {
        return value;
    }
    (value * 1e12).round() / 1e12
}

/// `t = (p - bbox_min) / bbox_span` per axis, clamped to `[0, 1]` (a tessellated centroid can sit a
/// few ulps outside the vertex bbox). A zero span maps to `0.0` (degenerate/flat solid axis).
fn normalize_point(point: [f64; 3], bbox_min: [f64; 3], span: [f64; 3]) -> [f64; 3] {
    let mut out = [0.0; 3];
    for axis in 0..3 {
        if span[axis] > 0.0 && point[axis].is_finite() {
            out[axis] = ((point[axis] - bbox_min[axis]) / span[axis]).clamp(0.0, 1.0);
        }
    }
    out
}

fn face_kind_tag(face: &BRepFace) -> u8 {
    match face.surface {
        AnalyticalSurface::Plane { .. } => 0,
        AnalyticalSurface::Cylinder { .. } => 1,
        AnalyticalSurface::Cone { .. } => 2,
        AnalyticalSurface::Sphere { .. } => 3,
        AnalyticalSurface::Torus { .. } => 4,
        AnalyticalSurface::NurbsPatch => 5,
    }
}

/// Edge classification tags. `kind` follows the numbering documented on
/// [`EntityFingerprint::kind`].
#[derive(Clone, Copy, Debug)]
struct EdgeClass {
    kind: u8,
}

fn classify_edge(edge: &BRepEdge) -> EdgeClass {
    let finite = edge.length_mm.is_finite()
        && edge.start.iter().all(|c| c.is_finite())
        && edge.end.iter().all(|c| c.is_finite())
        && edge.midpoint.iter().all(|c| c.is_finite())
        && edge.tangent.iter().all(|c| c.is_finite());
    if !finite {
        return EdgeClass { kind: 3 };
    }
    let chord = vector_sub(edge.end, edge.start);
    let chord_len = norm(chord);
    let closed_tol = CLOSED_EDGE_ABS_TOL_MM.max(CLOSED_EDGE_REL_TOL * edge.length_mm);
    if chord_len <= closed_tol && edge.length_mm > CLOSED_EDGE_ABS_TOL_MM {
        // A closed curve: a full circle when its length matches the circle through start/midpoint.
        let diameter = norm(vector_sub(edge.midpoint, edge.start));
        if diameter > 1e-9 {
            let implied_circle_length = std::f64::consts::PI * diameter;
            let relative_error = (edge.length_mm - implied_circle_length).abs() / implied_circle_length.max(1e-12);
            if relative_error <= CIRCLE_LENGTH_REL_TOL {
                return EdgeClass { kind: 1 };
            }
        }
        return EdgeClass { kind: 2 };
    }
    // A straight line: its arc length equals its chord (the polygonal B-Rep stores line edges that
    // way); anything else is an open curve (arc / spline).
    let length_tol = CLOSED_EDGE_REL_TOL * edge.length_mm.max(1.0);
    if chord_len > 0.0 && (edge.length_mm - chord_len).abs() <= length_tol {
        return EdgeClass { kind: 0 };
    }
    EdgeClass { kind: 3 }
}

fn face_canonical_direction(face: &BRepFace) -> [i8; 3] {
    match &face.surface {
        AnalyticalSurface::Plane { normal, .. } => sign_class(*normal),
        AnalyticalSurface::Cylinder { axis, .. }
        | AnalyticalSurface::Cone { axis, .. }
        | AnalyticalSurface::Torus { axis, .. } => canonical_sign_class(*axis),
        AnalyticalSurface::Sphere { .. } | AnalyticalSurface::NurbsPatch => [0, 0, 0],
    }
}

fn edge_canonical_direction(edge: &BRepEdge) -> [i8; 3] {
    let class = classify_edge(edge);
    match class.kind {
        0 | 3 => canonical_sign_class(edge.tangent),
        1 | 2 => {
            // Closed curve: the circle/curve plane normal from the radius vector `start -> midpoint`
            // and the tangent at the midpoint; the sign is arbitrary for a closed curve, so
            // canonicalise it.
            let radius_vector = vector_sub(edge.midpoint, edge.start);
            let normal = cross(radius_vector, edge.tangent);
            canonical_sign_class(normal)
        }
        _ => canonical_sign_class(edge.tangent),
    }
}

fn convexity_code(convexity: EdgeConvexityTag) -> u8 {
    match convexity {
        EdgeConvexityTag::Convex => 1,
        EdgeConvexityTag::Concave => 2,
        EdgeConvexityTag::Any | EdgeConvexityTag::SmoothTangent => 0,
    }
}

/// Raw sign class: `+1 / 0 / -1` per component with a 0.5 threshold.
fn sign_class(vector: [f64; 3]) -> [i8; 3] {
    let mut out = [0_i8; 3];
    for axis in 0..3 {
        out[axis] = if vector[axis] > DIRECTION_SIGN_TOL {
            1
        } else if vector[axis] < -DIRECTION_SIGN_TOL {
            -1
        } else {
            0
        };
    }
    out
}

/// Sign class of a direction whose **sign is arbitrary** (line tangent / full-circle plane normal /
/// cylinder axis): the first significant component is forced positive so `+Z` and `-Z` descriptions
/// of the same line/plane/axis hash identically.
fn canonical_sign_class(vector: [f64; 3]) -> [i8; 3] {
    let mut class = sign_class(vector);
    for component in class.iter_mut() {
        if *component != 0 {
            if *component < 0 {
                for value in class.iter_mut() {
                    *value = -*value;
                }
            }
            break;
        }
    }
    class
}

fn edge_provenance(edge: &BRepEdge, solid: &BRepSolid) -> String {
    edge.adjacent_face_ids
        .first()
        .and_then(|fid| solid.faces.iter().find(|face| face.face_id == *fid))
        .map(|face| face.provenance_feature.clone())
        .unwrap_or_default()
}

fn vector_sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

// ============================================================================
// PersistentId hash
// ============================================================================

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv_mix_byte(hash: &mut u64, byte: u8) {
    *hash ^= byte as u64;
    *hash = hash.wrapping_mul(FNV_PRIME);
}

fn fnv_mix_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        fnv_mix_byte(hash, byte);
    }
}

fn splitmix_finalize(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    value
}

/// Hash of the signature + tie index. Every field of [`EntityFingerprint`] participates; the version
/// salt keeps ids from an older signature definition from aliasing onto a newer one.
/// FNV-1a over the whole signature, *without* the tie rank and population size: the structural
/// class key. Two entities share a structural hash exactly when their signature field tuple is equal.
fn fingerprint_structural_hash(fingerprint: &EntityFingerprint) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv_mix_u64(&mut hash, PERSISTENT_ID_VERSION as u64);
    fnv_mix_byte(&mut hash, fingerprint.domain);
    fnv_mix_byte(&mut hash, fingerprint.kind);
    for component in fingerprint.direction {
        fnv_mix_byte(&mut hash, component as u8);
    }
    fnv_mix_byte(&mut hash, fingerprint.inner_cavity as u8);
    fnv_mix_byte(&mut hash, fingerprint.convexity);
    fnv_mix_u64(&mut hash, fingerprint.adjacency.len() as u64);
    for tag in &fingerprint.adjacency {
        fnv_mix_byte(&mut hash, tag.neighbor_kind);
        for component in tag.neighbor_direction {
            fnv_mix_byte(&mut hash, component as u8);
        }
        fnv_mix_byte(&mut hash, tag.shared_edge_convexity);
    }
    hash
}

/// Full persistent id: structural hash ^ population size ^ tie rank.
///
/// The **collision-group cardinality is part of the name** (see the module docs): a tie rank is an
/// index inside a population, so a name is only comparable across builds that have the same
/// population size. This is what makes "one bore wall -> two bore walls" report the old name as
/// missing instead of aliasing it onto another hole.
fn fingerprint_id(fingerprint: &EntityFingerprint, group_size: u32, tie_index: u32) -> PersistentId {
    let mut hash = fingerprint_structural_hash(fingerprint);
    fnv_mix_u64(&mut hash, group_size as u64);
    fnv_mix_u64(&mut hash, tie_index as u64);
    PersistentId(splitmix_finalize(hash))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep::make_box_brep;

    #[test]
    fn persistent_ids_are_unique_within_one_solid() {
        for solid in [
            make_box_brep(100.0, 80.0, 50.0, "box"),
            make_box_brep(10.0, 10.0, 10.0, "cube"),
        ] {
            let map = SolidPersistentIds::build(&solid);
            let face_ids = map.face_ids();
            let edge_ids = map.edge_ids();
            assert_eq!(face_ids.len(), solid.faces.len());
            assert_eq!(edge_ids.len(), solid.edges.len());
            let mut all = face_ids;
            all.extend(edge_ids);
            let unique: std::collections::HashSet<PersistentId> = all.iter().copied().collect();
            assert_eq!(unique.len(), all.len(), "persistent ids must be unique per solid");
        }
    }

    #[test]
    fn box_persistent_ids_survive_a_dimension_change() {
        let old = make_box_brep(100.0, 80.0, 50.0, "box");
        let rebuilt = make_box_brep(100.0, 80.0, 60.0, "box");
        let old_map = SolidPersistentIds::build(&old);
        let new_map = SolidPersistentIds::build(&rebuilt);
        assert_eq!(
            old_map.face_ids(),
            new_map.face_ids(),
            "all six box faces keep their persistent ids when only the height changes"
        );
        assert_eq!(
            old_map.edge_ids(),
            new_map.edge_ids(),
            "all twelve box edges keep their persistent ids when only the height changes"
        );
    }

    #[test]
    fn full_circle_edge_is_classified_as_closed_circle() {
        // The exact B-Rep of a cylinder carries two genuine topological circle rims. (The polygonal
        // `make_cylinder_brep` representation tessellates them into short line chords instead; that
        // representation is pinned by `polygonal_cylinder_edges_are_classified_as_lines` below, so
        // the two representations cannot silently swap classes.)
        use crate::exact_brep::{Axis2Placement3D, ExactManifoldSolidBRep};
        use crate::exact_tessellator::tessellate_exact_brep_to_solid;
        use nalgebra::{Point3, Vector3};
        let exact = ExactManifoldSolidBRep::make_exact_cylinder(
            12.0,
            50.0,
            Axis2Placement3D::new(Point3::new(0.0, 0.0, 0.0), Vector3::z(), Vector3::x()),
            "pin",
            "pin",
        );
        let cylinder = tessellate_exact_brep_to_solid(&exact);
        let map = SolidPersistentIds::build(&cylinder);
        let closed_circles: Vec<&PersistentEntry> = map
            .entries()
            .iter()
            .filter(|entry| entry.kind == TopologyEntityKind::Edge && entry.fingerprint.kind == 1)
            .collect();
        assert_eq!(
            closed_circles.len(),
            2,
            "an exact cylinder has two full-circle rims; got {:?}",
            map.entries()
                .iter()
                .filter(|entry| entry.kind == TopologyEntityKind::Edge)
                .map(|entry| (entry.entity_id, entry.fingerprint.kind, entry.size_mm2_or_mm))
                .collect::<Vec<_>>()
        );
        let expected = 2.0 * std::f64::consts::PI * 12.0;
        for edge in closed_circles {
            assert!(
                (edge.size_mm2_or_mm - expected).abs() <= 1e-6 * expected,
                "rim length {} does not match 2*pi*r = {}",
                edge.size_mm2_or_mm,
                expected
            );
        }
    }

    #[test]
    fn polygonal_cylinder_edges_are_classified_as_lines() {
        use crate::brep::make_cylinder_brep;
        let cylinder = make_cylinder_brep(12.0, 50.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "pin");
        let map = SolidPersistentIds::build(&cylinder);
        let edge_kinds: std::collections::BTreeSet<u8> = map
            .entries()
            .iter()
            .filter(|entry| entry.kind == TopologyEntityKind::Edge)
            .map(|entry| entry.fingerprint.kind)
            .collect();
        assert_eq!(
            edge_kinds,
            [0_u8].into_iter().collect(),
            "the polygonal cylinder's edges are straight chord segments, all classified as lines (0); got {edge_kinds:?}"
        );
    }

    #[test]
    fn binding_vertices_is_an_explicit_error() {
        let solid = make_box_brep(10.0, 10.0, 10.0, "box");
        let selector = SemanticSelectorContract {
            domain: TopologyDomain::Vertices,
            predicate: aether_contracts::SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
        };
        let error = BoundSelection::bind(&solid, &selector).expect_err("vertices are not persisted");
        assert!(error.contains("vertices"), "unexpected error: {error}");
    }
}
