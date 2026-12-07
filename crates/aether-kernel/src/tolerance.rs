//! WP-K9 / register R24 — global tolerance system for the analytic kernel (tier 3).
//!
//! The kernel used to carry exactly two tolerance values, both hard-coded: the BSP plane
//! classification epsilon `BSP_EPS = 1e-4` and the vertex-welding tolerance
//! `VERTEX_WELD_TOL_MM = 1e-4`. Neither is attached to an entity, neither is reported, and no
//! operation can be asked to work at a different tolerance. This module adds the missing model:
//! a **per-entity tolerance record**, **documented combination rules** for booleans / isometries /
//! scaling / sewing, and a **tolerance-parameterised boolean and sewing stage** that reports what
//! it actually did.
//!
//! # Relationship to `aether-lang`'s tolerance module (read this before reviewing)
//!
//! `aether_lang::tolerance` (WP-I2 / M09 / R56) is a different concept with a similar name: it is
//! **engineering tolerance** — the `+-0.02mm` band of a parameter, consumed by DFM feasibility,
//! clearance stack-up, drawing dimensions, the inspection plan and AP242 PMI. This module is
//! **geometric kernel tolerance** — how far a stored face/edge/vertex may be from the ideal shape,
//! consumed by boolean/transform/scale/sewing and reported per constructive step. The two never
//! share code or types; a review comment on "why two tolerance models" should land here, not on the
//! engineering-tolerance package.
//!
//! # Where the default numbers come from
//!
//! | Model | Value | Why |
//! |---|---|---|
//! | `ANALYTIC_EXACT_TOL_MM` | `1e-9` mm | The analytic pipeline evaluates closed forms on `f64` (plane/plane lines, circle/plane points) and the repository's own exact-path assertions are `rel <= 1e-12` on 100 mm parts, i.e. an absolute placement error of `~1e-10..1e-12` mm. `1e-9` mm is the documented decision tolerance of that pipeline: one nanometre. |
//! | `OCCT_CONFUSION_TOL_MM` | `1e-7` mm | Open CASCADE's `Precision::Confusion()`; it is the OCCT backend's stated modelling accuracy and therefore the tolerance an OCCT-owned solid must report (contract D20.4). |
//! | `FACET_CHORD_TOL_MM` | `0.05` mm | The delivered chord (sagitta) tolerance of a faceted body — `exact_tessellator::DEFAULT_CHORD_TOL_MM`. A faceted solid is only accurate to its chord deviation, so that is the honest tolerance to report for one. |
//! | `LEGACY_TOPO_TOL_MM` | `1e-7` mm | The value every `TopoVertex::tolerance` / `TopoEdge::tolerance` in [`crate::exact_brep`] has carried since Phase 15A (OCCT parity for STEP writing). It is **not** re-used as the decision tolerance here (that would silently declare the analytic pipeline to be 100x coarser than it is); it is reported separately as the stored topological record. |
//!
//! # Combination rules (contract D20.2, each one pinned by a test)
//!
//! * **Boolean** — `result = max(base, tool) + ANALYTIC_EXACT_TOL_MM`.
//!   A boolean cannot be more accurate than its least accurate operand (*max*, never *min*:
//!   *min* would claim the coarse operand's error disappeared), and the operation itself adds one
//!   round-off step (`+1e-9 mm`), so a chain of booleans grows linearly in the number of
//!   operations instead of resetting. The rule is **not** additive over the operands
//!   (`a + b`): two 5e-5 mm operands do not produce 1e-4 mm of error, they produce 5e-5 + 1e-9.
//! * **Isometry** (`translate` / `rotate`) — unchanged. A rigid motion adds no error; claiming
//!   growth would be as wrong as claiming shrinkage.
//! * **Scale** — `tolerance' = tolerance * |factor|`. A tolerance is a length in model space, so
//!   it scales with the model.
//! * **Sew** — a gap is absorbed by raising the affected entities' tolerance to the *measured*
//!   residual, never to the requested target (reporting the target as "achieved" would be the
//!   silent-fix LIE this register entry is about).
//!
//! # Sewing / healing (contract D20.3)
//!
//! [`find_gaps`] enumerates the open (1 half-edge) boundaries of a triangle body and pairs the
//! half-edges that *would* close them, with the measured residual of each pair. [`sew_solid`]
//! absorbs every pair whose residual is `<= target_tolerance_mm` and returns a [`SewReport`]
//! stating `gaps_found` / `gaps_absorbed` / `gaps_remaining` / `max_residual_mm`. Anything it could
//! not absorb is reported with its residual and forces `status = PartiallySealed` /
//! `NotSealed` plus a `warning` — a partly sewn body is never presented as sealed.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use aether_contracts::{ConstructiveOpKind, EdgeConvexityTag};
use nalgebra::Vector3;
use serde::{Deserialize, Serialize};

use crate::brep::{
    compute_mass_properties, diagnose_triangle_mesh_open_edges, validate_triangle_mesh_manifold, BRepEdge, BRepFace,
    BRepSolid,
};
use crate::exact_brep::ExactManifoldSolidBRep;

// ---------------------------------------------------------------------------
// Documented default tolerances
// ---------------------------------------------------------------------------

/// Decision tolerance of the analytic (closed-form) pipeline, in millimetres.
///
/// One nanometre. See the module documentation for the derivation: closed-form `f64` evaluation on
/// 100 mm parts lands at `1e-10..1e-12` mm absolute, so `1e-9` mm is a bound, not a wish.
pub const ANALYTIC_EXACT_TOL_MM: f64 = 1e-9;

/// Open CASCADE `Precision::Confusion()`, in millimetres: the OCCT backend's modelling accuracy.
pub const OCCT_CONFUSION_TOL_MM: f64 = 1e-7;

/// Chord (sagitta) tolerance of a delivered faceted body, in millimetres.
///
/// Single-sourced from `crate::exact_tessellator::EXACT_TESSELLATION_CHORD_TOL_MM` (the A07
/// constant): a faceted solid's placement accuracy is its chord deviation, so this is what such a
/// solid has to report.
pub const FACET_CHORD_TOL_MM: f64 = crate::exact_tessellator::EXACT_TESSELLATION_CHORD_TOL_MM;

/// Tolerance stored on every `TopoVertex` / `TopoEdge` of the analytic exact B-Rep (OCCT parity).
///
/// This is the *stored topological record* used by STEP writing; it is deliberately **not** the
/// decision tolerance of the analytic pipeline (see [`ANALYTIC_EXACT_TOL_MM`]).
pub const LEGACY_TOPO_TOL_MM: f64 = 1e-7;

/// An entity tolerance may never be larger than this. Above it the model is not a model: a
/// millimetre of "tolerance" means the declared shape and the real shape are different parts.
pub const MAX_ENTITY_TOLERANCE_MM: f64 = 1.0;

/// A residual above this is not a "gap to sew" but an open boundary that was never authored to
/// close (e.g. the rim of a genuinely open shell). Reported as `UnpairedBoundary`, not as a gap.
pub const SEW_PLAUSIBLE_GAP_MM: f64 = 1.0;

// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

/// Which kind of B-Rep entity a tolerance is attached to (contract v3.7 D20.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EntityKind {
    Solid,
    Face,
    Edge,
    Vertex,
}

/// How a [`ToleranceModel`] was obtained (contract v3.7 D20.1). Machine-readable provenance: a
/// consumer must be able to tell a measured/derived tolerance from a declared one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToleranceSource {
    /// The analytic closed-form pipeline (`1e-9` mm).
    AnalyticExact,
    /// The OCCT backend (`1e-7` mm, `Precision::Confusion`).
    OcctDefault,
    /// A faceted body, tolerance = its chord deviation (`0.05` mm).
    FacetChord,
    /// Explicitly supplied by the caller.
    Declared,
    /// Result of [`ToleranceModel::propagate_boolean`].
    PropagatedBoolean,
    /// Result of [`ToleranceModel::after_isometry`].
    PreservedIsometry,
    /// Result of [`ToleranceModel::after_scale`].
    Scaled,
    /// Result of [`ToleranceModel::absorb`] during sewing.
    SewAbsorbed,
}

impl ToleranceSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AnalyticExact => "analytic_exact",
            Self::OcctDefault => "occt_default",
            Self::FacetChord => "facet_chord",
            Self::Declared => "declared",
            Self::PropagatedBoolean => "propagated_boolean",
            Self::PreservedIsometry => "preserved_isometry",
            Self::Scaled => "scaled",
            Self::SewAbsorbed => "sew_absorbed",
        }
    }
}

/// One per-entity tolerance record (contract v3.7 D20.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityTolerance {
    pub kind: EntityKind,
    /// Dense id as used by the owning structure (`BRepFace::face_id`, `BRepEdge::edge_id`, vertex
    /// index). `0` for [`EntityKind::Solid`], which has no id.
    pub id: u32,
    pub tolerance_mm: f64,
}

/// Per-entity tolerance model of one solid (contract v3.7 D20.1).
///
/// Invariants enforced by [`ToleranceModel::validate`]:
/// * every value is finite and `> 0`;
/// * every value is `<= MAX_ENTITY_TOLERANCE_MM`;
/// * `solid_tolerance_mm >= max(face/edge/vertex tolerances)` is **not** required: a body may have
///   one badly placed vertex without the whole body being declared imprecise. `solid_tolerance_mm`
///   is the body-level accuracy statement used as the input of the combination rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToleranceModel {
    /// Body-level accuracy statement used by the combination rules.
    pub solid_tolerance_mm: f64,
    pub source: ToleranceSource,
    pub face_tolerances_mm: BTreeMap<u32, f64>,
    pub edge_tolerances_mm: BTreeMap<u32, f64>,
    pub vertex_tolerances_mm: BTreeMap<u32, f64>,
}

impl ToleranceModel {
    /// The analytic pipeline's default model: `1e-9` mm on the body and on every entity it owns.
    pub fn analytic_default() -> Self {
        Self::uniform(ANALYTIC_EXACT_TOL_MM, ToleranceSource::AnalyticExact)
    }

    /// The OCCT backend's default model: `1e-7` mm (`Precision::Confusion`).
    pub fn occt_default() -> Self {
        Self::uniform(OCCT_CONFUSION_TOL_MM, ToleranceSource::OcctDefault)
    }

    /// A faceted body's model: the chord deviation, which is its real placement accuracy.
    pub fn facet_default() -> Self {
        Self::uniform(FACET_CHORD_TOL_MM, ToleranceSource::FacetChord)
    }

    /// An explicitly declared uniform model (caller-supplied tolerance).
    pub fn declared(tolerance_mm: f64) -> Self {
        Self::uniform(tolerance_mm, ToleranceSource::Declared)
    }

    pub fn uniform(tolerance_mm: f64, source: ToleranceSource) -> Self {
        Self {
            solid_tolerance_mm: tolerance_mm,
            source,
            face_tolerances_mm: BTreeMap::new(),
            edge_tolerances_mm: BTreeMap::new(),
            vertex_tolerances_mm: BTreeMap::new(),
        }
    }

    /// Derive the model of an already-built solid from its **geometry**, not from any tolerance
    /// field it happens to carry.
    ///
    /// * exact B-Rep bodies are analytic closed-form geometry → [`ANALYTIC_EXACT_TOL_MM`];
    /// * a triangle body with only planar faces is exactly the polyhedron its coordinates describe,
    ///   so it is also [`ANALYTIC_EXACT_TOL_MM`];
    /// * a triangle body with **curved** faces is a tessellation of them: its placement accuracy is
    ///   the chord deviation ([`FACET_CHORD_TOL_MM`]), not the f64 accuracy of its vertices.
    ///
    /// The stored [`LEGACY_TOPO_TOL_MM`] topological record of the exact B-Rep is deliberately **not**
    /// folded into the decision value — reading it here would declare the analytic pipeline to be
    /// 100x coarser than its own closed forms. It is available separately through
    /// [`Self::stored_topology_tolerance_mm`]. Per-entity values therefore start empty and are only
    /// ever set by an explicit declaration ([`Self::with_entity_tolerance`]), by a propagated
    /// boolean ([`Self::propagate_boolean`] writes them into the B-Rep) or by sewing
    /// ([`ToleranceModel::absorb`]).
    pub fn for_solid(solid: &BRepSolid) -> Self {
        match &solid.exact_brep {
            Some(_) => Self::analytic_default(),
            None => {
                let has_curved_faces = solid
                    .faces
                    .iter()
                    .any(|face| !matches!(face.surface, crate::brep::AnalyticalSurface::Plane { .. }));
                if has_curved_faces {
                    Self::facet_default()
                } else {
                    Self::analytic_default()
                }
            }
        }
    }

    /// The **stored topological tolerance** actually present in the solid's exact B-Rep record (the
    /// legacy [`LEGACY_TOPO_TOL_MM`] OCCT-parity value, or a larger value a propagating operation
    /// wrote there). This is the STEP-writer record, not the decision tolerance — reported so a
    /// consumer can tell the two apart instead of conflating them.
    pub fn stored_topology_tolerance_mm(solid: &BRepSolid) -> Option<f64> {
        let exact = solid.exact_brep.as_ref()?;
        let max_vertex = exact.vertices.values().map(|v| v.tolerance).fold(0.0_f64, f64::max);
        let max_edge = exact.edges.values().map(|e| e.tolerance).fold(0.0_f64, f64::max);
        let stored = max_vertex.max(max_edge);
        if stored > 0.0 {
            Some(stored)
        } else {
            None
        }
    }

    /// Tolerance of one entity: the explicit per-entity value when present, else the body value.
    pub fn entity_tolerance_mm(&self, kind: EntityKind, id: u32) -> f64 {
        match kind {
            EntityKind::Solid => self.solid_tolerance_mm,
            EntityKind::Face => self
                .face_tolerances_mm
                .get(&id)
                .copied()
                .unwrap_or(self.solid_tolerance_mm),
            EntityKind::Edge => self
                .edge_tolerances_mm
                .get(&id)
                .copied()
                .unwrap_or(self.solid_tolerance_mm),
            EntityKind::Vertex => self
                .vertex_tolerances_mm
                .get(&id)
                .copied()
                .unwrap_or(self.solid_tolerance_mm),
        }
    }

    /// Largest tolerance this model declares anywhere (body, face, edge or vertex).
    pub fn max_entity_tolerance_mm(&self) -> f64 {
        let mut max = self.solid_tolerance_mm;
        for value in self
            .face_tolerances_mm
            .values()
            .chain(self.edge_tolerances_mm.values())
            .chain(self.vertex_tolerances_mm.values())
        {
            max = max.max(*value);
        }
        max
    }

    /// The tolerance a geometric predicate (point coincidence, coplanarity, gap acceptance) must
    /// use for this model: the worst declared tolerance anywhere in it.
    pub fn decision_tolerance_mm(&self) -> f64 {
        self.max_entity_tolerance_mm()
    }

    /// Builder: attach an explicit per-entity tolerance.
    pub fn with_entity_tolerance(mut self, kind: EntityKind, id: u32, tolerance_mm: f64) -> Self {
        match kind {
            EntityKind::Solid => self.solid_tolerance_mm = tolerance_mm,
            EntityKind::Face => {
                self.face_tolerances_mm.insert(id, tolerance_mm);
            }
            EntityKind::Edge => {
                self.edge_tolerances_mm.insert(id, tolerance_mm);
            }
            EntityKind::Vertex => {
                self.vertex_tolerances_mm.insert(id, tolerance_mm);
            }
        }
        self
    }

    /// **Boolean combination rule (contract D20.2.1):**
    /// `result = max(base, tool) + ANALYTIC_EXACT_TOL_MM`.
    ///
    /// *max*, never *min*: the result cannot be better placed than its worst operand, and using the
    /// minimum would claim the coarse operand's error vanished. The `+1e-9 mm` is this operation's
    /// own round-off step, so a chain of `n` booleans grows by `n * 1e-9 mm` instead of resetting to
    /// the last operand's value.
    pub fn propagate_boolean(base: &Self, tool: &Self) -> Self {
        let worst = base.decision_tolerance_mm().max(tool.decision_tolerance_mm());
        Self::uniform(worst + ANALYTIC_EXACT_TOL_MM, ToleranceSource::PropagatedBoolean)
    }

    /// **Isometry rule (contract D20.2.2):** a rigid motion preserves every tolerance.
    pub fn after_isometry(&self) -> Self {
        let mut out = self.clone();
        out.source = ToleranceSource::PreservedIsometry;
        out
    }

    /// **Scale rule (contract D20.2.3):** `tolerance * |factor|` on every level.
    ///
    /// A tolerance is a length in model space; scaling the model scales it. `factor <= 0` or
    /// non-finite is a caller error (`Err` — never silently `1.0`).
    pub fn after_scale(&self, factor: f64) -> Result<Self, String> {
        if !factor.is_finite() || factor <= 0.0 {
            return Err(format!(
                "scale factor must be finite and > 0 to scale tolerances, got {factor}"
            ));
        }
        let scale = |value: &f64| value * factor;
        Ok(Self {
            solid_tolerance_mm: self.solid_tolerance_mm * factor,
            source: ToleranceSource::Scaled,
            face_tolerances_mm: self.face_tolerances_mm.iter().map(|(k, v)| (*k, scale(v))).collect(),
            edge_tolerances_mm: self.edge_tolerances_mm.iter().map(|(k, v)| (*k, scale(v))).collect(),
            vertex_tolerances_mm: self.vertex_tolerances_mm.iter().map(|(k, v)| (*k, scale(v))).collect(),
        })
    }

    /// **Sew rule (contract D20.2.4):** raise the body tolerance to the *measured* residual that
    /// was absorbed. Returns `false` (and changes nothing) when the residual is not finite, `<= 0`
    /// or above [`MAX_ENTITY_TOLERANCE_MM`].
    pub fn absorb(&mut self, residual_mm: f64) -> bool {
        if !residual_mm.is_finite() || residual_mm <= 0.0 || residual_mm > MAX_ENTITY_TOLERANCE_MM {
            return false;
        }
        self.solid_tolerance_mm = self.solid_tolerance_mm.max(residual_mm);
        self.source = ToleranceSource::SewAbsorbed;
        true
    }

    /// Predicate: do two points coincide under this model?
    pub fn points_coincide(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        let d = Vector3::from(a) - Vector3::from(b);
        d.norm() <= self.decision_tolerance_mm()
    }

    /// Predicate: is `residual_mm` small enough for the two entities to be considered coincident?
    pub fn within(&self, residual_mm: f64) -> bool {
        residual_mm.is_finite() && residual_mm.abs() <= self.decision_tolerance_mm()
    }

    /// Predicate: does `edge_id` belong to `face_id` within `residual_mm`?
    ///
    /// The residual is compared against the **sum** of the two entities' tolerances: both ends may
    /// each be `tol` away from the ideal position, so the admissible distance between them is the
    /// sum, not the max (contract D20.2.5).
    pub fn edge_belongs_to_face(&self, edge_id: u32, face_id: u32, residual_mm: f64) -> bool {
        if !residual_mm.is_finite() {
            return false;
        }
        let admissible =
            self.entity_tolerance_mm(EntityKind::Edge, edge_id) + self.entity_tolerance_mm(EntityKind::Face, face_id);
        residual_mm.abs() <= admissible
    }

    /// Structural validation of the model (finite, positive, bounded values).
    pub fn validate(&self) -> Result<(), String> {
        let check = |label: &str, value: f64| -> Result<(), String> {
            if !value.is_finite() {
                return Err(format!("{label} tolerance must be finite, got {value}"));
            }
            if value <= 0.0 {
                return Err(format!("{label} tolerance must be > 0 mm, got {value}"));
            }
            if value > MAX_ENTITY_TOLERANCE_MM {
                return Err(format!(
                    "{label} tolerance {value} mm exceeds the maximum supported {MAX_ENTITY_TOLERANCE_MM} mm"
                ));
            }
            Ok(())
        };
        check("solid", self.solid_tolerance_mm)?;
        for (id, value) in &self.face_tolerances_mm {
            check(&format!("face {id}"), *value)?;
        }
        for (id, value) in &self.edge_tolerances_mm {
            check(&format!("edge {id}"), *value)?;
        }
        for (id, value) in &self.vertex_tolerances_mm {
            check(&format!("vertex {id}"), *value)?;
        }
        Ok(())
    }

    /// Flatten the model into one record per entity, in deterministic id order.
    pub fn entity_records(&self) -> Vec<EntityTolerance> {
        let mut out = Vec::with_capacity(
            1 + self.face_tolerances_mm.len() + self.edge_tolerances_mm.len() + self.vertex_tolerances_mm.len(),
        );
        out.push(EntityTolerance {
            kind: EntityKind::Solid,
            id: 0,
            tolerance_mm: self.solid_tolerance_mm,
        });
        for (id, value) in &self.face_tolerances_mm {
            out.push(EntityTolerance {
                kind: EntityKind::Face,
                id: *id,
                tolerance_mm: *value,
            });
        }
        for (id, value) in &self.edge_tolerances_mm {
            out.push(EntityTolerance {
                kind: EntityKind::Edge,
                id: *id,
                tolerance_mm: *value,
            });
        }
        for (id, value) in &self.vertex_tolerances_mm {
            out.push(EntityTolerance {
                kind: EntityKind::Vertex,
                id: *id,
                tolerance_mm: *value,
            });
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Contract projection (contract v3.7 D20.1 / D20.3)
// ---------------------------------------------------------------------------

fn entity_kind_to_contract(kind: EntityKind) -> aether_contracts::ToleranceEntityKind {
    match kind {
        EntityKind::Solid => aether_contracts::ToleranceEntityKind::Solid,
        EntityKind::Face => aether_contracts::ToleranceEntityKind::Face,
        EntityKind::Edge => aether_contracts::ToleranceEntityKind::Edge,
        EntityKind::Vertex => aether_contracts::ToleranceEntityKind::Vertex,
    }
}

fn source_to_contract(source: ToleranceSource) -> aether_contracts::ToleranceSourceContract {
    use aether_contracts::ToleranceSourceContract as C;
    match source {
        ToleranceSource::AnalyticExact => C::AnalyticExact,
        ToleranceSource::OcctDefault => C::OcctDefault,
        ToleranceSource::FacetChord => C::FacetChord,
        ToleranceSource::Declared => C::Declared,
        ToleranceSource::PropagatedBoolean => C::PropagatedBoolean,
        ToleranceSource::PreservedIsometry => C::PreservedIsometry,
        ToleranceSource::Scaled => C::Scaled,
        ToleranceSource::SewAbsorbed => C::SewAbsorbed,
    }
}

fn map_to_records(kind: EntityKind, values: &BTreeMap<u32, f64>) -> Vec<aether_contracts::EntityToleranceContract> {
    values
        .iter()
        .map(|(id, value)| aether_contracts::EntityToleranceContract {
            kind: entity_kind_to_contract(kind),
            id: *id,
            tolerance_mm: *value,
        })
        .collect()
}

impl ToleranceModel {
    /// Project the model into the frozen contract report (contract v3.7 D20.1).
    ///
    /// `stored_topological_tolerance_mm` is passed by the caller because only the caller has the
    /// B-Rep: it is the legacy `1e-7`-class record the STEP writer uses, reported separately from
    /// the decision tolerance (see the module documentation).
    pub fn to_contract(
        &self,
        stored_topological_tolerance_mm: Option<f64>,
    ) -> aether_contracts::ToleranceReportContract {
        aether_contracts::ToleranceReportContract {
            solid_tolerance_mm: self.solid_tolerance_mm,
            max_entity_tolerance_mm: self.max_entity_tolerance_mm(),
            tolerance_source: source_to_contract(self.source),
            rule: self.rule_statement(),
            face_tolerances: map_to_records(EntityKind::Face, &self.face_tolerances_mm),
            edge_tolerances: map_to_records(EntityKind::Edge, &self.edge_tolerances_mm),
            vertex_tolerances: map_to_records(EntityKind::Vertex, &self.vertex_tolerances_mm),
            stored_topological_tolerance_mm,
            note: None,
        }
    }

    /// One-line statement of where this model's body tolerance comes from.
    pub fn rule_statement(&self) -> String {
        match self.source {
            ToleranceSource::AnalyticExact => format!(
                "analytical closed form: {:.3e} mm (contract v3.7 D20.4)",
                self.solid_tolerance_mm
            ),
            ToleranceSource::OcctDefault => format!(
                "OCCT Precision::Confusion: {:.3e} mm (contract v3.7 D20.4)",
                self.solid_tolerance_mm
            ),
            ToleranceSource::FacetChord => format!(
                "faceted body: tolerance = chord deviation {:.6} mm (contract v3.7 D20.4)",
                self.solid_tolerance_mm
            ),
            ToleranceSource::Declared => format!("declared by the caller: {:.12e} mm", self.solid_tolerance_mm),
            ToleranceSource::PropagatedBoolean => format!(
                "boolean: max(base, tool) + {:.3e} = {:.12e} mm (contract v3.7 D20.2.1)",
                ANALYTIC_EXACT_TOL_MM, self.solid_tolerance_mm
            ),
            ToleranceSource::PreservedIsometry => format!(
                "rigid transform: preserved {:.12e} mm (contract v3.7 D20.2.2)",
                self.solid_tolerance_mm
            ),
            ToleranceSource::Scaled => format!(
                "scale: operand tolerance x factor = {:.12e} mm (contract v3.7 D20.2.3)",
                self.solid_tolerance_mm
            ),
            ToleranceSource::SewAbsorbed => format!(
                "sew: raised to the measured absorbed residual {:.12e} mm (contract v3.7 D20.2.4)",
                self.solid_tolerance_mm
            ),
        }
    }
}

impl SewReport {
    /// Project the report into the frozen contract form (contract v3.7 D20.3).
    pub fn to_contract(&self) -> aether_contracts::SewReportContract {
        use aether_contracts::SewStatusContract as C;
        aether_contracts::SewReportContract {
            target_tolerance_mm: self.target_tolerance_mm,
            gaps_found: self.gaps_found,
            gaps_absorbed: self.gaps_absorbed,
            gaps_remaining: self.gaps_remaining,
            max_residual_mm: self.max_residual_mm,
            vertices_merged: self.vertices_merged,
            status: match self.status {
                SewStatus::Sealed => C::Sealed,
                SewStatus::PartiallySealed => C::PartiallySealed,
                SewStatus::NotSealed => C::NotSealed,
            },
            warning: self.warning.clone(),
            accounting: if self.backend == "analytic" {
                "complete".to_string()
            } else {
                format!("unavailable: {} (backend {})", self.result_representation, self.backend)
            },
            backend: self.backend.clone(),
            result_representation: self.result_representation.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// Sewing / healing
// ---------------------------------------------------------------------------

/// What a [`GapRecord`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GapKind {
    /// Two open half-edges that look like the two sides of one seam.
    SeamGap,
    /// An open half-edge with no plausible partner anywhere within
    /// [`SEW_PLAUSIBLE_GAP_MM`]: an authored open boundary, not a gap.
    UnpairedBoundary,
}

impl GapKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SeamGap => "seam_gap",
            Self::UnpairedBoundary => "unpaired_boundary",
        }
    }
}

/// One measured seam gap: the two half-edges that would close it, and the residual between them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GapRecord {
    pub kind: GapKind,
    /// Start / end of the first half-edge, in millimetres.
    pub half_edge_a: [[f64; 3]; 2],
    /// Start / end of the mate (empty for [`GapKind::UnpairedBoundary`]).
    pub half_edge_b: [[f64; 3]; 2],
    /// `max(|a.start - b.end|, |a.end - b.start|)` (or the nearest-partner distance for an
    /// unpaired boundary), in millimetres.
    pub residual_mm: f64,
    /// Whether [`sew_solid`] absorbed this gap at its requested target tolerance.
    pub absorbed: bool,
}

/// Status of a sewing pass (contract v3.7 D20.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SewStatus {
    /// Every gap found was within the target tolerance and was absorbed.
    Sealed,
    /// Some gaps were absorbed and some were not; the body is **not** sealed.
    PartiallySealed,
    /// No gap was absorbable; the body is unchanged.
    NotSealed,
}

impl SewStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sealed => "sealed",
            Self::PartiallySealed => "partially_sealed",
            Self::NotSealed => "not_sealed",
        }
    }
}

/// Machine-checkable sewing report (contract v3.7 D20.3): what was asked, what was measured and
/// what was actually changed. Never reports a gap as absorbed unless the geometry was welded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SewReport {
    pub target_tolerance_mm: f64,
    pub gaps_found: usize,
    pub gaps_absorbed: usize,
    pub gaps_remaining: usize,
    /// Largest residual among the gaps that were **not** absorbed; `0.0` when all were.
    pub max_residual_mm: f64,
    pub vertices_merged: usize,
    pub status: SewStatus,
    pub gaps: Vec<GapRecord>,
    /// `Some(reason)` whenever `gaps_remaining > 0` (contract D4/D15: partial success carries a
    /// warning, it is never reported as a clean success).
    pub warning: Option<String>,
    /// Representation of what [`sew_solid`] returned, e.g. `triangle_mesh_weld`.
    pub result_representation: String,
    /// Which backend produced this report.
    pub backend: String,
}

impl SewReport {
    /// A report for a backend that can sew but cannot account for individual gaps (the OCCT bridge
    /// has no sewing diagnostics through `cadrum`). The accounting fields are then explicitly
    /// unavailable, never zero-filled.
    pub fn accounting_unavailable(backend: &str, target_tolerance_mm: f64, reason: &str, sealed: bool) -> Self {
        Self {
            target_tolerance_mm,
            gaps_found: 0,
            gaps_absorbed: 0,
            gaps_remaining: 0,
            max_residual_mm: 0.0,
            vertices_merged: 0,
            status: if sealed {
                SewStatus::Sealed
            } else {
                SewStatus::NotSealed
            },
            gaps: Vec::new(),
            warning: if sealed {
                None
            } else {
                Some(format!(
                    "sewing failed at target tolerance {target_tolerance_mm} mm: {reason}"
                ))
            },
            result_representation: format!("per-gap accounting unavailable: {reason}"),
            backend: backend.to_string(),
        }
    }
}

/// One open (1 half-edge) boundary of a triangle body.
#[derive(Debug, Clone, Copy)]
struct OpenHalfEdge {
    start_vertex: usize,
    end_vertex: usize,
    start: [f64; 3],
    end: [f64; 3],
}

impl OpenHalfEdge {
    fn reversed_residual(&self, other: &Self) -> f64 {
        let a = Vector3::from(self.start) - Vector3::from(other.end);
        let b = Vector3::from(self.end) - Vector3::from(other.start);
        a.norm().max(b.norm())
    }

    fn direct_residual(&self, other: &Self) -> f64 {
        let a = Vector3::from(self.start) - Vector3::from(other.start);
        let b = Vector3::from(self.end) - Vector3::from(other.end);
        a.norm().max(b.norm())
    }
}

fn open_half_edges(solid: &BRepSolid) -> Vec<OpenHalfEdge> {
    diagnose_triangle_mesh_open_edges(solid)
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == "boundary")
        .map(|diagnostic| OpenHalfEdge {
            start_vertex: diagnostic.start_vertex,
            end_vertex: diagnostic.end_vertex,
            start: diagnostic.start,
            end: diagnostic.end,
        })
        .collect()
}

/// One matched seam pair: indices into the open-half-edge list returned by [`pair_gaps`].
#[derive(Debug, Clone, Copy)]
struct SeamMatch {
    a: usize,
    b: usize,
    /// `true` when the mate closes the gap in the *reversed* direction (`a.start` joins `b.end`),
    /// which is the orientation a closed manifold requires for two half-edges on one edge.
    reversed: bool,
}

/// The measurement result of [`pair_gaps`]: the raw open half-edges, the gap records, and — for the
/// seam-gap records — the indices of the two half-edges that were paired, so [`sew_solid`] can weld
/// exactly the pairs it measured instead of re-matching them by coordinate equality.
fn pair_gaps(solid: &BRepSolid) -> (Vec<OpenHalfEdge>, Vec<GapRecord>, Vec<Option<SeamMatch>>) {
    let edges = open_half_edges(solid);
    if edges.is_empty() {
        return (edges, Vec::new(), Vec::new());
    }

    // Candidate pairs (i, j) with i < j, cheapest first. A seam is two half-edges that run in
    // opposite directions along nearly the same segment, so the cost is the reversed-endpoint
    // residual. Pairs whose vertex ids are directly connected by a triangle edge are excluded:
    // those are two consecutive edges of the *same* rim, not two sides of a seam.
    let mut connected: BTreeSet<(usize, usize)> = BTreeSet::new();
    for face in &solid.faces {
        for tri in &face.triangles {
            for k in 0..3 {
                let a = tri[k];
                let b = tri[(k + 1) % 3];
                if a == b {
                    continue;
                }
                let key = if a < b { (a, b) } else { (b, a) };
                connected.insert(key);
            }
        }
    }

    let mut candidates: Vec<(f64, usize, usize)> = Vec::new();
    for i in 0..edges.len() {
        for j in (i + 1)..edges.len() {
            // Two half-edges that share a vertex are two consecutive edges of one rim, not two sides
            // of a seam.
            let shared = edges[i].start_vertex == edges[j].start_vertex
                || edges[i].start_vertex == edges[j].end_vertex
                || edges[i].end_vertex == edges[j].start_vertex
                || edges[i].end_vertex == edges[j].end_vertex;
            if shared {
                continue;
            }
            let reversed = edges[i].reversed_residual(&edges[j]);
            let direct = edges[i].direct_residual(&edges[j]);
            let cost = reversed.min(direct);
            if cost <= SEW_PLAUSIBLE_GAP_MM {
                candidates.push((cost, i, j));
            }
        }
    }
    candidates.sort_by(|left, right| left.0.partial_cmp(&right.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut used = vec![false; edges.len()];
    let mut best_partner: Vec<Option<f64>> = vec![None; edges.len()];
    for &(cost, i, j) in &candidates {
        best_partner[i] = Some(best_partner[i].map_or(cost, |current| current.min(cost)));
        best_partner[j] = Some(best_partner[j].map_or(cost, |current| current.min(cost)));
    }
    let mut gaps: Vec<GapRecord> = Vec::new();
    let mut matches: Vec<Option<SeamMatch>> = Vec::new();
    for &(cost, i, j) in &candidates {
        if used[i] || used[j] {
            continue;
        }
        used[i] = true;
        used[j] = true;
        let reversed = edges[i].reversed_residual(&edges[j]) <= edges[i].direct_residual(&edges[j]);
        gaps.push(GapRecord {
            kind: GapKind::SeamGap,
            half_edge_a: [edges[i].start, edges[i].end],
            half_edge_b: [edges[j].start, edges[j].end],
            residual_mm: cost,
            absorbed: false,
        });
        matches.push(Some(SeamMatch { a: i, b: j, reversed }));
    }
    for (index, edge) in edges.iter().enumerate() {
        if used[index] {
            continue;
        }
        gaps.push(GapRecord {
            kind: GapKind::UnpairedBoundary,
            half_edge_a: [edge.start, edge.end],
            half_edge_b: [[0.0; 3]; 2],
            residual_mm: best_partner[index].unwrap_or(f64::INFINITY),
            absorbed: false,
        });
        matches.push(None);
    }
    (edges, gaps, matches)
}

/// Enumerate the seam gaps of a triangled solid without changing anything.
///
/// This is the measurement half of [`sew_solid`]: it pairs every open half-edge with the mate that
/// would close it, and returns the measured residual of each pair. Unpairable open half-edges are
/// reported as [`GapKind::UnpairedBoundary`] so a genuinely open shell is never mistaken for a
/// sewable gap.
pub fn find_gaps(solid: &BRepSolid) -> Vec<GapRecord> {
    pair_gaps(solid).1
}

/// Merge the listed coincident vertices into one vertex per group (average position) and return the
/// remapped vertex array plus a per-vertex permutation table.
fn merge_vertex_groups(
    vertices: &[[f64; 3]],
    pairs: &[(usize, usize)],
) -> (Vec<[f64; 3]>, HashMap<usize, usize>, usize) {
    // Union-find over the vertices involved in absorbed gaps only.
    let mut parent: HashMap<usize, usize> = HashMap::new();
    fn find(parent: &mut HashMap<usize, usize>, x: usize) -> usize {
        let mut root = x;
        while let Some(&next) = parent.get(&root) {
            if next == root {
                break;
            }
            root = next;
        }
        let mut cur = x;
        while let Some(&next) = parent.get(&cur) {
            if next == root {
                break;
            }
            parent.insert(cur, root);
            cur = next;
        }
        root
    }
    for &(a, b) in pairs {
        parent.entry(a).or_insert(a);
        parent.entry(b).or_insert(b);
        let ra = find(&mut parent, a);
        let rb = find(&mut parent, b);
        if ra != rb {
            // deterministic: smaller index is the root
            let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
            parent.insert(hi, lo);
        }
    }
    // Roots in deterministic order; merged coordinates are the mean of the group.
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let members: Vec<usize> = parent.keys().copied().collect();
    for member in members {
        let root = find(&mut parent, member);
        groups.entry(root).or_default().push(member);
    }
    let mut remap: HashMap<usize, usize> = HashMap::new();
    let mut out: Vec<[f64; 3]> = Vec::with_capacity(vertices.len());
    for (index, vertex) in vertices.iter().enumerate() {
        remap.insert(index, index);
        out.push(*vertex);
    }
    let mut merged = 0usize;
    for (root, members) in &groups {
        if members.len() < 2 {
            continue;
        }
        let mut acc = Vector3::from([0.0; 3]);
        for member in members {
            acc += Vector3::from(vertices[*member]);
        }
        acc /= members.len() as f64;
        out[*root] = acc.into();
        for member in members {
            if member != root {
                remap.insert(*member, *root);
                merged += 1;
            }
        }
    }
    (out, remap, merged)
}

/// Rebuild a `BRepSolid` from a remapped vertex array and the same triangle soup.
///
/// Deliberately does **not** re-use [`build_brep_solid_from_polys`]: that helper welds any two
/// vertices within `1e-4 mm`, which would silently close gaps a sewing pass at a tighter target
/// just reported as remaining (a silent fix — exactly what contract D4/D15 forbid). This rebuild
/// only applies the merges that were explicitly absorbed.
fn rebuild_solid_from_faces(name: &str, vertices: Vec<[f64; 3]>, faces: Vec<BRepFace>) -> BRepSolid {
    let mut clean_faces: Vec<BRepFace> = Vec::with_capacity(faces.len());
    for mut face in faces {
        let mut tris: Vec<[usize; 3]> = Vec::with_capacity(face.triangles.len());
        for tri in &face.triangles {
            let (a, b, c) = (tri[0], tri[1], tri[2]);
            if a >= vertices.len() || b >= vertices.len() || c >= vertices.len() {
                continue;
            }
            if a == b || b == c || a == c {
                continue;
            }
            // Reject zero-area triangles produced by the merge.
            let p0 = Vector3::from(vertices[a]);
            let p1 = Vector3::from(vertices[b]);
            let p2 = Vector3::from(vertices[c]);
            if (p1 - p0).cross(&(p2 - p0)).norm_squared() < 1e-20 {
                continue;
            }
            tris.push([a, b, c]);
        }
        if tris.is_empty() {
            continue;
        }
        face.triangles = tris;
        clean_faces.push(face);
    }

    let mut edges: Vec<BRepEdge> = Vec::new();
    let mut edge_id = 0u32;
    let mut adjacency: BTreeMap<(usize, usize), Vec<(u32, Vector3<f64>, bool)>> = BTreeMap::new();
    for face in &clean_faces {
        let normal = Vector3::from(face.normal);
        for tri in &face.triangles {
            for k in 0..3 {
                let a = tri[k];
                let b = tri[(k + 1) % 3];
                if a == b {
                    continue;
                }
                let key = if a < b { (a, b) } else { (b, a) };
                adjacency.entry(key).or_default().push((face.face_id, normal, a < b));
            }
        }
    }
    for ((a, b), occurrences) in &adjacency {
        let pa = Vector3::from(vertices[*a]);
        let pb = Vector3::from(vertices[*b]);
        let diff = pb - pa;
        let length = diff.norm();
        if length < 1e-9 {
            continue;
        }
        let tangent = diff / length;
        let face_ids: Vec<u32> = occurrences.iter().map(|(id, _, _)| *id).collect();
        let distinct: Vec<(u32, Vector3<f64>, bool)> = occurrences.clone();
        let (dihedral_deg, convexity) = if distinct.len() >= 2 && distinct[0].0 != distinct[1].0 {
            let n1 = distinct[0].1;
            let n2 = distinct[1].1;
            // The edge direction as traversed by the first owning face, so `n1 x t` points into
            // face 1's material side (same convention `build_brep_solid_from_polys` uses).
            let t = if distinct[0].2 { tangent } else { -tangent };
            let inward = n1.cross(&t);
            let bend = n1.dot(&n2).clamp(-1.0, 1.0).acos().to_degrees();
            let dihedral = if n2.dot(&inward) < 0.0 {
                180.0 + bend
            } else {
                180.0 - bend
            };
            let convexity = if dihedral > 180.5 {
                EdgeConvexityTag::Convex
            } else if dihedral < 179.5 {
                EdgeConvexityTag::Concave
            } else {
                EdgeConvexityTag::SmoothTangent
            };
            (dihedral, convexity)
        } else {
            (180.0, EdgeConvexityTag::SmoothTangent)
        };
        edges.push(BRepEdge {
            edge_id,
            start: vertices[*a],
            end: vertices[*b],
            midpoint: [(pa.x + pb.x) * 0.5, (pa.y + pb.y) * 0.5, (pa.z + pb.z) * 0.5],
            tangent: [tangent.x, tangent.y, tangent.z],
            length_mm: length,
            dihedral_angle_deg: dihedral_deg,
            convexity,
            adjacent_face_ids: face_ids,
        });
        edge_id += 1;
    }

    let (volume, area, com, bmin, bmax) = compute_mass_properties(&vertices, &clean_faces);
    let (boundary, non_manifold, misoriented) = validate_triangle_mesh_manifold(&clean_faces);
    let is_watertight =
        boundary == 0 && non_manifold == 0 && misoriented == 0 && !clean_faces.is_empty() && volume > 0.0;
    BRepSolid {
        name: name.to_string(),
        vertices,
        faces: clean_faces,
        edges,
        exact_brep: None,
        volume_mm3: volume,
        surface_area_mm2: area,
        center_of_mass: com,
        bbox_min: bmin,
        bbox_max: bmax,
        is_watertight,
    }
}

/// Sew `solid` at `target_tolerance_mm` and report exactly what happened (contract v3.7 D20.3).
///
/// * every seam gap with `residual <= target` is welded (the two coincident vertices are replaced
///   by their mean position), counted in `gaps_absorbed` and its **measured** residual raises the
///   returned model's body tolerance ([`ToleranceModel::absorb`]);
/// * every gap with a larger residual stays open, is counted in `gaps_remaining`, sets
///   `max_residual_mm` and forces a `warning` + `status != Sealed`;
/// * an open half-edge with no plausible partner at all is reported as
///   [`GapKind::UnpairedBoundary`] and is never counted as an absorbed gap.
///
/// # Errors
///
/// `target_tolerance_mm` must be finite, `> 0` and `<= MAX_ENTITY_TOLERANCE_MM`; the solid must be
/// non-empty and geometrically valid enough to weld (finite coordinates).
pub fn sew_solid(
    solid: &BRepSolid,
    target_tolerance_mm: f64,
) -> Result<(BRepSolid, SewReport, ToleranceModel), String> {
    if !target_tolerance_mm.is_finite() || target_tolerance_mm <= 0.0 {
        return Err(format!(
            "sew target tolerance must be finite and > 0 mm, got {target_tolerance_mm}"
        ));
    }
    if target_tolerance_mm > MAX_ENTITY_TOLERANCE_MM {
        return Err(format!(
            "sew target tolerance {target_tolerance_mm} mm exceeds the maximum supported {MAX_ENTITY_TOLERANCE_MM} mm"
        ));
    }
    if solid.faces.is_empty() {
        return Err("sew: the solid has no faces; there is nothing to sew".into());
    }

    let (open, mut gaps, matches) = pair_gaps(solid);
    for gap in &mut gaps {
        if gap.kind == GapKind::SeamGap && gap.residual_mm <= target_tolerance_mm {
            gap.absorbed = true;
        }
    }
    let found = gaps.iter().filter(|g| g.kind == GapKind::SeamGap).count();
    let absorbed: Vec<&GapRecord> = gaps.iter().filter(|g| g.absorbed).collect();
    let remaining: Vec<&GapRecord> = gaps
        .iter()
        .filter(|g| g.kind == GapKind::SeamGap && !g.absorbed)
        .collect();
    let max_residual = remaining.iter().map(|g| g.residual_mm).fold(0.0_f64, f64::max);

    let mut model = ToleranceModel::for_solid(solid);
    if absorbed.is_empty() {
        // Nothing was changed, so nothing may be claimed: the body is returned untouched.
        let status = if found == 0 {
            SewStatus::Sealed
        } else {
            SewStatus::NotSealed
        };
        let warning = if found == 0 {
            None
        } else {
            Some(format!(
                "sew left {} of {found} seam gap(s) open at target tolerance {target_tolerance_mm} mm; \
                 largest residual {:.9e} mm (geometry unchanged, exact B-Rep kept)",
                remaining.len(),
                max_residual
            ))
        };
        let report = SewReport {
            target_tolerance_mm,
            gaps_found: found,
            gaps_absorbed: 0,
            gaps_remaining: remaining.len(),
            max_residual_mm: max_residual,
            vertices_merged: 0,
            status,
            gaps,
            warning,
            result_representation: "unchanged_input".into(),
            backend: "analytic".into(),
        };
        return Ok((solid.clone(), report, model));
    }

    // Weld exactly the pairs that were measured and accepted: half-edge A's start joins B's end
    // when the mate closes the gap in the reversed direction, and A's end joins B's start.
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (gap, matched) in gaps.iter().zip(matches.iter()) {
        if !gap.absorbed {
            continue;
        }
        let Some(SeamMatch { a, b, reversed }) = *matched else {
            continue;
        };
        let (half_a, half_b) = (open[a], open[b]);
        if reversed {
            pairs.push((half_a.start_vertex, half_b.end_vertex));
            pairs.push((half_a.end_vertex, half_b.start_vertex));
        } else {
            pairs.push((half_a.start_vertex, half_b.start_vertex));
            pairs.push((half_a.end_vertex, half_b.end_vertex));
        }
    }

    let (merged_vertices, remap, merged_count) = merge_vertex_groups(&solid.vertices, &pairs);
    let mut remapped_faces: Vec<BRepFace> = solid.faces.clone();
    for face in &mut remapped_faces {
        for tri in &mut face.triangles {
            for index in tri.iter_mut() {
                if let Some(new) = remap.get(index) {
                    *index = *new;
                }
            }
        }
    }
    let rebuilt = rebuild_solid_from_faces(&format!("{}-sewn", solid.name), merged_vertices, remapped_faces);

    // The absorbed residuals raise the body tolerance to what was *measured*, not to the target.
    for gap in gaps.iter().filter(|g| g.absorbed) {
        model.absorb(gap.residual_mm);
    }
    model.face_tolerances_mm.clear();
    model.edge_tolerances_mm.clear();
    model.vertex_tolerances_mm.clear();
    let status = if remaining.is_empty() {
        SewStatus::Sealed
    } else {
        SewStatus::PartiallySealed
    };
    let warning = if remaining.is_empty() {
        None
    } else {
        Some(format!(
            "sew absorbed {} of {found} seam gap(s) at target tolerance {target_tolerance_mm} mm but left {} open; \
             largest residual {:.9e} mm (status {})",
            absorbed.len(),
            remaining.len(),
            max_residual,
            status.as_str()
        ))
    };
    let report = SewReport {
        target_tolerance_mm,
        gaps_found: found,
        gaps_absorbed: absorbed.len(),
        gaps_remaining: remaining.len(),
        max_residual_mm: max_residual,
        vertices_merged: merged_count,
        status,
        gaps,
        warning,
        result_representation: "triangle_mesh_weld (exact B-Rep not re-coalesced after welding)".into(),
        backend: "analytic".into(),
    };
    Ok((rebuilt, report, model))
}

/// Alias for [`sew_solid`] with the healing intent: weld what is within the target tolerance and
/// report the rest. Kept as a separate name because the two are separate product channels (a
/// `sew` request must not silently become a `heal` that also rewrites tolerances).
pub fn heal_solid(
    solid: &BRepSolid,
    target_tolerance_mm: f64,
) -> Result<(BRepSolid, SewReport, ToleranceModel), String> {
    sew_solid(solid, target_tolerance_mm)
}

// ---------------------------------------------------------------------------
// Tolerance-parameterised boolean
// ---------------------------------------------------------------------------

/// What a tolerance-parameterised boolean decided and produced (contract v3.7 D20.2.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TolerantBooleanReport {
    /// The decision tolerance the operation ran at (`max` of both operands' models).
    pub decision_tolerance_mm: f64,
    /// `true` when the tool was indistinguishable from the base at that tolerance and the base was
    /// returned unchanged (a tolerance-relative no-op).
    pub duplicate_operand: bool,
    /// Largest bounding-box component difference between the operands, in millimetres — the number
    /// the duplicate decision was made on.
    pub operand_bbox_delta_mm: f64,
    /// Absolute volume difference between the operands, in mm³.
    pub operand_volume_delta_mm3: f64,
    /// Model of the base operand.
    pub base_model: ToleranceModel,
    /// Model of the tool operand.
    pub tool_model: ToleranceModel,
    /// Model of the result ([`ToleranceModel::propagate_boolean`]).
    pub result_model: ToleranceModel,
    /// One-line statement of the rule that was applied.
    pub rule: String,
    /// How many stored `TopoVertex` / `TopoEdge` tolerance fields of the result's exact B-Rep were
    /// raised to the propagated value (0 when the result carries no exact B-Rep).
    pub stored_entities_updated: usize,
    /// Present whenever the operation did something the caller has to know about (a tolerance
    /// no-op, or a coarse operand that widened the result's tolerance).
    pub warning: Option<String>,
}

fn bbox_delta(a: &BRepSolid, b: &BRepSolid) -> f64 {
    let mut worst = 0.0_f64;
    for axis in 0..3 {
        worst = worst.max((a.bbox_min[axis] - b.bbox_min[axis]).abs());
        worst = worst.max((a.bbox_max[axis] - b.bbox_max[axis]).abs());
    }
    worst
}

/// A boolean that takes the operands' declared tolerances seriously (contract v3.7 D20.2).
///
/// Unlike [`crate::brep::boolean_brep`] — the exact-path boolean, which is left byte-for-byte
/// untouched — this entry point
///
/// 1. combines the operand models with [`ToleranceModel::propagate_boolean`] (documented
///    `max + 1e-9` rule) and returns the result model in the report;
/// 2. answers the *coincidence* question at the combined decision tolerance: when the two operands
///    are the same body within that tolerance, a **union** returns the base unchanged and says so
///    (`duplicate_operand = true`, with the measured bounding-box and volume deltas). This is the
///    documented meaning of a tolerance-relative union: within the declared accuracy the two
///    operands are the same part, so the result is the base *as declared*. It is never applied to
///    subtract/intersect (there a coincident tool is a modelling error, reported by the exact path);
/// 3. otherwise runs the exact boolean and attaches the propagated model.
///
/// This is an explicitly tolerance-relative operation, opt-in; it is not the default path.
pub fn boolean_with_tolerance(
    base: &BRepSolid,
    tool: &BRepSolid,
    op: ConstructiveOpKind,
    feature_tag: &str,
    base_model: &ToleranceModel,
    tool_model: &ToleranceModel,
) -> Result<(BRepSolid, TolerantBooleanReport), String> {
    base_model.validate()?;
    tool_model.validate()?;
    let decision = base_model
        .decision_tolerance_mm()
        .max(tool_model.decision_tolerance_mm());
    let result_model = ToleranceModel::propagate_boolean(base_model, tool_model);
    let bbox = bbox_delta(base, tool);
    let volume_delta = (base.volume_mm3 - tool.volume_mm3).abs();
    // A volume difference consistent with a bbox offset of at most `decision` is
    // `decision * surface_area`; anything larger is a real geometry difference.
    let volume_budget = decision * base.surface_area_mm2.max(1.0);
    let duplicate = bbox <= decision && volume_delta <= volume_budget;
    let mut report = TolerantBooleanReport {
        decision_tolerance_mm: decision,
        duplicate_operand: false,
        operand_bbox_delta_mm: bbox,
        operand_volume_delta_mm3: volume_delta,
        base_model: base_model.clone(),
        tool_model: tool_model.clone(),
        result_model: result_model.clone(),
        rule: format!(
            "result = max(base={:.12e}, tool={:.12e}) + {:.3e} = {:.12e} mm (contract D20.2.1)",
            base_model.decision_tolerance_mm(),
            tool_model.decision_tolerance_mm(),
            ANALYTIC_EXACT_TOL_MM,
            result_model.solid_tolerance_mm
        ),
        stored_entities_updated: 0,
        warning: None,
    };
    if duplicate && op == ConstructiveOpKind::BooleanUnion {
        report.duplicate_operand = true;
        report.warning = Some(format!(
            "tolerance-relative union: the tool is the base within the decision tolerance {decision:.3e} mm \
             (bbox delta {bbox:.3e} mm, volume delta {volume_delta:.3e} mm^3); the base was returned unchanged"
        ));
        let mut unchanged = base.clone();
        unchanged.name = format!("{}-{}", base.name, feature_tag);
        return Ok((unchanged, report));
    }
    if duplicate {
        report.duplicate_operand = true;
        report.warning = Some(format!(
            "operands are coincident within {decision:.3e} mm (bbox delta {bbox:.3e} mm); the exact boolean was \
             still performed because {} is not a union",
            match op {
                ConstructiveOpKind::BooleanSubtract => "subtract",
                ConstructiveOpKind::BooleanIntersect => "intersect",
                _ => "this operation",
            }
        ));
    }
    let (mut result, _ghost) = crate::brep::boolean_brep(base, tool, op, feature_tag)?;
    // Make the propagation visible in the geometry record, not only in this report: every stored
    // vertex / edge tolerance of the result is raised to the propagated value. A downstream STEP
    // writer or a caller inspecting the B-Rep then sees the inherited accuracy.
    let mut stored_entities_updated = 0usize;
    if let Some(exact) = result.exact_brep.as_mut() {
        for vertex in exact.vertices.values_mut() {
            if vertex.tolerance < result_model.solid_tolerance_mm {
                vertex.tolerance = result_model.solid_tolerance_mm;
                stored_entities_updated += 1;
            }
        }
        for edge in exact.edges.values_mut() {
            if edge.tolerance < result_model.solid_tolerance_mm {
                edge.tolerance = result_model.solid_tolerance_mm;
                stored_entities_updated += 1;
            }
        }
    }
    report.stored_entities_updated = stored_entities_updated;
    if result_model.solid_tolerance_mm > decision && report.warning.is_none() {
        // Always true by construction (the rule adds one round-off step); kept explicit so a future
        // rule change cannot silently drop the accumulation.
        report.warning = Some(format!(
            "result tolerance widened to {:.12e} mm (was max operand {:.12e} mm)",
            result_model.solid_tolerance_mm, decision
        ));
    }
    Ok((result, report))
}

/// Write a [`ToleranceModel`] into the exact B-Rep's stored `TopoVertex` / `TopoEdge` tolerance
/// fields, so a downstream STEP writer or a caller inspecting the B-Rep sees the propagated value.
///
/// Only touches entities the model has an explicit value for; the legacy [`LEGACY_TOPO_TOL_MM`]
/// record of everything else is left alone. Returns the number of fields updated.
pub fn apply_model_to_exact_brep(exact: &mut ExactManifoldSolidBRep, model: &ToleranceModel) -> usize {
    let mut updated = 0usize;
    for (id, vertex) in exact.vertices.iter_mut() {
        if let Some(value) = model.vertex_tolerances_mm.get(id) {
            if *value != vertex.tolerance {
                vertex.tolerance = *value;
                updated += 1;
            }
        }
    }
    for (id, edge) in exact.edges.iter_mut() {
        if let Some(value) = model.edge_tolerances_mm.get(id) {
            if *value != edge.tolerance {
                edge.tolerance = *value;
                updated += 1;
            }
        }
    }
    updated
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep::{make_box_brep, validate_triangle_mesh_manifold};

    fn box_100_80_50() -> BRepSolid {
        make_box_brep(100.0, 80.0, 50.0, "wp_k9_unit")
    }

    /// Build a 100x80x50 box split at z = 25 into two slabs separated by `gap_mm`.
    ///
    /// The lower slab keeps its z = 0 cap and is open at its top rim; the upper slab is open at its
    /// bottom rim and keeps its top cap. That is exactly two open rims facing each other across a
    /// `gap_mm` gap: four seam edges, one per side of the rectangle.
    fn seam_box_fixture(gap_mm: f64) -> BRepSolid {
        let lower = clipped_box(0.0, 25.0, true, false, "lower");
        let upper = clipped_box(25.0 + gap_mm, 50.0 + gap_mm, false, true, "upper");
        combine_face_soups("split_box", vec![lower, upper])
    }

    /// A body with three independent seams of different residuals: `gap_a` between slabs 0/1 and
    /// 1/2, `gap_b` between slabs 2/3.
    fn two_gap_fixture(gap_a: f64, gap_b: f64) -> BRepSolid {
        let p0 = clipped_box(0.0, 12.5, true, false, "p0");
        let p1 = clipped_box(12.5 + gap_a, 25.0, true, true, "p1");
        let p2 = clipped_box(25.0 + gap_a, 37.5, true, true, "p2");
        let p3 = clipped_box(37.5 + gap_b, 50.0 + gap_b, false, true, "p3");
        combine_face_soups("two_gap_box", vec![p0, p1, p2, p3])
    }

    fn combine_face_soups(name: &str, parts: Vec<BRepSolid>) -> BRepSolid {
        let mut vertices: Vec<[f64; 3]> = Vec::new();
        let mut faces: Vec<BRepFace> = Vec::new();
        let mut vertex_base = 0usize;
        let mut face_id = 1u32;
        for part in parts {
            vertices.extend(part.vertices.iter().copied());
            for mut face in part.faces {
                face.face_id = face_id;
                face_id += 1;
                for tri in &mut face.triangles {
                    for index in tri.iter_mut() {
                        *index += vertex_base;
                    }
                }
                faces.push(face);
            }
            vertex_base = vertices.len();
        }
        for vertex in &mut vertices {
            for value in vertex.iter_mut() {
                *value = (*value * 1e6).round() / 1e6;
            }
        }
        rebuild_solid_from_faces(name, vertices, faces)
    }

    /// A 100x80 box slab spanning `z in [z0, z1]`; `open_top` / `open_bottom` drop the corresponding
    /// z cap so that rim is an open boundary.
    fn clipped_box(z0: f64, z1: f64, open_top: bool, open_bottom: bool, tag: &str) -> BRepSolid {
        let full = make_box_brep(100.0, 80.0, 50.0, tag);
        let mut vertices = full.vertices.clone();
        for vertex in &mut vertices {
            let t = vertex[2] / 50.0;
            vertex[2] = z0 + (z1 - z0) * t;
        }
        let mut faces: Vec<BRepFace> = full.faces.clone();
        faces.retain(|face| match &face.surface {
            crate::brep::AnalyticalSurface::Plane { normal, .. } => {
                if normal[2] > 0.5 {
                    !open_top
                } else if normal[2] < -0.5 {
                    !open_bottom
                } else {
                    true
                }
            }
            _ => true,
        });
        rebuild_solid_from_faces(tag, vertices, faces)
    }

    #[test]
    fn face_soup_fixtures_are_open_exactly_at_the_seams() {
        let solid = seam_box_fixture(5e-5);
        let (boundary, non_manifold, misoriented) = validate_triangle_mesh_manifold(&solid.faces);
        assert_eq!((non_manifold, misoriented), (0, 0));
        assert_eq!(boundary, 8, "two open rims of four edges each");
        assert!(!solid.is_watertight);
        assert!(solid.volume_mm3 > 0.0);
        // A whole closed box has no gaps at all: sewing must not invent any.
        assert!(find_gaps(&box_100_80_50()).is_empty());
    }

    #[test]
    fn default_tolerances_are_the_documented_values() {
        assert_eq!(ANALYTIC_EXACT_TOL_MM, 1e-9);
        assert_eq!(OCCT_CONFUSION_TOL_MM, 1e-7);
        assert_eq!(FACET_CHORD_TOL_MM, 0.05);
        assert_eq!(LEGACY_TOPO_TOL_MM, 1e-7);
        let analytic = ToleranceModel::analytic_default();
        assert_eq!(analytic.solid_tolerance_mm, 1e-9);
        assert_eq!(analytic.source, ToleranceSource::AnalyticExact);
        assert_eq!(analytic.decision_tolerance_mm(), 1e-9);
        let occt = ToleranceModel::occt_default();
        assert_eq!(occt.decision_tolerance_mm(), 1e-7);
        assert_eq!(occt.source, ToleranceSource::OcctDefault);
        assert_eq!(ToleranceModel::facet_default().decision_tolerance_mm(), 0.05);
        analytic.validate().unwrap();
        occt.validate().unwrap();
    }

    #[test]
    fn per_entity_tolerances_override_the_body_value() {
        let mut model = ToleranceModel::analytic_default();
        assert_eq!(model.entity_tolerance_mm(EntityKind::Edge, 3), 1e-9);
        model = model.with_entity_tolerance(EntityKind::Edge, 3, 2.5e-5);
        model = model.with_entity_tolerance(EntityKind::Face, 1, 4e-6);
        assert_eq!(model.entity_tolerance_mm(EntityKind::Edge, 3), 2.5e-5);
        assert_eq!(model.entity_tolerance_mm(EntityKind::Face, 1), 4e-6);
        assert_eq!(model.entity_tolerance_mm(EntityKind::Face, 2), 1e-9);
        assert_eq!(model.max_entity_tolerance_mm(), 2.5e-5);
        assert_eq!(model.decision_tolerance_mm(), 2.5e-5);
        // A per-entity override must not leak into an unrelated id.
        assert_eq!(model.entity_tolerance_mm(EntityKind::Vertex, 3), 1e-9);
    }

    #[test]
    fn invalid_models_are_rejected_not_clamped() {
        let mut model = ToleranceModel::uniform(0.0, ToleranceSource::Declared);
        assert!(model.validate().is_err());
        model.solid_tolerance_mm = f64::NAN;
        assert!(model.validate().is_err());
        model = ToleranceModel::uniform(2.0, ToleranceSource::Declared);
        assert!(model.validate().is_err());
        model = ToleranceModel::analytic_default().with_entity_tolerance(EntityKind::Edge, 0, -3.0);
        assert!(model.validate().is_err());
        // Scaling by a non-positive factor is a caller error, never a silent identity.
        assert!(ToleranceModel::analytic_default().after_scale(0.0).is_err());
        assert!(ToleranceModel::analytic_default().after_scale(-2.0).is_err());
        assert!(ToleranceModel::analytic_default().after_scale(f64::INFINITY).is_err());
    }

    #[test]
    fn sew_absorbs_gaps_within_target_and_reports_tolerance() {
        // A 100x80x50 box split at z = 25 into two halves with the upper half lifted by 5e-5 mm:
        // the seam is a real, measurable 5e-5 mm gap.
        let solid = seam_box_fixture(5e-5);
        let before = find_gaps(&solid);
        let seams: Vec<&GapRecord> = before.iter().filter(|g| g.kind == GapKind::SeamGap).collect();
        assert_eq!(seams.len(), 4, "the split box rim has four gap edges: {before:#?}");
        let measured = seams.iter().map(|g| g.residual_mm).fold(0.0f64, f64::max);
        assert!(
            (measured - 5e-5).abs() < 1e-12,
            "measured seam residual must be the authored 5e-5 mm, got {measured:.3e}"
        );

        let (sewn, report, model) = sew_solid(&solid, 1e-4).expect("sewing at 1e-4 mm must succeed");
        assert_eq!(report.gaps_found, 4);
        assert_eq!(report.gaps_absorbed, 4);
        assert_eq!(report.gaps_remaining, 0);
        assert_eq!(report.max_residual_mm, 0.0);
        assert_eq!(report.status, SewStatus::Sealed);
        assert!(report.warning.is_none());
        // Four seam edges share their eight endpoints pairwise: the four lower corners are welded to
        // the four upper ones, so four vertices disappear from the body.
        assert_eq!(
            report.vertices_merged, 4,
            "four corners welded into the four opposite corners"
        );
        // The absorbed tolerance is the *measured* residual, not the requested target.
        assert!(
            (model.solid_tolerance_mm - 5e-5).abs() < 1e-12,
            "absorbed tolerance must be the measured 5e-5 mm, not the 1e-4 mm target, got {:.6e}",
            model.solid_tolerance_mm
        );
        assert_eq!(model.source, ToleranceSource::SewAbsorbed);
        // Welding the seam makes the body a closed 2-manifold box again.
        let (boundary, non_manifold, misoriented) = validate_triangle_mesh_manifold(&sewn.faces);
        assert_eq!((boundary, non_manifold, misoriented), (0, 0, 0));
        assert!(sewn.is_watertight, "the sewn box must be watertight");
        // The upper slab was authored 5e-5 mm above the lower one, so the welded body is a
        // 100 x 80 x (50 + 5e-5) box: 400000 + 100*80*5e-5 = 400000.4 mm^3.
        let expected = 400_000.0 + 100.0 * 80.0 * 5e-5;
        assert!(
            (sewn.volume_mm3 - expected).abs() < 1e-3,
            "sewn volume {} mm^3 must be {expected} (the authored gap is absorbed, not deleted)",
            sewn.volume_mm3
        );
    }

    #[test]
    fn sew_refuses_to_absorb_gaps_above_target_and_says_so() {
        // Same geometry, 100x tighter target: nothing may be absorbed, and the body must come back
        // untouched with a warning that names the residual.
        let solid = seam_box_fixture(5e-5);
        let (sewn, report, model) = sew_solid(&solid, 1e-6).expect("sewing at 1e-6 mm must not fail hard");
        assert_eq!(report.gaps_found, 4);
        assert_eq!(report.gaps_absorbed, 0);
        assert_eq!(report.gaps_remaining, 4);
        assert!((report.max_residual_mm - 5e-5).abs() < 1e-12);
        assert_eq!(report.status, SewStatus::NotSealed);
        let warning = report
            .warning
            .as_deref()
            .expect("a partial/failed sew must carry a warning");
        assert!(
            warning.contains("4"),
            "warning must name the remaining count: {warning}"
        );
        // Nothing was merged, nothing was claimed.
        assert_eq!(report.vertices_merged, 0);
        assert_eq!(sewn.vertices.len(), solid.vertices.len());
        assert_eq!(sewn.volume_mm3, solid.volume_mm3);
        assert!(!sewn.is_watertight, "the untouched split box is still open");
        assert!(model.solid_tolerance_mm <= 0.05);
    }

    #[test]
    fn sew_partial_success_carries_warning_and_rejects_bad_targets() {
        // Two seams at 1e-5 and two at 2e-3: a 1e-4 target absorbs half of them.
        let solid = two_gap_fixture(1e-5, 2e-3);
        let (sewn, report, model) = sew_solid(&solid, 1e-4).expect("partial sewing is a success");
        assert_eq!(report.gaps_found, 12, "three seams of four edges each");
        assert_eq!(report.gaps_absorbed, 8);
        assert_eq!(report.gaps_remaining, 4);
        assert!((report.max_residual_mm - 2e-3).abs() < 1e-12);
        assert_eq!(report.status, SewStatus::PartiallySealed);
        let warning = report.warning.as_deref().expect("partial success must carry a warning");
        assert!(
            warning.contains("2.0e-3") || warning.contains("2.000"),
            "warning: {warning}"
        );
        assert!((model.solid_tolerance_mm - 1e-5).abs() < 1e-12);
        // The absorbed half is welded, the remaining half is still open.
        let (boundary, _, _) = validate_triangle_mesh_manifold(&sewn.faces);
        // The absorbed seam closes (8 open half-edges become 4 manifold edges); the 2e-3 seam leaves
        // both of its rims open: eight boundary half-edges = four remaining gaps.
        assert_eq!(
            boundary, 8,
            "only the absorbed rim may close; the coarse gap keeps both rims open"
        );
        assert!(sew_solid(&solid, 0.0).is_err());
        assert!(sew_solid(&solid, f64::NAN).is_err());
        assert!(sew_solid(&solid, 5.0).is_err());
    }

    #[test]
    fn combination_rules_have_the_documented_numbers() {
        let fine = ToleranceModel::analytic_default();
        let coarse = ToleranceModel::declared(5e-5);
        let result = ToleranceModel::propagate_boolean(&fine, &coarse);
        assert_eq!(result.source, ToleranceSource::PropagatedBoolean);
        // max + one round-off step, NOT min and NOT a + b.
        assert!((result.solid_tolerance_mm - (5e-5 + 1e-9)).abs() < 1e-18);
        assert!(result.solid_tolerance_mm > coarse.solid_tolerance_mm);
        assert!((result.solid_tolerance_mm - fine.solid_tolerance_mm).abs() > 4e-5);
        let both_coarse = ToleranceModel::propagate_boolean(&coarse, &coarse);
        assert!((both_coarse.solid_tolerance_mm - (5e-5 + 1e-9)).abs() < 1e-18);
        // Isometry preserves everything.
        let moved = coarse.after_isometry();
        assert_eq!(moved.solid_tolerance_mm, 5e-5);
        assert_eq!(moved.source, ToleranceSource::PreservedIsometry);
        // Scale multiplies by |factor|.
        let twice = coarse.after_scale(2.5).unwrap();
        assert!((twice.solid_tolerance_mm - 1.25e-4).abs() < 1e-18);
        assert_eq!(twice.source, ToleranceSource::Scaled);
        // absorb() refuses nonsense.
        let mut model = fine.clone();
        assert!(model.absorb(3e-6));
        assert_eq!(model.solid_tolerance_mm, 3e-6);
        assert!(!model.absorb(0.0));
        assert!(!model.absorb(f64::NAN));
        assert!(!model.absorb(2.0));
    }

    #[test]
    fn predicates_use_the_model_tolerance() {
        let fine = ToleranceModel::analytic_default();
        assert!(fine.points_coincide([0.0, 0.0, 0.0], [5e-10, 0.0, 0.0]));
        assert!(!fine.points_coincide([0.0, 0.0, 0.0], [5e-8, 0.0, 0.0]));
        let coarse = ToleranceModel::declared(1e-7);
        assert!(coarse.points_coincide([0.0, 0.0, 0.0], [5e-8, 0.0, 0.0]));
        // edge_belongs_to_face compares against the SUM of both entity tolerances.
        let model = ToleranceModel::analytic_default()
            .with_entity_tolerance(EntityKind::Edge, 0, 3e-6)
            .with_entity_tolerance(EntityKind::Face, 0, 4e-6);
        assert!(model.edge_belongs_to_face(0, 0, 6.5e-6));
        assert!(!model.edge_belongs_to_face(0, 0, 7.5e-6));
        assert!(!model.edge_belongs_to_face(0, 0, f64::NAN));
    }
}
