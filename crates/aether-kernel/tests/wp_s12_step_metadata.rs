//! WP-S12 — STEP metadata authority (register D04).
//!
//! The STEP bytes are produced by `GeometryKernelTrait::write_step(h)`, whose signature has no name
//! channel (contract D16 #19) and which two different writers implement: the analytic AP242 writer
//! (names the file after the last feature, e.g. `FILE_NAME('drill_hole.stp',…) / PRODUCT('drill_hole',…)`)
//! and OpenCASCADE (its defaults: `FILE_NAME('Open CASCADE Shape Model',…) / PRODUCT('COMPOUND',…)`).
//! `retitle_step_part_name` is the single export-side authority that attaches the caller's
//! `part_name` to either writer's bytes. These tests pin the shipped bytes, not the helper's
//! configuration:
//!
//! * `step_product_name_is_part_name` — both the `FILE_NAME` name field and the `PRODUCT` entity
//!   carry the requested part name, the schema declaration and every geometry entity stay intact,
//!   and the retitled file still re-imports through the kernel at the same volume;
//! * the negative/metadata-safety tests pin escaping, the OpenCASCADE header shape and the explicit
//!   refusal when a payload has no `PRODUCT` entity to retitle.

use aether_contracts::{step_file_schema, GeometryKernelTrait, StepSchema};
use aether_kernel::step_io::{retitle_step_part_name, StepPart21Writer};
use aether_kernel::tessellator::HybridGeometryKernel;

const PART_NAME: &str = "GBX-45-HOUSING";

/// First string argument of `FILE_NAME(` in a Part 21 header.
fn file_name_argument(stp: &str) -> Option<String> {
    let start = stp.find("FILE_NAME(")? + "FILE_NAME(".len();
    let open = start + stp[start..].find('\'')?;
    let bytes = stp.as_bytes();
    let mut i = open + 1;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            if bytes.get(i + 1) == Some(&b'\'') {
                i += 2;
                continue;
            }
            return Some(stp[open + 1..i].replace("''", "'"));
        }
        i += 1;
    }
    None
}

/// `(id, name)` of every `PRODUCT(` entity in the file, in file order.
fn product_arguments(stp: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut cursor = 0;
    while let Some(found) = stp[cursor..].find("PRODUCT(") {
        let token_at = cursor + found;
        let mut at = token_at + "PRODUCT(".len();
        let mut args = Vec::new();
        for _ in 0..2 {
            while matches!(stp.as_bytes().get(at), Some(b' ') | Some(b',')) {
                at += 1;
            }
            if stp.as_bytes().get(at) != Some(&b'\'') {
                break;
            }
            let bytes = stp.as_bytes();
            let mut i = at + 1;
            let mut value = String::new();
            while i < bytes.len() {
                if bytes[i] == b'\'' {
                    if bytes.get(i + 1) == Some(&b'\'') {
                        value.push('\'');
                        i += 2;
                        continue;
                    }
                    break;
                }
                value.push(bytes[i] as char);
                i += 1;
            }
            args.push(value);
            at = i + 1;
        }
        if args.len() == 2 {
            out.push((args[0].clone(), args[1].clone()));
        }
        cursor = token_at + "PRODUCT(".len();
    }
    out
}

fn box_step() -> String {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel
        .create_box(100.0, 80.0, 50.0, "box")
        .expect("create_box must succeed");
    kernel
        .write_step(handle)
        .expect("write_step must succeed")
        .into_iter()
        .map(char::from)
        .collect()
}

#[test]
fn step_product_name_is_part_name() {
    let stp = box_step();
    // Pre-condition: the writer's own name is the internal feature tag, not the requested part name.
    assert_eq!(file_name_argument(&stp).as_deref(), Some("box.stp"));
    assert_eq!(product_arguments(&stp), vec![("box".to_string(), "box".to_string())]);

    let retitled = retitle_step_part_name(&stp, PART_NAME).expect("retitle must succeed on an analytic export");
    assert_eq!(
        file_name_argument(&retitled).as_deref(),
        Some("GBX-45-HOUSING.stp"),
        "FILE_NAME must carry the requested part name"
    );
    assert_eq!(
        product_arguments(&retitled),
        vec![(PART_NAME.to_string(), PART_NAME.to_string())],
        "PRODUCT('id','name',…) must carry the requested part name"
    );
    // The retitle is metadata-only: the schema declaration and the exact B-Rep entity lines are
    // byte-identical to the writer's output.
    assert_eq!(
        step_file_schema(retitled.as_bytes()).expect("the retitled file must still declare FILE_SCHEMA"),
        StepSchema::Ap242
    );
    assert!(
        retitled.contains("MANIFOLD_SOLID_BREP"),
        "exact B-Rep entity must survive the retitle"
    );
    let geometry_before: Vec<&str> = stp
        .lines()
        .filter(|line| !line.starts_with("FILE_NAME(") && !line.contains("PRODUCT("))
        .collect();
    let geometry_after: Vec<&str> = retitled
        .lines()
        .filter(|line| !line.starts_with("FILE_NAME(") && !line.contains("PRODUCT("))
        .collect();
    assert_eq!(
        geometry_before, geometry_after,
        "retitle_step_part_name must change only FILE_NAME/PRODUCT lines"
    );

    // The retitled file must still round-trip through the kernel's own reader at the same volume.
    let kernel = HybridGeometryKernel::new();
    let imported = kernel
        .read_step(retitled.as_bytes())
        .expect("the retitled AP242 file must remain readable");
    let volume = kernel.solid_metrics(imported).expect("metrics").volume_mm3;
    assert!(
        (volume - 400_000.0).abs() <= 1e-6 * 400_000.0,
        "retitled file must preserve the 100x80x50 box volume, got {volume}"
    );
}

#[test]
fn retitle_carries_part_name_into_an_opencascade_style_header() {
    // Shape of the bytes the OCCT writer really produces (captured in
    // docs/evidence/waves/WP-S12/probe_baseline_occt.json): OpenCASCADE defaults and a line-wrapped
    // header, which is exactly the payload the export layer has to retitle for the occt build.
    let occt = "ISO-10303-21;\n\
                HEADER;\n\
                FILE_DESCRIPTION(('Open CASCADE Model'),'2;1');\n\
                FILE_NAME('Open CASCADE Shape Model','1979-01-01T00:00:00',('Author'),(\n    \
                'Open CASCADE'),'Open CASCADE STEP processor 8.0','Open CASCADE 8.0'\n  ,'Unknown');\n\
                FILE_SCHEMA((\n'AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF {1 0 10303 442 1 1 4 }'\n    ));\n\
                ENDSEC;\n\
                DATA;\n\
                #7 = PRODUCT('COMPOUND','COMPOUND','',(#8));\n\
                #8 = PRODUCT_DEFINITION_FORMATION('','',#7);\n\
                ENDSEC;\n\
                END-ISO-10303-21;\n";
    let retitled = retitle_step_part_name(occt, PART_NAME).expect("the OCCT header shape must retitle");
    assert_eq!(file_name_argument(&retitled).as_deref(), Some("GBX-45-HOUSING.stp"));
    assert_eq!(
        product_arguments(&retitled),
        vec![(PART_NAME.to_string(), PART_NAME.to_string())]
    );
    assert_eq!(
        step_file_schema(retitled.as_bytes()).expect("FILE_SCHEMA survives the retitle"),
        StepSchema::Ap242
    );
    assert!(
        !retitled.contains("COMPOUND"),
        "the OpenCASCADE internal product name must be gone after retitling: {retitled}"
    );
}

#[test]
fn retitle_escapes_part_names_and_encodes_non_ascii() {
    let stp = box_step();
    let quoted = retitle_step_part_name(&stp, "O'Brien Housing").expect("quotes must be escaped");
    assert_eq!(file_name_argument(&quoted).as_deref(), Some("O'Brien Housing.stp"));
    assert_eq!(
        product_arguments(&quoted),
        vec![("O'Brien Housing".to_string(), "O'Brien Housing".to_string())]
    );
    assert!(
        quoted.contains("O''Brien"),
        "a single quote must be written as a doubled quote in the Part 21 string"
    );

    // Non-ASCII is encoded as a Part 21 `\\X2\\`…`\\X0\\` UCS-2 sequence so the header stays ASCII.
    let unicode = retitle_step_part_name(&stp, "壳体").expect("non-ASCII part names must encode");
    let raw = file_name_argument(&unicode).expect("FILE_NAME");
    assert!(
        raw.starts_with("\\X2\\") && raw.contains("\\X0\\"),
        "non-ASCII must use the UCS-2 escape, got {raw:?}"
    );
    assert!(
        unicode.is_ascii(),
        "the encoded STEP payload must stay 7-bit ASCII, found non-ASCII bytes"
    );
}

#[test]
fn retitle_refuses_payloads_it_cannot_name() {
    // Not a Part 21 file at all.
    let err = retitle_step_part_name("<html>not a step file</html>", PART_NAME)
        .expect_err("a non-STEP payload must be refused");
    assert!(err.contains("ISO 10303-21"), "unexpected reason: {err}");

    // A Part 21 file with no PRODUCT entity: an export layer that cannot attach the requested name
    // must fail explicitly instead of returning bytes that keep the writer's internal name.
    let no_product =
        "ISO-10303-21;\nHEADER;\nFILE_NAME('x.stp','',(),(),'','','');\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n";
    let err = retitle_step_part_name(no_product, PART_NAME).expect_err("missing PRODUCT must be refused");
    assert!(err.contains("PRODUCT"), "unexpected reason: {err}");

    // Blank / control-character names cannot be represented honestly, so they are refused.
    let stp = box_step();
    assert!(
        retitle_step_part_name(&stp, "   ").is_err(),
        "blank part name must be refused"
    );
    assert!(
        retitle_step_part_name(&stp, "bad\nname").is_err(),
        "control characters must be refused"
    );
}

#[test]
fn analytic_writer_without_retitle_still_names_the_export_after_the_feature() {
    // Documents the defect this work package fixes (register D04): the writer alone cannot know the
    // caller's part name, so the pre-fix bytes carry the internal feature tag.
    let mut writer = StepPart21Writer::new(true);
    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(100.0, 80.0, 50.0, "drill_hole").expect("box");
    let solid = kernel.get_solid(handle).expect("analytic solid");
    let stp = writer.compile_brep_solid_to_stp_string(&solid.solid);
    assert_eq!(
        file_name_argument(&stp).as_deref(),
        Some("drill_hole.stp"),
        "the analytic writer names the file after the internal feature tag (D04); retitling is the \
         export layer's job"
    );
    assert_eq!(
        product_arguments(&stp),
        vec![("drill_hole".to_string(), "drill_hole".to_string())]
    );
}
