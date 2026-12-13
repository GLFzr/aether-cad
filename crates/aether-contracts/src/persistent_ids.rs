//! TNP persistent identifiers in the metadata channel (register M08 / R55; WP-18.3).
//!
//! # The problem this closes
//!
//! `FaceMetadataContract::face_id` / `EdgeMetadataContract::edge_id` are **ordinals**: the 1-based
//! position of the entity in the owning backend's iteration order (contract D7.3). They are valid
//! only for one version of one handle: a parameter edit that rebuilds the body renumbers them, so a
//! stored selection (a fillet target, a mating face, a drawing reference) dangles.
//!
//! [`crate::GeometryKernelTrait::persistent_ids`] publishes a *name* beside that ordinal. This
//! module is the shared, backend-independent definition of that name and of the re-binding rule, so
//! the analytic and the OCCT backend answer with the **same algorithm** instead of two private
//! ones.
//!
//! # What is hashed (parameter-invariant) and what is not
//!
//! The name is computed **from the metadata channel itself** — the face/edge contracts a backend
//! already publishes — because that is the only channel both backends have in common, and because
//! `WP-18.3`'s brief is precisely "lift the TNP logic onto `Face/EdgeMetadataContract`".
//!
//! | hashed into the name | why it survives a parameter edit |
//! |---|---|
//! | domain tag (face / edge) | a face stays a face |
//! | surface kind (plane / cylinder / cone / sphere / torus / NURBS) | a dimension change does not turn a plane into a cylinder |
//! | canonical direction class of the sampled normal (face) | resizing/translating does not rotate a face |
//! | `is_inner_cavity` (face) | a bore stays a bore, an outer skin stays an outer skin |
//! | `cylinder_radius_mm.is_some()` (face) | the *presence* of a radius is invariant, its value is not |
//! | convexity class of the shared edge (edge) | a dimension change does not flip the dihedral sign |
//! | canonical direction class of the edge tangent | same reason as the face normal |
//! | adjacent-face count (edge) | the local topology is unchanged |
//!
//! Deliberately **not** hashed (they move with the parameters): area, edge length, centroid,
//! midpoint, bounding boxes, plane offsets, radii, absolute coordinates. They are used only as a
//! *tie-break inside a collision group*, in an order that is invariant under the affine map
//! `t = (p - bbox_min) / (bbox_max - bbox_min)` a resize induces: the normalized relative position
//! lexicographically, then the dimensionless size, then the ordinal as a last-resort stable key.
//!
//! The **population size** of the collision group is hashed into the name as well, so a name can
//! only ever match another build in which the same signature class has the same number of members:
//! adding a feature that changes the number of bore walls **loses** the old names instead of
//! silently aliasing them onto a different face.
//!
//! # Honest limitations (what this name is *not*)
//!
//! * It is a **geometric signature**, not a full history-based naming scheme
//!   (`[post, src]` provenance): `cadrum` (and therefore the OCCT channel) relays a per-operation
//!   `[post, src]` history, not "which feature produced this face", and the analytic kernel keeps
//!   its own audit map in `aether_kernel::persistent_id` (WP-I1). A topology change — a pocket
//!   breaking through, a face split, a pattern count change — alters either the signature or the
//!   group size, so the affected entities are **lost**, never mis-bound.
//! * Names are comparable **within one backend and one model**: [`rebind`] refuses to pair two
//!   maps produced by different schemas ([`PERSISTENT_ID_SCHEMA`]).
//! * A degenerate body (zero-extent bounding box) cannot normalize positions; the tie-break then
//!   falls back to the dimensionless size and the ordinal, which is deterministic but not
//!   parameter-invariant. Such bodies are not resizable anyway.
//! * Nothing here guesses: a backend that publishes no id leaves the field `None`, and
//!   [`PersistentIdMapContract::from_metadata`] then returns `Err` instead of an empty map (D17).

use serde::{Deserialize, Serialize};

use crate::{EdgeConvexityTag, EdgeMetadataContract, FaceMetadataContract, SurfaceTypeTag, TopologyDomain};

/// Version salt of the id format. A name produced by one schema is never paired with a name from
/// another: [`rebind`] refuses a mismatch instead of producing a plausible-looking pairing.
pub const PERSISTENT_ID_SCHEMA: u32 = 1;

/// Domain tags mixed into the hash so a face and an edge can never collide.
const FACE_DOMAIN_TAG: u64 = 0x4641_4345_5f54_4e50;
const EDGE_DOMAIN_TAG: u64 = 0x4544_4745_5f54_4e50;

/// A normal/tangent component whose absolute value exceeds this lands in a `+1`/`-1` bin; anything
/// below is `0`. Axis-aligned prismatic faces (the overwhelming majority) are far from the 45°
/// boundary this draws.
const DIRECTION_SIGN_TOL: f64 = 0.5;

/// Quantization of the normalized relative position before it becomes a sort key: `1e-6` of the
/// bounding-box span, i.e. well below any engineering feature and far above float noise.
const POSITION_QUANTUM: f64 = 1e-6;

/// One persistent-id binding of one handle version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistentIdBindingContract {
    /// Which topology domain the binding names.
    pub domain: TopologyDomain,
    /// The handle-scoped ordinal the name is attached to *in this version* (contract D7.3).
    pub entity_id: u32,
    /// The persistent name.
    pub persistent_id: u64,
    /// The signature hash **without** the population size / tie rank. [`rebind`] re-checks it, so a
    /// name whose meaning drifted can never be paired even if the hashes coincide.
    pub structural_hash: u64,
}

/// The persistent ids of one handle version, for both topology domains.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistentIdMapContract {
    /// Schema version the names were produced with ([`PERSISTENT_ID_SCHEMA`]).
    pub schema: u32,
    /// Bindings, sorted by `(domain, entity_id)`. Deterministic: the same solid always yields the
    /// same order, so two maps can be compared field by field.
    pub bindings: Vec<PersistentIdBindingContract>,
}

impl PersistentIdMapContract {
    /// Collects the ids a backend already stamped into its metadata channel.
    ///
    /// * Fails with a stated reason when the channel publishes no id at all — a backend that cannot
    ///   name its topology must say so instead of returning an empty map that reads as "nothing to
    ///   bind" (contract D17).
    /// * Fails when two entities share one name: a persistent id must be unique inside its
    ///   population, otherwise a rebind cannot decide.
    pub fn from_metadata(faces: &[FaceMetadataContract], edges: &[EdgeMetadataContract]) -> Result<Self, String> {
        if faces.is_empty() && edges.is_empty() {
            return Err(
                "persistent_ids: this handle published neither faces nor edges, so there is no topology to name".into(),
            );
        }
        let mut bindings: Vec<PersistentIdBindingContract> = Vec::with_capacity(faces.len() + edges.len());
        for face in faces {
            let persistent_id = face.persistent_id.ok_or_else(|| {
                format!(
                    "persistent_ids: face {} carries no persistent id — this backend publishes no TNP names (the field is `None`, never a guess)",
                    face.face_id
                )
            })?;
            bindings.push(PersistentIdBindingContract {
                domain: TopologyDomain::Faces,
                entity_id: face.face_id,
                persistent_id,
                structural_hash: face_signature(face),
            });
        }
        for edge in edges {
            let persistent_id = edge.persistent_id.ok_or_else(|| {
                format!(
                    "persistent_ids: edge {} carries no persistent id — this backend publishes no TNP names (the field is `None`, never a guess)",
                    edge.edge_id
                )
            })?;
            bindings.push(PersistentIdBindingContract {
                domain: TopologyDomain::Edges,
                entity_id: edge.edge_id,
                persistent_id,
                structural_hash: edge_signature(edge),
            });
        }
        bindings.sort_by_key(|binding| (domain_rank(binding.domain), binding.entity_id));
        let map = Self {
            schema: PERSISTENT_ID_SCHEMA,
            bindings,
        };
        map.validate()?;
        Ok(map)
    }

    /// Checks uniqueness of both the names and the `(domain, entity_id)` keys.
    pub fn validate(&self) -> Result<(), String> {
        let mut seen_ids: std::collections::HashMap<u64, (TopologyDomain, u32)> = Default::default();
        let mut seen_entities: std::collections::HashMap<(u8, u32), u64> = Default::default();
        for binding in &self.bindings {
            if binding.entity_id == 0 {
                return Err(
                    "persistent_ids: entity id 0 is not a dense ordinal (contract D7.3: ids are 1-based)".into(),
                );
            }
            if let Some(previous) = seen_ids.insert(binding.persistent_id, (binding.domain, binding.entity_id)) {
                return Err(format!(
                    "persistent_ids: the name {:#018x} is bound to {:?} {} and to {:?} {} — a persistent id must be unique inside its population",
                    binding.persistent_id, previous.0, previous.1, binding.domain, binding.entity_id
                ));
            }
            if let Some(previous) =
                seen_entities.insert((domain_rank(binding.domain), binding.entity_id), binding.persistent_id)
            {
                return Err(format!(
                    "persistent_ids: {:?} {} carries two names ({:#018x} and {:#018x})",
                    binding.domain, binding.entity_id, previous, binding.persistent_id
                ));
            }
        }
        Ok(())
    }

    /// Name of `face_id`, or `None` when this version has no such face.
    pub fn face(&self, face_id: u32) -> Option<u64> {
        self.lookup(TopologyDomain::Faces, face_id)
    }

    /// Name of `edge_id`, or `None` when this version has no such edge.
    pub fn edge(&self, edge_id: u32) -> Option<u64> {
        self.lookup(TopologyDomain::Edges, edge_id)
    }

    fn lookup(&self, domain: TopologyDomain, entity_id: u32) -> Option<u64> {
        self.bindings
            .iter()
            .find(|binding| binding.domain == domain && binding.entity_id == entity_id)
            .map(|binding| binding.persistent_id)
    }

    /// `(faces, edges)` binding counts.
    pub fn counts(&self) -> (usize, usize) {
        let faces = self
            .bindings
            .iter()
            .filter(|binding| binding.domain == TopologyDomain::Faces)
            .count();
        (faces, self.bindings.len() - faces)
    }

    /// Is this map empty of *both* domains?
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }
}

/// One row of a rebind: an old name and the ordinal it lands on in the rebuilt version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistentRebindEntryContract {
    /// Domain of the named entity.
    pub domain: TopologyDomain,
    /// Ordinal in the **old** version.
    pub old_entity_id: u32,
    /// The persistent name that is being rebound.
    pub old_persistent_id: u64,
    /// Ordinal in the **rebuilt** version, or `None` when the name is *lost* (no match, or a match
    /// whose signature drifted). A lost name is a recoverable event — the caller re-selects — while
    /// a wrong binding is not.
    pub new_entity_id: Option<u32>,
    /// Signature of the old binding, carried through for the caller's audit.
    pub structural_hash: u64,
}

/// The result of [`rebind`] on one old → rebuilt pair.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistentRebindContract {
    /// Schema of the two maps this report was built from.
    pub schema: u32,
    /// One entry per old binding, in the old map's order.
    pub entries: Vec<PersistentRebindEntryContract>,
}

impl PersistentRebindContract {
    /// How many old names landed on a rebuilt entity.
    pub fn bound_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.new_entity_id.is_some())
            .count()
    }

    /// How many old names were lost (the honest outcome after a topology change).
    pub fn lost_count(&self) -> usize {
        self.entries.len() - self.bound_count()
    }

    /// True when **every** old name landed on a rebuilt entity.
    pub fn is_complete(&self) -> bool {
        !self.entries.is_empty() && self.lost_count() == 0
    }

    /// The entries that landed.
    pub fn bound(&self) -> impl Iterator<Item = &PersistentRebindEntryContract> {
        self.entries.iter().filter(|entry| entry.new_entity_id.is_some())
    }

    /// The entries that were lost.
    pub fn lost(&self) -> impl Iterator<Item = &PersistentRebindEntryContract> {
        self.entries.iter().filter(|entry| entry.new_entity_id.is_none())
    }

    /// One-line audit summary (used by the tests and the report).
    pub fn summary(&self) -> String {
        format!(
            "persistent rebind: {} bound / {} lost (schema {})",
            self.bound_count(),
            self.lost_count(),
            self.schema
        )
    }
}

/// Stamps the face channel of **one handle version** with persistent names.
///
/// `bbox` is the body's bounding box (`[min, max]`, mm). It is passed explicitly rather than
/// derived from the faces so the face channel and the edge channel of the *same* body normalize
/// against the same scale — otherwise a face and an edge could be ranked against different frames.
///
/// The function is deterministic for a given `(faces, bbox)`: the collision groups are keyed by a
/// `BTreeMap`, the in-group order is a total order over quantized, parameter-invariant keys.
pub fn assign_face_persistent_ids(
    faces: &mut [FaceMetadataContract],
    bbox: ([f64; 3], [f64; 3]),
) -> Result<(), String> {
    if faces.is_empty() {
        return Ok(());
    }
    let frame = Normalizer::new(bbox)?;
    let mut groups: std::collections::BTreeMap<u64, Vec<usize>> = Default::default();
    for (index, face) in faces.iter().enumerate() {
        if face.face_id == 0 {
            return Err(format!(
                "persistent_ids: the face at position {index} has ordinal 0 (contract D7.3: ids are 1-based)"
            ));
        }
        if !face.area_mm2.is_finite() || !is_finite3(face.centroid_mm) {
            return Err(format!(
                "persistent_ids: face {} has a non-finite area/centroid ({}, {:?}); it cannot be named",
                face.face_id, face.area_mm2, face.centroid_mm
            ));
        }
        groups.entry(face_signature(face)).or_default().push(index);
    }
    for (signature, mut members) in groups {
        let group_size = members.len() as u32;
        members.sort_by(|&a, &b| {
            let ka = frame.face_key(&faces[a]);
            let kb = frame.face_key(&faces[b]);
            ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
        });
        for (rank, &index) in members.iter().enumerate() {
            let id = derive_id(signature, group_size, rank as u32);
            faces[index].persistent_id = Some(id);
        }
    }
    reject_duplicate_names(faces.iter().map(|face| face.persistent_id), "face")?;
    Ok(())
}

/// Stamps the edge channel of **one handle version** with persistent names (same rules as
/// [`assign_face_persistent_ids`]; `bbox` must be the same body box).
pub fn assign_edge_persistent_ids(
    edges: &mut [EdgeMetadataContract],
    bbox: ([f64; 3], [f64; 3]),
) -> Result<(), String> {
    if edges.is_empty() {
        return Ok(());
    }
    let frame = Normalizer::new(bbox)?;
    let mut groups: std::collections::BTreeMap<u64, Vec<usize>> = Default::default();
    for (index, edge) in edges.iter().enumerate() {
        if edge.edge_id == 0 {
            return Err(format!(
                "persistent_ids: the edge at position {index} has ordinal 0 (contract D7.3: ids are 1-based)"
            ));
        }
        if !edge.length_mm.is_finite() || !is_finite3(edge.midpoint_mm) {
            return Err(format!(
                "persistent_ids: edge {} has a non-finite length/midpoint ({}, {:?}); it cannot be named",
                edge.edge_id, edge.length_mm, edge.midpoint_mm
            ));
        }
        groups.entry(edge_signature(edge)).or_default().push(index);
    }
    for (signature, mut members) in groups {
        let group_size = members.len() as u32;
        members.sort_by(|&a, &b| {
            let ka = frame.edge_key(&edges[a]);
            let kb = frame.edge_key(&edges[b]);
            ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
        });
        for (rank, &index) in members.iter().enumerate() {
            let id = derive_id(signature, group_size, rank as u32);
            edges[index].persistent_id = Some(id);
        }
    }
    reject_duplicate_names(edges.iter().map(|edge| edge.persistent_id), "edge")?;
    Ok(())
}

/// Re-binds the names of `before` onto `rebuilt`.
///
/// A name is *bound* only when the rebuilt map holds the very same name **and** the rebuilt
/// entity's signature hash equals the old one; everything else is reported *lost*. Names are never
/// matched by ordinal and never by coordinates, so a rebuild that renumbers every face (or moves
/// every face) still re-binds the entities that are genuinely the same.
pub fn rebind(before: &PersistentIdMapContract, rebuilt: &PersistentIdMapContract) -> PersistentRebindContract {
    let mut entries = Vec::with_capacity(before.bindings.len());
    let mut schema = before.schema;
    if before.schema != rebuilt.schema {
        // Different id formats are not comparable: report every name as lost rather than pairing
        // values that merely look alike (the reason is carried in `schema`).
        schema = before.schema;
        for binding in &before.bindings {
            entries.push(PersistentRebindEntryContract {
                domain: binding.domain,
                old_entity_id: binding.entity_id,
                old_persistent_id: binding.persistent_id,
                new_entity_id: None,
                structural_hash: binding.structural_hash,
            });
        }
        return PersistentRebindContract { schema, entries };
    }
    for binding in &before.bindings {
        let landed = rebuilt.bindings.iter().find(|candidate| {
            candidate.persistent_id == binding.persistent_id
                && candidate.domain == binding.domain
                && candidate.structural_hash == binding.structural_hash
        });
        entries.push(PersistentRebindEntryContract {
            domain: binding.domain,
            old_entity_id: binding.entity_id,
            old_persistent_id: binding.persistent_id,
            new_entity_id: landed.map(|candidate| candidate.entity_id),
            structural_hash: binding.structural_hash,
        });
    }
    PersistentRebindContract { schema, entries }
}

// ============================================================================
// Signature definition
// ============================================================================

/// Structural signature of one face: domain, surface kind, direction class, cavity flag and the
/// *presence* of a radius. See the module docs' table for why each item is invariant.
pub fn face_signature(face: &FaceMetadataContract) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    fnv_mix_u64(&mut hash, PERSISTENT_ID_SCHEMA as u64);
    fnv_mix_u64(&mut hash, FACE_DOMAIN_TAG);
    fnv_mix_u64(&mut hash, surface_kind_tag(&face.surface_kind));
    fnv_mix_direction(&mut hash, direction_class(face.normal));
    fnv_mix_byte(&mut hash, u8::from(face.is_inner_cavity));
    fnv_mix_byte(&mut hash, u8::from(face.cylinder_radius_mm.is_some()));
    splitmix_finalize(hash)
}

/// Structural signature of one edge: domain, convexity class, tangent direction class and the
/// number of adjacent faces.
pub fn edge_signature(edge: &EdgeMetadataContract) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    fnv_mix_u64(&mut hash, PERSISTENT_ID_SCHEMA as u64);
    fnv_mix_u64(&mut hash, EDGE_DOMAIN_TAG);
    fnv_mix_u64(&mut hash, convexity_tag(edge.convexity));
    fnv_mix_direction(&mut hash, direction_class(edge.tangent));
    fnv_mix_byte(&mut hash, edge.adjacent_face_ids.len().min(u8::MAX as usize) as u8);
    splitmix_finalize(hash)
}

fn derive_id(signature: u64, group_size: u32, tie_index: u32) -> u64 {
    let mut hash = signature;
    fnv_mix_u64(&mut hash, u64::from(group_size));
    fnv_mix_u64(&mut hash, u64::from(tie_index));
    splitmix_finalize(hash)
}

fn reject_duplicate_names(names: impl Iterator<Item = Option<u64>>, what: &str) -> Result<(), String> {
    let mut seen: std::collections::HashMap<u64, ()> = Default::default();
    for name in names.flatten() {
        if seen.insert(name, ()).is_some() {
            return Err(format!(
                "persistent_ids: two {what}(s) of one body were assigned the same name {name:#018x}; the tie-break is not a total order on this population"
            ));
        }
    }
    Ok(())
}

/// Normalizes representative points against the body bounding box and produces the in-group sort
/// keys (quantized so that float noise cannot reorder two coincident entities).
struct Normalizer {
    min: [f64; 3],
    span: [f64; 3],
    diagonal: f64,
}

impl Normalizer {
    fn new(bbox: ([f64; 3], [f64; 3])) -> Result<Self, String> {
        let (min, max) = bbox;
        if !is_finite3(min) || !is_finite3(max) {
            return Err(format!(
                "persistent_ids: the body bounding box is not finite ({min:?}, {max:?})"
            ));
        }
        let span = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
        let diagonal = (span[0] * span[0] + span[1] * span[1] + span[2] * span[2]).sqrt();
        Ok(Self { min, span, diagonal })
    }

    fn normalized(&self, point: [f64; 3]) -> [f64; 3] {
        let mut out = [0.0; 3];
        for axis in 0..3 {
            out[axis] = if self.span[axis] > 0.0 {
                quantize((point[axis] - self.min[axis]) / self.span[axis])
            } else {
                0.0
            };
        }
        out
    }

    fn face_key(&self, face: &FaceMetadataContract) -> [f64; 4] {
        let position = self.normalized(face.centroid_mm);
        let size = if self.diagonal > 0.0 {
            face.area_mm2 / (self.diagonal * self.diagonal)
        } else {
            0.0
        };
        [position[0], position[1], position[2], quantize(size)]
    }

    fn edge_key(&self, edge: &EdgeMetadataContract) -> [f64; 4] {
        let position = self.normalized(edge.midpoint_mm);
        let size = if self.diagonal > 0.0 {
            edge.length_mm / self.diagonal
        } else {
            0.0
        };
        [position[0], position[1], position[2], quantize(size)]
    }
}

fn quantize(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    (value / POSITION_QUANTUM).round() * POSITION_QUANTUM
}

fn is_finite3(v: [f64; 3]) -> bool {
    v.iter().all(|component| component.is_finite())
}

fn domain_rank(domain: TopologyDomain) -> u8 {
    match domain {
        TopologyDomain::Faces => 0,
        TopologyDomain::Edges => 1,
        TopologyDomain::Vertices => 2,
    }
}

fn surface_kind_tag(kind: &SurfaceTypeTag) -> u64 {
    match kind {
        SurfaceTypeTag::Any => 0,
        SurfaceTypeTag::Plane => 1,
        SurfaceTypeTag::Cylinder => 2,
        SurfaceTypeTag::Cone => 3,
        SurfaceTypeTag::Sphere => 4,
        SurfaceTypeTag::Torus => 5,
        SurfaceTypeTag::NurbsFreeform => 6,
    }
}

fn convexity_tag(tag: EdgeConvexityTag) -> u64 {
    match tag {
        EdgeConvexityTag::Any => 0,
        EdgeConvexityTag::Convex => 1,
        EdgeConvexityTag::Concave => 2,
        EdgeConvexityTag::SmoothTangent => 3,
    }
}

/// Canonical `-1 / 0 / +1` class of a direction vector, per component, with the documented 0.5
/// threshold. A non-finite or zero vector has no class and yields `[0, 0, 0]`.
fn direction_class(vector: [f64; 3]) -> [i8; 3] {
    let mut out = [0_i8; 3];
    for axis in 0..3 {
        let component = vector[axis];
        if !component.is_finite() {
            return [0; 3];
        }
        out[axis] = if component > DIRECTION_SIGN_TOL {
            1
        } else if component < -DIRECTION_SIGN_TOL {
            -1
        } else {
            0
        };
    }
    out
}

fn fnv_mix_byte(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
}

fn fnv_mix_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        fnv_mix_byte(hash, byte);
    }
}

fn fnv_mix_direction(hash: &mut u64, direction: [i8; 3]) {
    for component in direction {
        fnv_mix_byte(hash, component as u8);
    }
}

fn splitmix_finalize(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(
        face_id: u32,
        kind: SurfaceTypeTag,
        normal: [f64; 3],
        centroid: [f64; 3],
        area: f64,
    ) -> FaceMetadataContract {
        FaceMetadataContract {
            face_id,
            surface_kind: kind,
            area_mm2: area,
            centroid_mm: centroid,
            normal,
            bbox_min_mm: centroid,
            bbox_max_mm: centroid,
            provenance_feature: String::new(),
            is_inner_cavity: false,
            cylinder_radius_mm: None,
            persistent_id: None,
        }
    }

    fn edge(edge_id: u32, midpoint: [f64; 3], tangent: [f64; 3], length: f64) -> EdgeMetadataContract {
        EdgeMetadataContract {
            edge_id,
            length_mm: length,
            midpoint_mm: midpoint,
            tangent,
            dihedral_angle_deg: 270.0,
            convexity: EdgeConvexityTag::Convex,
            adjacent_face_ids: vec![1, 2],
            persistent_id: None,
        }
    }

    /// A 100 x 80 x 50 box resized to 140 x 80 x 50: the +Z face keeps its name even though every
    /// coordinate on it moved and the body bbox changed.
    #[test]
    fn face_ids_survive_a_bbox_resize() {
        let mut small = vec![
            face(1, SurfaceTypeTag::Plane, [0.0, 0.0, 1.0], [50.0, 40.0, 50.0], 8_000.0),
            face(2, SurfaceTypeTag::Plane, [0.0, 0.0, -1.0], [50.0, 40.0, 0.0], 8_000.0),
        ];
        let mut large = vec![
            face(1, SurfaceTypeTag::Plane, [0.0, 0.0, -1.0], [70.0, 40.0, 0.0], 11_200.0),
            face(2, SurfaceTypeTag::Plane, [0.0, 0.0, 1.0], [70.0, 40.0, 50.0], 11_200.0),
        ];
        assign_face_persistent_ids(&mut small, ([0.0, 0.0, 0.0], [100.0, 80.0, 50.0])).expect("small");
        assign_face_persistent_ids(&mut large, ([0.0, 0.0, 0.0], [140.0, 80.0, 50.0])).expect("large");
        // Same topological face, different ordinal and different centroid.
        assert_eq!(
            small[0].persistent_id, large[1].persistent_id,
            "the +Z face must keep its name across a resize (neither by ordinal nor by coordinate)"
        );
        assert_ne!(
            small[0].persistent_id, small[1].persistent_id,
            "two different faces must never share a name"
        );
    }

    /// A topology change (extra bore wall) shrinks nothing but grows the population: the old names
    /// are lost, never silently aliased.
    #[test]
    fn population_growth_loses_names_instead_of_aliasing_them() {
        let hole = |face_id: u32, centroid: [f64; 3]| {
            let mut contract = face(face_id, SurfaceTypeTag::Cylinder, [-1.0, 0.0, 0.0], centroid, 1_500.0);
            contract.is_inner_cavity = true;
            contract.cylinder_radius_mm = Some(6.0);
            contract
        };
        let mut one = vec![hole(1, [20.0, 20.0, 25.0])];
        let mut two = vec![hole(1, [20.0, 20.0, 25.0]), hole(2, [60.0, 20.0, 25.0])];
        let bbox = ([0.0, 0.0, 0.0], [100.0, 80.0, 50.0]);
        assign_face_persistent_ids(&mut one, bbox).expect("one hole");
        assign_face_persistent_ids(&mut two, bbox).expect("two holes");
        let before = PersistentIdMapContract::from_metadata(&one, &[]).expect("map before");
        let after = PersistentIdMapContract::from_metadata(&two, &[]).expect("map after");
        let report = rebind(&before, &after);
        assert_eq!(report.bound_count(), 0, "{}", report.summary());
        assert_eq!(report.lost_count(), 1, "{}", report.summary());
    }

    #[test]
    fn a_channel_without_names_is_an_error_not_an_empty_map() {
        let faces = vec![face(1, SurfaceTypeTag::Plane, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 1.0)];
        let error = PersistentIdMapContract::from_metadata(&faces, &[]).expect_err("must refuse");
        assert!(error.contains("no persistent id"), "{error}");
    }

    #[test]
    fn edge_ids_ignore_the_ordinal_and_the_length() {
        let mut before = vec![
            edge(1, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0),
            edge(2, [0.0, 80.0, 0.0], [1.0, 0.0, 0.0], 100.0),
        ];
        let mut after = vec![
            edge(2, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 140.0),
            edge(1, [0.0, 80.0, 0.0], [1.0, 0.0, 0.0], 140.0),
        ];
        let bbox = ([0.0, 0.0, 0.0], [140.0, 80.0, 50.0]);
        assign_edge_persistent_ids(&mut before, bbox).expect("before");
        assign_edge_persistent_ids(&mut after, bbox).expect("after");
        let map_before = PersistentIdMapContract::from_metadata(&[], &before).expect("map before");
        let map_after = PersistentIdMapContract::from_metadata(&[], &after).expect("map after");
        let report = rebind(&map_before, &map_after);
        assert!(report.is_complete(), "{}", report.summary());
        // The y = 0 edge is old edge 1 and new edge 2: the name followed the geometry, not the index.
        assert_eq!(map_before.edge(1), map_after.edge(2));
        assert_eq!(map_before.edge(2), map_after.edge(1));
    }
}
