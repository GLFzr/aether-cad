//! WP-D2 / M01+M02 — the assembly entry subset: `part(...)` / `mate(...)`, a mass-aware BOM and a
//! multi-body assembly STEP export.
//!
//! # What this module is
//!
//! * **Entrance**: an `.aether` module can declare `part("NAME", solid = <let>)` (inline geometry)
//!   or `part("NAME", file = "<path>.stp")` (STEP file) plus the four mate constraints
//!   `coincident` / `offset` / `angle` / `parallel`. [`build_assembly`] resolves the parts, computes
//!   their mass through the WP-D1 mass channel and measures every mate.
//! * **BOM** ([`AssemblyBuild::bom`]): part number (`part_number`, defaulting to the instance
//!   name), quantity (instances sharing a part number aggregate into one line), material and mass
//!   (`unit_mass_kg × quantity`). Every mass is `volume × 1e-9 × density` — the documented WP-D1
//!   conversion, reported together with the density and its provenance. A part with no material is
//!   weighted at the documented default structural steel (7850 kg/m³) and labelled
//!   [`MaterialDensitySource::AssumedDefault`], never given an unlabelled density.
//! * **Unsatisfied mates**: every mate is *measured* on the part poses the model declared. An
//!   unsatisfied constraint carries a [`MateSatisfaction::reason`] naming the mate, the residual and
//!   the tolerance. There is **no DOF solver** in this work package (V3 assigns it to WP-I3), so
//!   nothing is silently moved to fake convergence.
//! * **Export** ([`AssemblyBuild::export_step`]): the positioned parts are united into one
//!   `BRepSolid` and written through the WP-S11 body-per-shell STEP writer, so a disjoint N-part
//!   assembly ships N `MANIFOLD_SOLID_BREP` bodies. A degraded (faceted) fallback is refused here:
//!   an assembly file that claims to be an exact B-Rep must be one.
//!
//! # What this module deliberately does not do
//!
//! Interference/clash detection is WP-D3's narrow phase (its state is reported by the assembly
//! model, not re-invented here), the DOF solver is WP-I3, full third-party STEP import is WP-D5
//! (`file=` goes through the engine's own Part 21 subset that produced the file), and there is no
//! assembly-tree/GUI layer (that is the WP-I series).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, MassPropertyAccuracy, MaterialDensitySource,
    DEFAULT_MATERIAL_DENSITY_KG_M3,
};
use aether_kernel::brep::{boolean_brep_with_diagnostics, BRepSolid};
use aether_kernel::exact_features::translate_brep_solid;
use aether_kernel::step_io::{validate_step_exportable_solid, StepPart21Writer};
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::ast::{Expr, MateDecl, MateKindDecl, ModuleAst, NamedArg, PartSourceDecl};
use aether_lang::evaluator::{eval_expr_scalar, parameter_env, IncrementalDagEvaluator};
use nalgebra::Isometry3;

use crate::mates::{AssemblyGraph, AssemblyPartInstance, BomItem, MateConstraint, MateSatisfaction};

/// Default name of an assembly when the caller does not provide one (written into the STEP header).
pub const DEFAULT_ASSEMBLY_NAME: &str = "assembly";

/// Default mate tolerance in mm: a 1 µm residual is "satisfied", anything larger is reported.
pub const DEFAULT_MATE_TOL_MM: f64 = 1e-3;

/// Nominal densities (kg/m³) used to resolve a declared `material = "..."` in a BOM mass.
///
/// These are **nominal handbook values, not measurements** of the caller's material; they exist so
/// a model that names a common material gets a physically sensible mass instead of the steel
/// default. A material that is not listed must carry an explicit `density = ...` (an unknown
/// material is an error, never silently weighted at 7850 kg/m³).
pub const MATERIAL_DENSITY_TABLE: &[(&str, f64)] = &[
    ("steel", 7_850.0),
    ("structural_steel", 7_850.0),
    ("carbon_steel", 7_850.0),
    ("stainless_steel", 7_930.0),
    ("aluminium", 2_700.0),
    ("aluminum", 2_700.0),
    ("brass", 8_500.0),
    ("copper", 8_960.0),
    ("titanium", 4_430.0),
];

/// Normalise a material name for table lookup: lower case, spaces/hyphens become underscores.
fn normalize_material(name: &str) -> String {
    name.trim().to_ascii_lowercase().replace([' ', '-'], "_")
}

/// Resolve the density of a declared material name. `None` for a material not in the documented
/// table (the caller then has to supply `density = ...`).
pub fn material_density_kg_m3(material: &str) -> Option<f64> {
    let key = normalize_material(material);
    MATERIAL_DENSITY_TABLE
        .iter()
        .find_map(|(name, density)| (*name == key).then_some(*density))
}

/// Options of [`build_assembly_with`].
#[derive(Debug, Clone)]
pub struct AssemblyOptions {
    /// Name written into the STEP header/product of the exported assembly.
    pub assembly_name: String,
    /// Directory used to resolve a relative `part(..., file = "...")` path.
    pub base_dir: PathBuf,
}

impl Default for AssemblyOptions {
    fn default() -> Self {
        Self {
            assembly_name: DEFAULT_ASSEMBLY_NAME.to_string(),
            base_dir: PathBuf::from("."),
        }
    }
}

/// One resolved assembly part: instance name, BOM identity, geometry and mass.
#[derive(Debug, Clone)]
pub struct AssemblyPart {
    /// Instance name declared by `part("...")`.
    pub instance_name: String,
    /// BOM part number (`part_number = "..."` when written, otherwise the instance name).
    pub part_number: String,
    /// Declared material label, if any.
    pub material: Option<String>,
    /// Density the mass was computed at, kg/m³.
    pub density_kg_m3: f64,
    /// Provenance of that density (D17).
    pub density_source: MaterialDensitySource,
    /// Note explaining an assumed (default-material) density, `None` when the density was explicit.
    pub density_note: Option<String>,
    /// Volume of this instance, mm³.
    pub volume_mm3: f64,
    /// Mass of this instance, kg.
    pub mass_kg: f64,
    /// How `volume_mm3` / `mass_kg` were obtained (D17 accuracy statement of the mass channel).
    pub mass_accuracy: MassPropertyAccuracy,
    /// Declared placement translation of this instance, mm.
    pub translation_mm: [f64; 3],
    /// Resolved STEP file path when the geometry came from `file = "..."`.
    pub source_path: Option<String>,
    /// The part geometry in its local frame.
    pub solid: BRepSolid,
}

/// A built assembly: parts, BOM, mate satisfaction and the STEP export entry point.
#[derive(Debug, Clone)]
pub struct AssemblyBuild {
    /// Assembly name (STEP header/product when exported).
    pub assembly_name: String,
    /// Resolved part instances, in declaration order.
    pub parts: Vec<AssemblyPart>,
    /// BOM, one line per distinct part number, sorted by part number (deterministic).
    pub bom: Vec<BomItem>,
    /// Total mass of one of every BOM line, kg.
    pub total_mass_kg: f64,
    /// Measured satisfaction of every declared mate, in declaration order.
    pub mates: Vec<MateSatisfaction>,
    /// Default tolerance used for mates that did not declare their own `tol = ...`.
    pub mate_tolerance_mm: f64,
}

/// The result of [`AssemblyBuild::export_step`].
#[derive(Debug, Clone)]
pub struct AssemblyStepExport {
    /// ISO 10303-21 text.
    pub text: String,
    /// Number of `MANIFOLD_SOLID_BREP` entities actually written (one per connected body).
    pub body_count: usize,
    /// Number of `CLOSED_SHELL` entities actually written (one per body).
    pub shell_count: usize,
    /// D17 representation honesty of the export (must be non-degraded for an exact assembly).
    pub honesty: aether_contracts::RepresentationHonesty,
}

impl AssemblyBuild {
    /// Every mate whose measured residual exceeded its tolerance, in declaration order.
    pub fn unsatisfied_mates(&self) -> Vec<&MateSatisfaction> {
        self.mates.iter().filter(|mate| !mate.satisfied).collect()
    }

    /// The BOM line of one part number.
    pub fn bom_line(&self, part_number: &str) -> Option<&BomItem> {
        self.bom.iter().find(|line| line.part_number == part_number)
    }

    /// One resolved part by its instance name.
    pub fn part(&self, instance_name: &str) -> Option<&AssemblyPart> {
        self.parts.iter().find(|part| part.instance_name == instance_name)
    }

    /// Export the assembly as a flat exact STEP file with one `MANIFOLD_SOLID_BREP` per connected
    /// body (the WP-S11 body-per-shell write-out).
    ///
    /// The positioned part solids are united into a single `BRepSolid`; the exact-B-Rep writer then
    /// emits one `CLOSED_SHELL` / `MANIFOLD_SOLID_BREP` per connected component. For an assembly
    /// whose parts are disjoint — the normal case and the pinned witness — that is exactly one body
    /// per part instance. Parts that touch or overlap merge into one connected body, which is what
    /// the geometry says; the returned [`AssemblyStepExport::body_count`] is what was really
    /// written, so a caller can tell the two situations apart instead of assuming N == N.
    ///
    /// This is a *flat* assembly export (a compound of positioned bodies), not the AP242 product
    /// hierarchy of `StepPart21Writer::compile_assembly_to_stp_string`; the WP-D2 contract is
    /// "one MANIFOLD_SOLID_BREP per part", and reusing the S11 shell partition is what guarantees
    /// each part keeps its own shell.
    pub fn export_step(&self) -> Result<AssemblyStepExport, String> {
        if self.parts.is_empty() {
            return Err("assembly STEP export: the assembly has no parts, there is nothing to export".to_string());
        }

        // Position every part in the assembly frame. `translate_brep_solid` keeps the exact B-Rep
        // (and its provenance names) so the S11 partition below still sees each part's topology.
        let mut positioned: Vec<BRepSolid> = Vec::with_capacity(self.parts.len());
        for part in &self.parts {
            if part.translation_mm == [0.0, 0.0, 0.0] {
                positioned.push(part.solid.clone());
            } else {
                positioned.push(translate_brep_solid(
                    &part.solid,
                    part.translation_mm,
                    &format!("{}_placed", part.instance_name),
                ));
            }
        }

        let mut compound = positioned.remove(0);
        for (index, part_solid) in positioned.into_iter().enumerate() {
            let tag = format!("assembly_union_body_{}", index + 2);
            let (united, _ghost, diagnostics) =
                boolean_brep_with_diagnostics(&compound, &part_solid, ConstructiveOpKind::BooleanUnion, &tag, false)
                    .map_err(|error| format!("assembly STEP export: joining the positioned parts failed: {error}"))?;
            if !diagnostics.used_exact_brep {
                return Err(format!(
                    "assembly STEP export refused: the union of the positioned parts fell back to a mesh \
                     ({}) instead of an exact B-Rep; a faceted assembly would not be an exact \
                     MANIFOLD_SOLID_BREP file",
                    diagnostics
                        .fallback_reason
                        .unwrap_or_else(|| "no fallback reason reported".to_string())
                ));
            }
            compound = united;
        }
        validate_step_exportable_solid(&compound).map_err(|error| format!("assembly STEP export: {error}"))?;
        // The assembly name is the product/file name of the exported file. The exact-B-Rep writer
        // names PRODUCT/SHAPE_REPRESENTATION from the exact B-Rep, so both names are set.
        compound.name = self.assembly_name.clone();
        if let Some(exact) = compound.exact_brep.as_mut() {
            exact.name = self.assembly_name.clone();
        }

        let mut writer = StepPart21Writer::new(false);
        let export = writer.compile_brep_solid_to_stp_with_honesty(&compound);
        if export.honesty.degraded {
            return Err(format!(
                "assembly STEP export refused: the writer degraded the representation to a mesh ({}) \
                 instead of exact MANIFOLD_SOLID_BREP",
                export
                    .honesty
                    .degraded_reason
                    .unwrap_or_else(|| "no degraded reason reported".to_string())
            ));
        }

        let body_count = export.text.matches("MANIFOLD_SOLID_BREP(").count();
        let shell_count = export.text.matches("CLOSED_SHELL(").count();
        if body_count == 0 || shell_count == 0 {
            return Err(format!(
                "assembly STEP export produced no MANIFOLD_SOLID_BREP body ({} bodies, {} shells); \
                 an assembly file without a body is not a deliverable",
                body_count, shell_count
            ));
        }
        Ok(AssemblyStepExport {
            text: export.text,
            body_count,
            shell_count,
            honesty: export.honesty,
        })
    }
}

/// Build an assembly from a parsed `.aether` module (see [`build_assembly_with`]).
pub fn build_assembly(module: &ModuleAst, kernel: &HybridGeometryKernel) -> Result<AssemblyBuild, String> {
    build_assembly_with(module, kernel, &AssemblyOptions::default())
}

/// Build an assembly from a parsed `.aether` module.
///
/// Evaluation order: the module's `let` pipelines are evaluated first (so an inline `part(...)`
/// can reference them), then every part is resolved to its BRep + mass properties, then the mates
/// are measured. Every failure names the part or mate declaration it belongs to.
pub fn build_assembly_with(
    module: &ModuleAst,
    kernel: &HybridGeometryKernel,
    options: &AssemblyOptions,
) -> Result<AssemblyBuild, String> {
    if module.parts.is_empty() {
        return Err(
            "this module declares no part(...) declarations, so it is a single-part model, not an \
             assembly; add `part(\"NAME\", solid = <let name>)` declarations first"
                .to_string(),
        );
    }
    let mut seen_names = BTreeSet::new();
    for decl in &module.parts {
        if !seen_names.insert(decl.name.clone()) {
            return Err(format!(
                "duplicate part instance name '{}': every part(...) declaration needs a unique name \
                 (instances that are the same 件号 share the part_number, not the name)",
                decl.name
            ));
        }
    }

    // Parameter environment for the `at` / `material` / `density` / mate parameters, and the
    // feature evaluation that resolves every inline `let` solid.
    //
    // `evaluate_assembly_inputs` is the explicit assembly-entry evaluation: the ordinary
    // single-part paths (`evaluate` / `evaluate_with_overrides`, used by `/api/evaluate` and MCP
    // `aether_apply_code_patch`) refuse a module that declares `part(...)`/`mate(...)` instead of
    // silently dropping the declarations (review P1).
    let env = parameter_env(module, &HashMap::new())?;
    let report = IncrementalDagEvaluator::new().evaluate_assembly_inputs(module, kernel)?;

    let mut parts: Vec<AssemblyPart> = Vec::with_capacity(module.parts.len());
    for decl in &module.parts {
        let (solid, handle, source_path) = resolve_part_solid(decl, kernel, &report.solids, &options.base_dir)
            .map_err(|error| format!("part '{}': {error}", decl.name))?;
        validate_step_exportable_solid(&solid).map_err(|error| format!("part '{}': {error}", decl.name))?;

        let mut part_number: Option<String> = None;
        let mut material: Option<String> = None;
        let mut explicit_density: Option<f64> = None;
        let mut translation = [0.0_f64; 3];
        for arg in &decl.args {
            match arg.name.as_str() {
                "part_number" => part_number = Some(string_argument(arg, "part_number", &decl.name)?),
                "material" => material = Some(string_argument(arg, "material", &decl.name)?),
                "density" => {
                    let density = scalar_argument(arg, &env, "density", &decl.name)?;
                    if !density.is_finite() || density <= 0.0 {
                        return Err(format!(
                            "part '{}': density must be finite and > 0 kg/m³, got {density}",
                            decl.name
                        ));
                    }
                    explicit_density = Some(density);
                }
                "at" => translation = vec3_argument(arg, &env, "at", &decl.name)?,
                other => {
                    return Err(format!(
                        "part '{}': unknown argument '{}'; accepted part(...) arguments are \
                         solid, file, part_number, material, density, at",
                        decl.name, other
                    ))
                }
            }
        }
        let (density_kg_m3, density_source, density_note) = resolve_density(material.as_deref(), explicit_density)
            .map_err(|error| format!("part '{}': {error}", decl.name))?;

        // WP-D1 mass channel: the owning backend's metrics converted at the resolved density.
        // (The analytic kernel has no second-moment integrator, so inertia stays unavailable with
        // an explicit accuracy tag — never a fabricated zero matrix.)
        let metrics = kernel
            .solid_metrics(handle)
            .map_err(|error| format!("part '{}': the backend could not measure the part: {error}", decl.name))?;
        let properties = metrics
            .mass_properties_at(density_kg_m3)
            .map_err(|error| format!("part '{}': {error}", decl.name))?;

        parts.push(AssemblyPart {
            instance_name: decl.name.clone(),
            part_number: part_number.unwrap_or_else(|| decl.name.clone()),
            material,
            density_kg_m3,
            density_source,
            density_note,
            volume_mm3: properties.volume_mm3,
            mass_kg: properties.mass_kg,
            mass_accuracy: properties.accuracy,
            translation_mm: translation,
            source_path,
            solid,
        });
    }

    // Assembly model: instances at their declared poses, plus the declared mates.
    let mut graph = AssemblyGraph::default();
    let mut index_by_name: HashMap<String, usize> = HashMap::new();
    for part in &parts {
        let pose = Isometry3::translation(part.translation_mm[0], part.translation_mm[1], part.translation_mm[2]);
        let id = graph.add_part(AssemblyPartInstance {
            id: 0,
            name: part.instance_name.clone(),
            part_number: part.part_number.clone(),
            // WP-D2 does not solve mates, so grounding does not affect any reported number; every
            // instance is left ungrounded and keeps its declared pose.
            is_grounded: false,
            pose,
            local_bbox_min: part.solid.bbox_min,
            local_bbox_max: part.solid.bbox_max,
            // Clash narrow phase is WP-D3's; WP-D2 only measures constrained geometry.
            local_triangles: Vec::new(),
        });
        index_by_name.insert(part.instance_name.clone(), id);
    }

    let mut mate_tolerances: Vec<f64> = Vec::with_capacity(module.mates.len());
    for (index, decl) in module.mates.iter().enumerate() {
        let part_a = *index_by_name.get(&decl.part_a).ok_or_else(|| {
            format!(
                "mate #{}: part '{}' is not declared by any part(...) in this module (declared: {})",
                index,
                decl.part_a,
                parts
                    .iter()
                    .map(|part| part.instance_name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;
        let part_b = *index_by_name.get(&decl.part_b).ok_or_else(|| {
            format!(
                "mate #{}: part '{}' is not declared by any part(...) in this module (declared: {})",
                index,
                decl.part_b,
                parts
                    .iter()
                    .map(|part| part.instance_name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;
        if part_a == part_b {
            return Err(format!(
                "mate #{}: a mate must connect two different parts, but both sides name '{}'",
                index, decl.part_a
            ));
        }
        let (constraint, tol_mm) =
            build_mate_constraint(decl, part_a, part_b, &env).map_err(|error| format!("mate #{}: {error}", index))?;
        graph.add_mate(constraint);
        mate_tolerances.push(tol_mm);
    }
    let mates = graph
        .evaluate_mate_satisfaction_with_tolerances(&mate_tolerances)
        .map_err(|error| format!("assembly mate satisfaction: {error}"))?;

    let (bom, total_mass_kg) = build_bom(&parts)?;
    Ok(AssemblyBuild {
        assembly_name: options.assembly_name.clone(),
        parts,
        bom,
        total_mass_kg,
        mates,
        mate_tolerance_mm: DEFAULT_MATE_TOL_MM,
    })
}

/// Resolve one `part(...)` declaration to its geometry, kernel handle and (for files) its path.
fn resolve_part_solid(
    decl: &aether_lang::ast::PartDecl,
    kernel: &HybridGeometryKernel,
    solids: &HashMap<String, u64>,
    base_dir: &Path,
) -> Result<(BRepSolid, u64, Option<String>), String> {
    match &decl.source {
        PartSourceDecl::Inline { solid } => {
            let handle = *solids.get(solid).ok_or_else(|| {
                format!(
                    "inline solid '{}' was not emitted by any `let` pipeline of this module (available: {})",
                    solid,
                    if solids.is_empty() {
                        "none".to_string()
                    } else {
                        solids.keys().cloned().collect::<Vec<_>>().join(", ")
                    }
                )
            })?;
            let state = kernel
                .get_solid(handle)
                .map_err(|error| format!("cannot read inline solid '{}' (handle {}): {error}", solid, handle))?;
            Ok((state.solid.clone(), handle, None))
        }
        PartSourceDecl::File { path } => {
            let resolved = if Path::new(path).is_absolute() {
                PathBuf::from(path)
            } else {
                base_dir.join(path)
            };
            let bytes = std::fs::read(&resolved).map_err(|error| {
                format!(
                    "cannot read STEP file '{}' (resolved to '{}'): {error}",
                    path,
                    resolved.display()
                )
            })?;
            let handle = kernel.read_step(&bytes).map_err(|error| {
                format!(
                    "STEP file '{}' is not importable by this engine's Part 21 subset: {error} \
                     (full third-party STEP import is WP-D5)",
                    path
                )
            })?;
            let state = kernel
                .get_solid(handle)
                .map_err(|error| format!("cannot read the imported STEP solid (handle {}): {error}", handle))?;
            Ok((state.solid.clone(), handle, Some(resolved.display().to_string())))
        }
    }
}

/// Resolve the density of one part: explicit `density = ...`, a documented material-table entry, or
/// (no material at all) the documented default structural steel, labelled as an assumption.
fn resolve_density(
    material: Option<&str>,
    explicit_density: Option<f64>,
) -> Result<(f64, MaterialDensitySource, Option<String>), String> {
    if let Some(density) = explicit_density {
        return Ok((density, MaterialDensitySource::Assigned, None));
    }
    if let Some(material) = material {
        return match material_density_kg_m3(material) {
            Some(density) => Ok((
                density,
                MaterialDensitySource::Assigned,
                Some(format!(
                    "density {density} kg/m³ resolved from the documented material table for \
                     '{material}' (a nominal handbook value, not a measurement)"
                )),
            )),
            None => Err(format!(
                "unknown material '{material}': its density is not in the documented material table, \
                 so the mass cannot be computed; pass `density = <kg/m³>` explicitly (known \
                 materials: {})",
                MATERIAL_DENSITY_TABLE
                    .iter()
                    .map(|(name, _)| *name)
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        };
    }
    Ok((
        DEFAULT_MATERIAL_DENSITY_KG_M3,
        MaterialDensitySource::AssumedDefault,
        Some(format!(
            "no material was assigned; the documented default material (structural steel, \
             {DEFAULT_MATERIAL_DENSITY_KG_M3} kg/m³) was assumed — it is an assumption, not a \
             measurement of the part's material"
        )),
    ))
}

/// Aggregate part instances into BOM lines: one line per distinct part number, quantity and mass
/// summed. Two instances of the same part number must agree on material, density and unit
/// volume/mass; anything else is a conflicting 件号 and an explicit error.
fn build_bom(parts: &[AssemblyPart]) -> Result<(Vec<BomItem>, f64), String> {
    let mut lines: BTreeMap<String, BomItem> = BTreeMap::new();
    for part in parts {
        if let Some(existing) = lines.get_mut(&part.part_number) {
            if existing.material != part.material {
                return Err(format!(
                    "part number '{}' is used by instances with different materials ({:?} vs {:?}); \
                     the same 件号 must name the same part",
                    part.part_number, existing.material, part.material
                ));
            }
            let density_matches = existing
                .density_kg_m3
                .is_some_and(|density| (density - part.density_kg_m3).abs() <= 1e-9);
            if !density_matches {
                return Err(format!(
                    "part number '{}' is used by instances with different densities ({:?} vs {} kg/m³); \
                     the same 件号 must name the same part",
                    part.part_number, existing.density_kg_m3, part.density_kg_m3
                ));
            }
            let volume_matches = existing
                .unit_volume_mm3
                .is_some_and(|volume| (volume - part.volume_mm3).abs() <= 1e-9 * volume.abs().max(1.0));
            if !volume_matches {
                return Err(format!(
                    "part number '{}' is used by instances with different unit volumes ({:?} vs {} mm³); \
                     the same 件号 must name the same part",
                    part.part_number, existing.unit_volume_mm3, part.volume_mm3
                ));
            }
            existing.quantity += 1;
            existing.total_mass_kg = Some(existing.unit_mass_kg.unwrap_or(0.0) * existing.quantity as f64);
            continue;
        }
        lines.insert(
            part.part_number.clone(),
            BomItem {
                part_number: part.part_number.clone(),
                name: part.instance_name.clone(),
                quantity: 1,
                material: part.material.clone(),
                density_kg_m3: Some(part.density_kg_m3),
                density_source: Some(part.density_source),
                density_note: part.density_note.clone(),
                unit_volume_mm3: Some(part.volume_mm3),
                unit_mass_kg: Some(part.mass_kg),
                total_mass_kg: Some(part.mass_kg),
            },
        );
    }
    let mut total_mass_kg = 0.0_f64;
    for line in lines.values_mut() {
        let unit = line.unit_mass_kg.unwrap_or(0.0);
        line.total_mass_kg = Some(unit * line.quantity as f64);
        total_mass_kg += unit * line.quantity as f64;
    }
    Ok((lines.into_values().collect(), total_mass_kg))
}

/// The argument set each mate kind accepts (for typo-proof error messages).
fn accepted_mate_arguments(kind: MateKindDecl) -> &'static [&'static str] {
    match kind {
        MateKindDecl::Coincident => &["point_a", "point_b", "tol"],
        MateKindDecl::Offset => &["origin_a", "normal_a", "origin_b", "normal_b", "distance", "tol"],
        MateKindDecl::Angle => &["normal_a", "normal_b", "angle", "tol"],
        MateKindDecl::Parallel => &["axis_a", "axis_b", "tol"],
    }
}

/// The evaluated parameters of one mate declaration.
#[derive(Default)]
struct MateArguments {
    point_a: Option<[f64; 3]>,
    point_b: Option<[f64; 3]>,
    origin_a: Option<[f64; 3]>,
    normal_a: Option<[f64; 3]>,
    origin_b: Option<[f64; 3]>,
    normal_b: Option<[f64; 3]>,
    axis_a: Option<[f64; 3]>,
    axis_b: Option<[f64; 3]>,
    distance_mm: Option<f64>,
    angle_deg: Option<f64>,
    tol_mm: Option<f64>,
}

/// Build the assembly-model constraint of one `mate(...)` declaration.
fn build_mate_constraint(
    decl: &MateDecl,
    part_a: usize,
    part_b: usize,
    env: &HashMap<String, f64>,
) -> Result<(MateConstraint, f64), String> {
    let mut names = BTreeSet::new();
    let mut args = MateArguments::default();
    for arg in &decl.args {
        if !names.insert(arg.name.clone()) {
            return Err(format!("argument '{}' is given more than once", arg.name));
        }
        match arg.name.as_str() {
            "point_a" => args.point_a = Some(vec3_argument(arg, env, "point_a", &decl.part_a)?),
            "point_b" => args.point_b = Some(vec3_argument(arg, env, "point_b", &decl.part_b)?),
            "origin_a" => args.origin_a = Some(vec3_argument(arg, env, "origin_a", &decl.part_a)?),
            "origin_b" => args.origin_b = Some(vec3_argument(arg, env, "origin_b", &decl.part_b)?),
            "normal_a" => args.normal_a = Some(vec3_argument(arg, env, "normal_a", &decl.part_a)?),
            "normal_b" => args.normal_b = Some(vec3_argument(arg, env, "normal_b", &decl.part_b)?),
            "axis_a" => args.axis_a = Some(vec3_argument(arg, env, "axis_a", &decl.part_a)?),
            "axis_b" => args.axis_b = Some(vec3_argument(arg, env, "axis_b", &decl.part_b)?),
            "distance" => args.distance_mm = Some(scalar_argument(arg, env, "distance", &decl.part_a)?),
            "angle" => args.angle_deg = Some(scalar_argument(arg, env, "angle", &decl.part_a)?),
            "tol" => {
                let tol = scalar_argument(arg, env, "tol", &decl.part_a)?;
                if !tol.is_finite() || tol < 0.0 {
                    return Err(format!("tol must be finite and >= 0 mm, got {tol}"));
                }
                args.tol_mm = Some(tol);
            }
            other => {
                return Err(format!(
                    "unknown argument '{}' for a '{}' mate; accepted arguments: {}",
                    other,
                    decl.kind.as_str(),
                    accepted_mate_arguments(decl.kind).join(", ")
                ))
            }
        }
    }
    let tol_mm = args.tol_mm.unwrap_or(DEFAULT_MATE_TOL_MM);

    let constraint = match decl.kind {
        MateKindDecl::Coincident => MateConstraint::CoincidentPoints {
            part_a,
            local_pt_a: args.point_a.unwrap_or([0.0; 3]),
            part_b,
            local_pt_b: args.point_b.unwrap_or([0.0; 3]),
        },
        MateKindDecl::Offset => {
            let normal_a = args.normal_a.unwrap_or([0.0, 0.0, 1.0]);
            let normal_b = args.normal_b.unwrap_or([0.0, 0.0, 1.0]);
            ensure_direction(&normal_a, "normal_a")?;
            ensure_direction(&normal_b, "normal_b")?;
            MateConstraint::PlaneMateDistance {
                part_a,
                local_origin_a: args.origin_a.unwrap_or([0.0; 3]),
                local_normal_a: normal_a,
                part_b,
                local_origin_b: args.origin_b.unwrap_or([0.0; 3]),
                local_normal_b: normal_b,
                distance_mm: args.distance_mm.unwrap_or(0.0),
            }
        }
        MateKindDecl::Angle => {
            let normal_a = args.normal_a.unwrap_or([0.0, 0.0, 1.0]);
            let normal_b = args.normal_b.unwrap_or([0.0, 0.0, 1.0]);
            ensure_direction(&normal_a, "normal_a")?;
            ensure_direction(&normal_b, "normal_b")?;
            let angle_deg = args.angle_deg.ok_or_else(|| {
                "an 'angle' mate needs `angle = <degrees>` (the target angle between the two face \
                 normals)"
                    .to_string()
            })?;
            if !angle_deg.is_finite() || !(0.0..=180.0).contains(&angle_deg) {
                return Err(format!(
                    "angle must be a finite angle in 0..=180 degrees, got {angle_deg}"
                ));
            }
            MateConstraint::AngleBetweenPlanes {
                part_a,
                local_normal_a: normal_a,
                part_b,
                local_normal_b: normal_b,
                angle_deg,
            }
        }
        MateKindDecl::Parallel => {
            let axis_a = args.axis_a.unwrap_or([0.0, 0.0, 1.0]);
            let axis_b = args.axis_b.unwrap_or([0.0, 0.0, 1.0]);
            ensure_direction(&axis_a, "axis_a")?;
            ensure_direction(&axis_b, "axis_b")?;
            MateConstraint::ParallelAxes {
                part_a,
                local_axis_a: axis_a,
                part_b,
                local_axis_b: axis_b,
            }
        }
    };
    Ok((constraint, tol_mm))
}

/// A direction must be a finite non-zero vector; a zero axis/normal would make an unconstrained
/// assembly look "satisfied" (cross product zero, dot product zero), so it is refused.
fn ensure_direction(direction: &[f64; 3], what: &str) -> Result<(), String> {
    let norm = (direction[0] * direction[0] + direction[1] * direction[1] + direction[2] * direction[2]).sqrt();
    if !norm.is_finite() || norm <= 1e-12 {
        return Err(format!(
            "{what} must be a non-zero direction vector, got [{}, {}, {}]",
            direction[0], direction[1], direction[2]
        ));
    }
    Ok(())
}

/// Evaluate a string-valued argument (`part_number`, `material`).
fn string_argument(arg: &NamedArg, what: &str, owner: &str) -> Result<String, String> {
    match &arg.value {
        Expr::String(value, _) => Ok(value.clone()),
        Expr::Ident(name, _) => Err(format!(
            "{} must be a quoted string (got the identifier '{}')",
            what, name
        )),
        _ => Err(format!("{} of '{}' must be a quoted string", what, owner)),
    }
}

/// Evaluate a scalar-valued argument (mm / degrees / kg·m⁻³ depending on the argument).
fn scalar_argument(arg: &NamedArg, env: &HashMap<String, f64>, what: &str, owner: &str) -> Result<f64, String> {
    eval_expr_scalar(&arg.value, env).map_err(|error| format!("{} of '{}': {error}", what, owner))
}

/// Evaluate a 3-vector argument written as `[x, y, z]` (each element a length expression).
fn vec3_argument(arg: &NamedArg, env: &HashMap<String, f64>, what: &str, owner: &str) -> Result<[f64; 3], String> {
    match &arg.value {
        Expr::VecLit(items, _) => {
            if items.len() != 3 {
                return Err(format!(
                    "{} of '{}' must be a 3-vector [x, y, z], got {} element(s)",
                    what,
                    owner,
                    items.len()
                ));
            }
            let mut vector = [0.0_f64; 3];
            for (index, item) in items.iter().enumerate() {
                vector[index] = eval_expr_scalar(item, env)
                    .map_err(|error| format!("{} of '{}': component {}: {error}", what, owner, index + 1))?;
            }
            Ok(vector)
        }
        _ => Err(format!(
            "{} of '{}' must be written as a 3-vector [x, y, z]",
            what, owner
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_table_resolves_case_and_separators() {
        assert_eq!(material_density_kg_m3("Steel"), Some(7_850.0));
        assert_eq!(material_density_kg_m3("stainless-steel"), Some(7_930.0));
        assert_eq!(material_density_kg_m3("Unobtainium"), None);
    }

    #[test]
    fn default_density_is_labelled_as_an_assumption() {
        let (density, source, note) = resolve_density(None, None).expect("default density");
        assert_eq!(density, DEFAULT_MATERIAL_DENSITY_KG_M3);
        assert_eq!(source, MaterialDensitySource::AssumedDefault);
        assert!(note.unwrap().contains("assumption"));
    }

    #[test]
    fn explicit_density_wins_over_the_material_label() {
        let (density, source, note) = resolve_density(Some("steel"), Some(2_700.0)).expect("explicit density");
        assert_eq!(density, 2_700.0);
        assert_eq!(source, MaterialDensitySource::Assigned);
        assert!(note.is_none(), "an explicit density is not an assumption");
    }
}
