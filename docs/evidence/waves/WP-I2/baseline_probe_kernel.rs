//! WP-I2 proven-red baseline probe for the drawing half — runs against **master `60db96a`** using
//! only APIs that exist there. Copied into
//! `G:/newcad/.worktrees/WP-I2-red/crates/aether-kernel/tests/` for the baseline run and deleted
//! from the task branch afterwards (kept as evidence).
//!
//! On master the drawing has dimensions (WP-D4 merged) but `DimensionSeed` carries **no tolerance
//! channel at all**, so the DXF dimension text is always a bare nominal — register M09's "±0.02 仅
//! 元数据" applies to the drawing exactly like to DFM/STEP.

use aether_contracts::GeometryKernelTrait;
use aether_kernel::hlr_drafting::{AnalyticalHlrEngine, DimensionSeed, DrawingSpec};
use aether_kernel::tessellator::HybridGeometryKernel;

#[test]
fn baseline_drawing_dimension_carries_tolerance() {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(100.0, 80.0, 50.0, "plate").expect("box");
    let solid = kernel.get_solid(handle).expect("stored solid").solid.clone();
    // The same dimension source the WP-I2 test uses (`@param L: mm = 100.0mm +-0.02mm` -> a 100 mm
    // length dimension). On master the seed can only carry the nominal value: `DimensionSeed` has
    // the fields `label / value_mm / source` and nothing else.
    let seeds = vec![DimensionSeed::parameter("L", 100.0)];
    let dxf = AnalyticalHlrEngine::export_drawing_dxf(&solid, &seeds, &DrawingSpec::default()).text;
    let band_markers = dxf.matches("%%p").count() + dxf.matches('\u{00b1}').count();
    println!(
        "BASELINE drawing_dimension_carries_tolerance: DXF bytes={} tolerance band markers={band_markers} \
         (master's DimensionSeed has no tolerance field; the dimension text can only be a bare \
         nominal, e.g. `100`, so a ±0.02 model parameter cannot reach the drawing)",
        dxf.len()
    );
    assert!(
        band_markers >= 1,
        "baseline M09/R56: the drawing cannot state a tolerance band ({band_markers} markers)"
    );
}
