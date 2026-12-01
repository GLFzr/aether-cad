# AETHER-CAD

A pure-Rust hybrid geometric kernel, parametric `.aether` DSL, assembly/simulation toolkit, and AI-native CAD workbench (MCP + HTTP/Binary IPC).

> **Project Status**: Active engineering hardening & verification phase (see [AETHER_CAD_DEEP_ANALYSIS.md](./AETHER_CAD_DEEP_ANALYSIS.md)). Core NURBS math, 2D LM+SVD sketch solver, analytical B-Rep primitives, and AP242 STEP export are functional; boolean exactness, PCurve completeness, assembly solver integration, and workbench UI are under active iteration.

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
