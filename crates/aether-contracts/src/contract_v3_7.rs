//! Contract v3.7 (WP-K9 / register R24): the global tolerance system.
//!
//! The normative prose lives in `docs/evidence/T15.0b_contract.md` under
//! "## Contract v3.7 附录"; this module is its machine-checkable form, in the same spirit as
//! [`crate::contract_v3`]. The types here are the **report** half of the contract: what a backend
//! must be able to say about the tolerances of the geometry it produced, so that a consumer can
//! tell a measured tolerance from a declared one and from a legacy storage field.
//!
//! Three things are frozen here:
//!
//! * [`tolerance`] — the per-entity tolerance report (`D20.1`) and the sewing report (`D20.3`);
//! * the combination rules themselves are kernel behaviour (`D20.2`) and are pinned by
//!   `crates/aether-kernel/tests/wp_k9_tolerance.rs`, not by this module;
//! * the two additive `GeometryKernelTrait` members (`tolerance_report`, `sew_solid`), whose
//!   default implementations are explicit `Err` per D17 rule 1: a backend that cannot answer must
//!   refuse, never return a zero or an empty report.
//!
//! Nothing in this module changes D1–D19, v3 or v3.1–v3.6 semantics.

pub mod tolerance {
    use serde::{Deserialize, Serialize};

    /// The analytic (closed-form) pipeline's decision tolerance, in millimetres (`1e-9`).
    ///
    /// The repository's own exact-path assertions are `rel <= 1e-12` on 100 mm parts, i.e. an
    /// absolute placement error of `~1e-10..1e-12` mm, so one nanometre is a bound the pipeline
    /// actually meets rather than a wish.
    pub const ANALYTIC_EXACT_TOL_MM: f64 = 1e-9;

    /// Open CASCADE `Precision::Confusion()`, in millimetres: the OCCT backend's modelling accuracy.
    pub const OCCT_CONFUSION_TOL_MM: f64 = 1e-7;

    /// The upper bound of a supportable entity tolerance, in millimetres. A tolerance above this is
    /// not a tolerance: it means the declared shape and the real shape are different parts.
    pub const MAX_ENTITY_TOLERANCE_MM: f64 = 1.0;

    /// The JSON key the tolerance report occupies in a step snapshot (frozen, like
    /// [`crate::SNAPSHOT_HONESTY_FIELD`]).
    pub const SNAPSHOT_TOLERANCES_FIELD: &str = "tolerances";

    /// Which kind of B-Rep entity a tolerance is attached to (contract v3.7 D20.1).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum ToleranceEntityKind {
        Solid,
        Face,
        Edge,
        Vertex,
    }

    /// How a tolerance value came to be (contract v3.7 D20.1).
    ///
    /// A consumer must be able to tell a measured/derived tolerance from an explicitly declared
    /// one, and must be able to see when a value is the backend's default rather than a property of
    /// the specific body.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum ToleranceSourceContract {
        /// The analytic closed-form pipeline (`1e-9` mm).
        AnalyticExact,
        /// The OCCT backend (`1e-7` mm, `Precision::Confusion`).
        OcctDefault,
        /// A faceted body, tolerance = its chord deviation (`0.05` mm).
        FacetChord,
        /// Explicitly supplied by the caller.
        Declared,
        /// Result of the boolean rule `max(a, b) + 1e-9` (contract v3.7 D20.2.1).
        PropagatedBoolean,
        /// A rigid transform preserved the operand's tolerance (D20.2.2).
        PreservedIsometry,
        /// A uniform scale multiplied the operand's tolerance by the factor (D20.2.3).
        Scaled,
        /// Sewing absorbed a gap and raised the tolerance to the measured residual (D20.3).
        SewAbsorbed,
    }

    impl ToleranceSourceContract {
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
    pub struct EntityToleranceContract {
        pub kind: ToleranceEntityKind,
        /// Dense id in the owning structure; `0` for [`ToleranceEntityKind::Solid`].
        pub id: u32,
        pub tolerance_mm: f64,
    }

    /// The tolerance model of one result (contract v3.7 D20.1).
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct ToleranceReportContract {
        /// Body-level accuracy statement.
        pub solid_tolerance_mm: f64,
        /// Largest value anywhere in the model (body or any entity).
        pub max_entity_tolerance_mm: f64,
        /// Where `solid_tolerance_mm` comes from.
        pub tolerance_source: ToleranceSourceContract,
        /// Human-readable statement of the rule that produced `solid_tolerance_mm`, e.g.
        /// `result = max(base=1.0e-9, tool=5.0e-5) + 1.0e-9 = 5.0e-5 mm (contract D20.2.1)`.
        pub rule: String,
        pub face_tolerances: Vec<EntityToleranceContract>,
        pub edge_tolerances: Vec<EntityToleranceContract>,
        pub vertex_tolerances: Vec<EntityToleranceContract>,
        /// The **stored topological record** of the B-Rep (the legacy `1e-7` OCCT-parity value used
        /// by the STEP writer, or a larger value a propagating operation wrote there). Reported
        /// separately from `solid_tolerance_mm` on purpose: conflating the two would declare the
        /// analytic pipeline 100x coarser than its own closed forms.
        #[serde(default)]
        pub stored_topological_tolerance_mm: Option<f64>,
        /// Why the report is limited, when it is (`None` = complete).
        #[serde(default)]
        pub note: Option<String>,
    }

    impl ToleranceReportContract {
        /// Validate the report: every tolerance finite, `> 0` and `<= MAX_ENTITY_TOLERANCE_MM`;
        /// `max_entity_tolerance_mm` must equal the largest value actually present. Returns the
        /// first violation, never a silently clamped value.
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
            let mut max = self.solid_tolerance_mm;
            for entity in self
                .face_tolerances
                .iter()
                .chain(self.edge_tolerances.iter())
                .chain(self.vertex_tolerances.iter())
            {
                check("entity", entity.tolerance_mm)?;
                max = max.max(entity.tolerance_mm);
            }
            if (max - self.max_entity_tolerance_mm).abs() > f64::EPSILON * max.max(1.0) {
                return Err(format!(
                    "max_entity_tolerance_mm {} does not equal the largest tolerance present {}",
                    self.max_entity_tolerance_mm, max
                ));
            }
            if let Some(stored) = self.stored_topological_tolerance_mm {
                if !stored.is_finite() || stored <= 0.0 {
                    return Err(format!(
                        "stored_topological_tolerance_mm must be finite and > 0 when present, got {stored}"
                    ));
                }
            }
            Ok(())
        }
    }

    /// Status of a sewing pass (contract v3.7 D20.3).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum SewStatusContract {
        /// Every gap found was inside the target tolerance and was absorbed.
        Sealed,
        /// Some gaps were absorbed and some were not; the body is **not** sealed.
        PartiallySealed,
        /// Nothing was absorbed; the body is unchanged.
        NotSealed,
    }

    /// Machine-checkable sewing report (contract v3.7 D20.3).
    ///
    /// `gaps_found` / `gaps_absorbed` / `gaps_remaining` / `max_residual_mm` are the four numbers a
    /// caller needs to decide whether a body can be trusted. A backend that cannot measure per-gap
    /// accounting (the OCCT bridge has no sewing diagnostics through `cadrum`) must say so in
    /// `accounting` instead of reporting zeroes — `accounting = "unavailable: …"` means the numbers
    /// are meaningless, not that there were no gaps.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct SewReportContract {
        pub target_tolerance_mm: f64,
        pub gaps_found: usize,
        pub gaps_absorbed: usize,
        pub gaps_remaining: usize,
        pub max_residual_mm: f64,
        pub vertices_merged: usize,
        pub status: SewStatusContract,
        /// `Some(reason)` whenever `gaps_remaining > 0` (contract D4/D15: partial success carries a
        /// warning, it is never reported as a clean success).
        #[serde(default)]
        pub warning: Option<String>,
        /// `"complete"` when per-gap accounting was measured, `"unavailable: <reason>"` otherwise.
        pub accounting: String,
        pub backend: String,
        /// Representation of the returned body (e.g. `triangle_mesh_weld`).
        pub result_representation: String,
    }

    impl SewReportContract {
        /// Validate the report against its own status: a `Sealed` report may not carry a residual or
        /// a warning, and a non-`Sealed` one must.
        pub fn validate(&self) -> Result<(), String> {
            if !self.target_tolerance_mm.is_finite() || self.target_tolerance_mm <= 0.0 {
                return Err(format!(
                    "sew target tolerance must be finite and > 0 mm, got {}",
                    self.target_tolerance_mm
                ));
            }
            if self.gaps_absorbed > self.gaps_found {
                return Err(format!(
                    "gaps_absorbed {} exceeds gaps_found {}",
                    self.gaps_absorbed, self.gaps_found
                ));
            }
            if self.status == SewStatusContract::Sealed {
                if self.gaps_remaining != 0 {
                    return Err(format!(
                        "status sealed contradicts gaps_remaining {}",
                        self.gaps_remaining
                    ));
                }
                if self.warning.is_some() {
                    return Err("status sealed must not carry a warning".into());
                }
            } else if self.warning.is_none() {
                return Err(format!(
                    "status {:?} requires a warning naming what was left open",
                    self.status
                ));
            }
            if self.status == SewStatusContract::Sealed && self.max_residual_mm > self.target_tolerance_mm {
                return Err(format!(
                    "status sealed but max_residual_mm {} exceeds the target {} mm",
                    self.max_residual_mm, self.target_tolerance_mm
                ));
            }
            Ok(())
        }
    }
}
