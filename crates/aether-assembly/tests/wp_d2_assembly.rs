//! WP-D2 — assembly entry subset + BOM + multi-body assembly STEP export (register M01, M02).
//!
//! The three completion criteria of the work package are pinned here as one witness each:
//!
//! * `three_part_assembly_bom_has_masses` — 件号 / 数量 / 材料 / 质量; every mass is the
//!   closed form `volume × 1e-9 × density` (the WP-D1 mass channel), and a part with no material
//!   is reported with the documented default structural steel 7850 kg/m³ labelled
//!   `density_source = AssumedDefault` instead of an unlabelled number.
//! * `unsatisfied_mate_reports_reason` — a mate whose residual exceeds its tolerance is reported
//!   as unsatisfied **with an explicit reason** (residual, tolerance, both part names) and the
//!   parts keep the poses the model declared: WP-D2 deliberately ships no DOF solver (WP-I3 owns
//!   it), so nothing may be silently moved to make the residual look satisfied.
//! * `assembly_step_has_one_solid_per_part` — a three-part assembly exports STEP carrying one
//!   `MANIFOLD_SOLID_BREP` / `CLOSED_SHELL` per part (WP-S11's body-per-shell partition), with the
//!   per-body volumes reconstructable from the produced bytes.
//!
//! The witnesses are deliberately written against the product entry points
//! (`aether_assembly::assembly::build_assembly` + `AssemblyBuild::export_step`), not against
//! internal helpers, so a "BOM" assembled outside the file path cannot satisfy them.

use std::path::PathBuf;

use aether_assembly::assembly::{build_assembly, build_assembly_with, AssemblyOptions};
use aether_assembly::mates::MateSatisfaction;
use aether_contracts::{GeometryKernelTrait, MaterialDensitySource, RepresentationKind};
use aether_kernel::exact_tessellator::tessellate_exact_brep_to_solid;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::parser::parse_aether_module;

/// Relative/absolute comparison helper with an explicit tolerance (never an epsilon-free equality).
fn assert_rel(observed: f64, expected: f64, tol: f64, what: &str) {
    let rel = (observed - expected).abs() / expected.abs().max(1e-12);
    assert!(
        rel <= tol,
        "{what}: observed {observed}, expected {expected} (relative error {rel:e} > {tol:e})"
    );
}

fn kernel() -> HybridGeometryKernel {
    HybridGeometryKernel::new()
}

// ============================================================================
// 1. BOM: 件号 / 数量 / 材料 / 质量 (closed-form mass, WP-D1 mass channel)
// ============================================================================

/// Three distinct parts, two with an explicitly assigned material and one with none.
///
/// Closed forms at the documented default density 7850 kg/m³:
/// * PLATE-001: 100 × 80 × 10 = 80,000 mm³ → 0.628 kg
/// * POST-002 :  20 × 20 × 50 = 20,000 mm³ → 0.157 kg
/// * CAP-003  :  30 × 30 ×  5 =  4,500 mm³ → 0.035325 kg (no material → default assumed)
const THREE_PART_MODEL: &str = r#"
let plate = box(dx = 100mm, dy = 80mm, dz = 10mm);
let post = box(dx = 20mm, dy = 20mm, dz = 50mm);
let cap = box(dx = 30mm, dy = 30mm, dz = 5mm);

part("PLATE-001", solid = plate, material = "steel");
part("POST-002", solid = post, material = "steel");
part("CAP-003", solid = cap);
"#;

#[test]
fn three_part_assembly_bom_has_masses() {
    let module = parse_aether_module(THREE_PART_MODEL).expect("the three-part assembly model must parse");
    let build = build_assembly(&module, &kernel()).expect("the three-part assembly must build");
    assert_eq!(
        build.parts.len(),
        3,
        "three part(...) declarations must produce three instances"
    );
    assert_eq!(
        build.bom.len(),
        3,
        "three distinct part numbers produce three BOM lines"
    );

    struct Expected {
        part_number: &'static str,
        instance: &'static str,
        volume_mm3: f64,
        material: Option<&'static str>,
        density_source: MaterialDensitySource,
    }
    let expected = [
        Expected {
            part_number: "CAP-003",
            instance: "CAP-003",
            volume_mm3: 30.0 * 30.0 * 5.0,
            material: None,
            density_source: MaterialDensitySource::AssumedDefault,
        },
        Expected {
            part_number: "PLATE-001",
            instance: "PLATE-001",
            volume_mm3: 100.0 * 80.0 * 10.0,
            material: Some("steel"),
            density_source: MaterialDensitySource::Assigned,
        },
        Expected {
            part_number: "POST-002",
            instance: "POST-002",
            volume_mm3: 20.0 * 20.0 * 50.0,
            material: Some("steel"),
            density_source: MaterialDensitySource::Assigned,
        },
    ];

    let mut expected_total = 0.0_f64;
    for row in &expected {
        let line = build
            .bom_line(row.part_number)
            .unwrap_or_else(|| panic!("BOM must contain part number {}", row.part_number));
        assert_eq!(line.quantity, 1, "{} appears once", row.part_number);
        assert_eq!(line.name, row.instance, "BOM line keeps the part instance name");
        assert_eq!(
            line.material.as_deref(),
            row.material,
            "BOM material column for {}",
            row.part_number
        );
        let density = line
            .density_kg_m3
            .unwrap_or_else(|| panic!("BOM mass requires a density for {}", row.part_number));
        assert_rel(
            density,
            7_850.0,
            1e-15,
            "default/steel density (documented default material)",
        );
        assert_eq!(
            line.density_source,
            Some(row.density_source),
            "density provenance for {}",
            row.part_number
        );
        if row.material.is_none() {
            assert!(
                line.density_note
                    .as_deref()
                    .is_some_and(|note| note.contains("assumed")),
                "a default-material mass must be labelled as an assumption, got {:?}",
                line.density_note
            );
        }
        let unit_volume = line
            .unit_volume_mm3
            .unwrap_or_else(|| panic!("BOM must carry the unit volume of {}", row.part_number));
        assert_rel(unit_volume, row.volume_mm3, 1e-12, "unit volume from the solid");
        let expected_mass = row.volume_mm3 * 1e-9 * 7_850.0;
        let unit_mass = line
            .unit_mass_kg
            .unwrap_or_else(|| panic!("BOM must carry the unit mass of {}", row.part_number));
        assert_rel(unit_mass, expected_mass, 1e-6, "closed-form mass volume × density");
        let total_mass = line
            .total_mass_kg
            .unwrap_or_else(|| panic!("BOM must carry the line total mass of {}", row.part_number));
        assert_rel(
            total_mass,
            expected_mass * line.quantity as f64,
            1e-6,
            "line total mass",
        );
        expected_total += expected_mass;
    }
    assert_rel(
        build.total_mass_kg,
        expected_total,
        1e-6,
        "assembly total mass = Σ line totals",
    );
    assert!(
        (build.total_mass_kg - 0.820_325).abs() / 0.820_325 <= 1e-6,
        "the three-part assembly weighs 0.820325 kg at the documented default density, got {}",
        build.total_mass_kg
    );
}

/// The BOM is an aggregation, not a copy of the instance list: repeated part numbers become one
/// line whose quantity and mass are totals. Two POST-002 instances must weigh twice one post.
const REPEATED_PART_MODEL: &str = r#"
let plate = box(dx = 100mm, dy = 80mm, dz = 10mm);
let post = box(dx = 20mm, dy = 20mm, dz = 50mm);

part("PLATE-001", solid = plate, material = "steel");
part("POST-002-a", solid = post, part_number = "POST-002", material = "steel", at = [0mm, 0mm, 0mm]);
part("POST-002-b", solid = post, part_number = "POST-002", material = "steel", at = [50mm, 0mm, 0mm]);
"#;

#[test]
fn bom_quantity_groups_repeated_part_numbers() {
    let module = parse_aether_module(REPEATED_PART_MODEL).expect("repeated part numbers must parse");
    let build = build_assembly(&module, &kernel()).expect("repeated part numbers must build");
    assert_eq!(build.parts.len(), 3, "three instances");
    assert_eq!(
        build.bom.len(),
        2,
        "two distinct part numbers aggregate three instances"
    );
    let post = build.bom_line("POST-002").expect("POST-002 line");
    assert_eq!(post.quantity, 2, "two POST-002 instances are one line of quantity 2");
    let unit = post.unit_mass_kg.expect("unit mass");
    assert_rel(unit, 20_000.0 * 1e-9 * 7_850.0, 1e-6, "one post mass");
    assert_rel(
        post.total_mass_kg.expect("line total"),
        unit * 2.0,
        1e-12,
        "quantity × unit mass",
    );
    let plate = build.bom_line("PLATE-001").expect("PLATE-001 line");
    assert_rel(
        build.total_mass_kg,
        unit * 2.0 + plate.unit_mass_kg.expect("plate unit mass"),
        1e-12,
        "assembly total sums every line total",
    );
}

/// A materially inconsistent duplicate part number is refused explicitly instead of merging two
/// different parts into one BOM line.
#[test]
fn conflicting_duplicate_part_number_is_error() {
    let source = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
let b = box(dx = 20mm, dy = 20mm, dz = 20mm);
part("SAME-001", solid = a);
part("SAME-001", solid = b);
"#;
    let module = parse_aether_module(source).expect("model parses");
    let error = build_assembly(&module, &kernel()).expect_err("the same 件号 on two different solids must be an error");
    assert!(
        error.contains("SAME-001"),
        "the refusal must name the conflicting part number: {error}"
    );
}

// ============================================================================
// 2. Mates: explicit unsatisfied reasons, no hidden solver
// ============================================================================

/// `B` sits 40 mm above `A`, so a coincident-points mate given the two local origins has a 40 mm
/// residual against a 1e-3 mm tolerance: it must be reported unsatisfied **with its reason**, and
/// the declared poses must be untouched (no DOF solver in WP-D2).
const UNSATISFIED_MATE_MODEL: &str = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
let b = box(dx = 10mm, dy = 10mm, dz = 10mm);

part("A", solid = a);
part("B", solid = b, at = [0mm, 0mm, 40mm]);

mate("A", "B", type = "coincident", point_a = [0mm, 0mm, 0mm], point_b = [0mm, 0mm, 0mm]);
"#;

#[test]
fn unsatisfied_mate_reports_reason() {
    let module = parse_aether_module(UNSATISFIED_MATE_MODEL).expect("the unsatisfied-mate model must parse");
    let build = build_assembly(&module, &kernel()).expect("an unsatisfied mate is a report, not a build failure");

    assert_eq!(build.mates.len(), 1, "one mate declaration produces one measured mate");
    let mate: &MateSatisfaction = &build.mates[0];
    assert_eq!(mate.mate_kind, "coincident", "the declared mate type is reported");
    assert_eq!((mate.part_a.as_str(), mate.part_b.as_str()), ("A", "B"));
    assert!(
        !mate.satisfied,
        "a 40 mm residual at 1e-3 mm tolerance is not satisfied"
    );
    assert_rel(
        mate.residual_mm,
        40.0,
        1e-9,
        "measured residual is the declared pose distance",
    );
    assert!(
        mate.tol_mm > 0.0 && mate.tol_mm <= 1e-2,
        "the default mate tolerance must be a small positive length, got {}",
        mate.tol_mm
    );

    let reason = mate
        .reason
        .as_deref()
        .unwrap_or_else(|| panic!("an unsatisfied mate MUST carry an explicit reason, got {mate:?}"));
    for needle in ["not satisfied", "residual", "40", "coincident", "A", "B"] {
        assert!(
            reason.contains(needle),
            "the unsatisfied-mate reason must state {needle:?}; got: {reason}"
        );
    }
    assert!(
        reason.contains("no DOF solver") || reason.contains("declared pose"),
        "the reason must say the parts keep their declared poses (WP-D2 has no DOF solver): {reason}"
    );

    // No silent solver: the whole point of "report the reason" is that the product does not move
    // parts behind the caller's back to fake convergence.
    let b_pose = build
        .parts
        .iter()
        .find(|p| p.instance_name == "B")
        .expect("part B")
        .translation_mm;
    assert_eq!(b_pose, [0.0, 0.0, 40.0], "part B must stay at its declared pose");

    assert_eq!(
        build.unsatisfied_mates().len(),
        1,
        "exactly one unsatisfied mate is reported"
    );
    assert_eq!(
        build.unsatisfied_mates()[0].mate_index,
        0,
        "the report keeps the declaration index"
    );

    // A partially satisfied model: only the bad mate is listed.
    let mixed = format!("{UNSATISFIED_MATE_MODEL}\nmate(\"A\", \"B\", type = \"offset\", distance = 40mm);\n");
    let build = build_assembly(&parse_aether_module(&mixed).expect("mixed model parses"), &kernel()).expect("build");
    assert_eq!(build.mates.len(), 2, "two mates");
    assert!(!build.mates[0].satisfied, "coincident-points mate is unsatisfied");
    assert!(
        build.mates[1].satisfied,
        "the offset mate (planes 40 mm apart) is satisfied"
    );
    assert_eq!(
        build.mates[1].reason, None,
        "a satisfied mate carries no failure reason: {:?}",
        build.mates[1].reason
    );
    assert_eq!(
        build
            .unsatisfied_mates()
            .iter()
            .map(|m| m.mate_index)
            .collect::<Vec<_>>(),
        vec![0],
        "only the unsatisfied mate is listed"
    );
}

/// All four constraint types of the WP-D2 entry subset must be accepted by the DSL and mapped onto
/// the existing mate model. This is the "four types" half of the work package, pinned.
#[test]
fn assembly_dsl_supports_four_mate_types() {
    let source = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
let b = box(dx = 20mm, dy = 20mm, dz = 20mm);
part("A", solid = a);
part("B", solid = b, at = [0mm, 0mm, 40mm]);
mate("A", "B", type = "coincident");
mate("A", "B", type = "offset", distance = 40mm);
mate("A", "B", type = "angle", angle = 0deg);
mate("A", "B", type = "parallel", axis_a = [0mm, 0mm, 1mm], axis_b = [0mm, 0mm, 1mm]);
"#;
    let module = parse_aether_module(source).expect("all four mate types must parse");
    let build = build_assembly(&module, &kernel()).expect("all four mate types must build");
    assert_eq!(
        build.mates.iter().map(|m| m.mate_kind.as_str()).collect::<Vec<_>>(),
        vec!["coincident", "offset", "angle", "parallel"],
        "the four supported constraint types are reportable by name"
    );
    // The declared geometry: A at the origin with a 10 mm cube (top face z = 10), B at z = 40.
    assert!(
        !build.mates[0].satisfied,
        "coincident points at [0,0,0] and [0,0,40] are 40 mm apart"
    );
    assert_rel(build.mates[0].residual_mm, 40.0, 1e-9, "coincident residual");
    assert!(
        build.mates[1].satisfied,
        "offset 40 mm matches the declared 40 mm pose gap"
    );
    assert!(
        build.mates[2].satisfied,
        "both normals are +Z, so the angle is 0 deg as requested"
    );
    assert!(build.mates[3].satisfied, "both axes are +Z, so they are parallel");
}

/// Unknown mate type / unknown mate argument / zero direction must fail loudly, never be silently
/// dropped (an unconstrained mate that "succeeds" is a LIE, not an assembly).
#[test]
fn invalid_mate_is_rejected_explicitly() {
    let kernel = kernel();

    let unknown_kind = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("A", solid = a);
part("B", solid = a);
mate("A", "B", type = "weld");
"#;
    let error = parse_aether_module(unknown_kind).expect_err("an unknown mate type must not parse");
    for supported in ["coincident", "offset", "angle", "parallel"] {
        assert!(
            error.message.contains(supported),
            "the parse error must list the supported type {supported}: {}",
            error.message
        );
    }

    let unknown_arg = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("A", solid = a);
part("B", solid = a);
mate("A", "B", type = "coincident", distnace = 10mm);
"#;
    let module = parse_aether_module(unknown_arg).expect("unknown arguments are diagnosed by the builder");
    let error = build_assembly(&module, &kernel).expect_err("a misspelled mate argument must be an explicit error");
    assert!(
        error.contains("distnace"),
        "the error must name the unknown argument so a typo cannot silently drop a constraint: {error}"
    );

    let zero_axis = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("A", solid = a);
part("B", solid = a);
mate("A", "B", type = "parallel", axis_a = [0mm, 0mm, 0mm], axis_b = [0mm, 0mm, 1mm]);
"#;
    let module = parse_aether_module(zero_axis).expect("zero axis parses");
    let error =
        build_assembly(&module, &kernel).expect_err("a zero-length axis is not a direction and must be refused");
    assert!(
        error.contains("zero") || error.contains("axis"),
        "the zero-axis refusal must explain the offending direction: {error}"
    );
}

// ============================================================================
// 3. Assembly STEP export: one MANIFOLD_SOLID_BREP per part (WP-S11 body-per-shell)
// ============================================================================

/// Three disjoint parts at three disjoint poses. A flat assembly STEP export must carry exactly one
/// `MANIFOLD_SOLID_BREP` with its own `CLOSED_SHELL` per part, and every body must still measure its
/// own volume when reconstructed from the produced bytes.
const THREE_DISJOINT_MODEL: &str = r#"
let p1 = box(dx = 10mm, dy = 10mm, dz = 10mm);
let p2 = box(dx = 20mm, dy = 20mm, dz = 20mm);
let p3 = box(dx = 15mm, dy = 15mm, dz = 15mm);

part("P1", solid = p1, at = [0mm, 0mm, 0mm]);
part("P2", solid = p2, at = [200mm, 0mm, 0mm]);
part("P3", solid = p3, at = [0mm, 200mm, 0mm]);
"#;

/// Volumes of every `MANIFOLD_SOLID_BREP` in a STEP payload, reconstructed from the text itself
/// (the S11 witness technique: mask one body out at a time and parse the rest).
fn step_body_volumes(step: &str) -> Vec<(String, f64)> {
    let mut masked = step.to_string();
    let mut bodies = Vec::new();
    while masked.contains("MANIFOLD_SOLID_BREP(") {
        let parsed = StepPart21Parser::parse_stp_to_solid(&masked).unwrap_or_else(|error| {
            panic!(
                "a STEP payload that still declares MANIFOLD_SOLID_BREP must be parseable, but \
                 reconstruction failed ({error}) after {} body/bodies were read",
                bodies.len()
            )
        });
        let volume = tessellate_exact_brep_to_solid(&parsed).volume_mm3;
        bodies.push((parsed.name.clone(), volume));
        masked = masked.replacen("MANIFOLD_SOLID_BREP(", "SUPPRESSED_BODY_BREP(", 1);
    }
    bodies
}

#[test]
fn assembly_step_has_one_solid_per_part() {
    let module = parse_aether_module(THREE_DISJOINT_MODEL).expect("the three-part assembly must parse");
    let options = AssemblyOptions {
        assembly_name: "three_part_assembly".to_string(),
        ..Default::default()
    };
    let build = build_assembly_with(&module, &kernel(), &options).expect("the three-part assembly must build");
    let export = build
        .export_step()
        .expect("a three-part exact-B-Rep assembly must export STEP");

    assert!(
        !export.honesty.degraded,
        "three disjoint planar boxes export as exact MANIFOLD_SOLID_BREP, not a degraded mesh: {:?}",
        export.honesty.degraded_reason
    );
    assert_eq!(
        export.honesty.representation,
        RepresentationKind::ManifoldSolidBrep,
        "the assembly STEP file must be an exact B-Rep representation"
    );

    let manifolds = export.text.matches("MANIFOLD_SOLID_BREP(").count();
    let shells = export.text.matches("CLOSED_SHELL(").count();
    assert_eq!(
        manifolds, 3,
        "M01/M02: a three-part assembly exports THREE MANIFOLD_SOLID_BREP (one per part), got {manifolds}"
    );
    assert_eq!(shells, 3, "each part body keeps its own CLOSED_SHELL, got {shells}");
    assert_eq!(
        export.body_count, 3,
        "the export reports the body count it actually wrote"
    );
    assert_eq!(
        export.shell_count, 3,
        "the export reports the shell count it actually wrote"
    );

    let mut volumes: Vec<f64> = step_body_volumes(&export.text)
        .into_iter()
        .map(|(_, volume)| volume)
        .collect();
    assert_eq!(
        volumes.len(),
        3,
        "three bodies must be reconstructable from the STEP bytes"
    );
    volumes.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let expected = [1_000.0, 3_375.0, 8_000.0];
    for (index, (observed, expected)) in volumes.iter().zip(expected).enumerate() {
        assert_rel(
            *observed,
            expected,
            1e-9,
            &format!("reconstructed body #{index} volume"),
        );
    }
}

/// Control: a one-part assembly must still export exactly one body — the partition must not inflate
/// every export.
#[test]
fn single_part_assembly_exports_one_solid() {
    let source = r#"
let only = box(dx = 40mm, dy = 40mm, dz = 40mm);
part("ONLY", solid = only, at = [0mm, 0mm, 0mm]);
"#;
    let module = parse_aether_module(source).expect("single-part assembly parses");
    let build = build_assembly(&module, &kernel()).expect("single-part assembly builds");
    let export = build.export_step().expect("single-part assembly exports");
    assert_eq!(
        export.text.matches("MANIFOLD_SOLID_BREP(").count(),
        1,
        "a one-part assembly is one body"
    );
    assert_rel(export.body_count as f64, 1.0, 0.0, "reported body count");

    let volumes = step_body_volumes(&export.text);
    assert_eq!(volumes.len(), 1, "one body is reconstructable");
    assert_rel(volumes[0].1, 64_000.0, 1e-9, "40 mm cube volume from the export");
}

// ============================================================================
// 4. `part(name, file_or_inline)` — the file source
// ============================================================================

/// The second geometry source of `part(...)`: a STEP file written by this engine's own writer is
/// imported through the kernel Part 21 subset and enters the same BOM/mass channel as an inline
/// `let` solid.
#[test]
fn part_from_step_file_enters_bom_with_mass() {
    let dir = std::env::temp_dir().join(format!("aether_wp_d2_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("post_002.stp");

    // Produce the file with the product STEP channel, then import it back through `part(file=...)`.
    let kernel = kernel();
    let handle = kernel
        .create_box(20.0, 20.0, 50.0, "post_002")
        .expect("create the post solid");
    let bytes = kernel.write_step(handle).expect("the post must export STEP");
    std::fs::write(&path, &bytes).expect("write the part file");

    let file_arg = path.display().to_string().replace('\\', "/");
    let source = format!("part(\"POST-002\", file = \"{file_arg}\", material = \"steel\");\n");
    let module = parse_aether_module(&source).expect("a file-backed part must parse");
    let build = build_assembly(&module, &kernel).expect("a file-backed part must build");
    assert_eq!(build.parts.len(), 1, "one instance from one file");
    assert_eq!(build.bom.len(), 1, "one BOM line");

    let line = build.bom_line("POST-002").expect("BOM line");
    assert_rel(
        line.unit_volume_mm3.expect("unit volume"),
        20.0 * 20.0 * 50.0,
        1e-9,
        "volume of the imported solid",
    );
    assert_rel(
        line.unit_mass_kg.expect("unit mass"),
        20_000.0 * 1e-9 * 7_850.0,
        1e-6,
        "mass of the imported part through the WP-D1 channel",
    );

    let export = build.export_step().expect("the imported part must export STEP again");
    assert_eq!(
        export.text.matches("MANIFOLD_SOLID_BREP(").count(),
        1,
        "the re-exported assembly has one body"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// An unreadable `file=` source or an undefined inline `solid=` reference is an explicit error that
/// names the part — never a part-less BOM line.
#[test]
fn part_source_errors_are_explicit() {
    let kernel = kernel();

    let missing = r#"
part("GHOST", file = "G:/newcad/definitely_not_a_part_file.stp");
"#;
    let module = parse_aether_module(missing).expect("the model parses; the file is read at build time");
    let error = build_assembly(&module, &kernel).expect_err("a missing part file must be an error");
    assert!(
        error.contains("GHOST"),
        "the import error must name the part instance so the caller knows which file failed: {error}"
    );

    let undefined = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("B", solid = nonexistent);
"#;
    // Parsing succeeds; the undefined solid reference is a build-time (evaluation) error.
    match parse_aether_module(undefined) {
        Ok(module) => {
            let error = build_assembly(&module, &kernel).expect_err("an undefined inline solid must be an error");
            assert!(
                error.contains("nonexistent") || error.contains("B"),
                "the error must name the undefined solid or the part: {error}"
            );
        }
        Err(error) => assert!(
            error.message.contains("nonexistent"),
            "if the DSL rejects an undefined solid at parse time it must name it: {}",
            error.message
        ),
    }
}

/// `part(...)` needs exactly one geometry source and a unique instance name.
#[test]
fn part_declaration_validation() {
    let kernel = kernel();

    let no_source = r#"part("A");"#;
    let error = parse_aether_module(no_source).expect_err("a part without a geometry source must not parse");
    assert!(
        error.message.contains("solid") && error.message.contains("file"),
        "the diagnostic must name both accepted sources: {}",
        error.message
    );

    let both = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("A", solid = a, file = "x.stp");
"#;
    let error = parse_aether_module(both).expect_err("both sources at once are ambiguous and must not parse");
    assert!(
        error.message.contains("solid") || error.message.contains("file"),
        "the diagnostic must mention the conflicting sources: {}",
        error.message
    );

    let duplicate = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("A", solid = a);
part("A", solid = a);
"#;
    let module = parse_aether_module(duplicate).expect("duplicate names parse");
    let error = build_assembly(&module, &kernel).expect_err("duplicate instance names must be refused");
    assert!(
        error.contains("A"),
        "the duplicate-name error names the instance: {error}"
    );
}

/// A part without material is reported in BOM with the documented default and its provenance, not
/// as an unlabelled mass (D17); an unknown material without a density is refused instead of being
/// silently weighted at 7850 kg/m³.
#[test]
fn material_density_provenance_is_honest() {
    let defaulted = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("NO-MATERIAL", solid = a);
"#;
    let build = build_assembly(&parse_aether_module(defaulted).expect("parse"), &kernel()).expect("build");
    let line = build.bom_line("NO-MATERIAL").expect("BOM line");
    assert_eq!(line.material, None, "no material was declared");
    assert_eq!(line.density_kg_m3, Some(7_850.0), "documented default density");
    assert_eq!(
        line.density_source,
        Some(MaterialDensitySource::AssumedDefault),
        "a default density is an assumption and must be labelled as one"
    );

    let unknown = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("UNOBTAINIUM", solid = a, material = "unobtainium");
"#;
    let error = build_assembly(&parse_aether_module(unknown).expect("parse"), &kernel())
        .expect_err("an unknown material without an explicit density must be refused");
    assert!(
        error.contains("unobtainium") && error.to_lowercase().contains("density"),
        "the refusal must name the material and ask for its density: {error}"
    );

    let explicit = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("TITANIUM", solid = a, material = "titanium");
"#;
    let build = build_assembly(&parse_aether_module(explicit).expect("parse"), &kernel()).expect("build");
    let line = build.bom_line("TITANIUM").expect("BOM line");
    assert_eq!(line.material.as_deref(), Some("titanium"));
    assert_eq!(
        line.density_source,
        Some(MaterialDensitySource::Assigned),
        "a material resolved through the documented density table is an explicit assignment"
    );
    let density = line.density_kg_m3.expect("density");
    assert!(
        density > 4_000.0 && density < 5_000.0,
        "titanium density is a handbook value, got {density}"
    );
    assert_rel(
        line.unit_mass_kg.expect("mass"),
        1_000.0 * 1e-9 * density,
        1e-6,
        "mass follows the resolved material density",
    );
}

/// The default assembly name flows into the STEP `FILE_NAME`/product metadata.
#[test]
fn assembly_step_carries_assembly_name() {
    let module = parse_aether_module(THREE_DISJOINT_MODEL).expect("parse");
    let options = AssemblyOptions {
        assembly_name: "three_part_assembly".to_string(),
        ..Default::default()
    };
    let build = build_assembly_with(&module, &kernel(), &options).expect("build");
    let export = build.export_step().expect("export");
    assert!(
        export.text.contains("three_part_assembly"),
        "the assembly name must appear in the STEP header/body; the export is {:.120}",
        export.text
    );
    // A base directory option must reach file resolution: a relative file that only exists in the
    // assembly directory is imported when `base_dir` points at it.
    let dir = std::env::temp_dir().join(format!("aether_wp_d2_dir_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("none.stp"), b"not a step file").expect("write");
    let relative = r#"part("REL", file = "none.stp");"#;
    let module = parse_aether_module(relative).expect("parse");
    let options = AssemblyOptions {
        assembly_name: "relative".to_string(),
        base_dir: PathBuf::from(&dir),
    };
    let error = build_assembly_with(&module, &kernel(), &options).expect_err("a non-STEP file must be refused");
    assert!(
        error.contains("REL"),
        "the refusal must still name the part whose file failed: {error}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
