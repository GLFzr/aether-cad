//! AETHER-CAD Frozen Cross-Crate Contracts (Wave 0 Interface Freeze)
//! Shared data structures and traits across all industrial kernel, compiler, CAE, render, MCP, and GUI crates.

use serde::{Deserialize, Serialize};

// Contract v3 addenda (WP0.1): D7.7 revision, D10 clarification, new D17. Additive only — the
// D1–D16 items above/below keep their v2 meaning. See `docs/evidence/T15.0b_contract.md` §
// "Contract v3" for the normative prose and `tests/contract_v3.rs` for the pinned tests.
pub mod contract_v3;

pub use contract_v3::diagnostics::KernelReadOnlyDiagnostics;
pub use contract_v3::edge_parallel::{evaluate_edge_parallel, EdgeParallelContractError, EdgeStraightness};
pub use contract_v3::honesty::{
    step_file_schema, AccuracyContract, AccuracyKind, AccuracyUnit, HonestyViolation, RepresentationHonesty,
    RepresentationKind, StepSchema, REPRESENTATION_HONESTY_FIELDS, SNAPSHOT_HONESTY_FIELD,
};

// Contract v3.7 addendum (WP-K9 / register R24): the global tolerance system. Additive only — the
// D1–D19 items keep their meaning. See `docs/evidence/T15.0b_contract.md` § "Contract v3.7 附录"
// for the normative prose, `crates/aether-contracts/tests/contract_v3_7.rs` for the pinned
// contract tests and `crates/aether-kernel/tests/wp_k9_tolerance.rs` for the measured behaviour.
pub mod contract_v3_7;

pub use contract_v3_7::tolerance::{
    EntityToleranceContract, SewReportContract, SewStatusContract, ToleranceEntityKind, ToleranceReportContract,
    ToleranceSourceContract, ANALYTIC_EXACT_TOL_MM, MAX_ENTITY_TOLERANCE_MM, OCCT_CONFUSION_TOL_MM,
    SNAPSHOT_TOLERANCES_FIELD,
};

// TNP addendum (WP-18.3, register M08 / R55): persistent topology names in the metadata channel.
// Additive only — the D1–D20 items keep their meaning. Normative prose lives in the module docs and
// in `docs/evidence/waves/WP-18.3/REPORT.md`; the pinned tests are
// `crates/aether-contracts/src/persistent_ids.rs` (unit) and
// `crates/aether-kernel/tests/wp_18_3_tnp.rs` (measured behaviour on both backends).
pub mod persistent_ids;

pub use persistent_ids::{
    assign_edge_persistent_ids, assign_face_persistent_ids, edge_signature, face_signature,
    PersistentIdBindingContract, PersistentIdMapContract, PersistentRebindContract, PersistentRebindEntryContract,
    PERSISTENT_ID_SCHEMA,
};

// ============================================================================
// 1. Source Span & Physical Units Contracts
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SourceSpanContract {
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhysicalUnit {
    Millimeter,
    Centimeter,
    Meter,
    Inch,
    Degree,
    Radian,
    Newton,
    MegaPascal,
    Dimensionless,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiParameterContract {
    pub name: String,
    pub group: String,
    pub label: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub unit: PhysicalUnit,
    pub tolerance_upper: Option<f64>,
    pub tolerance_lower: Option<f64>,
    pub literal_span: SourceSpanContract,
    pub mutability_kind: ParamMutabilityKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamMutabilityKind {
    DirectLiteral,
    SingleParamRef,
    CompoundExpression,
}

// ============================================================================
// 2. Zero-TNP Spatial Semantic Selector Contracts
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TopologyDomain {
    Faces,
    Edges,
    Vertices,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfaceTypeTag {
    Any,
    Plane,
    Cylinder,
    Cone,
    Sphere,
    Torus,
    NurbsFreeform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeConvexityTag {
    Any,
    Convex,
    Concave,
    SmoothTangent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SemanticPredicateContract {
    NormalParallel {
        dir: [f64; 3],
        angle_tol_deg: f64,
        bidirectional: bool,
    },
    AxisExtreme {
        axis: [f64; 3],
        top_k: usize,
    },
    WithinSphere {
        center: [f64; 3],
        radius_mm: f64,
    },
    /// Axis-aligned local selection box (contract v3.3 / Lead D-025, additive): an element matches
    /// when its **representative point** is inside the closed box
    /// `min[i] <= point[i] <= max[i]` (all three components; bounds inclusive).
    ///
    /// * face representative point = area-weighted centroid; edge representative point =
    ///   arc-length midpoint; vertex domain = the vertex point itself (the "corner" case);
    /// * bounds are mm, all six components finite, and `min[i] <= max[i]` for every axis —
    ///   `min > max` on any axis and any non-finite bound are caller errors, never an empty
    ///   selection (a box that can never match would silently no-op a local fillet/shell);
    /// * `min == max` (a degenerate point/plane box) is well defined and matches a representative
    ///   point exactly on it.
    ///
    /// Both selector backends implement the same containment table; see
    /// `docs/evidence/T15.0b_contract.md` §「Contract v3.3」D7.8.
    WithinBox {
        min: [f64; 3],
        max: [f64; 3],
    },
    SurfaceKind(SurfaceTypeTag),
    EdgeConvexity(EdgeConvexityTag),
    EdgeParallel {
        axis: [f64; 3],
        angle_tol_deg: f64,
    },
    FromFeature {
        feature_name: String,
    },
    AdjacentToFaces(Box<SemanticSelectorContract>),
    AreaRange {
        min_mm2: f64,
        max_mm2: f64,
    },
    And(Vec<SemanticPredicateContract>),
    Or(Vec<SemanticPredicateContract>),
    Not(Box<SemanticPredicateContract>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticSelectorContract {
    pub domain: TopologyDomain,
    pub predicate: SemanticPredicateContract,
}

// ============================================================================
// 3. Topology Descriptors & Zero-Copy Binary Mesh Protocol
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FaceMetadataContract {
    pub face_id: u32,
    pub surface_kind: SurfaceTypeTag,
    pub area_mm2: f64,
    pub centroid_mm: [f64; 3],
    pub normal: [f64; 3],
    pub bbox_min_mm: [f64; 3],
    pub bbox_max_mm: [f64; 3],
    pub provenance_feature: String,
    pub is_inner_cavity: bool,
    pub cylinder_radius_mm: Option<f64>,
    /// TNP persistent name of this face inside the solid's population (WP-18.3, register M08/R55).
    ///
    /// This is the field [`GeometryKernelTrait::persistent_ids`] publishes: unlike `face_id` (a
    /// handle-scoped **ordinal**, contract D7.3) it survives a parameter edit, so a stored selection
    /// can be re-bound after a rebuild. The signature it is derived from — surface kind, direction
    /// class of `normal`, `is_inner_cavity`, the *presence* (never the value) of
    /// `cylinder_radius_mm` — is documented in [`crate::persistent_ids`].
    ///
    /// `None` means **this backend assigned no name** for this entity (it has no TNP channel, or it
    /// refused). It is never a guess, never an alias of `face_id`, and it is not comparable across
    /// backends: a name is only meaningful inside the population that produced it.
    #[serde(default)]
    pub persistent_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeMetadataContract {
    pub edge_id: u32,
    pub length_mm: f64,
    pub midpoint_mm: [f64; 3],
    pub tangent: [f64; 3],
    pub dihedral_angle_deg: f64,
    pub convexity: EdgeConvexityTag,
    pub adjacent_face_ids: Vec<u32>,
    /// TNP persistent name of this edge (WP-18.3). Same contract as
    /// [`FaceMetadataContract::persistent_id`]: derived from the convexity class, the direction
    /// class of `tangent` and the number of adjacent faces, so a parameter edit that renumbers the
    /// edges still re-binds the same edge. `None` = not assigned by this backend.
    #[serde(default)]
    pub persistent_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TessellatedSolidContract {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub dist_to_intersection: Vec<f32>,
    pub indices: Vec<u32>,
    pub triangle_face_ids: Vec<u32>,
    pub edge_polylines: Vec<f32>,
}

/// Mass properties and topology status of one solid handle.
///
/// Returned by [`GeometryKernelTrait::solid_metrics`]. The values are authoritative for the
/// backend that owns the handle (contract D16 #16) — metrics are never blended across backends.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolidMetricsContract {
    /// Enclosed volume in mm³ (mass = volume at unit density).
    pub volume_mm3: f64,
    /// Total surface area in mm², inner cavities included.
    pub surface_area_mm2: f64,
    /// Volume centroid in mm.
    pub centroid_mm: [f64; 3],
    /// Lower corner of the (tolerance-inflated) bounding box, in mm.
    pub bbox_min_mm: [f64; 3],
    /// Upper corner of the (tolerance-inflated) bounding box, in mm.
    pub bbox_max_mm: [f64; 3],
    /// Second moment of mass about the **world origin** at **unit density** (`mass = volume_mm3`,
    /// so the values carry mm⁵); element `[row][col]` is `I_row,col` and the tensor is symmetric.
    /// The parallel-axis term is already included, so a translated body gets a larger tensor
    /// (contract D5).
    ///
    /// `None` means *this backend does not provide inertia* (the analytic kernel is always
    /// `None`). **Never substitute an all-zero matrix for `None`** — downstream code would read
    /// "zero inertia" instead of "unknown" (contract D5).
    pub inertia_world_origin_unit_density: Option<[[f64; 3]; 3]>,
    /// Single-shell closed proxy: true when the body's faces sew into **exactly one** closed
    /// shell. Multi-shell bodies (a hollow part with an inner cavity) report `false` even when
    /// they are watertight — a known false negative. This is not a complete watertightness
    /// definition; the authoritative gate is the STEP export round-trip (contract D6).
    pub is_watertight: bool,
}

// ============================================================================
// 3b. Mass properties (WP-D1 / M07): mass, density, world-origin inertia
// ============================================================================
//
// The engine's authoritative length unit is the millimetre and `SolidMetricsContract` carries the
// second moment at **unit density** in mm⁵ (`inertia_world_origin_unit_density`). The product-level
// mass-property channel below converts that into SI units with *explicit* factors instead of
// silently reinterpreting the numbers:
//
// * mass_kg        = volume_mm3 × 1e-9            × density_kg_m3
// * inertia[kg·m²] = inertia_unit[mm⁵] × 1e-15    × density_kg_m3
//
// (r_m = r_mm·1e-3 and dV_m = dV_mm·1e-9 ⇒ ∫r_m²dV_m = 1e-15·∫r_mm²dV_mm.)

/// `1 mm³` expressed in `m³`.
pub const MM3_TO_M3: f64 = 1e-9;

/// Factor turning a unit-density second moment in mm⁵ into kg·m² at a density in kg/m³:
/// `I[kg·m²] = I_unit[mm⁵] × density[kg/m³] × UNIT_DENSITY_MM5_TO_KG_M2`.
pub const UNIT_DENSITY_MM5_TO_KG_M2: f64 = 1e-15;

/// Explicit reason attached to `inertia_world_origin_kg_m2 == None` when the owning backend
/// cannot integrate second moments. The value is **unknown**, never zero (contract D5/D17).
pub const INERTIA_UNAVAILABLE_REASON: &str = "the owning backend has no second-moment integrator (the pure-Rust analytic kernel always reports inertia as unavailable, contract D5); the inertia tensor is unknown, not zero";

/// Explicit note attached to a snapshot whose mass fields are absent because this **export path**
/// received no density. The product workspace does not leave them absent: with no material
/// assigned it uses the documented default ([`DEFAULT_MATERIAL_DENSITY_KG_M3`]) and labels it
/// `density_source = AssumedDefault`; only a direct kernel call without a density (e.g. the
/// deterministic mock) reaches this unset state (contract D17: an assumption must be labelled).
pub const NO_DENSITY_ASSIGNED_REASON: &str = "no material density was supplied on this export path, so mass is left unset here; the product workspace instead uses the documented default material (structural steel, 7850 kg/m³) and labels it density_source=assumed_default";

/// Documented default material of a workspace with **no assigned material**: structural steel,
/// 7850 kg/m³. It is an **assumption, never a measurement** of the part's material, and it is
/// disclosed through [`MaterialDensitySource::AssumedDefault`] / the snapshot's `density_source`.
pub const DEFAULT_MATERIAL_DENSITY_KG_M3: f64 = 7_850.0;

/// Where the density behind a mass computation came from (D17: an assumption must be labelled).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialDensitySource {
    /// Explicitly assigned through the product API (tool argument or workspace assignment).
    Assigned,
    /// No material was assigned, so the documented default ([`DEFAULT_MATERIAL_DENSITY_KG_M3`],
    /// structural steel) was used. This is an assumption, not a measurement.
    AssumedDefault,
}

/// Provenance/accuracy of the mass-property numbers that could be computed.
///
/// This is the D17 `accuracy` statement of the mass channel: it says *how* the numbers were
/// obtained, so a caller can tell a closed-form analytic volume from a real B-Rep integration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MassPropertyAccuracy {
    /// Volume and centroid are the analytic kernel's closed-form values. That backend has no
    /// second-moment integrator, so the inertia tensor is `None` (contract D5).
    AnalyticVolumeOnly,
    /// Volume, centroid and second moments are integrated from the real B-Rep boundary
    /// (OCCT BRepGProp). For the analytic-faced solids this engine produces, the measured
    /// relative error against closed forms is below 1e-9.
    BrepIntegration,
}

/// Mass properties of one solid at one caller-supplied density (WP-D1 / M07).
///
/// Produced by [`SolidMetricsContract::mass_properties_at`]; the owning backend never supplies a
/// density of its own, so the density is always an explicit caller input.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MassPropertiesContract {
    /// Enclosed volume in mm³ (same number as [`SolidMetricsContract::volume_mm3`]).
    pub volume_mm3: f64,
    /// Volume centroid in mm.
    pub centroid_mm: [f64; 3],
    /// Density the mass properties were computed at, kg/m³.
    pub density_kg_m3: f64,
    /// Mass in kg: `volume_mm3 × 1e-9 × density_kg_m3`.
    pub mass_kg: f64,
    /// Second moment of mass about the **world origin** in kg·m², row-major symmetric 3×3.
    /// `None` = this backend has no second-moment integrator; never an all-zero matrix (contract D5).
    pub inertia_world_origin_kg_m2: Option<[[f64; 3]; 3]>,
    /// How the numbers were obtained (D17 accuracy statement).
    pub accuracy: MassPropertyAccuracy,
    /// Why the inertia tensor is unavailable; `None` iff the tensor is `Some`.
    pub inertia_unavailable_reason: Option<String>,
}

impl SolidMetricsContract {
    /// Converts this backend's metrics into mass properties at `density_kg_m3` (kg/m³).
    ///
    /// The density is validated here, so no fabricated default can enter through this path.
    /// The accuracy tag is derived from whether the owning backend integrated second moments:
    /// `Some(_)` can only come from a real boundary integration (OCCT BRepGProp) and `None`
    /// from the analytic kernel (contract D5), which is exactly what distinguishes the two tags.
    pub fn mass_properties_at(&self, density_kg_m3: f64) -> Result<MassPropertiesContract, String> {
        if !density_kg_m3.is_finite() || density_kg_m3 <= 0.0 {
            return Err(format!(
                "density_kg_m3 must be finite and > 0 kg/m³, got {density_kg_m3}"
            ));
        }
        let mass_kg = self.volume_mm3 * MM3_TO_M3 * density_kg_m3;
        let (inertia_world_origin_kg_m2, accuracy, inertia_unavailable_reason) =
            match self.inertia_world_origin_unit_density {
                Some(unit_density) => {
                    let mut scaled = unit_density;
                    for row in scaled.iter_mut() {
                        for value in row.iter_mut() {
                            *value *= UNIT_DENSITY_MM5_TO_KG_M2 * density_kg_m3;
                        }
                    }
                    (Some(scaled), MassPropertyAccuracy::BrepIntegration, None)
                }
                None => (
                    None,
                    MassPropertyAccuracy::AnalyticVolumeOnly,
                    Some(INERTIA_UNAVAILABLE_REASON.to_string()),
                ),
            };
        Ok(MassPropertiesContract {
            volume_mm3: self.volume_mm3,
            centroid_mm: self.centroid_mm,
            density_kg_m3,
            mass_kg,
            inertia_world_origin_kg_m2,
            accuracy,
            inertia_unavailable_reason,
        })
    }
}

// ============================================================================
// 4. 4D Constructive Timeline Snapshot Contracts
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConstructiveOpKind {
    Sketch2D,
    Extrude,
    Revolve,
    LoftClassA,
    SweepG2,
    BooleanUnion,
    BooleanSubtract,
    BooleanIntersect,
    Fillet,
    Chamfer,
    ShellHollow,
    CircularPattern,
    LinearPattern,
    SdfGyroidLattice,
    SheetMetalFlange,
    TubeRouteYbc,
    /// A rigid or uniform transform step — `translate` / `rotate` / `scale` (Contract v3.2,
    /// D11 #21/#22). The concrete operator is carried by the snapshot's `feature_name`.
    Transform,
    /// A closed analytic *surface* primitive — `sphere` / `cone` (frustum or apex) / `torus`
    /// (Contract v3.5, D18). The concrete primitive is carried by the snapshot's
    /// `feature_name`; `volume_after_mm3` is the closed form of the analytic surface, not a
    /// faceted approximation, whenever the owning backend carries the exact representation.
    SurfacePrimitive,
    /// An **open** NURBS patch thickened into a one-sided wall solid (Contract v3.6, D19 #1).
    /// Unlike [`Self::SurfacePrimitive`], the body is not a closed analytic surface: the volume is
    /// that of the wall solid the patch was thickened into.
    NurbsPatch,
    /// A **closed** NURBS control-net patch and the solid it encloses (Contract v3.6, D19 #2).
    NurbsSurface,
    /// A **workspace aggregate** over several independent root bodies (Contract v3.8 appendix,
    /// WP-SLIE / register S11).
    ///
    /// A single-part evaluation whose program leaves more than one `let` body unconsumed does not
    /// silently drop all but the last body: it reports an aggregate snapshot whose volume is the
    /// **sum of every root body's own volume** and whose `representation_honesty` is degraded with
    /// the reason naming the bodies. This variant is never produced by a geometry kernel — it
    /// labels the synthetic aggregate snapshot the evaluator appends to the product response.
    MultiBodyAggregate,
    /// An **involute spur gear** body — true involute flank curves, not a faceted flank polygon
    /// (Contract v3.9, D22 #1). The concrete parameter set is carried by the feature name; the
    /// volume is an integrated property of the true B-Rep, so the criterion
    /// `involute_gear_volume_matches_closed_form` can compare it against the closed form of the
    /// same definition.
    InvoluteGear,
    /// A **helical sweep** body — the screw sweep of a closed planar profile (Contract v3.9,
    /// D22 #2). This is a true three-dimensional helical body (its lateral faces are swept
    /// B-spline surfaces); it is not a stack of straight prisms and not a faceted helix.
    HelicalSweep,
    /// A **metric triangular thread** body — a core cylinder plus a helically swept trapezoidal
    /// ridge (Contract v3.9, D22 #3). The ridge is a real helical solid; a plain cylinder (a
    /// "光孔" or unthreaded shank) is *not* an acceptable representation of this op kind.
    MetricThread,
}

// ============================================================================
// Contract v3.9 (D22, additive): involute gears, helical sweeps, metric threads
// (WP-I8). Every struct below is an input *specification*; a backend validates it and
// either builds the true B-Rep or returns an explicit `Err`. None of them may be
// silently replaced by a faceted stand-in (D17 honesty rule).
// ============================================================================

/// Specification of a standard **involute spur gear** (external, straight teeth).
///
/// # Geometry that is normative for the volume criterion
///
/// Let `r_p = m*z/2` (pitch radius), `r_b = r_p*cos(alpha)` (base radius),
/// `r_a = r_p + m*(1 + x)` (tip radius), `r_f = r_p - m*(1.25 - x)` (root radius).
/// The tooth thickness at the pitch circle is `m*(pi/2 + 2*x*tan(alpha))`; every flank is the
/// **involute of the base circle** from the base circle out to the tip circle, and the root is a
/// circular arc at `r_f` joined by a radial line when `r_f < r_b` (the standard simplified
/// full-depth profile — the root trochoid/fillet of a hobbed gear is *not* modelled; see the
/// WP-I8 report `not_covered`).
///
/// The closed-form cross-section area of that definition is
/// `z * ( r_a^2*theta_a + I(r_a) - I(r_0) - r_0^2*theta_0 )` where
/// `I(r) = (r^2 - r_b^2)^(3/2) / (3*r_b)`, `r_0 = max(r_b, r_f)`,
/// `theta(r) = theta_p + inv(alpha) - inv(acos(r_b/r))`, `theta_p = (pi/2 + 2*x*tan(alpha))/z`,
/// `inv(t) = tan(t) - t`; a central bore of radius `r_bore` subtracts `pi*r_bore^2`.
/// The criterion test recomputes that area by an independent high-precision numerical
/// integration (Green's theorem) before comparing the measured B-Rep volume.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InvoluteGearSpec {
    /// Module `m` in mm (the pitch diameter is `m*z`).
    pub module_mm: f64,
    /// Number of teeth `z`.
    pub teeth: u32,
    /// Pressure angle `alpha` in degrees (ISO standard full-depth is 20.0).
    pub pressure_angle_deg: f64,
    /// Face width in mm (the extrusion height of the gear body).
    pub face_width_mm: f64,
    /// Central bore radius in mm; `0.0` means "no bore" (a solid gear disk).
    pub bore_radius_mm: f64,
    /// Profile shift coefficient `x` (`0.0` = standard, unshifted profile).
    pub profile_shift: f64,
    /// Circumferential backlash in mm at the pitch circle (`0.0` = none). The backlash is taken
    /// out of the tooth thickness symmetrically on both flanks.
    pub backlash_mm: f64,
}

impl InvoluteGearSpec {
    /// A standard, unshifted, backlash-free, bore-free full-depth gear with a 20° pressure angle.
    pub fn standard(module_mm: f64, teeth: u32, face_width_mm: f64) -> Self {
        Self {
            module_mm,
            teeth,
            pressure_angle_deg: 20.0,
            face_width_mm,
            bore_radius_mm: 0.0,
            profile_shift: 0.0,
            backlash_mm: 0.0,
        }
    }
}

/// Specification of a **helical sweep** body: the screw sweep of a closed planar profile.
///
/// The profile is the regular `profile_segments`-gon inscribed in a circle of
/// `profile_radius_mm` centred at `coil_radius_mm` in the axial half-plane; the sweep advances
/// `pitch_mm` per turn over `turns` turns about the +Z axis. The volume of that definition is
/// `2*pi*turns*centroid_radius*profile_area` (the screw sweep of a planar area is the Pappus
/// volume of one turn times the number of turns), which the witness test recomputes in closed
/// form from the polygon area and its exact radial centroid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HelicalSweepSpec {
    /// Radius of the helical centreline (the profile's radial position) in mm.
    pub coil_radius_mm: f64,
    /// Radius of the swept circular profile in mm.
    pub profile_radius_mm: f64,
    /// Number of straight segments of the swept profile polygon (>= 8; higher = closer to a
    /// true circular cross-section). The polygon is the geometric definition, not a tessellation
    /// of a circle.
    pub profile_segments: u32,
    /// Axial advance per full turn in mm.
    pub pitch_mm: f64,
    /// Number of turns (>= 1; an integer number of turns leaves planar end caps).
    pub turns: f64,
    /// `true` for a right-handed helix, `false` for a left-handed one.
    pub right_hand: bool,
}

/// Specification of a **metric triangular thread** (external, ISO 68-1 basic profile).
///
/// The body is a core cylinder of the minor diameter plus a helically swept trapezoidal ridge.
/// In the axial half-plane the ridge profile runs radially from `r_1 = d_1/2` to `r_2 = d/2` with
/// the basic-profile flank angle of 30° from the radial direction (60° included thread angle):
/// axial width `0.75*pitch` at the minor radius and `0.125*pitch` at the major radius — exactly
/// `w(r) = pitch/2 + (d_2 - 2*r)/sqrt(3)` with `d_2 = d - 0.649519052838329*pitch` and
/// `d_1 = d - 1.0825317547305483*pitch` (the rounded ISO coefficients). The volume of that
/// definition is `pi*r_1^2*length + 2*pi*turns*centroid_radius*profile_area`.
///
/// The thread is a true helical body: a plain cylinder is **not** an acceptable stand-in, and a
/// backend that cannot build the swept ridge must return `Err` (a "光孔" LIE is forbidden).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetricThreadSpec {
    /// Nominal major diameter `d` in mm.
    pub nominal_diameter_mm: f64,
    /// Thread pitch `p` in mm.
    pub pitch_mm: f64,
    /// Threaded length in mm; must be an integer number of pitches so the end caps are planar.
    pub length_mm: f64,
    /// `true` for a right-hand thread (the ISO default), `false` for a left-hand thread.
    pub right_hand: bool,
}

impl MetricThreadSpec {
    /// A right-hand metric thread of the given nominal diameter and pitch.
    pub fn right_hand(nominal_diameter_mm: f64, pitch_mm: f64, length_mm: f64) -> Self {
        Self {
            nominal_diameter_mm,
            pitch_mm,
            length_mm,
            right_hand: true,
        }
    }
}

/// Tensor-product NURBS control net handed to a kernel backend (Contract v3.6, D19).
///
/// The layout is normative and is validated before any backend sees OCCT:
///
/// * `control_points` is row-major, `nu` rows by `nv` columns (`u` outer, `v` inner).
/// * `knots_u` / `knots_v` are the **expanded, clamped** knot vectors: length
///   `poles + degree + 1`, non-decreasing, with `degree + 1` repeats at both ends.
/// * `weights` is `None` for the non-rational surface or exactly one finite, strictly positive
///   value per control point.
///
/// A closed patch means the first and last control-net rows/columns *coincide*; the clamped form
/// carries no periodic flag. Anything that does not satisfy the above is an explicit `Err`
/// (contract D17): a backend never repairs, clamps or samples the net.
#[derive(Debug, Clone, Copy)]
pub struct NurbsPatchInput<'a> {
    pub control_points: &'a [[f64; 3]],
    pub nu: usize,
    pub nv: usize,
    pub degree_u: usize,
    pub degree_v: usize,
    pub knots_u: &'a [f64],
    pub knots_v: &'a [f64],
    pub weights: Option<&'a [f64]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfHealingWarningContract {
    pub feature_name: String,
    pub requested_value_mm: f64,
    pub fallback_value_mm: f64,
    pub reason: String,
    pub offending_edge_ids: Vec<u32>,
    pub suggested_code_patch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstructiveStepSnapshot {
    pub step_index: usize,
    pub feature_name: String,
    pub op_kind: ConstructiveOpKind,
    pub source_span: SourceSpanContract,
    pub volume_before_mm3: f64,
    pub volume_after_mm3: f64,
    pub volume_delta_mm3: f64,
    pub surface_area_mm2: f64,
    pub center_of_mass_mm: [f64; 3],
    pub bbox_min_mm: [f64; 3],
    pub bbox_max_mm: [f64; 3],
    pub is_watertight: bool,
    pub execution_time_ms: f64,
    pub main_solid_mesh: TessellatedSolidContract,
    pub ghost_tool_mesh: Option<TessellatedSolidContract>,
    pub faces: Vec<FaceMetadataContract>,
    pub edges: Vec<EdgeMetadataContract>,
    pub healing_warning: Option<SelfHealingWarningContract>,
    // ---- WP-D1 (M07): mass properties (contract D5 second moments, D17 honesty) ----------
    /// Material density used for the mass fields below, in kg/m³. The product workspace always
    /// has one: an explicitly assigned material (`density_source = Assigned`) or the documented
    /// default structural steel 7850 kg/m³ (`AssumedDefault`). `None` only occurs on export paths
    /// that were handed no density at all (e.g. the deterministic mock); mass is then `None`.
    #[serde(default)]
    pub density_kg_m3: Option<f64>,
    /// Mass of the solid in kg: `volume_after_mm3 × 1e-9 × density_kg_m3`. `None` = not computed
    /// (see [`Self::mass_property_note`] for why).
    #[serde(default)]
    pub mass_kg: Option<f64>,
    /// Second moment of mass about the **world origin** in kg·m², row-major symmetric 3×3
    /// (`[row][col]`). `None` = the owning backend has no second-moment integrator or no density
    /// was assigned — never an all-zero matrix standing in for "unknown" (contract D5).
    #[serde(default)]
    pub inertia_world_origin_kg_m2: Option<[[f64; 3]; 3]>,
    /// The same world-origin tensor flattened to its six independent components in kg·m², in the
    /// documented order `[Ixx, Iyy, Izz, Ixy, Ixz, Iyz]` (the tensor is symmetric, so this loses
    /// nothing). Machine-checkable surfaces (e.g. Gate-S assertions) compare a flat vector; the
    /// 3×3 field above remains the human-readable form. `None` iff `inertia_world_origin_kg_m2`
    /// is `None` (never a zero vector standing in for "unknown", contract D5).
    #[serde(default)]
    pub inertia_components_kg_m2: Option<[f64; 6]>,
    /// How the mass fields were obtained (D17 accuracy statement); `None` = not computed.
    #[serde(default)]
    pub mass_property_accuracy: Option<MassPropertyAccuracy>,
    /// Why `mass_kg` / `inertia_world_origin_kg_m2` are absent or limited (no density assigned,
    /// backend without a second-moment integrator). `None` = fully computed (contract D17 rule 1).
    #[serde(default)]
    pub mass_property_note: Option<String>,
    /// Where `density_kg_m3` came from. `Some(AssumedDefault)` means no material was assigned and
    /// the documented default (structural steel, 7850 kg/m³) was assumed — not measured (D17).
    #[serde(default)]
    pub density_source: Option<MaterialDensitySource>,
    /// Contract D17 representation honesty of the step's resulting geometry.
    ///
    /// The field name is frozen by [`SNAPSHOT_HONESTY_FIELD`] (`"representation_honesty"`) and the
    /// value is the five-field [`RepresentationHonesty`] envelope
    /// (`representation / degraded / degraded_reason / accuracy / schema`). It is `None` only for
    /// synthetic snapshots that describe no real geometry result (mock/deterministic-mock fixtures
    /// and hand-built test data); every backend-produced snapshot fills it.
    ///
    /// WP-K5 (D-023 wiring) integrates the field: an OCCT-owned result that lost edges to the
    /// per-edge fillet precheck carries `degraded: true` plus the reason (measured/requested
    /// radius and skipped edge ids), and a faceted (non-exact) analytic body is `FacetedBrep` +
    /// degraded instead of silently claiming an exact B-Rep. `serde(default)` keeps old cached
    /// snapshots deserialisable; a consumer must treat a missing key as "not stateable", never as
    /// `degraded: false`.
    #[serde(default)]
    pub representation_honesty: Option<RepresentationHonesty>,
    /// Contract v3.7 D20.1: the per-entity tolerance model of this step's resulting geometry.
    ///
    /// JSON key frozen by [`SNAPSHOT_TOLERANCES_FIELD`] (`"tolerances"`). `None` only for synthetic
    /// snapshots that describe no real geometry result; every backend-produced snapshot fills it
    /// (analytic → `1e-9` mm or the facet chord deviation; OCCT → `1e-7` mm `Precision::Confusion`
    /// reported at body level, because the bridge exposes no per-entity tolerance).
    ///
    /// This is an **accuracy statement**, not a modelling request: it is what the geometry can be
    /// trusted to, derived from the operation chain (a boolean takes the worse operand plus one
    /// round-off step, an isometry preserves it, a scale multiplies it, sewing raises it to the
    /// measured residual it absorbed).
    #[serde(default)]
    pub tolerances: Option<ToleranceReportContract>,
}

impl ConstructiveStepSnapshot {
    /// Populates the mass-property fields of this snapshot from the owning backend's geometry.
    ///
    /// * `volume_mm3` — the backend's volume for the same version of the solid;
    /// * `inertia_world_origin_unit_density` — the backend's unit-density second moment, or `None`
    ///   when it has no integrator (serialized as "unavailable" + reason, never as zeros);
    /// * `density_kg_m3` — the material density to use; callers pass the explicitly assigned one,
    ///   or [`DEFAULT_MATERIAL_DENSITY_KG_M3`] together with
    ///   [`MaterialDensitySource::AssumedDefault`] when no material was assigned (the product
    ///   workspaces always do the latter, so the assumption is visible in `density_source` and
    ///   `density_note`). `None` is reserved for export paths that received no density at all: the
    ///   mass fields then stay `None` and the note names the missing input.
    pub fn set_mass_properties(
        &mut self,
        volume_mm3: f64,
        inertia_world_origin_unit_density: Option<[[f64; 3]; 3]>,
        density_kg_m3: Option<f64>,
        density_source: MaterialDensitySource,
    ) {
        let Some(density_kg_m3) = density_kg_m3 else {
            self.density_kg_m3 = None;
            self.mass_kg = None;
            self.inertia_world_origin_kg_m2 = None;
            self.inertia_components_kg_m2 = None;
            self.mass_property_accuracy = None;
            self.mass_property_note = Some(NO_DENSITY_ASSIGNED_REASON.to_string());
            self.density_source = None;
            return;
        };
        self.density_kg_m3 = Some(density_kg_m3);
        self.density_source = Some(density_source);
        self.mass_kg = Some(volume_mm3 * MM3_TO_M3 * density_kg_m3);
        match inertia_world_origin_unit_density {
            Some(unit_density) => {
                let mut scaled = unit_density;
                for row in scaled.iter_mut() {
                    for value in row.iter_mut() {
                        *value *= UNIT_DENSITY_MM5_TO_KG_M2 * density_kg_m3;
                    }
                }
                self.inertia_world_origin_kg_m2 = Some(scaled);
                self.inertia_components_kg_m2 = Some([
                    scaled[0][0],
                    scaled[1][1],
                    scaled[2][2],
                    scaled[0][1],
                    scaled[0][2],
                    scaled[1][2],
                ]);
                self.mass_property_accuracy = Some(MassPropertyAccuracy::BrepIntegration);
                self.mass_property_note = None;
            }
            None => {
                self.inertia_world_origin_kg_m2 = None;
                self.inertia_components_kg_m2 = None;
                self.mass_property_accuracy = Some(MassPropertyAccuracy::AnalyticVolumeOnly);
                self.mass_property_note = Some(INERTIA_UNAVAILABLE_REASON.to_string());
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpatialAnchorContract {
    pub anchor_id: String,
    pub target_feature_name: String,
    pub picked_face_ids: Vec<u32>,
    pub picked_edge_ids: Vec<u32>,
    pub brush_stroke_world_pts: Vec<[f64; 3]>,
    pub local_normal: [f64; 3],
    pub inferred_semantic_selector: String,
    pub user_prompt_note: String,
}

// ============================================================================
// 4b. WP-18.2 (M17 channel unification) — drafting / analysis contracts
//
// Register M17: the HLR/drawing/IGES/section/curvature/SDF/face-measurement channels were only
// reachable for an **analytic-owned** handle. These five contracts are the additive carrier that
// lets a backend publish the exact geometry those channels need, so the product can serve them for
// every handle instead of refusing the OCCT-owned ones. They are *new* types: no existing contract
// field, method signature or `T15.0b` clause is changed by them.
// ============================================================================

/// Continuity class of a surface at a point or of an edge between two faces.
///
/// `Unknown` is a real answer (the backend cannot classify it) and must never be folded into `G0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfaceContinuityTag {
    /// Positional continuity only.
    G0,
    /// Tangent (normal) continuity.
    G1,
    /// Curvature continuity.
    G2,
    /// Not classified by the backend.
    Unknown,
}

/// A planar cross-section of one solid.
///
/// Produced by [`GeometryKernelTrait::section_cut`]. `total_length_mm` is the **exact** summed
/// length of the real intersection edges from the backend's own integration; `contours` is the
/// sampled display polyline and may be shorter (a chord of an arc). A caller that needs an exact
/// quantity reads `total_length_mm`, never the polyline length.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SectionCutContract {
    /// Plane origin in mm.
    pub origin_mm: [f64; 3],
    /// Plane unit normal (normalised by the backend before use).
    pub normal_mm: [f64; 3],
    /// Exact summed length of the intersection edges in mm.
    pub total_length_mm: f64,
    /// Number of non-degenerate intersection edges (`== contours.len()`).
    pub edge_count: usize,
    /// One sampled polyline per intersection edge, in mm, at least two points each.
    pub contours: Vec<Vec<[f64; 3]>>,
    /// Samples per edge the backend emitted (`0` when it returns no polyline).
    pub samples_per_edge: usize,
}

/// Surface value, normal and second-order geometry at one `(u, v)` on one face.
///
/// Produced by [`GeometryKernelTrait::surface_analysis`]. Sign conventions are the backend's and
/// must be documented by it; `NaN` in a curvature field means **the normal is defined but the
/// curvature is not**, and must never be reported as `0.0` (zero is a real answer).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceAnalysisContract {
    /// 1-based face id in the same handle-scoped dense namespace as
    /// [`FaceMetadataContract::face_id`] (contract D7.3).
    pub face_id: u32,
    /// The evaluated parameter pair.
    pub u: f64,
    /// The evaluated parameter pair.
    pub v: f64,
    /// The evaluated point in mm.
    pub point_mm: [f64; 3],
    /// The unit surface normal (as oriented by the backend, which must say which convention).
    pub normal: [f64; 3],
    /// Gaussian curvature `K = k_max * k_min`, `NaN` when undefined.
    pub gaussian_curvature: f64,
    /// Mean curvature `H = (k_max + k_min) / 2`, `NaN` when undefined.
    pub mean_curvature: f64,
    /// Largest principal curvature, `NaN` when undefined.
    pub max_curvature: f64,
    /// Smallest principal curvature, `NaN` when undefined.
    pub min_curvature: f64,
    /// Principal direction of [`Self::max_curvature`], `NaN` components when undefined.
    pub max_direction: [f64; 3],
    /// Principal direction of [`Self::min_curvature`], `NaN` components when undefined.
    pub min_direction: [f64; 3],
    /// Continuity implied by what is defined **at this point**.
    pub point_continuity: SurfaceContinuityTag,
    /// Continuity of the face's support surface away from the point.
    pub surface_continuity: SurfaceContinuityTag,
}

/// Minimum distance between two selections of faces (one face each in the common case).
///
/// Produced by [`GeometryKernelTrait::min_distance_subshapes`]. `exact` and `error_bound_mm` are
/// part of the answer, not diagnostics: a backend that can only bound the distance must say so
/// (`exact = false`, a non-zero bound) instead of presenting an approximation as the measure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubshapeDistanceContract {
    /// Minimum distance in mm (an upper bound of the true minimum when `exact` is false).
    pub distance_mm: f64,
    /// Closest point on the first selection, in mm.
    pub point_a_mm: [f64; 3],
    /// Closest point on the second selection, in mm.
    pub point_b_mm: [f64; 3],
    /// The face ids the distance was measured between.
    pub face_a: Vec<u32>,
    /// The face ids the distance was measured between.
    pub face_b: Vec<u32>,
    /// How the backend computed the number (e.g. `exact_brep_triangle_mesh`).
    pub method: String,
    /// `true` when `distance_mm` is the exact minimum; `false` when it is an upper bound.
    pub exact: bool,
    /// Certified bound on `|reported - true|` in mm; `0.0` for an exact answer.
    pub error_bound_mm: f64,
}

/// The exact drafting B-Rep of one solid, plus the capability facts a drafting consumer needs.
///
/// Produced by [`GeometryKernelTrait::extract_drafting_brep`]. The exact geometry travels as the
/// backend's own ISO 10303-21 payload (`step`): that is the only lossless carrier both backends can
/// produce without a second geometry model, and the drafting layer re-reads it into its exact
/// B-Rep. The remaining fields are **measurements of that payload**, so a caller can decide which
/// channels are really exact instead of guessing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftingBrepContract {
    /// The exact ISO 10303-21 text carrying the surfaces and 3D curves (never a faceted body
    /// unless `representation` says so).
    pub step: String,
    /// What the payload really is: `MANIFOLD_SOLID_BREP`, `BREP_WITH_VOIDS` or `FACETED_BREP`.
    pub representation: String,
    /// Faces in the payload.
    pub face_count: usize,
    /// Edges in the payload.
    pub edge_count: usize,
    /// Shells (outer + voids).
    pub shell_count: usize,
    /// Solids.
    pub solid_count: usize,
    /// Support-surface class of each face, in the payload's face order (e.g. `plane`, `cylinder`).
    pub face_surfaces: Vec<String>,
    /// Faces whose support surface is analytic or B-spline (i.e. exact, not faceted).
    pub exact_surface_face_count: usize,
    /// Faces whose support surface is a B-spline surface.
    pub bspline_face_count: usize,
    /// The backend's own solid check on the same version (`BRepCheck_Analyzer` on OCCT).
    pub is_valid_solid: bool,
    /// Largest finite tolerance in mm the backend reports for this body.
    pub max_tolerance_mm: f64,
    /// Volume of the rebuilt drafting mesh in mm³ (the divergence integral over its triangles).
    ///
    /// Published next to [`Self::backend_volume_mm3`] so a consumer can see the measured fidelity of
    /// the reconstruction instead of trusting it.
    ///
    /// # This pair exposes a **known defect**, not a tolerance that was chosen
    ///
    /// The exact geometry of the reconstruction is faithful — for a body whose surfaces are planes,
    /// cylinders and cones the two numbers are bit-identical (measured: a single-edge R2 fillet,
    /// `399931.327412` mm³ on both sides) — but the drafting tessellator mis-trims a **trimmed
    /// spherical corner blend**, the patch a rolling-ball fillet leaves where three fillets meet.
    /// Tracked as `OPEN-TESS-01` (own work package). Measured deficits on real OCCT output:
    ///
    /// | body                              | backend volume | rebuilt volume | relative |
    /// |-----------------------------------|----------------|----------------|----------|
    /// | 100 × 80 × 50, R1 on all 12 edges | 399803.905545  | 395004.335091  | 1.20 %   |
    /// | 20 × 20 × 10, R2 on all 12 edges  | 3839.032405    | 3503.471298    | 8.74 %   |
    ///
    /// Consequences a consumer must respect:
    ///
    /// * the backend's volume in [`Self::backend_volume_mm3`] is the authoritative one; the rebuilt
    ///   number exists so the difference is **measurable**, never to be quoted as the body's volume;
    /// * the drawing / HLR / IGES / section channels read the **exact** B-Rep (surfaces, curves,
    ///   topology) and do not read this volume at all;
    /// * a backend that publishes this pair may only guard *gross* inconsistency (a dropped shell, a
    ///   flipped face, a wrong body measure tens of percent). The 20 % bound an implementation
    ///   currently uses is a **temporary gross-failure guard, not a precision promise**; when
    ///   `OPEN-TESS-01` is fixed the guard must be tightened to `1e-6`.
    pub rebuilt_volume_mm3: f64,
    /// The owning backend's own volume measurement for the same handle, in mm³.
    pub backend_volume_mm3: f64,
    /// Where the payload came from (`analytic_exact_brep`, `occt_step_ap214`, …).
    pub source: String,
}

// ============================================================================
// 5. Core Kernel Trait & Deterministic Mock Implementation
// ============================================================================

pub trait GeometryKernelTrait: Send + Sync {
    fn create_box(&self, dx: f64, dy: f64, dz: f64, feature_tag: &str) -> Result<u64, String>;
    fn create_cylinder(
        &self,
        radius: f64,
        height: f64,
        center: [f64; 3],
        axis: [f64; 3],
        feature_tag: &str,
    ) -> Result<u64, String>;
    fn extrude_polygon(
        &self,
        pts_2d: &[[f64; 2]],
        plane_origin: [f64; 3],
        plane_normal: [f64; 3],
        distance: f64,
        draft_deg: f64,
        feature_tag: &str,
    ) -> Result<u64, String>;

    // ========================================================================
    // Contract v3.5 (D18, additive): the three closed analytic *surface* primitives.
    //
    // Parameter domains and the normal convention are normative in
    // `docs/evidence/T15.0b_contract.md` §「Contract v3.5」D18. In short:
    //
    // * `sphere_solid(radius, center)`: ball of `radius` about `center`; outward unit normal at
    //   surface point `p` is `(p - center)/|p - center|`; Gauss curvature `1/radius^2`.
    // * `cone_solid(r1, r2, height, center, axis)`: right circular frustum whose **base** circle
    //   (radius `r1`) is centred at `center` and whose top circle (radius `r2`) is at
    //   `center + axis_unit*height`; `r2 == 0` is the apex cone. Outward unit normal of the
    //   lateral surface makes the half-angle `alpha = atan((r2-r1)/height)` with the base plane
    //   normal: `n = cos(alpha)*radial - sin(alpha)*axis_unit`; volume
    //   `pi*h*(r1^2 + r1*r2 + r2^2)/3`.
    // * `torus_solid(major_radius, minor_radius, center, axis)`: ring of tube radius `r` swept at
    //   distance `R` about `axis` through `center`; outward unit normal at the tube point with
    //   tube angle `v` is `cos(v)*radial + sin(v)*axis_unit`; volume `2*pi^2*R*r^2`; Gaussian
    //   curvature `cos(v)/(r*(R + r*cos v))`.
    //
    // Every method validates its parameters and returns `Err` (never a degenerate body) for a
    // non-finite or non-positive radius/dimension, `r1 <= 0`, `r2 < 0`, `minor_radius >=
    // major_radius` (self-intersecting torus), or a zero-length axis. A zero-length axis is an
    // explicit `Err` and is **never** substituted with `+Z` (contract v3.5.1 D18.1 erratum); a
    // backend that cannot honour the requested frame must refuse instead of silently rotating the
    // body. The defaults are explicit
    // `Err(Unsupported)` per contract D17 so a backend that cannot build a surface primitive
    // refuses instead of returning a faceted stand-in under the analytic name.
    // ========================================================================

    /// Closed ball of `radius` about `center` (contract v3.5 D18 #1). The default is `Err`.
    fn sphere_solid(&self, _radius: f64, _center: [f64; 3], _feature_tag: &str) -> Result<u64, String> {
        Err("sphere_solid: unsupported by this kernel (contract v3.5 D18 #1)".into())
    }

    /// Right circular frustum / apex cone (contract v3.5 D18 #2). The default is `Err`.
    fn cone_solid(
        &self,
        _r1: f64,
        _r2: f64,
        _height: f64,
        _center: [f64; 3],
        _axis: [f64; 3],
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err("cone_solid: unsupported by this kernel (contract v3.5 D18 #2)".into())
    }

    /// Torus of major radius `R` and minor radius `r < R` (contract v3.5 D18 #3). Default `Err`.
    fn torus_solid(
        &self,
        _major_radius: f64,
        _minor_radius: f64,
        _center: [f64; 3],
        _axis: [f64; 3],
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err("torus_solid: unsupported by this kernel (contract v3.5 D18 #3)".into())
    }

    // ========================================================================
    // Contract v3.10 (D23, additive; WP-22.1): free-form surfacing.
    //
    // Every method below is **new** and every one carries a default `Err`, so no existing backend
    // changes behaviour and no existing signature moves (D17 rule 1: a backend that cannot do the
    // operation refuses, it does not return a faceted stand-in or the input handle).
    //
    // The results are **handles**, exactly like every other constructive operation: the body is a
    // real `TopoDS_Solid` in the backend's table. An operation that legitimately produces more than
    // one body (`surface_split`) returns one handle per piece — pieces are never merged or dropped.
    //
    // The `*_report` variants additionally return the measurements the backend actually made, so a
    // caller can prove the result instead of trusting the return code:
    //
    // * `surface_fillet_report` — contours / fillet surfaces / measured volume;
    // * `surface_patch_report` — boundary count, loops, and the builder's G0/G1/G2 residuals;
    // * `surface_section_radii` — the radii of the arcs in a cross-section of the **finished**
    //   body, which is how a variable-radius fillet is checked from the outside.
    // ========================================================================

    /// Guides a sweep: sweeps `profile` along `spine` (`BRepOffsetAPI_MakePipeShell`).
    ///
    /// `frame` is one of `"corrected_frenet"`, `"frenet"`, `"constant_binormal"`, `"discrete"`;
    /// an unknown token is an `Err` (never a silent default). `make_solid` asks the backend to close
    /// the swept shell into a solid; a backend that cannot hold a shell must refuse when it is
    /// `false` rather than pretend the shell is a solid. The default is `Err`.
    fn surface_pipe_shell(&self, _spine: u64, _profile: u64, _frame: &str, _make_solid: bool) -> Result<u64, String> {
        Err("surface_pipe_shell: unsupported by this kernel (contract v3.10 D23.1)".into())
    }

    /// Patches a hole: removes `removed_faces` (1-based) then fills the resulting boundary loop
    /// with an N-sided surface of the requested continuity (`BRepOffsetAPI_MakeFilling`).
    ///
    /// `continuity` is `"G0"`, `"G1"` or `"G2"`; an unknown token is an `Err`. `loop_index` picks
    /// the free boundary loop when the opened body has more than one. `close_solid` sews the patch
    /// back into the body. A continuity the supports cannot carry (G1 across perpendicular walls)
    /// must be an `Err`, never a patch reported as G1. The default is `Err`.
    fn surface_patch_hole(
        &self,
        _body: u64,
        _removed_faces: &[u32],
        _continuity: &str,
        _loop_index: usize,
        _close_solid: bool,
    ) -> Result<u64, String> {
        Err("surface_patch_hole: unsupported by this kernel (contract v3.10 D23.2)".into())
    }

    /// Same as [`Self::surface_patch_hole`], with the measured continuity residuals.
    ///
    /// `residual` is `[G0 mm, G1 rad, G2 1/mm]` as reported by the builder; a caller that needs to
    /// publish a continuity claim must quote these numbers. The default is `Err`.
    fn surface_patch_report(
        &self,
        _body: u64,
        _removed_faces: &[u32],
        _continuity: &str,
        _loop_index: usize,
        _close_solid: bool,
    ) -> Result<(u64, [f64; 3]), String> {
        Err("surface_patch_report: unsupported by this kernel (contract v3.10 D23.2)".into())
    }

    /// Splits `object` by `tool` and returns **every** piece.
    ///
    /// `Ok(vec![object])` is a lie: a tool that never reaches the object must be an `Err`, because
    /// there is no trim to report. The default is `Err`.
    fn surface_split(&self, _object: u64, _tool: u64) -> Result<Vec<u64>, String> {
        Err("surface_split: unsupported by this kernel (contract v3.10 D23.3)".into())
    }

    /// Offsets `body` by `offset_mm` (`BRepOffsetAPI_MakeOffsetShape`). A zero or non-finite offset
    /// is an `Err`. The default is `Err`.
    fn surface_offset(&self, _body: u64, _offset_mm: f64) -> Result<u64, String> {
        Err("surface_offset: unsupported by this kernel (contract v3.10 D23.4)".into())
    }

    /// Hollows `body` by `thickness_mm`, opening the 1-based `closing_faces`
    /// (`BRepOffsetAPI_MakeThickSolid`). A non-positive thickness is an `Err`. The default is `Err`.
    fn surface_thick_solid(&self, _body: u64, _thickness_mm: f64, _closing_faces: &[u32]) -> Result<u64, String> {
        Err("surface_thick_solid: unsupported by this kernel (contract v3.10 D23.5)".into())
    }

    /// Fillets `edges` with a per-edge **radius law** (`BRepFilletAPI_MakeFillet`).
    ///
    /// `laws[i]` is the radius sequence along `edges[i]`, first vertex to last. A law with fewer
    /// than two stations, or with a non-finite/non-positive radius, is an `Err` — a constant radius
    /// is a different operation and is never substituted. The default is `Err`.
    fn surface_variable_fillet(&self, _body: u64, _edges: &[u32], _laws: &[Vec<f64>]) -> Result<u64, String> {
        Err("surface_variable_fillet: unsupported by this kernel (contract v3.10 D23.6)".into())
    }

    /// Same as [`Self::surface_variable_fillet`], with the contours, fillet-surface count and
    /// measured volume the builder reported. The default is `Err`.
    fn surface_fillet_report(
        &self,
        _body: u64,
        _edges: &[u32],
        _laws: &[Vec<f64>],
    ) -> Result<(u64, u32, u32, f64), String> {
        Err("surface_fillet_report: unsupported by this kernel (contract v3.10 D23.6)".into())
    }

    /// Drafts `body` about its largest planar face (`BRepOffsetAPI_MakeDraft`).
    ///
    /// A draft surface is open by nature; `as_solid` asks the backend to sew it into the body, and a
    /// backend that cannot close it must refuse rather than cap it with an invented face. The
    /// default is `Err`.
    fn surface_draft(
        &self,
        _body: u64,
        _direction: [f64; 3],
        _angle_deg: f64,
        _length_max_mm: f64,
        _as_solid: bool,
    ) -> Result<u64, String> {
        Err("surface_draft: unsupported by this kernel (contract v3.10 D23.7)".into())
    }

    /// Builds a **periodic** NURBS body from `net` (`Geom_BSplineSurface::SetUPeriodic`).
    ///
    /// `periodic_u` selects the periodic direction; the control net must close in that direction,
    /// and a net that does not is an `Err` (OCCT would otherwise build a torn shell and call it
    /// periodic). `thickness_mm > 0` builds a wall solid, `<= 0` closes the patch into the solid it
    /// encloses. The default is `Err`.
    fn surface_periodic_nurbs(
        &self,
        _net: &NurbsPatchInput<'_>,
        _periodic_u: bool,
        _thickness_mm: f64,
    ) -> Result<u64, String> {
        Err("surface_periodic_nurbs: unsupported by this kernel (contract v3.10 D23.8)".into())
    }

    /// Section `body` with the plane `(origin, normal)` and return the radius of every arc in the
    /// intersection, plus the number of section edges examined.
    ///
    /// This is the measurement channel for a variable-radius fillet: the radii come from the
    /// finished body's cross-sections, so they cannot echo the radius law the builder was given.
    /// The default is `Err`.
    fn surface_section_radii(
        &self,
        _body: u64,
        _origin: [f64; 3],
        _normal: [f64; 3],
    ) -> Result<(Vec<f64>, u32), String> {
        Err("surface_section_radii: unsupported by this kernel (contract v3.10 D23.9)".into())
    }

    /// Serialises a handle into the backend's own B-Rep bytes, for external instruments.
    ///
    /// The default is `Err`: a backend without an exact B-Rep has nothing lossless to hand out.
    fn surface_brep_bytes(&self, _handle: u64) -> Result<Vec<u8>, String> {
        Err("surface_brep_bytes: unsupported by this kernel (contract v3.10 D23.10)".into())
    }

    /// WP-K9 / R24 (contract v3.7 D20.1): the per-entity tolerance model of `handle`.
    ///
    /// The default is an explicit `Err` (D17 rule 1): a backend that cannot state its tolerances
    /// must refuse, never return an empty or all-zero report that a consumer would read as
    /// "exact". The returned report must satisfy [`ToleranceReportContract::validate`].
    fn tolerance_report(
        &self,
        _handle: u64,
    ) -> Result<crate::contract_v3_7::tolerance::ToleranceReportContract, String> {
        Err("tolerance_report: unsupported by this kernel (contract v3.7 D20.1)".into())
    }

    /// WP-K9 / R24 (contract v3.7 D20.3): sew `handle` at `target_tolerance_mm`.
    ///
    /// Returns a **new** handle plus the report; `Ok(base_handle)` is a LIE and is not allowed
    /// (D20.3.4: a sewing pass that changed nothing must return `Err` or the unchanged handle with
    /// `status = not_sealed` and a warning). The default is an explicit `Err`.
    fn sew_solid(
        &self,
        _handle: u64,
        _target_tolerance_mm: f64,
    ) -> Result<(u64, crate::contract_v3_7::tolerance::SewReportContract), String> {
        Err("sew_solid: unsupported by this kernel (contract v3.7 D20.3)".into())
    }

    // ========================================================================
    // Contract v3.6 (D19, additive): NURBS control-net input (WP-K8).
    //
    // Both methods take a [`NurbsPatchInput`] — a tensor-product control net with explicit
    // degrees, expanded clamped knot vectors and optional weights. The *only* accepted normals
    // and closure rules are the ones documented on that struct; a net that violates them, or a
    // backend that cannot build an exact `Geom_BSplineSurface`, must return an explicit `Err`.
    //
    // * `nurbs_patch`: the net is **open** in at least one direction; the returned handle is the
    //   one-sided wall solid of `thickness_mm` mm built on the `+du x +dv` side of the surface.
    //   The wall volume is the product of the patch area and the thickness for a planar patch.
    // * `nurbs_surface_solid`: the net is **closed** (first/last rows or columns coincide); the
    //   returned handle is the solid the surface encloses.
    //
    // Neither method may silently fall back to a faceted or interpolated stand-in: the default
    // implementation is an explicit `Err`, so a backend that cannot honour the control net refuses
    // instead of substituting a different surface (contract D17 #3).
    // ========================================================================

    /// Open NURBS patch thickened into a wall solid (contract v3.6 D19 #1). Default `Err`.
    fn nurbs_patch(&self, _net: &NurbsPatchInput<'_>, _thickness_mm: f64, _feature_tag: &str) -> Result<u64, String> {
        Err("nurbs_patch: unsupported by this kernel (contract v3.6 D19 #1)".into())
    }

    /// Closed NURBS patch and the solid it encloses (contract v3.6 D19 #2). Default `Err`.
    fn nurbs_surface_solid(&self, _net: &NurbsPatchInput<'_>, _feature_tag: &str) -> Result<u64, String> {
        Err("nurbs_surface_solid: unsupported by this kernel (contract v3.6 D19 #2)".into())
    }

    // ========================================================================
    // Contract v3.9 (D22, additive): involute gears, helical sweeps and metric
    // threads (WP-I8).
    //
    // All three build **true curved B-Rep** bodies:
    //
    // * `involute_gear_solid`: the flanks are the involute of the base circle, built as real
    //   curves (a B-spline curve interpolating the exact involute, or an exact representation if
    //   a backend has one) — never a flank polyline. The body must export to STEP with real
    //   curve/surface entities (`B_SPLINE_CURVE_WITH_KNOTS`, `CIRCLE`, `LINE`, ...), not only
    //   `FACETED_BREP`/planar facets.
    // * `helical_solid`: the screw sweep of a closed planar profile — a true helical body.
    // * `metric_thread_solid`: a core cylinder plus a helically swept trapezoidal ridge. A plain
    //   cylinder is NOT a thread and must never be returned in place of one.
    //
    // Every method's default implementation is an explicit `Err`, so a backend without the
    // capability refuses instead of substituting a faceted approximation (contract D17 #3).
    // ========================================================================

    /// True involute spur gear body (contract v3.9 D22 #1). Default `Err`.
    fn involute_gear_solid(&self, _spec: &InvoluteGearSpec, _feature_tag: &str) -> Result<u64, String> {
        Err("involute_gear_solid: unsupported by this kernel (contract v3.9 D22 #1)".into())
    }

    /// Helical sweep body (screw sweep of a closed planar profile; contract v3.9 D22 #2).
    /// Default `Err`.
    fn helical_solid(&self, _spec: &HelicalSweepSpec, _feature_tag: &str) -> Result<u64, String> {
        Err("helical_solid: unsupported by this kernel (contract v3.9 D22 #2)".into())
    }

    /// Metric triangular thread body (core cylinder + helically swept ridge; contract v3.9
    /// D20 #3). Default `Err`.
    fn metric_thread_solid(&self, _spec: &MetricThreadSpec, _feature_tag: &str) -> Result<u64, String> {
        Err("metric_thread_solid: unsupported by this kernel (contract v3.9 D22 #3)".into())
    }

    fn boolean_op(
        &self,
        base_handle: u64,
        tool_handle: u64,
        op: ConstructiveOpKind,
        feature_tag: &str,
    ) -> Result<u64, String>;
    fn apply_fillet(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        radius_mm: f64,
        feature_tag: &str,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String>;
    fn apply_chamfer(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        distance_mm: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let _ = (selector, distance_mm, feature_tag);
        Ok(base_handle)
    }
    fn revolve_profile(
        &self,
        _profile_rz: &[[f64; 2]],
        _axis_origin: [f64; 3],
        _axis_dir: [f64; 3],
        _angle_deg: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err("revolve_profile not implemented for this kernel".into())
    }
    fn sweep_profile(
        &self,
        _profile_2d: &[[f64; 2]],
        _path_3d: &[[f64; 3]],
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err("sweep_profile not implemented for this kernel".into())
    }
    fn loft_sections(&self, _sections: &[Vec<[f64; 3]>], _feature_tag: &str) -> Result<u64, String> {
        Err("loft_sections not implemented for this kernel".into())
    }
    fn mirror_solid(
        &self,
        base_handle: u64,
        _plane_origin: [f64; 3],
        _plane_normal: [f64; 3],
        _merge_union: bool,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Ok(base_handle)
    }
    fn translate_solid(&self, base_handle: u64, _delta: [f64; 3], _feature_tag: &str) -> Result<u64, String> {
        Ok(base_handle)
    }

    /// Rotates `h` about the given axis through the **world origin** by `angle_deg` **degrees**
    /// (right-hand rule), returning a *new* handle (contract v3.2, D11 #21).
    ///
    /// `axis` must be a finite, non-zero direction; the implementation normalises it. The source
    /// handle stays valid and keeps its topology ids.
    ///
    /// The default is an explicit `Err`: a backend that cannot rotate must refuse rather than
    /// return the untransformed handle — a silent no-op would be a LIE (contract D17 #5).
    fn rotate_solid(
        &self,
        _base_handle: u64,
        _axis: [f64; 3],
        _angle_deg: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err("rotate_solid: unsupported by this kernel (contract v3.2 D11 #21)".into())
    }

    /// Uniformly scales `h` about the **world origin** by `factor` (dimensionless, `> 0`),
    /// returning a *new* handle (contract v3.2, D11 #22).
    ///
    /// The bbox scales by `factor` (component-wise, including the min corner), volume and mass by
    /// `factor^3`, surface area by `factor^2`; density is unchanged. The source handle stays valid.
    ///
    /// The default is an explicit `Err` for the same honesty reason as [`Self::rotate_solid`].
    fn scale_solid(&self, _base_handle: u64, _factor: f64, _feature_tag: &str) -> Result<u64, String> {
        Err("scale_solid: unsupported by this kernel (contract v3.2 D11 #22)".into())
    }
    fn apply_shell(
        &self,
        base_handle: u64,
        open_faces: &SemanticSelectorContract,
        thickness_mm: f64,
        feature_tag: &str,
    ) -> Result<u64, String>;
    fn query_selector(&self, handle: u64, selector: &SemanticSelectorContract) -> Result<Vec<u32>, String>;
    fn export_snapshot(
        &self,
        handle: u64,
        step_index: usize,
        feature_name: &str,
        op_kind: ConstructiveOpKind,
        span: SourceSpanContract,
    ) -> Result<ConstructiveStepSnapshot, String>;

    // ========================================================================
    // Phase 15A additions (contract D11). All six carry a default `Err` so that
    // read-only kernels such as `DeterministicMockKernel` keep compiling and so
    // that a backend only advertises the channels it really implements.
    // ========================================================================

    /// Mass properties and watertightness proxy of `h`.
    ///
    /// The handle's owning backend answers; metrics are never borrowed from another backend
    /// (contract D16 #16). `inertia_world_origin_unit_density` is `None` on backends that do
    /// not integrate second moments — `None` means "unavailable", never "zero" (contract D5).
    fn solid_metrics(&self, _h: u64) -> Result<SolidMetricsContract, String> {
        Err("solid_metrics not implemented".into())
    }

    /// Assigns (or clears) the material density in kg/m³ used by [`Self::export_snapshot`].
    ///
    /// `None` clears the assignment: product snapshots then fall back to the documented default
    /// material ([`DEFAULT_MATERIAL_DENSITY_KG_M3`], structural steel) and label it
    /// `density_source = AssumedDefault`; only a backend export that is handed no density at all
    /// leaves the mass fields unset. A density that is not finite or not positive is an `Err`
    /// (a mass computed from it would be meaningless). The default implementation is
    /// `Err` because a backend that stores no material data must say so instead of pretending.
    fn set_mass_density_kg_m3(&self, _density_kg_m3: Option<f64>) -> Result<(), String> {
        Err("set_mass_density_kg_m3 is not implemented by this kernel".into())
    }

    /// Current material density in kg/m³, or `None` when no density has been assigned.
    fn mass_density_kg_m3(&self) -> Option<f64> {
        None
    }

    /// Triangle mesh of `h`, mapped field-by-field onto [`TessellatedSolidContract`].
    ///
    /// `triangle_face_ids` must use the same per-handle dense id remapping as
    /// [`Self::face_metadata`] and [`Self::query_selector`] (contract D7.3).
    fn solid_mesh(&self, _h: u64) -> Result<TessellatedSolidContract, String> {
        Err("solid_mesh not implemented".into())
    }

    /// Per-face metadata of `h`.
    ///
    /// `face_id` is a **dense `u32` remapping that is only valid within the current version of
    /// this handle** (contract D7.3): it is the 1-based position of the face in the owning
    /// backend's iteration order, and it is shared with [`Self::query_selector`],
    /// [`Self::edge_metadata`] and [`Self::export_snapshot`]. It is not a persistent id and must
    /// be re-read after any operation that replaces the handle.
    fn face_metadata(&self, _h: u64) -> Result<Vec<FaceMetadataContract>, String> {
        Err("face_metadata not implemented".into())
    }

    /// Per-edge metadata of `h`.
    ///
    /// `edge_id` and `adjacent_face_ids` use the same handle-scoped dense `u32` remapping as
    /// [`Self::face_metadata`] (contract D7.3) — valid only within the current version of `h`.
    fn edge_metadata(&self, _h: u64) -> Result<Vec<EdgeMetadataContract>, String> {
        Err("edge_metadata not implemented".into())
    }

    /// TNP (register M08 / R55; WP-18.3): the persistent names of `h`'s faces and edges.
    ///
    /// The default implementation is the shared rule of [`crate::persistent_ids`]: it reads the
    /// [`Self::face_metadata`] / [`Self::edge_metadata`] channel of the *same* handle version and
    /// collects the names each backend stamped into `persistent_id`. It therefore **adds no new
    /// obligation to a backend**: a backend that publishes names answers for free, and one that
    /// does not fails inside [`PersistentIdMapContract::from_metadata`] with a stated reason
    /// ("this backend publishes no TNP names") instead of an empty map that reads as "nothing to
    /// bind" (contract D17). A backend that can name topology by a stronger scheme (a real feature
    /// history) may override this, but the map must keep the same meaning: unique names, one per
    /// entity, comparable only inside the population that produced them.
    fn persistent_ids(&self, h: u64) -> Result<crate::persistent_ids::PersistentIdMapContract, String> {
        let faces = self.face_metadata(h)?;
        let edges = self.edge_metadata(h)?;
        crate::persistent_ids::PersistentIdMapContract::from_metadata(&faces, &edges)
    }

    /// TNP re-bind (WP-18.3): carry the names of `before` onto `rebuilt`.
    ///
    /// `before` and `rebuilt` must be two handle versions of the **same** body (the same backend,
    /// typically a body and its parameter-edited rebuild). The answer is a per-entity report:
    /// `bound` entries carry the rebuilt ordinal, `lost` entries say a name could not be re-bound.
    /// Losing a name is a recoverable event (the caller re-selects); silently binding a feature to
    /// a different face is not, so nothing here is ever matched by ordinal or by coordinates. The
    /// default reads both maps through [`Self::persistent_ids`] and applies the shared rule.
    fn rebind_persistent_ids(
        &self,
        before: u64,
        rebuilt: u64,
    ) -> Result<crate::persistent_ids::PersistentRebindContract, String> {
        let old = self.persistent_ids(before)?;
        let new = self.persistent_ids(rebuilt)?;
        Ok(crate::persistent_ids::rebind(&old, &new))
    }

    /// Serialises `h` to ISO 10303-21 STEP bytes (contract D11 — OCCT is the export authority).
    fn write_step(&self, _h: u64) -> Result<Vec<u8>, String> {
        Err("write_step not implemented".into())
    }

    /// Imports STEP bytes and returns a new handle to the imported solid.
    ///
    /// Implementations must reject an empty import: a STEP file that yields no solid, or a
    /// silently empty one (`volume <= 0` or no faces), is an `Err`, not a successful import
    /// (contract D9 decision 3 / D11).
    fn read_step(&self, _bytes: &[u8]) -> Result<u64, String> {
        Err("read_step not implemented".into())
    }

    // ========================================================================
    // WP-18.2 / M17 additions (contract v4.0). All five carry a default `Err`
    // for the same honesty reason as the Phase 15A block above: a backend that
    // cannot answer says so instead of approximating, and every existing
    // implementation keeps compiling untouched (additive-only change).
    // ========================================================================

    /// Planar cross-section of `h` by the plane `(origin, normal)`.
    ///
    /// `total_length_mm` must be the backend's own exact integration of the real intersection
    /// edges; a polyline chord length is not an acceptable substitute. A degenerate plane (zero or
    /// non-finite normal, non-finite origin) and a plane that misses the body are `Err`, never an
    /// empty `Ok` (an empty section would read as "the body is not there").
    fn section_cut(&self, _h: u64, _origin: [f64; 3], _normal: [f64; 3]) -> Result<SectionCutContract, String> {
        Err("section_cut not implemented".into())
    }

    /// Surface value, normal and G0/G1/G2 geometry at `(u, v)` on face `face_id` of `h`.
    ///
    /// `face_id` uses the same handle-scoped dense namespace as [`Self::face_metadata`] (contract
    /// D7.3). A point where the normal is undefined is `Err`; a point where the normal exists but
    /// the curvature does not is `Ok` with `NaN` curvatures (see [`SurfaceAnalysisContract`]).
    fn surface_analysis(&self, _h: u64, _face_id: u32, _u: f64, _v: f64) -> Result<SurfaceAnalysisContract, String> {
        Err("surface_analysis not implemented".into())
    }

    /// Minimum distance between the faces `faces_a` of `a` and `faces_b` of `b`.
    ///
    /// Empty selections, unknown face ids and a backend that cannot see the requested sub-shapes
    /// are `Err`. An answer that is only an upper bound must set
    /// [`SubshapeDistanceContract::exact`] to `false` and publish `error_bound_mm`; it must never
    /// be reported as exact.
    fn min_distance_subshapes(
        &self,
        _a: u64,
        _b: u64,
        _faces_a: &[u32],
        _faces_b: &[u32],
    ) -> Result<SubshapeDistanceContract, String> {
        Err("min_distance_subshapes not implemented".into())
    }

    /// IGES 5.3 (fixed-column ASCII) bytes of `h`, carrying entities Type 126 / 128 / 144.
    ///
    /// A backend that cannot express the body's surfaces in that dialect must `Err` with the name
    /// of the surface class it cannot represent, instead of emitting a partially empty file.
    fn export_iges_bytes(&self, _h: u64, _part_name: &str) -> Result<Vec<u8>, String> {
        Err("export_iges_bytes not implemented".into())
    }

    /// The exact drafting B-Rep of `h` (surfaces + 3D curves + shell structure) for the
    /// HLR / drawing / section / IGES channels.
    ///
    /// This is the channel that removes the M17 split: the product no longer has to ask "is this
    /// handle analytic?", it asks the owning backend for its own exact geometry. A backend with no
    /// exact representation (a mesh-only body, or one whose surfaces cannot be written losslessly)
    /// must `Err` with the reason.
    fn extract_drafting_brep(&self, _h: u64) -> Result<DraftingBrepContract, String> {
        Err("extract_drafting_brep not implemented".into())
    }
}

pub struct DeterministicMockKernel;

impl GeometryKernelTrait for DeterministicMockKernel {
    fn create_box(&self, _dx: f64, _dy: f64, _dz: f64, _tag: &str) -> Result<u64, String> {
        Ok(1)
    }
    fn create_cylinder(&self, _r: f64, _h: f64, _c: [f64; 3], _a: [f64; 3], _tag: &str) -> Result<u64, String> {
        Ok(2)
    }
    fn extrude_polygon(
        &self,
        _pts: &[[f64; 2]],
        _o: [f64; 3],
        _n: [f64; 3],
        _d: f64,
        _dr: f64,
        _tag: &str,
    ) -> Result<u64, String> {
        Ok(3)
    }
    fn boolean_op(&self, base: u64, _tool: u64, _op: ConstructiveOpKind, _tag: &str) -> Result<u64, String> {
        Ok(base + 10)
    }
    fn apply_fillet(
        &self,
        base: u64,
        _sel: &SemanticSelectorContract,
        r: f64,
        tag: &str,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
        let warn = if r > 8.0 {
            Some(SelfHealingWarningContract {
                feature_name: tag.to_string(),
                requested_value_mm: r,
                fallback_value_mm: 7.4,
                reason: "Mock ribbon self-intersection above 7.5mm".into(),
                offending_edge_ids: vec![1, 2, 3, 4],
                suggested_code_patch: "fillet(radius = 7.4mm)".into(),
            })
        } else {
            None
        };
        Ok((base + 100, warn))
    }
    fn apply_shell(&self, base: u64, _open: &SemanticSelectorContract, _t: f64, _tag: &str) -> Result<u64, String> {
        Ok(base + 200)
    }
    fn query_selector(&self, _handle: u64, _selector: &SemanticSelectorContract) -> Result<Vec<u32>, String> {
        Ok(vec![1, 2, 3, 4])
    }
    fn export_snapshot(
        &self,
        handle: u64,
        step_index: usize,
        feature_name: &str,
        op_kind: ConstructiveOpKind,
        span: SourceSpanContract,
    ) -> Result<ConstructiveStepSnapshot, String> {
        let vol = 120.0 * 70.0 * 55.0 - (handle as f64) * 100.0;
        Ok(ConstructiveStepSnapshot {
            step_index,
            feature_name: feature_name.to_string(),
            op_kind,
            source_span: span,
            volume_before_mm3: vol + 1500.0,
            volume_after_mm3: vol,
            volume_delta_mm3: -1500.0,
            surface_area_mm2: 38400.0,
            center_of_mass_mm: [0.0, 0.0, 27.5],
            bbox_min_mm: [-60.0, -35.0, 0.0],
            bbox_max_mm: [60.0, 35.0, 55.0],
            is_watertight: true,
            execution_time_ms: 4.2,
            main_solid_mesh: TessellatedSolidContract {
                positions: vec![-60.0, -35.0, 0.0, 60.0, -35.0, 0.0, 60.0, 35.0, 0.0, -60.0, 35.0, 55.0],
                normals: vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
                dist_to_intersection: vec![0.5, 1.2, 2.0, 0.1],
                indices: vec![0, 1, 2, 0, 2, 3],
                triangle_face_ids: vec![1, 2],
                edge_polylines: vec![-60.0, -35.0, 0.0, 60.0, -35.0, 0.0, 1.0],
            },
            ghost_tool_mesh: None,
            faces: vec![FaceMetadataContract {
                face_id: 1,
                surface_kind: SurfaceTypeTag::Plane,
                area_mm2: 8400.0,
                centroid_mm: [0.0, 0.0, 55.0],
                normal: [0.0, 0.0, 1.0],
                bbox_min_mm: [-60.0, -35.0, 55.0],
                bbox_max_mm: [60.0, 35.0, 55.0],
                provenance_feature: feature_name.to_string(),
                is_inner_cavity: false,
                cylinder_radius_mm: None,
                persistent_id: None,
            }],
            edges: vec![EdgeMetadataContract {
                edge_id: 1,
                length_mm: 120.0,
                midpoint_mm: [0.0, -35.0, 55.0],
                tangent: [1.0, 0.0, 0.0],
                dihedral_angle_deg: 270.0,
                convexity: EdgeConvexityTag::Convex,
                adjacent_face_ids: vec![1, 2],
                persistent_id: None,
            }],
            healing_warning: None,
            // The deterministic mock carries no material and no integrator: both facts are
            // stated explicitly instead of inventing a mass for the placeholder box.
            density_kg_m3: None,
            mass_kg: None,
            inertia_world_origin_kg_m2: None,
            inertia_components_kg_m2: None,
            mass_property_accuracy: None,
            mass_property_note: Some(NO_DENSITY_ASSIGNED_REASON.to_string()),
            density_source: None,
            representation_honesty: None,
            tolerances: None,
        })
    }
}
