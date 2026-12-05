//! WP-S6 harness (batch 4): proof that regenerating the composite assembly models through the
//! upgraded/new generators (with parameter de-duplication) changes no geometry. Committed for
//! reproducibility; not part of the default test run.
//!
//! Method: compare the pre-regeneration file (with only the identical duplicate declarations
//! removed in memory, which is exactly the last-wins behaviour the evaluator used to have) against
//! the generator-regenerated file, bit-for-bit on every snapshot field (wall-clock timing excluded).
//!
//! Reproduction recipe (Windows/MSYS path for the old copies):
//! ```bash
//! OLD=G:/newcad/target/tmp/wp-s6-harness-old-comp && mkdir -p "$OLD"
//! for f in docs/evidence/independent_audit/models/htc180_asm.aether \
//!          docs/evidence/independent_audit/models/htc180_asm_inj.aether \
//!          docs/evidence/independent_audit/models/htc180_asm_inj2.aether \
//!          docs/challenge_exam/models/asm_interference_nominal.aether \
//!          docs/challenge_exam/models/asm_interference_injected.aether; do
//!   git show 434b54a:$f > "$OLD/$(basename "$f")"
//! done
//! cp docs/evidence/waves/WP-S6/harness/composite_fixture_proof.rs crates/aether-lang/tests/
//! WP_S6_OLD_FIXTURES_DIR="$OLD" cargo test -j 1 -p aether-lang --test composite_fixture_proof -- --nocapture
//! rm crates/aether-lang/tests/composite_fixture_proof.rs
//! ```
//! (434b54a is the commit just before the generator regeneration commit e41154c.)
//! Expected: 5 x `RESULT: IDENTICAL (strict regenerated evaluation Ok)`, 1 passed.

use aether_contracts::GeometryKernelTrait;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::ast::ParamDecl;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

const FIXTURES: &[(&str, &str)] = &[
    (
        "htc180_asm.aether",
        "../../docs/evidence/independent_audit/models/htc180_asm.aether",
    ),
    (
        "htc180_asm_inj.aether",
        "../../docs/evidence/independent_audit/models/htc180_asm_inj.aether",
    ),
    (
        "htc180_asm_inj2.aether",
        "../../docs/evidence/independent_audit/models/htc180_asm_inj2.aether",
    ),
    (
        "asm_interference_nominal.aether",
        "../../docs/challenge_exam/models/asm_interference_nominal.aether",
    ),
    (
        "asm_interference_injected.aether",
        "../../docs/challenge_exam/models/asm_interference_injected.aether",
    ),
];

#[derive(Debug, PartialEq)]
struct GeometryProof {
    snapshots: usize,
    last_volume_bits: u64,
    last_bbox_min_bits: [u64; 3],
    last_bbox_max_bits: [u64; 3],
    last_watertight: bool,
    last_face_count: usize,
    last_edge_count: usize,
    representation_hash: u64,
}

fn hash_mesh(mesh: &aether_contracts::TessellatedSolidContract, hasher: &mut DefaultHasher) {
    for v in &mesh.positions {
        v.to_bits().hash(hasher);
    }
    for v in &mesh.normals {
        v.to_bits().hash(hasher);
    }
    for v in &mesh.dist_to_intersection {
        v.to_bits().hash(hasher);
    }
    mesh.indices.hash(hasher);
    mesh.triangle_face_ids.hash(hasher);
    for v in &mesh.edge_polylines {
        v.to_bits().hash(hasher);
    }
}

fn dedupe_identical_params(params: &mut Vec<ParamDecl>, fixture: &str) {
    let snapshot: Vec<ParamDecl> = params.clone();
    let mut seen: Vec<String> = Vec::new();
    params.retain(|p| {
        let first = snapshot
            .iter()
            .find(|q| q.name == p.name)
            .expect("parameter present in pre-dedupe snapshot");
        let identical = first.default_value.to_bits() == p.default_value.to_bits()
            && first.min.to_bits() == p.min.to_bits()
            && first.max.to_bits() == p.max.to_bits()
            && first.step.to_bits() == p.step.to_bits()
            && first.unit == p.unit
            && first.group == p.group;
        assert!(
            identical,
            "{fixture}: duplicate param '{}' is not an identical declaration",
            p.name
        );
        if seen.contains(&p.name) {
            false
        } else {
            seen.push(p.name.clone());
            true
        }
    });
}

fn evaluate(source: &str, old_form: bool) -> Result<(GeometryProof, Vec<u64>), String> {
    let mut ast = parse_aether_module(source).map_err(|e| format!("parse: {e}"))?;
    if old_form {
        dedupe_identical_params(&mut ast.params, "fixture");
    }
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator.evaluate(&ast, &kernel)?;
    let last = report.snapshots.last().ok_or("no snapshot produced")?;

    let mut hasher = DefaultHasher::new();
    for s in &report.snapshots {
        s.feature_name.hash(&mut hasher);
        format!("{:?}", s.op_kind).hash(&mut hasher);
        s.volume_before_mm3.to_bits().hash(&mut hasher);
        s.volume_after_mm3.to_bits().hash(&mut hasher);
        s.volume_delta_mm3.to_bits().hash(&mut hasher);
        s.surface_area_mm2.to_bits().hash(&mut hasher);
        for c in s.center_of_mass_mm {
            c.to_bits().hash(&mut hasher);
        }
        for c in s.bbox_min_mm {
            c.to_bits().hash(&mut hasher);
        }
        for c in s.bbox_max_mm {
            c.to_bits().hash(&mut hasher);
        }
        s.is_watertight.hash(&mut hasher);
        format!("{:?}", s.healing_warning).hash(&mut hasher);
        s.faces.len().hash(&mut hasher);
        s.edges.len().hash(&mut hasher);
        hash_mesh(&s.main_solid_mesh, &mut hasher);
        match &s.ghost_tool_mesh {
            None => 0u8.hash(&mut hasher),
            Some(ghost) => {
                1u8.hash(&mut hasher);
                hash_mesh(ghost, &mut hasher);
            }
        }
    }
    let proof = GeometryProof {
        snapshots: report.snapshots.len(),
        last_volume_bits: last.volume_after_mm3.to_bits(),
        last_bbox_min_bits: [
            last.bbox_min_mm[0].to_bits(),
            last.bbox_min_mm[1].to_bits(),
            last.bbox_min_mm[2].to_bits(),
        ],
        last_bbox_max_bits: [
            last.bbox_max_mm[0].to_bits(),
            last.bbox_max_mm[1].to_bits(),
            last.bbox_max_mm[2].to_bits(),
        ],
        last_watertight: last.is_watertight,
        last_face_count: last.faces.len(),
        last_edge_count: last.edges.len(),
        representation_hash: hasher.finish(),
    };
    let volumes = report
        .snapshots
        .iter()
        .map(|s| s.volume_after_mm3.to_bits())
        .collect();
    Ok((proof, volumes))
}

#[test]
fn regenerated_composite_fixtures_preserve_geometry_bit_for_bit() {
    let old_dir = std::env::var("WP_S6_OLD_FIXTURES_DIR")
        .expect("set WP_S6_OLD_FIXTURES_DIR to the directory holding the pre-regeneration copies");
    for (name, repo_path) in FIXTURES {
        let old_source = std::fs::read_to_string(format!("{old_dir}/{name}")).expect("read old copy");
        let new_source = std::fs::read_to_string(repo_path).expect("read regenerated file");
        let (old_proof, old_volumes) = evaluate(&old_source, true).expect("pre-regeneration geometry");
        let (new_proof, new_volumes) = evaluate(&new_source, false).expect("regenerated geometry");
        println!(
            "FIXTURE {name}: snapshots {} -> {} | volume_bits 0x{:016x} -> 0x{:016x} | repr 0x{:016x} -> 0x{:016x}",
            old_proof.snapshots,
            new_proof.snapshots,
            old_proof.last_volume_bits,
            new_proof.last_volume_bits,
            old_proof.representation_hash,
            new_proof.representation_hash
        );
        assert_eq!(old_volumes, new_volumes, "{name}: all snapshot volumes must be bit-identical");
        assert_eq!(old_proof, new_proof, "{name}: geometry must be bit-identical");
        println!("  RESULT: IDENTICAL (strict regenerated evaluation Ok)");
    }
}
