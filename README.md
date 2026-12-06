# AETHER-CAD

A pure-Rust hybrid geometric kernel, parametric `.aether` DSL, assembly/simulation toolkit, and AI-native CAD workbench (MCP + HTTP/Binary IPC).

## 当前能力范围（Current Capability Scope）

> **对外措辞以本节为准**（原文：`docs/NEXT_ROUND_PLAN_V3.md` §2.3）。
>
> AETHER-CAD 当前是**参数化解析单件建模 + 可自校验 STEP 导出**工具：对无自由曲面的棱柱/回转件可把体积/质心算到闭式解级，并导出可复现 STEP。
> 它不是装配设计、工程图或 NURBS 曲面工具，交付前需人工核验。

上方的 tagline 与「Project Status」描述的是仓库构成与 Phase 9–14 的过程实测状态，**不构成能力承诺**；逐条能力边界、8 条临时排除项各自的「解禁条件 / 对应 WP / 措辞何时改 / 当前状态」，见 [docs/CAPABILITY_SCOPE.md](./docs/CAPABILITY_SCOPE.md)（§1 能力声明 + 5 条限制、§2 解禁台账、§3 已查出缺陷）。

> **Project Status**: Phase 9–14 complete (2026-12-03). See [AETHER_CAD_PHASE9_14_REPORT.md](./AETHER_CAD_PHASE9_14_REPORT.md) for the current, measured state — this block is a summary of it, not a claim.
>
> - **Geometry kernel** — BSP booleans with a 0.1 µm seam-weld tolerance, an Exact-First analytic pipeline (planar/cylindrical/conical/spherical/toroidal/NURBS surface intersection, multi-axis and coaxial coalescing, dual-domain exact tessellation), true B-Rep signed-distance fields with shared-vertex Surface Nets lattices, and analytic offset shelling.
> - **Representation honesty** — STEP exports must declare what they are: true B-Rep parts are written as `MANIFOLD_SOLID_BREP`, and parts that cannot be built as a true B-Rep are honestly written as `FACETED_BREP` + `POLY_LOOP` instead of mislabelling a polygon soup. Assembly-level part ratios are **not** a capability statistic and are no longer quoted here — Gate-S `C-AUDIT-D03-readme` measured that the former ratio claim was misleading (measured user `.aether` models are widely faceted). The one known volumetric defect is pinned explicitly in `crates/aether-app/tests/catia_volume_regression.rs`.
> - **Determinism** — the kernel is bit-reproducible: the same source produces byte-identical STEP output across independent build processes, asserted by `crates/aether-kernel/tests/boolean_determinism.rs` which re-executes its own binary.
> - **Verification** — <!-- AUTO:test-counts-inline -->默认构建 **568** / OCCT 构建 **327** Rust 测试（数据源 `docs/evidence/docs_gate/test_counts.json`，由 Lead 每波门禁更新）<!-- /AUTO:test-counts-inline -->, `cargo fmt`/`clippy -D warnings` clean, three-job CI, and CATIA V5 live re-import of all 82 parts behind per-part timeouts and a crash-safe progress journal (`scripts/catia_run_all.py`).
> - **Known / Remaining Boundaries** — 7 of the 82 built-in **demo-assembly** parts still fall back to `FACETED_BREP` (demo scope only, **not** a user-model statistic; per-part causes recorded in `AETHER_CAD_T13BC_BOOLEAN_REPORT.md`); true rolling-ball variable-radius fillets are implemented but were **reverted** because they broke the closed-manifold invariant (`healing.rs` still discards the solver result — a known debt); one freeform thickened sheet disagrees with CATIA by 2.57 %; NURBS-NURBS general trimming and torus/NURBS shelling remain unimplemented; and `selector.rs` edge ranking is not yet a total order, so determinism currently depends on stable inputs rather than on a total order.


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
