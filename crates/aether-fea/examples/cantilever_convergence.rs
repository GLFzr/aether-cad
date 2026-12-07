//! Runs the WP-I9 cantilever convergence benchmark on the kernel's B-Rep tessellation of a
//! 100 x 10 x 10 mm box and prints the measured report as JSON on stdout plus a CSV table on
//! stderr.
//!
//! Usage: `cargo run -p aether-fea --example cantilever_convergence -- [refine,layers] [refine,layers] ...`
//! With no arguments the four WP-I9 acceptance levels are used. This is the evidence generator for
//! `docs/evidence/waves/WP-I9/raw/convergence.json` and `convergence.csv`; the acceptance test
//! asserts on the same `run_cantilever_benchmark` report.

use aether_contracts::GeometryKernelTrait;
use aether_fea::{run_cantilever_benchmark, CantileverLevel, CantileverSpec, TriMesh};
use aether_kernel::tessellator::HybridGeometryKernel;

fn default_levels() -> Vec<CantileverLevel> {
    vec![
        CantileverLevel {
            refinement_levels: 0,
            layers: 16,
        },
        CantileverLevel {
            refinement_levels: 1,
            layers: 24,
        },
        CantileverLevel {
            refinement_levels: 2,
            layers: 40,
        },
        CantileverLevel {
            refinement_levels: 3,
            layers: 32,
        },
    ]
}

fn parse_levels(args: &[String]) -> Result<Vec<CantileverLevel>, String> {
    if args.is_empty() {
        return Ok(default_levels());
    }
    let mut levels = Vec::new();
    for arg in args {
        let (a, b) = arg
            .split_once(',')
            .ok_or_else(|| format!("level '{arg}' must be 'refinement_levels,layers'"))?;
        levels.push(CantileverLevel {
            refinement_levels: a.parse().map_err(|e| format!("bad refinement level '{a}': {e}"))?,
            layers: b.parse().map_err(|e| format!("bad layer count '{b}': {e}"))?,
        });
    }
    Ok(levels)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let levels = parse_levels(&args)?;
    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(100.0, 10.0, 10.0, "wp_i9_cantilever")?;
    let mesh = kernel.solid_mesh(handle)?;
    let metrics = kernel.solid_metrics(handle)?;
    let surface = TriMesh::from_tessellated_contract_default(&mesh)?;
    println!(
        "// kernel_volume_mm3={:.9} kernel_surface_area_mm2={:.9} surface_vertices={} surface_triangles={}",
        metrics.volume_mm3,
        metrics.surface_area_mm2,
        surface.vertex_count(),
        surface.triangle_count()
    );
    let spec = CantileverSpec::wp_i9_steel_cantilever().with_linear_tet_reference(true);
    let started = std::time::Instant::now();
    let report = run_cantilever_benchmark(&surface, &spec, &levels)?;
    let elapsed = started.elapsed().as_secs_f64();
    eprintln!("# element_type={}", report.element_type);
    eprintln!("# linear_tet_levels (same mesh, 4-node constant-strain element; evidence of the element limitation)");
    eprintln!("element,level,refinement,layers,corner_nodes,quad_nodes,tets,dofs,nnz,tip_mm,rel_error,iters,iters_rel,vm_max_mpa,equilibrium_rel,max_free_residual_n");
    for level in &report.linear_tet_levels {
        eprintln!(
            "linear,{},{},{},{},{},{},{},{},{:.12e},{:.6e},{},{:.3e},{:.6},{:.3e},{:.6e}",
            level.level,
            level.meshing.refinement_levels,
            level.meshing.layers,
            level.corner_node_count,
            level.node_count,
            level.tet_count,
            level.dof_count,
            level.matrix_scalar_nonzeros,
            level.tip_deflection_mm,
            level.relative_error,
            level.iterations,
            level.relative_residual,
            level.max_von_mises_mpa,
            level.equilibrium_relative_error,
            level.max_free_equilibrium_residual_n
        );
    }
    for level in &report.levels {
        eprintln!(
            "quadratic,{},{},{},{},{},{},{},{},{:.12e},{:.6e},{},{:.3e},{:.6},{:.3e},{:.6e}",
            level.level,
            level.meshing.refinement_levels,
            level.meshing.layers,
            level.corner_node_count,
            level.node_count,
            level.tet_count,
            level.dof_count,
            level.matrix_scalar_nonzeros,
            level.tip_deflection_mm,
            level.relative_error,
            level.iterations,
            level.relative_residual,
            level.max_von_mises_mpa,
            level.equilibrium_relative_error,
            level.max_free_equilibrium_residual_n
        );
    }
    eprintln!(
        "// total wall time {elapsed:.3} s; monotone={} finest_rel_error={:.6e} max_volume_rel_error={:.3e} aitken_tip_mm={:?}",
        report.monotone_tip_deflection,
        report.finest_relative_error,
        report.max_volume_relative_error,
        report.aitken_extrapolated_tip_mm
    );
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
