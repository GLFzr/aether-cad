# Changelog

## Unreleased

### Phase 0: Engineering Hygiene & Portability
- Added `.gitignore` (excluding `target/`, `exports/`, `apps/workbench-ui/node_modules/`, `apps/workbench-ui/dist/`).
- Added `LICENSE` (MIT), `README.md`, `CHANGELOG.md`, `rust-toolchain.toml` (`1.99.0`), `rustfmt.toml`, `clippy.toml`, and `.github/workflows/ci.yml`.
- Updated all 9 crate `Cargo.toml` manifests to inherit `license`, `authors`, and `repository` from `[workspace.package]` with per-crate `description`.
- Replaced hardcoded `g:/newcad` / `g:\newcad` paths in integration tests (`capability_boundary_eval.rs`, `chassis_boundary_eval.rs`) with `std::env::temp_dir()`, and in Python CATIA COM scripts (`scripts/catia_import_*.py`) with CLI arg / relative repo root resolution.
- Eliminated all workspace clippy warnings (`cargo clippy --workspace --all-targets -- -D warnings` passes with 0 warnings).

### Phase 1: Verification Hardening & Silent Bug Fixes
- **Watertightness & Mass Properties**:
  - `exact_brep.rs`: Strengthened `validate_closed_manifold` to verify non-empty topology, `outer_shell` face references, dangling edges, and vertex-to-curve endpoint tolerances.
  - `exact_tessellator.rs`: Computed `is_watertight` via `validate_closed_manifold()` and positive signed volume instead of trusting `outer_shell.is_closed`; added 2D bridge visibility intersection check in `merge_outer_and_holes_2d`.
  - `brep.rs`: Added `validate_triangle_mesh_manifold` checking boundary edges (`adj == 1`), non-manifold edges (`adj > 2`), and misoriented triangle half-edges (`(a->b)` vs `(b->a)`); removed `.abs()` in `compute_mass_properties` so inverted meshes are exposed rather than masked; fixed `BooleanUnion` to build `bsp_a_full` from full `a_polys`.
  - `tessellator.rs`: Switched `HybridGeometryKernel::boolean_op` to use `tessellate_exact_brep_to_solid(&exact_res)` as primary solid when `exact_solid.is_watertight && exact_solid.volume_mm3 > 1e-6`, falling back to BSP only when exact fails.
- **Inverted Winding & Geometry Bug Fixes**:
  - `exact_features.rs`: Fixed inverted cross-section winding in `build_skinned_solid_from_sections` (fixed negative signed volume on `Rear_LED_Lightbar`, `sweep_elbow`, `loft_4_4`, `loft_4to8`) and fixed side-quad vs cap winding mismatch in `revolve_profile_brep` (`rev120` 8 misoriented edges).
  - `exact_boolean.rs` & `brep.rs`: Documented the right-handed local frame `(x, y = z × x, z = plane_normal)` in `extrude_polygon_exact` / `extrude_polygon_brep`.
  - `chassis.rs`: Fixed `CHS-SIL-02` rocker sill contour coordinates (`y_2d in [-118, 0]`) so it extrudes `Z in [125, 243]` and receives all 6 lightening bores (`Z=184, R=24`), with explicit Z-bbox and >= 6 cylindrical face assertions.
  - `chassis.rs`, `porsche911.rs`, `turbofan_engine.rs`: Wired `ERR_NO_OP_BOOLEAN` (`|dV| < 1e-3`) and `ERR_CATASTROPHIC_OVERCUT` (`> 95%`) checks into `k_bool` / `k_boolean`.
- **Probe & HTTP Server Hardening**:
  - `capability_boundary_eval.rs` & `chassis_boundary_eval.rs`: Replaced hardcoded `"PASS"` and silent `"WARN"` checks with real `assert!` conditions and accurate `boundary_note` descriptions (`T1.5_24` truthfully reports `KNOWN_BSP_LIMIT`).
  - `server.rs`: Implemented full header + `Content-Length` loop reading (`read_http_request`), strict JSON validation returning `400 Bad Request` on invalid payloads, and restricted CORS `Access-Control-Allow-Origin` to localhost / `127.0.0.1` origins, with unit tests covering fragmented >80 KB payloads and origin checks.
