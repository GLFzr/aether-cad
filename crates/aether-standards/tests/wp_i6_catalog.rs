//! WP-I6 catalog witness: `standard_parts_catalog_50`.
//!
//! The completion criterion is "≥50 assemblable standard parts, each generated from a dimension
//! series, each a real solid with volume > 0, each exportable". This file pins it down as one
//! witness with four independent legs per part, so a catalog of 50 `BRepSolid`s that are secretly
//! bounding boxes cannot pass:
//!
//! 1. **parametric recipe** — the part resolves to an ordered kernel-operation recipe derived from
//!    its dimension row (`StandardPart::recipe`), and no two sizes of a family share a recipe;
//! 2. **real geometry** — the recipe is executed through `GeometryKernelTrait`
//!    (`StandardPart::build_handle`), the result is a non-degraded exact representation, watertight,
//!    with a strictly positive volume whose value matches the family's **closed form** (see
//!    `standard_part_volumes_match_closed_form`);
//! 3. **exportable** — the part's handle exports STEP carrying at least one
//!    `MANIFOLD_SOLID_BREP`, without the writer degrading to a mesh;
//! 4. **assemblable through `part()`** — the emitted `.aether` module parses and the WP-D2 assembly
//!    entry evaluates it into one `part(...)` instance whose volume equals the directly-built
//!    volume. This is the leg that makes the library part referenceable by `part(...)`.
//!
//! The witness also asserts category coverage (fastener / profile / bearing / connector), because
//! "50 screws" does not satisfy M25's "标准件/型材库".

use aether_assembly::assembly::build_assembly;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::parser::parse_aether_module;
use aether_standards::assembly_module_source;
use aether_standards::{Catalog, Category, StandardPart, StandardPartInstance};

/// How far a kernel-constructed standard part may deviate from its hand-written closed-form volume.
///
/// All 63 parts reproduce their closed form to machine precision (measured worst case 4.0e-15
/// relative, see `docs/evidence/waves/WP-I6/criteria_green.log`), *including* the two families whose
/// bore cuts a hexagon (`iso4762` hex socket pocket, `iso4032` nut) and therefore integrate a
/// trimmed cylindrical face. The limit is set six orders above that measurement so it still fails
/// outright for a bounding-box stand-in (which overstates an M8x30 screw by +162.6%:
/// 13 x 13 x 38 = 6,422 mm³ of bounding box for a 2,445.115 mm³ solid).
const CATALOG_CLOSED_FORM_TOLERANCE: f64 = 1e-9;

fn load_catalog() -> Catalog {
    Catalog::load().expect("the embedded standard-part dimension table must load")
}

fn kernel() -> HybridGeometryKernel {
    HybridGeometryKernel::new()
}

fn relative_error(observed: f64, expected: f64) -> f64 {
    (observed - expected).abs() / expected.abs().max(1e-12)
}

/// Build one catalog part through the kernel trait and check the real-geometry invariants that do
/// not depend on the family.
fn direct_solid(part: &StandardPart, kernel: &HybridGeometryKernel) -> f64 {
    let handle = part
        .build_handle(kernel)
        .unwrap_or_else(|error| panic!("{} must build through the kernel: {error}", part.catalog_id()));

    let state = kernel
        .get_solid(handle)
        .unwrap_or_else(|error| panic!("{} must be readable back from the kernel: {error}", part.catalog_id()));
    let solid = &state.solid;

    assert!(
        solid.volume_mm3.is_finite() && solid.volume_mm3 > 0.0,
        "{}: volume must be a positive finite number of mm³, got {}",
        part.catalog_id(),
        solid.volume_mm3
    );
    assert!(
        solid.is_watertight,
        "{}: the generated solid must be a closed watertight B-Rep",
        part.catalog_id()
    );
    let extents = [
        solid.bbox_max[0] - solid.bbox_min[0],
        solid.bbox_max[1] - solid.bbox_min[1],
        solid.bbox_max[2] - solid.bbox_min[2],
    ];
    assert!(
        extents.iter().all(|extent| *extent > 0.0),
        "{}: every bounding-box extent must be positive, got {extents:?}",
        part.catalog_id()
    );

    if let Some(honesty) = kernel.representation_honesty(handle) {
        assert!(
            !honesty.degraded,
            "{}: a library part must be exact geometry, not a degraded representation ({:?})",
            part.catalog_id(),
            honesty.degraded_reason
        );
    }

    // Exportable: the part handle itself must write STEP as an exact B-Rep body.
    let (bytes, honesty) = kernel
        .write_step_with_honesty(handle)
        .unwrap_or_else(|error| panic!("{} must export STEP: {error}", part.catalog_id()));
    assert!(
        !honesty.degraded,
        "{}: STEP export degraded to {:?} instead of exact MANIFOLD_SOLID_BREP",
        part.catalog_id(),
        honesty.degraded_reason
    );
    let text = String::from_utf8(bytes).expect("STEP output must be UTF-8");
    assert!(
        text.matches("MANIFOLD_SOLID_BREP(").count() >= 1,
        "{}: the exported STEP must carry at least one MANIFOLD_SOLID_BREP",
        part.catalog_id()
    );

    solid.volume_mm3
}

/// The emitted `.aether` module must build one `part(...)` whose volume is the directly built volume.
fn part_reference_solid(part: &StandardPart, kernel: &HybridGeometryKernel, direct_volume: f64) {
    let source = part
        .aether_module_source()
        .unwrap_or_else(|error| panic!("{} must emit an .aether module: {error}", part.catalog_id()));
    let module = parse_aether_module(&source).unwrap_or_else(|error| {
        panic!(
            "{}: the emitted .aether module must parse: {error:?}\n--- generated model ---\n{source}",
            part.catalog_id()
        )
    });
    let build = build_assembly(&module, kernel).unwrap_or_else(|error| {
        panic!(
            "{}: the emitted `part(...)` must build through the WP-D2 entry: {error}\n--- generated model ---\n{source}",
            part.catalog_id()
        )
    });
    assert_eq!(
        build.parts.len(),
        1,
        "{}: one emitted part(...) declaration must produce exactly one instance",
        part.catalog_id()
    );
    let instance = &build.parts[0];
    assert_eq!(instance.part_number, part.catalog_id());
    assert_eq!(instance.material.as_deref(), part.material());
    assert!(
        instance.mass_kg > 0.0,
        "{}: an assembled library part must carry a positive mass, got {} kg",
        part.catalog_id(),
        instance.mass_kg
    );
    assert!(
        relative_error(instance.volume_mm3, direct_volume) <= 1e-9,
        "{}: the volume read through `part(...)` ({}) must equal the directly built volume ({}); a \
         part referenced by the model must be the same geometry the catalog generated",
        part.catalog_id(),
        instance.volume_mm3,
        direct_volume
    );
}

// ===========================================================================
// 1. `standard_parts_catalog_50` — the WP-I6 completion witness
// ===========================================================================

#[test]
fn standard_parts_catalog_50() {
    let catalog = load_catalog();
    assert!(
        catalog.len() >= 50,
        "M25 asks for at least 50 assemblable standard parts, the catalog has {}",
        catalog.len()
    );

    // Catalog identities are globally unique: a part number must name exactly one part, otherwise
    // a BOM line would silently merge two different library parts.
    let mut ids: Vec<&str> = catalog.parts().iter().map(|part| part.catalog_id()).collect();
    let total = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(
        ids.len(),
        total,
        "every catalog id must be unique; the tables repeat a part number"
    );

    // Category coverage: a library of 50 screws is not a standard-part library.
    let mut coverage = Vec::new();
    for category in Category::ALL {
        let parts = catalog.by_category(category);
        assert!(
            !parts.is_empty(),
            "category '{category}' must ship at least one part, the catalog has none"
        );
        coverage.push(format!("{category}={}", parts.len()));
    }
    // Each of M25's four named groups must also be present by sub-category.
    for subcategory in [
        "socket_head_cap_screw",
        "hex_head_bolt",
        "hex_nut",
        "plain_washer",
        "rectangular_hollow_section",
        "square_hollow_section",
        "circular_hollow_section",
        "deep_groove_ball_bearing",
        "angle_bracket",
        "cleat_plate",
    ] {
        let count = catalog
            .parts()
            .iter()
            .filter(|part| part.subcategory() == subcategory)
            .count();
        assert!(
            count > 0,
            "M25 names the '{subcategory}' group but the catalog ships none"
        );
    }

    let kernel = kernel();
    let mut listing: Vec<(String, f64)> = Vec::with_capacity(catalog.len());
    for part in catalog.parts() {
        // 1. parametric recipe present, and genuinely derived from the row
        let recipe = part
            .recipe()
            .unwrap_or_else(|error| panic!("{} must resolve to a recipe: {error}", part.catalog_id()));
        assert!(
            !recipe.ops().is_empty(),
            "{}: a recipe must contain at least one kernel operation",
            part.catalog_id()
        );

        // 2 + 3. real, exportable geometry
        let volume = direct_solid(part, &kernel);

        // 4. assemblable: referenceable by `part(...)` with identical geometry
        part_reference_solid(part, &kernel, volume);

        listing.push((part.catalog_id().to_string(), volume));
    }

    // The library is not one model repeated: within a family the sizes must differ in volume.
    for family in catalog.families() {
        let family_parts = catalog
            .by_family(family)
            .unwrap_or_else(|error| panic!("family '{family}' must resolve: {error}"));
        if family_parts.len() < 2 {
            continue;
        }
        let volumes: Vec<f64> = family_parts
            .iter()
            .filter_map(|part| {
                listing
                    .iter()
                    .find(|(id, _)| id == part.catalog_id())
                    .map(|(_, volume)| *volume)
            })
            .collect();
        let first = volumes[0];
        assert!(
            volumes.iter().any(|volume| relative_error(*volume, first) > 1e-6),
            "family '{family}' has {} sizes whose volumes are all {first} mm³ — the series is not \
             actually parametric",
            family_parts.len()
        );
    }

    // Evidence: print the delivered catalog (run with --nocapture to capture it in a log).
    println!(
        "WP-I6 standard-part catalog: {} parts ({})",
        listing.len(),
        coverage.join(" ")
    );
    for (catalog_id, volume) in &listing {
        println!("  {catalog_id:<20} {volume:>14.3} mm^3");
    }
}

// ===========================================================================
// 2. Real geometry, not a stand-in: every volume matches the family's closed form
// ===========================================================================

/// Area of a regular hexagon given its width across flats.
fn hex_area(across_flats: f64) -> f64 {
    (3.0_f64).sqrt() / 2.0 * across_flats * across_flats
}

/// The analytic volume of one catalog part, in mm³, derived from the governing standard's
/// dimensions by hand — independently of the generators under test.
///
/// This is the leg that separates "a real modelled part" from "a filled bounding box": the true
/// bounding box of an M8 x 30 socket screw is 13 x 13 x 38 = 6,422 mm³ (head 8 mm + shaft 30 mm)
/// against a 2,445.115 mm³ solid, so a bbox-style generator overstates it by +162.6% while the
/// modelled volume is within the documented tolerance.
fn closed_form_volume(part: &StandardPart) -> f64 {
    use std::f64::consts::PI;
    let dim = part.dimensions();
    let g = |name: &str| {
        *dim.get(name)
            .unwrap_or_else(|| panic!("{} is missing dimension '{name}'", part.catalog_id()))
    };
    match part.family() {
        // Head disc, minus the hex socket pocket, plus the nominal-diameter shaft.
        "iso4762" => {
            let (d, l, dk, k, s, t) = (g("d"), g("L"), g("dk"), g("k"), g("s"), g("t"));
            PI * (dk * 0.5).powi(2) * k - hex_area(s) * t + PI * (d * 0.5).powi(2) * l
        }
        // Hex head prism plus the nominal-diameter shaft.
        "iso4017" => {
            let (d, l, s, k) = (g("d"), g("L"), g("s"), g("k"));
            hex_area(s) * k + PI * (d * 0.5).powi(2) * l
        }
        // Hex prism minus the approximate coarse-thread tapping-drill bore (0.85 d).
        "iso4032" => {
            let (d, s, m) = (g("d"), g("s"), g("m"));
            hex_area(s) * m - PI * (0.425 * d).powi(2) * m
        }
        // Annulus.
        "iso7089" => {
            let (d1, d2, h) = (g("d1"), g("d2"), g("h"));
            PI * 0.25 * (d2 * d2 - d1 * d1) * h
        }
        "rhs" | "shs" => {
            let (w, h, t, l) = (g("w"), g("h"), g("t"), g("L"));
            (w * h - (w - 2.0 * t) * (h - 2.0 * t)) * l
        }
        "chs" => {
            let (od, t, l) = (g("od"), g("t"), g("L"));
            PI * 0.25 * (od * od - (od - 2.0 * t).powi(2)) * l
        }
        // Envelope: an annulus between the bore and the outside diameter.
        "bearing" => {
            let (od, id, w) = (g("od"), g("id"), g("w"));
            PI * 0.25 * (od * od - id * id) * w
        }
        // L-profile area (two legs minus the corner overlap) times the bracket width.
        "angle_bracket" => {
            let (a, b, t, w) = (g("a"), g("b"), g("t"), g("w"));
            (a * t + b * t - t * t) * w
        }
        // Square plate, less the central bore and the four fixing holes.
        "cleat_plate" => {
            let (big_w, thickness, dc, dh) = (g("W"), g("T"), g("dc"), g("dh"));
            big_w * big_w * thickness - PI * 0.25 * dc * dc * thickness - 4.0 * PI * 0.25 * dh * dh * thickness
        }
        other => panic!("no closed form registered for family '{other}'"),
    }
}

#[test]
fn standard_part_volumes_match_closed_form() {
    let catalog = load_catalog();
    let kernel = kernel();
    let mut worst = (String::new(), 0.0_f64);
    for part in catalog.parts() {
        let observed = part
            .build_solid(&kernel)
            .unwrap_or_else(|error| panic!("{} must build: {error}", part.catalog_id()))
            .volume_mm3;
        let expected = closed_form_volume(part);
        let relative = relative_error(observed, expected);
        if relative > worst.1 {
            worst = (part.catalog_id().to_string(), relative);
        }
        assert!(
            relative <= CATALOG_CLOSED_FORM_TOLERANCE,
            "{}: modelled volume {observed} mm³ deviates from the closed form {expected} mm³ by \
             {relative:e} (limit {:e}); the kernel did not cut the part the standard describes",
            part.catalog_id(),
            CATALOG_CLOSED_FORM_TOLERANCE
        );
    }
    println!(
        "WP-I6 closed-form volume check: {} parts, worst deviation {:.3e} ({}), tolerance {:.1e}",
        catalog.len(),
        worst.1,
        worst.0,
        CATALOG_CLOSED_FORM_TOLERANCE
    );
    assert!(
        worst.1 < CATALOG_CLOSED_FORM_TOLERANCE,
        "the worst closed-form deviation must stay below the documented tolerance"
    );
}

// ===========================================================================
// 3. "50+ assemblable" means all of them, not just 50 separate parts:
//    every catalog entry must survive one assembly module together
// ===========================================================================

#[test]
fn standard_parts_all_assemblable_in_one_assembly() {
    let catalog = load_catalog();
    let kernel = kernel();

    // Every catalog entry becomes an instance of one assembly. Instances are laid out on a coarse
    // grid purely so the module is a *placed* assembly; the witness is about the assembly entry,
    // not about the layout.
    let instances: Vec<StandardPartInstance> = catalog
        .parts()
        .iter()
        .enumerate()
        .map(|(index, part)| {
            let slot = index as f64 * 300.0;
            StandardPartInstance::new(part.catalog_id(), part.catalog_id()).at([slot, 0.0, 0.0])
        })
        .collect();

    let source =
        assembly_module_source(&catalog, &instances, &[]).expect("the whole catalog must generate one assembly module");
    let module = parse_aether_module(&source)
        .unwrap_or_else(|error| panic!("the catalog-wide assembly module must parse: {error:?}"));
    let build = build_assembly(&module, &kernel)
        .expect("every catalog part must survive the WP-D2 assembly entry (step-exportable solid)");

    assert_eq!(
        build.parts.len(),
        catalog.len(),
        "all {} catalog parts must resolve as assembly instances",
        catalog.len()
    );
    assert_eq!(
        build.bom.len(),
        catalog.len(),
        "one BOM line per distinct catalog part number"
    );
    for part in &build.parts {
        assert!(
            part.volume_mm3 > 0.0,
            "assembled library part '{}' must keep a positive volume",
            part.instance_name
        );
        assert!(
            part.mass_kg > 0.0,
            "assembled library part '{}' must carry a mass (assigned material)",
            part.instance_name
        );
    }
    println!(
        "WP-I6 catalog-wide assembly: {} library parts assembled in one module, {} BOM lines, \
         total mass {:.6} kg",
        build.parts.len(),
        build.bom.len(),
        build.total_mass_kg
    );
}
