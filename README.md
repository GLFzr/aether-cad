# AETHER-CAD

A pure-Rust hybrid geometric kernel, parametric `.aether` DSL, assembly/simulation toolkit, and AI-native CAD workbench (MCP + HTTP/Binary IPC).

> **Project Status**: Remediation complete across Phases 0–4 & 6–8 (2026-12-02). Following the independent audit ([AETHER_CAD_DEEP_ANALYSIS.md](./AETHER_CAD_DEEP_ANALYSIS.md)), the fixes tracked in [AETHER_CAD_WORK_PLAN.md](./AETHER_CAD_WORK_PLAN.md) and documented in [AETHER_CAD_REMEDIATION_REPORT.md](./AETHER_CAD_REMEDIATION_REPORT.md) have landed:
> - **STEP AP242 & Geometry Kernel** — CoEdges carry `PCURVE` / `SURFACE_CURVE` / `SEAM_CURVE` entities (`‖C₃D − S(u,v)‖` validated), polyhedral BSP fallbacks emit honest `FACETED_BREP` + `POLY_LOOP` (25/82 standalone `.stp` parts vs 57/82 exact `MANIFOLD_SOLID_BREP`), `step_parser.rs` supports comments / `$` default placements / partial arcs / `PCURVE`, `hlr_drafting.rs` slices actual triangle meshes into closed SVG section loops, and volumes use Pappus/Gauss quadrature.
> - **MCP & Assembly/CAE** — all 24 MCP tools carry explicit `source`/`supported` envelopes; mate solving is Gauss-Seidel without zero-iter pseudo-convergence; containment + coplanar interference, world-origin crank-slider kinematics, 26-neighbor voxel FEA, and axial-depth DFM are tested.
> - **App Parameterization & Multi-Body Mates** — `ChassisSpec`, `PorscheSpec`, `TurbofanSpec` thread dimensions/hole counts/blade counts cleanly; exported STEP assemblies carry solved multi-body poses (`PoseExportAudit`); front jounce and N1 tip clearance sweeps evaluate against real obstacle bounds & 3D rotated blade vertices.
> - **Workbench UI & CATIA Gate** — `apps/workbench-ui` builds with Tailwind + Vitest (`45/45`) and gated mock mode (`VITE_USE_MOCK=1`); `scripts/catia_import_*.py` enforce volume-delta gates (`<= 0.5%` analytical, `<= 1.0%` freeform/faceted).
>
> **Known / Remaining Boundaries**: `18_Rear_Upright_LH` logs a 3-edge polyhedral watertight warning (`tri_boundary=3`); `healing.rs` lacks full rolling-ball UV surface trimming; `sdf.rs` uses voxel cell boundary quads rather than Marching Cubes / Surface Nets; `aether-lang` evaluator evaluates scalar/vec parameters cleanly without cross-solid `Expr::Ident` DAG entity resolution; `aether-render` remains a CPU rasterizer.


## Workspace Architecture (9 Crates)

- `aether-contracts`: Zero-dependency cross-layer contracts, Zero-TNP semantic selectors, snapshot & diagnostic schemas.
- `aether-math`: Coordinate frames, unit conversion, 2D sketch constraint solver (LM + SVD), NURBS & differential geometry.
- `aether-kernel`: Hybrid B-Rep (`ExactManifoldSolidBRep` + polyhedral `BRepSolid`), analytical features, healing, HLR drafting, STEP/IGES/STL/3MF I/O.
- `aether-decompiler`: AAG adjacency graph analysis and feature recognition to `.aether` DSL.
- `aether-assembly`: Assembly mate solver, mechanism kinematics, voxel FEA, DFM checks, 3D sheet metal & piping.
- `aether-lang`: `.aether` DSL lexer, parser, AST, DAG evaluator, and code rewriter.
- `aether-render`: Headless CPU 4-quad VLM renderer, constructive player, 3D visual diff, and WGSL shader validation.
- `aether-mcp`: JSON-RPC 2.0 MCP server and geometry health auditor.
- `aether-app`: CLI entrypoints, HTTP + 64-byte binary mesh IPC server (default port `7878`), and assembly builders (`porsche911`, `turbofan`, `chassis`).

## Build & Verification

```bash
# Run full workspace tests
cargo test --workspace

# Run lint checks (zero warnings gate)
cargo clippy --workspace --all-targets -- -D warnings

# Start HTTP + Binary IPC server (default port 7878)
cargo run -p aether-app -- --serve 7878

# Start MCP stdio server
cargo run -p aether-app -- --mcp-stdio

# Generate assembly STEP exports into ./exports/
cargo run -p aether-app -- --build-porsche911
cargo run -p aether-app -- --build-turbofan
cargo run -p aether-app -- --build-chassis
```

## License

Licensed under the [MIT License](./LICENSE).
