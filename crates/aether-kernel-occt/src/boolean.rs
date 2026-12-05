//! Boolean operations on OCCT solids — **owned by T2** (contract D3).
//!
//! Every expression goes through `Boolean::build_vec()`, never `build()`. The difference is not
//! cosmetic: `build()` returns `Err(NotOne(n))` for a *valid* result that happens to be more than
//! one body, which conflates "OCCT could not do the boolean" with "the trait can only carry one
//! solid". `build_vec()` separates the two, and this module then applies the D3.2 result contract:
//!
//! | `build_vec()` result | meaning | this module |
//! |---|---|---|
//! | `Err(NotOne(0))` (empty expression) | caller bug | `Err` |
//! | `Err(..)` (BOPAlgo failure, e.g. a repeated operand) | OCCT refused | `Err`, classified |
//! | `Ok`, `len == 1` | the normal case | new handle |
//! | `Ok`, `len == 0` | the tool consumed the base | `Err` containing `no solid` |
//! | `Ok`, `len > 1` | the result is disjoint | `Err` containing `disjoint` and the count |
//!
//! **The result is never truncated to its first element.** Disjointness is a property of the
//! requested operation, and silently returning one of several bodies would fabricate a part that
//! was never asked for (contract D3.2, D16 #5).

use std::time::Instant;

use aether_contracts::ConstructiveOpKind;
use cadrum::Solid;

use crate::budget::check_deadline;
use crate::OcctKernel;

/// Relative tolerance of the duplicate-operand probe (identical copies differ only by round-off).
const DUPLICATE_VOLUME_REL_TOL: f64 = 1e-9;
/// Absolute tolerance, in mm, of the duplicate-operand probe.
///
/// `Solid::bounding_box()` is a **tolerance-inflated loose box** (contract D12), so identical
/// geometry can differ in the last few units of the last place; anything larger than this is a
/// real size difference.
const DUPLICATE_BBOX_TOL_MM: f64 = 1e-6;

/// The DNF clause encoding of a two-operand expression `[base, tool]` (contract D3.1).
///
/// Positive literals are `toTake`, negative ones `toAvoid`, and every clause is terminated by a
/// `0`. `union` is *two* clauses (`[1,0,2,0]`, i.e. take the base OR take the tool) whereas
/// `subtract` and `intersect` are one clause each.
fn clauses_for(op: ConstructiveOpKind) -> Result<Vec<i64>, String> {
    match op {
        ConstructiveOpKind::BooleanSubtract => Ok(vec![1, -2, 0]),
        ConstructiveOpKind::BooleanIntersect => Ok(vec![1, 2, 0]),
        ConstructiveOpKind::BooleanUnion => Ok(vec![1, 0, 2, 0]),
        other => Err(format!(
            "boolean_op: {other:?} is not a two-operand boolean; expected BooleanUnion, \
             BooleanSubtract or BooleanIntersect (contract D16 #5)"
        )),
    }
}

/// Subtracts / intersects / unions the two handled solids (contract D3).
pub(crate) fn boolean_op(
    kernel: &OcctKernel,
    base_handle: u64,
    tool_handle: u64,
    op: ConstructiveOpKind,
    deadline: Option<Instant>,
) -> Result<u64, String> {
    let clauses = clauses_for(op)?;
    let op_name = format!("{op:?}");

    // R03: refuse a boolean whose request budget has already run out, before taking the lock and
    // running BOPAlgo on both operands.
    check_deadline(deadline, "boolean_op", "the B-Rep boolean")?;

    // Both operands are borrowed under a single table lock: `cadrum::Solid` is `!Sync`, so the
    // two references cannot be acquired by two separate lock acquisitions and held together.
    let built = kernel.with_two_solids(base_handle, tool_handle, |base, tool| {
        Solid::boolean([base, tool], clauses).build_vec()
    })?;

    let parts = match built {
        Ok(parts) => parts,
        Err(error) => {
            // Contract D3.3: `BOPAlgo_CellsBuilder` rejects an operand list in which the same
            // shape appears twice. `OcctKernel` is only the *fallback* layer — de-duplication that
            // returns the base belongs to `AutoKernel` (T5) — so it reports the misuse, keeping
            // cadrum's original text for the log instead of losing it.
            if kernel.with_two_solids(base_handle, tool_handle, is_duplicate_geometry)? {
                return Err(format!(
                    "duplicate solids: handles {base_handle} and {tool_handle} describe the same \
                     geometry (identical volume and bounding box), which OCCT's boolean builder \
                     rejects (cadrum: {error}); de-duplicate before the boolean (contract D3.3)"
                ));
            }
            return Err(format!(
                "boolean_op({op_name}) failed for handles {base_handle} and {tool_handle}: {error}"
            ));
        }
    };

    match parts.len() {
        1 => {
            let solid = parts.into_iter().next().expect("len checked immediately above");
            Ok(kernel.insert_new(solid))
        }
        0 => Err(format!(
            "boolean produced no solid (op={op_name}, base={base_handle}, tool={tool_handle}): the \
             tool consumed the base and the trait returns a single handle"
        )),
        n => Err(format!(
            "boolean produced {n} disjoint solids (op={op_name}, base={base_handle}, \
             tool={tool_handle}); the trait returns a single handle, so the result is not \
             truncated to its first solid (contract D3.2)"
        )),
    }
}

/// Conservative "these two handles carry the same geometry" probe, used only to *classify* a
/// boolean that OCCT already refused (contract D3.3).
///
/// Equal volume plus an equal loose bounding box is necessary but not sufficient (a box and a
/// sphere can share both), which is exactly why the result is never used to merge or de-duplicate
/// anything — only to label an existing error. Real de-duplication returns the base and lives in
/// `AutoKernel`.
fn is_duplicate_geometry(a: &Solid, b: &Solid) -> bool {
    let (volume_a, volume_b) = (a.volume(), b.volume());
    let scale = volume_a.abs().max(volume_b.abs()).max(1.0);
    if (volume_a - volume_b).abs() > DUPLICATE_VOLUME_REL_TOL * scale {
        return false;
    }
    let (box_a, box_b) = (a.bounding_box(), b.bounding_box());
    (0..3).all(|axis| {
        (box_a[0][axis] - box_b[0][axis]).abs() <= DUPLICATE_BBOX_TOL_MM
            && (box_a[1][axis] - box_b[1][axis]).abs() <= DUPLICATE_BBOX_TOL_MM
    })
}
