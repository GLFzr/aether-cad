//! WP-D2 — the DSL surface of the assembly entry subset (register M01): top-level `part(...)` and
//! `mate(...)` declarations and their parse-level refusals.
//!
//! Product behaviour (BOM masses, mate residuals, STEP bodies) is pinned in
//! `crates/aether-assembly/tests/wp_d2_assembly.rs`; this witness only owns the language surface,
//! so a renamed/removed declaration keyword cannot silently disappear from the parser.

use aether_lang::ast::{MateKindDecl, PartSourceDecl};
use aether_lang::parser::parse_aether_module;

const ASSEMBLY_MODULE: &str = r#"
let base = box(dx = 100mm, dy = 80mm, dz = 10mm);
let bolt = box(dx = 10mm, dy = 10mm, dz = 30mm);

part("BASE-001", solid = base, material = "steel", at = [0mm, 0mm, 0mm]);
part("BOLT-002", solid = bolt, part_number = "BOLT-M10", at = [10mm, 10mm, 10mm]);
part("PANEL-003", file = "parts/panel.stp", density = 2700);

mate("BASE-001", "BOLT-002", type = "coincident", point_a = [0mm, 0mm, 10mm], point_b = [0mm, 0mm, 0mm]);
mate("BASE-001", "BOLT-002", type = "offset", distance = 25mm, tol = 0.01mm);
mate("BASE-001", "PANEL-003", type = "angle", angle = 90deg);
mate("BASE-001", "PANEL-003", type = "parallel", axis_a = [0mm, 0mm, 1mm], axis_b = [1mm, 0mm, 0mm]);
"#;

/// The parser recognises the assembly declarations, keeps the geometry source typed (inline vs
/// file) and maps every mate keyword onto one of the four supported constraints.
#[test]
fn assembly_module_parses_part_and_mate_declarations() {
    let module = parse_aether_module(ASSEMBLY_MODULE).expect("the assembly module must parse");

    assert_eq!(module.parts.len(), 3, "three part(...) declarations");
    let first = &module.parts[0];
    assert_eq!(
        first.name, "BASE-001",
        "the first positional argument is the instance name"
    );
    match &first.source {
        PartSourceDecl::Inline { solid } => assert_eq!(solid, "base", "inline source names the `let` solid"),
        other => panic!("expected an inline part source, got {other:?}"),
    }

    let second = &module.parts[1];
    assert_eq!(second.name, "BOLT-002");
    assert!(
        second.args.iter().any(|arg| arg.name == "part_number"),
        "part_number is carried for the BOM 件号 column: {:?}",
        second.args.iter().map(|arg| &arg.name).collect::<Vec<_>>()
    );

    let third = &module.parts[2];
    match &third.source {
        PartSourceDecl::File { path } => assert_eq!(path, "parts/panel.stp", "file source keeps the path"),
        other => panic!("expected a file part source, got {other:?}"),
    }
    assert!(
        third.args.iter().any(|arg| arg.name == "density"),
        "an explicit density argument must survive parsing"
    );

    assert_eq!(module.mates.len(), 4, "four mate(...) declarations");
    let kinds: Vec<MateKindDecl> = module.mates.iter().map(|mate| mate.kind).collect();
    assert_eq!(
        kinds,
        vec![
            MateKindDecl::Coincident,
            MateKindDecl::Offset,
            MateKindDecl::Angle,
            MateKindDecl::Parallel,
        ],
        "coincident/offset/angle/parallel are the four supported constraint types"
    );
    assert_eq!(module.mates[0].part_a, "BASE-001");
    assert_eq!(module.mates[0].part_b, "BOLT-002");
    assert!(
        module.mates[1].args.iter().any(|arg| arg.name == "distance"),
        "offset parameters survive parsing"
    );
    assert!(
        module.mates[3].args.iter().any(|arg| arg.name == "axis_a"),
        "parallel parameters survive parsing"
    );
}

/// A module without assembly declarations keeps parsing exactly as before (no regression of the
/// existing single-part DSL).
#[test]
fn plain_part_module_has_no_assembly_declarations() {
    let module = parse_aether_module("let a = box(dx = 10mm, dy = 10mm, dz = 10mm);").expect("plain model parses");
    assert!(module.parts.is_empty(), "a plain model declares no parts");
    assert!(module.mates.is_empty(), "a plain model declares no mates");
    assert_eq!(module.features.len(), 1, "the `let` pipeline is unchanged");
}

/// Positional `file_or_inline` is part of the required signature: a second positional string is a
/// file, a second positional identifier is an inline solid name.
#[test]
fn part_accepts_positional_file_or_inline_source() {
    let module = parse_aether_module(
        r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("INLINE", a);
part("FROM-FILE", "parts/x.stp");
"#,
    )
    .expect("positional geometry sources must parse");
    assert_eq!(module.parts.len(), 2);
    match &module.parts[0].source {
        PartSourceDecl::Inline { solid } => assert_eq!(solid, "a"),
        other => panic!("positional identifier must be an inline solid, got {other:?}"),
    }
    match &module.parts[1].source {
        PartSourceDecl::File { path } => assert_eq!(path, "parts/x.stp"),
        other => panic!("positional string must be a file path, got {other:?}"),
    }
}

/// An unknown mate type is a parse error whose suggestion lists the supported types; it is never
/// silently accepted as "some other constraint".
#[test]
fn unknown_mate_type_is_rejected_with_supported_list() {
    let source = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("A", solid = a);
part("B", solid = a);
mate("A", "B", type = "weld");
"#;
    let error = parse_aether_module(source).expect_err("type = weld is not a supported mate");
    let text = format!("{} {}", error.message, error.suggestion);
    for supported in ["coincident", "offset", "angle", "parallel"] {
        assert!(
            text.contains(supported),
            "the diagnostic must list the supported mate type {supported}: {text}"
        );
    }
    assert!(
        text.contains("weld"),
        "the diagnostic must name the rejected type: {text}"
    );
}

/// A part declaration without a geometry source (or with both) is a parse error that names both
/// accepted forms, not a silently empty part.
#[test]
fn part_requires_exactly_one_of_solid_or_file() {
    let missing = r#"part("A");"#;
    let error = parse_aether_module(missing).expect_err("a part needs a geometry source");
    assert!(
        error.message.contains("solid") && error.message.contains("file"),
        "the diagnostic names both accepted sources: {}",
        error.message
    );

    let both = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("A", solid = a, file = "parts/a.stp");
"#;
    let error = parse_aether_module(both).expect_err("two geometry sources are ambiguous");
    let text = format!("{} {}", error.message, error.suggestion);
    assert!(
        text.contains("solid") || text.contains("file"),
        "the diagnostic names the conflicting sources: {text}"
    );
}

/// `mate` needs two part names and a type; a malformed declaration is refused with a diagnostic.
#[test]
fn mate_requires_two_parts_and_a_type() {
    let only_one_part = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("A", solid = a);
mate("A", type = "parallel");
"#;
    let error = parse_aether_module(only_one_part).expect_err("a mate needs two parts");
    let text = format!("{} {}", error.message, error.suggestion);
    assert!(
        text.contains("two") || text.contains("part"),
        "the diagnostic must explain that a mate needs two parts: {text}"
    );

    let no_type = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("A", solid = a);
part("B", solid = a);
mate("A", "B", distance = 10mm);
"#;
    let error = parse_aether_module(no_type).expect_err("a mate needs a type");
    let text = format!("{} {}", error.message, error.suggestion);
    assert!(
        text.contains("type") || text.contains("coincident"),
        "the diagnostic must ask for the mate type: {text}"
    );
}
