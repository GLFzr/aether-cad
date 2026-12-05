//! WP-S6 harness (batch 3): proof that correcting 4 fixtures' `@param` min/max *declarations*
//! does not change any geometry. Committed for reproducibility; not part of the default test run.
//!
//! Method: for each fixture evaluate two forms and compare bit-for-bit:
//!   * "old": the pre-edit fixture text, with (a) the identical duplicate `param` declarations
//!     removed in memory (the pre-fix evaluator let the last duplicate win; the removed duplicates
//!     are asserted to be identical declarations) and (b) the new declared-bounds validation
//!     disabled on the parsed AST (`min_declared/max_declared = false`) — under the fixed code the
//!     old declaration is rejected, so this is how the *pre-edit geometry* is produced;
//!   * "new": the post-edit fixture text, with the same duplicate-removal applied in memory and
//!     validation fully on.
//!
//! Reproduction recipe (Windows/MSYS path for the old copies):
//! ```bash
//! OLD=G:/newcad/target/tmp/wp-s6-harness-old-decl && mkdir -p "$OLD"
//! for f in docs/challenge_exam/models/gbx45_shaft.aether \
//!          docs/evidence/independent_audit/models/htc180_asm_inj2.aether \
//!          docs/evidence/independent_audit/models/htc180_base_gw3.aether \
//!          docs/evidence/independent_audit/models/p_inter_asm_simple.aether; do
//!   git show 0f8e5cc:$f > "$OLD/$(basename "$f")"
//! done
//! cp docs/evidence/waves/WP-S6/harness/fixture_geometry_proof.rs crates/aether-lang/tests/
//! WP_S6_OLD_FIXTURES_DIR="$OLD" cargo test -j 1 -p aether-lang --test fixture_geometry_proof -- --nocapture
//! rm crates/aether-lang/tests/fixture_geometry_proof.rs
//! ```
//! Expected: `FIXTURE ... RESULT: IDENTICAL`, `STRICT DEFAULT-BUILD EVAL: Ok`, 1 passed.

use aether_contracts::GeometryKernelTrait;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::ast::ParamDecl;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

const FIXTURES: &[(&str, &str)] = &[
    ("gbx45_shaft.aether", "../../docs/challenge_exam/models/gbx45_shaft.aether"),
    (
        "htc180_asm_inj2.aether",
        "../../docs/evidence/independent_audit/models/htc180_asm_inj2.aether",
    ),
    (
        "htc180_base_gw3.aether",
        "../../docs/evidence/independent_audit/models/htc180_base_gw3.aether",
    ),
    (
        "p_inter_asm_simple.aether",
        "../../docs/evidence/independent_audit/models/p_inter_asm_simple.aether",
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

fn evaluate(source: &str, bypass_bounds: bool) -> Result<(GeometryProof, Vec<u64>), String> {
    let mut ast = parse_aether_module(source).map_err(|e| format!("parse: {e}"))?;
    dedupe_identical_params(&mut ast.params, "fixture");
    if bypass_bounds {
        for p in &mut ast.params {
            p.min_declared = false;
            p.max_declared = false;
        }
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

fn strict_status(source: &str) -> Result<usize, String> {
    let ast = parse_aether_module(source).map_err(|e| format!("parse: {e}"))?;
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    evaluator.evaluate(&ast, &kernel).map(|r| r.snapshots.len())
}

#[test]
fn fixture_declaration_edit_preserves_geometry_bit_for_bit() {
    let old_dir = std::env::var("WP_S6_OLD_FIXTURES_DIR")
        .expect("set WP_S6_OLD_FIXTURES_DIR to the directory holding the pre-edit fixture copies");
    let mut strict_ok = 0usize;
    for (name, repo_path) in FIXTURES {
        let old_source = std::fs::read_to_string(format!("{old_dir}/{name}")).expect("read old copy");
        let new_source = std::fs::read_to_string(repo_path).expect("read post-edit fixture");
        assert_ne!(old_source, new_source, "{name}: the declaration edit must change the file");
        let (old_proof, old_volumes) = evaluate(&old_source, true).expect("pre-edit fixture must evaluate");
        let (new_proof, new_volumes) = evaluate(&new_source, false).expect("post-edit fixture must evaluate");
        println!(
            "FIXTURE {name}: snapshots {} -> {} | volume_bits 0x{:016x} -> 0x{:016x} | repr 0x{:016x} -> 0x{:016x}",
            old_proof.snapshots,
            new_proof.snapshots,
            old_proof.last_volume_bits,
            new_proof.last_volume_bits,
            old_proof.representation_hash,
            new_proof.representation_hash
        );
        assert_eq!(old_volumes, new_volumes, "{name}: every snapshot volume must be bit-identical");
        assert_eq!(old_proof, new_proof, "{name}: geometry/representation must be bit-identical");
        println!("  RESULT: IDENTICAL (bit-for-bit)");
        let snapshots = strict_status(&new_source).expect("post-edit fixture must evaluate Ok");
        strict_ok += 1;
        println!("  STRICT DEFAULT-BUILD EVAL: Ok ({snapshots} snapshots)");
    }
    assert_eq!(strict_ok, 4, "all four fixtures must evaluate strictly");
}
