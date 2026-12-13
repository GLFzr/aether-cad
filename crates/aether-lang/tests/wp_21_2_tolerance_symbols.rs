//! WP-21.2 · the DSL side of the symbol library, exercised through the public crate surface.
//!
//! `@geometric_tolerance` / `@surface_roughness` / `@welding` / `@tolerance_band` are declarations the
//! drawing layer consumes. The point of these tests is that the **values** come from ISO tables and
//! ISO 1101 rules, not from the declaration text: a class outside the ISO 286-2 tables is an `Err`
//! naming it, and a tolerance whose datum references contradict its characteristic is refused.
use aether_kernel::hlr_drafting::{GeometricCharacteristic, MaterialCondition};
use aether_lang::parser::parse_aether_module;
use aether_lang::tolerance::{drafting_symbols_from_module, pmi_from_module};

fn symbols(source: &str) -> aether_lang::tolerance::DraftingSymbols {
    let module = parse_aether_module(source).expect("the fixture must parse");
    drafting_symbols_from_module(&module).expect("the fixture symbols must validate")
}

#[test]
fn the_four_symbol_families_survive_the_module_boundary() {
    let symbols = symbols(
        "@geometric_tolerance(kind = \"POSITION\", zone = 0.2mm, diameter = true, material = \"MMC\", \
         datums = \"A,B,C\");\n\
         @surface_roughness(ra_um = 0.8, rz_um = 4.0, material_removal = true, note = \"GROUND\");\n\
         @welding(type = \"V-BUTT\", size = 4mm, length = 30mm, pitch = 60mm, field = true);\n\
         @tolerance_band(class = \"25 f7\");\n\
         let b = box(dx = 100mm, dy = 80mm, dz = 50mm);",
    );
    assert!(symbols.ignored.is_empty(), "{:?}", symbols.ignored);

    let frame = &symbols.frames[0];
    assert_eq!(frame.characteristic, GeometricCharacteristic::Position);
    assert_eq!(frame.material_condition, Some(MaterialCondition::Maximum));
    assert_eq!(frame.datums, vec!["A", "B", "C"]);
    // Square brackets, ISO glyph, diametral zone, MMC glyph, three datums — in that order.
    assert_eq!(
        frame.format_text(),
        "[\u{2316}|\u{2300}0.2 \u{24c2}|A|B|C]",
        "the frame must print characteristic, zone, condition and datums"
    );
    // The DXF channel spells the same requirement with the ASCII subset.
    assert_eq!(frame.format_dxf(), "[POS|%%c0.2(MMC)|A|B|C]");

    let roughness = &symbols.roughness[0];
    assert_eq!(roughness.ra_um, 0.8);
    assert_eq!(roughness.rz_um, Some(4.0));
    assert_eq!(roughness.format_text(), "Ra 0.8 Rz 4");

    let weld = &symbols.welds[0];
    assert!(weld.field_weld);
    assert_eq!(weld.format_dxf(), "V-BUTT 4-30(60) (FIELD)");

    // ISO 286-2: for 18..30 mm IT7 = 21 um; f7 is a shaft with es = -20 um.
    let band = &symbols.bands[0];
    assert_eq!(band.format_text(), "25 f7");
    assert_eq!(band.format_with_deviations().expect("band"), "25 f7 (-0.02/-0.041)");
}

#[test]
fn an_untabulated_iso_class_is_an_error_naming_itself() {
    let module = parse_aether_module("@tolerance_band(class = \"24 Z9\");").expect("parse");
    let error = drafting_symbols_from_module(&module).expect_err("Z9 is not tabulated");
    assert!(error.contains("Z9"), "the refusal must name the class: {error}");
    let module = parse_aether_module("@tolerance_band(class = \"800 H7\");").expect("parse");
    let error = drafting_symbols_from_module(&module).expect_err("800 mm is outside the tables");
    assert!(error.contains("outside the ISO 286-2 tables"), "{error}");
}

#[test]
fn the_ap242_channel_refuses_an_invented_characteristic() {
    let module = parse_aether_module("@geometric_tolerance(kind = \"SMOOTHNESS\", zone = 0.05mm);").expect("parse");
    let error = pmi_from_module(&module).expect_err("an invented characteristic must not reach STEP");
    assert!(error.contains("SMOOTHNESS"), "{error}");
    // The legal ones are unchanged.
    let module = parse_aether_module("@geometric_tolerance(kind = \"FLATNESS\", zone = 0.05mm);").expect("parse");
    let mapping = pmi_from_module(&module).expect("a legal characteristic still maps");
    assert_eq!(mapping.annotations.len(), 1);
    assert!(mapping.ignored.is_empty());
}
