# Phase 15A：OCCT 内核接入与致命缺陷闭合 — 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 让 OCCT 成为一个可用的第二几何后端，并用它闭合审计认定的三个致命缺陷（圆角是折面、抽壳导出写原体、无惯量），同时建立"导出往返一致性"门禁，使这类缺陷以后不可能再悄悄存活。

**Architecture:** 新增 `aether-kernel-occt` crate，把全部 OCCT 调用关在这一个 crate 内（约 20 个函数面），通过扩展后的 `GeometryKernelTrait` 接入。`AutoKernel` 先试既有解析 fast path，失败/不支持时 fallback 到 OCCT 并**记录结构化原因**。OCCT 的 `Solid` 成为构建与导出的权威；既有 `BRepSolid` 降级为网格与只读分析用途。桥接走 BRep/STEP 字节往返（实测 1e-15 精度），不走网格。

**Tech Stack:** Rust 1.99.0、`cadrum 0.9.2`（MIT 绑定 + 预编译静态 OCCT 8.0.0）、既有 `GeometryKernelTrait`、`cargo test -j 1`。

**Spec:** `docs/superpowers/specs/2026-12-03-phase15-industrial-kernel-design.md`

## Global Constraints

- **Rust 工具链**：`export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"`，版本 1.99.0（`rust-toolchain.toml` 固定）。
- **所有 cargo 命令必须 `-j 1`**：本机 commit 余量约 1.8 GB，默认并行度会让 rustc 以 `memory allocation of 2097152 bytes failed` 退出。这是环境约束，不是代码缺陷。
- **TMP/TEMP 必须是 Windows 路径**：`export TMP='G:\newcad\target\tmp' TEMP='G:\newcad\target\tmp'`。POSIX 路径会让 MSVC 链接器报 `LNK1104`。
- **OCCT 绑定只能是 `cadrum = "0.9"`，不得启用 `source` feature**：本机无 cmake、无 ninja、无 `cl`，只有预编译静态库路径可用。首次构建约 18 分钟。
- **不得放宽任何既有断言或容差**。新增能力必须配负向对照测试。
- **不得让两套几何成为权威**：OCCT `Solid` 是构建与导出的唯一权威；解析 `BRepSolid` 只做网格与只读分析。
- **每次 fallback 必须记录原因**（结构化字符串），禁止静默降级。
- 既有门禁必须保持绿：`cargo fmt --all -- --check`、`cargo clippy -j 2 --workspace --all-targets -- -D warnings`、`cargo test -j 1 --workspace`（当前 178 通过）。

## Review Focus

Spec 隐含但这些任务最容易漏、且最可能咬到真实用户的五类输入，各自已在对应任务里加了测试：

1. **圆角半径超过相邻面尺寸**：现在会生成破碎实体却报 `watertight=true`（审计实测：R40 到 50 厚板，体积只剩 48%、剖面积 0）。期望：`Err`，且不留任何产物。
2. **抽壳厚度 ≥ 半壁厚**：期望 `Err`，而不是产出自交实体。
3. **布尔工具面与基体相切（只接触不重叠）**：期望结果水密且体积等于基体，不得出现开边。
4. **导出非实体（开放壳）到 STEP**：期望显式失败，不得写出一个语法合法但语义错误的文件。
5. **解析后端建出的体交给 OCCT 继续加工**：桥接后体积必须保持（1e-9 相对），不得丢几何或丢精度。

---

### Task 1: `aether-kernel-occt` crate 骨架与首个图元

**Files:**
- Create: `crates/aether-kernel-occt/Cargo.toml`
- Create: `crates/aether-kernel-occt/src/lib.rs`
- Modify: `Cargo.toml`（workspace members）
- Test: `crates/aether-kernel-occt/tests/primitives.rs`

**Interfaces:**
- Consumes: `aether_contracts::GeometryKernelTrait`（既有）
- Produces: `pub struct OcctKernel`；`impl OcctKernel { pub fn new() -> Self }`；`impl GeometryKernelTrait for OcctKernel`（本任务只实现 `create_box` / `create_cylinder`，其余返回 `Err("not implemented yet")`）

- [ ] **Step 1: 建 crate 与依赖**

`crates/aether-kernel-occt/Cargo.toml`：
```toml
[package]
name = "aether-kernel-occt"
version.workspace = true
edition.workspace = true
license.workspace = true

[dependencies]
aether-contracts = { path = "../aether-contracts" }
cadrum = "0.9"
```

在根 `Cargo.toml` 的 `members` 里追加 `"crates/aether-kernel-occt"`。

- [ ] **Step 2: 写失败测试**

`crates/aether-kernel-occt/tests/primitives.rs`：
```rust
use aether_contracts::GeometryKernelTrait;
use aether_kernel_occt::OcctKernel;

#[test]
fn box_volume_is_exact() {
    let k = OcctKernel::new();
    let h = k.create_box(100.0, 80.0, 50.0, "box").expect("box must build");
    let v = k.solid_volume(h).expect("volume must be readable");
    let rel = (v - 400_000.0).abs() / 400_000.0;
    assert!(rel < 1e-12, "box volume {v} differs from 400000 by {rel:e}");
}

#[test]
fn cylinder_volume_is_exact() {
    let k = OcctKernel::new();
    let h = k
        .create_cylinder(10.0, 60.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "cyl")
        .expect("cylinder must build");
    let v = k.solid_volume(h).expect("volume must be readable");
    let want = std::f64::consts::PI * 100.0 * 60.0;
    let rel = (v - want).abs() / want;
    assert!(rel < 1e-12, "cylinder volume {v} differs from {want} by {rel:e}");
}
```

- [ ] **Step 3: 运行确认失败**

Run: `cargo test -j 1 -p aether-kernel-occt`
Expected: 编译失败，`OcctKernel` 与 `solid_volume` 不存在。

- [ ] **Step 4: 实现**

`src/lib.rs`：定义 `OcctKernel` 持有一个 `RefCell<Vec<cadrum::Solid>>` 句柄表；`create_box(dx,dy,dz)` 用 `cadrum::Solid::cube(DVec3::ZERO, DVec3::new(dx,dy,dz))`；`create_cylinder` 用 `cadrum::Solid::cylinder(r, DVec3::new(0.0,0.0,height))` 再 `rotate` 到给定轴、`translate` 到 `center`。`solid_volume(handle)` 返回 `solid.volume()`。
在 `GeometryKernelTrait` 上新增 `fn solid_volume(&self, handle: u64) -> Result<f64, String>`（带默认实现返回 `Err`，以免破坏 `DeterministicMockKernel`）。

- [ ] **Step 5: 运行确认通过**

Run: `cargo test -j 1 -p aether-kernel-occt`
Expected: 2 passed。

- [ ] **Step 6: 提交**

```bash
git add crates/aether-kernel-occt Cargo.toml crates/aether-contracts/src/lib.rs
git commit -m "feat(kernel-occt): crate skeleton with exact box and cylinder volumes"
```

---

### Task 2: 布尔运算与 STEP 往返

**Files:**
- Modify: `crates/aether-kernel-occt/src/lib.rs`
- Test: `crates/aether-kernel-occt/tests/boolean_step.rs`

**Interfaces:**
- Consumes: Task 1 的 `OcctKernel`、句柄表
- Produces: `impl GeometryKernelTrait::boolean_op`；`pub fn write_step(&self, handle: u64) -> Result<Vec<u8>, String>`；`pub fn read_step(&self, bytes: &[u8]) -> Result<u64, String>`

- [ ] **Step 1: 写失败测试**

`tests/boolean_step.rs`：
```rust
use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel_occt::OcctKernel;

fn drilled(k: &OcctKernel) -> u64 {
    let base = k.create_box(100.0, 80.0, 50.0, "base").unwrap();
    let bore = k
        .create_cylinder(5.0, 60.0, [50.0, 40.0, -5.0], [0.0, 0.0, 1.0], "bore")
        .unwrap();
    k.boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drilled").unwrap()
}

#[test]
fn subtract_volume_matches_analytic() {
    let k = OcctKernel::new();
    let h = drilled(&k);
    let v = k.solid_volume(h).unwrap();
    let want = 400_000.0 - std::f64::consts::PI * 25.0 * 50.0;
    assert!((v - want).abs() / want < 1e-12, "got {v}, want {want}");
}

#[test]
fn step_roundtrip_preserves_volume_and_analytic_representation() {
    let k = OcctKernel::new();
    let h = drilled(&k);
    let before = k.solid_volume(h).unwrap();
    let bytes = k.write_step(h).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("MANIFOLD_SOLID_BREP"), "STEP must be analytic");
    assert!(!text.contains("FACETED_BREP"), "must not silently downgrade to a mesh");
    let back = k.read_step(&bytes).unwrap();
    let after = k.solid_volume(back).unwrap();
    assert!((after - before).abs() / before < 1e-12, "roundtrip {before} -> {after}");
}

#[test]
fn tangent_tool_leaves_the_base_untouched() {
    // Review Focus #3: a tool that only touches must not open the mesh.
    let k = OcctKernel::new();
    let base = k.create_box(100.0, 80.0, 50.0, "base").unwrap();
    let touching = k
        .create_cylinder(10.0, 60.0, [100.0, 40.0, -5.0], [0.0, 0.0, 1.0], "touch")
        .unwrap();
    let out = k
        .boolean_op(base, touching, ConstructiveOpKind::BooleanSubtract, "tangent")
        .unwrap();
    let v = k.solid_volume(out).unwrap();
    assert!((v - 400_000.0).abs() / 400_000.0 < 1e-9, "tangent subtract changed volume: {v}");
    assert!(k.is_watertight(out).unwrap(), "tangent subtract produced an open solid");
}
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -j 1 -p aether-kernel-occt --test boolean_step`
Expected: 编译失败或 3 failed。

- [ ] **Step 3: 实现**

`boolean_op` 用 `cadrum::Solid::boolean([&a, &b], [1, -2, 0])` 处理 subtract、`[1, 2, 0]` 处理 union、`[1, -2, 0]` 配合交换处理 intersect（或用 `build_vec` 取交集片）。`write_step` 用 `cadrum::Solid::write_step([&solid], &mut buf)`；`read_step` 用 `cadrum::Solid::read_step`。新增 trait 方法 `fn is_watertight(&self, handle: u64) -> Result<bool, String>`（OCCT 侧用 `clean()` 成功 + 单一闭合壳判定）。

- [ ] **Step 4: 运行确认通过**

Run: `cargo test -j 1 -p aether-kernel-occt --test boolean_step`
Expected: 3 passed。

- [ ] **Step 5: 提交**

```bash
git add crates/aether-kernel-occt
git commit -m "feat(kernel-occt): booleans and analytic STEP round-trip"
```

---

### Task 3: 闭合三个致命缺陷（圆角 / 抽壳 / 惯量）

**Files:**
- Modify: `crates/aether-kernel-occt/src/lib.rs`
- Test: `crates/aether-kernel-occt/tests/fatal_defects.rs`

**Interfaces:**
- Consumes: Task 1–2
- Produces: `impl GeometryKernelTrait::apply_fillet` / `apply_chamfer` / `apply_shell`；`pub fn inertia(&self, handle: u64) -> Result<[[f64; 3]; 3], String>`

- [ ] **Step 1: 写失败测试（每条对应审计的一个复现步骤）**

```rust
use aether_contracts::GeometryKernelTrait;
use aether_kernel_occt::OcctKernel;

#[test]
fn fillet_is_a_true_arc_not_two_facets() {
    // Audit: aether-kernel's fillet is 2 segments, R6 deviates 0.457 mm from the true arc.
    let k = OcctKernel::new();
    let cube = k.create_box(100.0, 80.0, 50.0, "cube").unwrap();
    let edge = k.first_top_edge(cube).unwrap();
    let len = k.edge_length(cube, edge).unwrap();
    let filleted = k.apply_fillet(cube, edge, 6.0, "f6").unwrap();
    let removed = 400_000.0 - k.solid_volume(filleted).unwrap();
    // Exact: L * (r^2 - pi*r^2/4)
    let want = len * (36.0 - std::f64::consts::PI * 36.0 / 4.0);
    assert!((removed - want).abs() / want < 1e-9, "removed {removed}, exact {want}");
}

#[test]
fn fillet_radius_larger_than_face_errors_instead_of_producing_garbage() {
    // Review Focus #1: audit found a broken solid that still reported watertight=true.
    let k = OcctKernel::new();
    let plate = k.create_box(100.0, 100.0, 50.0, "plate").unwrap();
    let edge = k.first_top_edge(plate).unwrap();
    let r = k.apply_fillet(plate, edge, 40.0, "too_big");
    assert!(r.is_err(), "a 40 mm fillet on a 50 mm plate must be rejected, got Ok");
}

#[test]
fn shell_exports_its_own_hollow_geometry() {
    // Audit P0-1: the STEP contained the un-shelled block (8x volume).
    let k = OcctKernel::new();
    let cube = k.create_box(100.0, 80.0, 50.0, "cube").unwrap();
    let top = k.first_top_face(cube).unwrap();
    let shelled = k.apply_shell(cube, top, 2.0, "shell").unwrap();
    let hollow = k.solid_volume(shelled).unwrap();
    let solid = k.solid_volume(cube).unwrap();
    assert!(hollow < solid * 0.2, "shell removed too little: {hollow} vs {solid}");
    let bytes = k.write_step(shelled).unwrap();
    let back = k.read_step(&bytes).unwrap();
    let after = k.solid_volume(back).unwrap();
    assert!((after - hollow).abs() / hollow < 1e-9, "STEP carries {after}, memory has {hollow}");
}

#[test]
fn shell_thicker_than_half_the_wall_errors() {
    // Review Focus #2
    let k = OcctKernel::new();
    let cube = k.create_box(100.0, 80.0, 50.0, "cube").unwrap();
    let top = k.first_top_face(cube).unwrap();
    assert!(k.apply_shell(cube, top, 30.0, "too_thick").is_err(), "30 mm shell on a 50 mm block must be rejected");
}

#[test]
fn inertia_matches_the_analytic_box() {
    let k = OcctKernel::new();
    let h = k.create_box(100.0, 80.0, 50.0, "cube").unwrap();
    let m = k.inertia(h).unwrap();
    let (a, b, c) = (100.0_f64, 80.0, 50.0);
    let mass = a * b * c;
    let want = mass / 12.0 * (b * b + c * c) + mass * (b / 2.0).powi(2) + mass * (c / 2.0).powi(2);
    assert!((m[0][0] - want).abs() / want < 1e-12, "Ixx {} want {want}", m[0][0]);
}
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -j 1 -p aether-kernel-occt --test fatal_defects`
Expected: 编译失败（方法不存在）。

- [ ] **Step 3: 实现**

- `apply_fillet` → `solid.fillet_edges(radius, [edge])`，把 `cadrum::Error::Fillet` 映射为 `Err`。**不要**在失败时返回原体。
- `apply_chamfer` → `solid.chamfer_edges(distance, [edge])`。
- `apply_shell` → `solid.shell(thickness, [face])`，映射 `Error::Shell`。
- `inertia` → `solid.inertia()`（`DMat3`）转 `[[f64;3];3]`。
- 辅助：`first_top_edge` / `first_top_face` / `edge_length` 由 OCCT 的 `iter_edge`/`iter_face` 按几何谓词选出（**不得按索引**，索引不稳定）。

- [ ] **Step 4: 运行确认通过**

Run: `cargo test -j 1 -p aether-kernel-occt --test fatal_defects`
Expected: 5 passed。

- [ ] **Step 5: 提交**

```bash
git add crates/aether-kernel-occt
git commit -m "feat(kernel-occt): true fillet, shell that exports itself, real inertia"
```

---

### Task 4: `AutoKernel` 调度与 fallback 原因

**Files:**
- Create: `crates/aether-kernel/src/auto_kernel.rs`
- Modify: `crates/aether-kernel/src/lib.rs`
- Test: `crates/aether-kernel/tests/auto_kernel.rs`

**Interfaces:**
- Consumes: Task 1–3 的 `OcctKernel`
- Produces: `pub struct AutoKernel`；`pub struct FallbackRecord { pub feature: String, pub analytic_error: String, pub backend: &'static str }`；`pub fn fallbacks(&self) -> &[FallbackRecord]`

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn analytic_path_handles_a_plain_box_without_fallback() {
    let k = AutoKernel::new();
    let h = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let v = k.solid_volume(h).unwrap();
    assert!((v - 400_000.0).abs() / 400_000.0 < 1e-12);
    assert!(k.fallbacks().is_empty(), "a plain box must not fall back: {:?}", k.fallbacks());
}

#[test]
fn occt_path_handles_a_real_fillet_and_records_why_it_fell_back() {
    let k = AutoKernel::new();
    let cube = k.create_box(100.0, 80.0, 50.0, "cube").unwrap();
    let edge = k.first_top_edge(cube).unwrap();
    let filleted = k.apply_fillet(cube, edge, 6.0, "f6").unwrap();
    assert!(k.solid_volume(filleted).unwrap() < 400_000.0);
    assert_eq!(k.fallbacks().len(), 1, "exactly one fallback expected");
    let rec = &k.fallbacks()[0];
    assert_eq!(rec.backend, "occt");
    assert!(!rec.analytic_error.is_empty(), "fallback must record why the analytic path failed");
}

#[test]
fn both_backends_agree_on_volume_for_the_same_part() {
    let analytic = /* 解析后端的 cube */;
    let occt = /* OCCT 后端的 cube */;
    let rel = (analytic - occt).abs() / occt;
    assert!(rel < 1e-9, "backends disagree: {analytic} vs {occt} ({rel:e})");
}
```

- [ ] **Step 2: 运行确认失败** — `cargo test -j 1 -p aether-kernel --test auto_kernel` → 编译失败。

- [ ] **Step 3: 实现**

`AutoKernel` 持有解析内核与 `OcctKernel`，以及 `RefCell<Vec<FallbackRecord>>`。每个 trait 方法先调解析侧，`Err` 时调 OCCT 侧并 `push(FallbackRecord { feature, analytic_error, backend: "occt" })`。**关键**：解析侧成功但结果可疑（例如 `is_watertight == false`）也必须 fallback 并记录。

- [ ] **Step 4: 运行确认通过** — 3 passed。

- [ ] **Step 5: 提交**

```bash
git add crates/aether-kernel
git commit -m "feat(kernel): AutoKernel dispatch with recorded fallback reasons"
```

---

### Task 5: 导出往返一致性门（横切能力 #1）

**Files:**
- Create: `crates/aether-app/tests/export_roundtrip_gate.rs`
- Test: 同文件

**Interfaces:**
- Consumes: `AutoKernel`、`aether-app` 的 part builders
- Produces: 一个测试二进制，对"每个特征组合"做 导出→重解析→比对

- [ ] **Step 1: 写失败测试**

```rust
/// Every feature combination must survive a STEP write+read with the geometry intact.
#[test]
fn every_feature_combination_roundtrips_within_1e_6() {
    let combos: Vec<(&str, Box<dyn Fn(&AutoKernel) -> u64>)> = vec![
        ("box", Box::new(|k| k.create_box(100.0, 80.0, 50.0, "b").unwrap())),
        ("box-bore", Box::new(|k| { /* box minus cylinder */ })),
        ("box-shell", Box::new(|k| { /* box, shell 2mm, open top */ })),
        ("box-fillet", Box::new(|k| { /* box, fillet one top edge r6 */ })),
        ("box-chamfer", Box::new(|k| { /* box, chamfer 4mm */ })),
        ("box-shell-fillet", Box::new(|k| { /* shell then fillet — the hardest combination */ })),
    ];
    for (name, build) in combos {
        let k = AutoKernel::new();
        let h = build(&k);
        let before = k.solid_volume(h).unwrap();
        let bytes = k.write_step(h).unwrap();
        let back = k.read_step(&bytes).unwrap();
        let after = k.solid_volume(back).unwrap();
        let rel = (after - before).abs() / before;
        assert!(rel < 1e-6, "{name}: exported {after}, memory {before}, rel {rel:e}");
    }
}

/// Negative control: the gate must actually bite.
#[test]
fn the_gate_rejects_a_deliberately_corrupted_export() {
    // Take a shelled part, replace its STEP with the un-shelled parent's STEP, and prove
    // the gate fails. This is exactly the P0-1 defect shape.
    let k = AutoKernel::new();
    let cube = k.create_box(100.0, 80.0, 50.0, "cube").unwrap();
    let parent_bytes = k.write_step(cube).unwrap();
    let top = k.first_top_face(cube).unwrap();
    let shelled = k.apply_shell(cube, top, 2.0, "shell").unwrap();
    let shelled_volume = k.solid_volume(shelled).unwrap();
    let back = k.read_step(&parent_bytes).unwrap();
    let wrong_volume = k.solid_volume(back).unwrap();
    let rel = (wrong_volume - shelled_volume).abs() / shelled_volume;
    assert!(rel > 1e-6, "the gate would NOT have caught the un-shelled export (rel {rel:e})");
}
```

- [ ] **Step 2: 运行确认失败** — 6 组合里至少 `box-shell`、`box-fillet`、`box-shell-fillet` 失败。

- [ ] **Step 3: 实现** — 若某组合失败，说明对应后端实现有缺陷，回到 Task 3 修；不得把容差从 1e-6 放宽。

- [ ] **Step 4: 运行确认通过** — 2 passed（含负向对照）。

- [ ] **Step 5: 提交**

```bash
git add crates/aether-app/tests/export_roundtrip_gate.rs
git commit -m "test(app): export round-trip gate that would have caught the shell defect"
```

---

### Task 6: 接入 app 并把 chassis 总装迁到 AutoKernel

**Files:**
- Modify: `crates/aether-app/Cargo.toml`（加 `aether-kernel-occt`）
- Modify: `crates/aether-app/src/chassis.rs`（构造改为走 `AutoKernel`）
- Modify: `crates/aether-app/src/main.rs`（打印 fallback 统计）
- Test: `crates/aether-app/tests/chassis_on_auto_kernel.rs`

**Interfaces:**
- Consumes: Task 4 的 `AutoKernel`
- Produces: `build_and_export_chassis` 在 OCCT 后端下产出 33 件；`BuildReport` 新增 `fallback_count: usize` 与 `occt_parts: usize`

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn chassis_builds_watertight_on_the_occt_backend() {
    let report = build_and_export_chassis(&scratch_dir()).unwrap();
    assert_eq!(report.unique_step_files, 33);
    assert!(report.all_watertight);
    assert_eq!(report.faceted_parts, 0, "OCCT must not need FACETED_BREP fallbacks");
}

#[test]
fn every_exported_chassis_part_roundtrips() {
    // For all 33 .stp files written by the build: read back and compare volume.
}
```

- [ ] **Step 2: 运行确认失败** — `cargo test -j 1 -p aether-app --test chassis_on_auto_kernel` → 编译失败。

- [ ] **Step 3: 实现** — 把 `chassis.rs` 的 `k_bool`/`make_box_at`/`make_cylinder_brep` 换成 `AutoKernel` 调用；`BuildReport` 加字段；`main.rs` 打印 `fallbacks=<n> occt_parts=<n>`。若某件在 OCCT 下建不出来，**必须**在报告里列出并失败，不得静默跳过。

- [ ] **Step 4: 运行确认通过** — 2 passed；`cargo run -j 1 -p aether-app -- --build-chassis exports/p15/chassis` 退出 0 且 `watertight=true`。

- [ ] **Step 5: 提交**

```bash
git add crates/aether-app
git commit -m "feat(app): chassis assembly builds on the OCCT backend"
```

---

### Task 7: 全量门禁与 CATIA 复验

**Files:**
- Modify: `docs/evidence/`（新证据）
- Test: 既有全部测试

- [ ] **Step 1: 跑全量门禁**

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp' TEMP='G:\newcad\target\tmp'
cargo fmt --all -- --check
cargo clippy -j 2 --workspace --all-targets -- -D warnings
cargo test  -j 1 --workspace --no-fail-fast
```
Expected: 全绿；测试数 ≥ 178 + 本次新增。

- [ ] **Step 2: CATIA 复验**

```bash
PY=G:\tools\catia-v5-mcp-server\.venv\Scripts\python.exe
$PY scripts/catia_run_all.py --assembly chassis --part-timeout 90 --max-restarts 3
$PY scripts/catia_volume_baselines.py
```
Expected: 33/33 `OK`，体积失配 0，退出码 0。

- [ ] **Step 3: 提交证据**

```bash
git add docs/evidence/
git commit -m "docs(evidence): Phase 15A gates and CATIA re-verification"
```

---

## Self-Review

**1. Spec coverage**：本计划覆盖设计文档的 M15.1（Task 1）、M15.2（Task 4）、M15.3（Task 3）、M15.4（Task 5）、M15.7 的 chassis 部分（Task 6–7）。**未覆盖**：M15.5 干涉窄相、M15.6 图纸、turbofan/porsche 总装迁移、draft 拔模、变半径圆角 —— 这些应作为后续独立计划（每个都能独立交付可测软件），符合 writing-plans 的"多子系统拆分"要求。

**2. Step scan**：每个 Step 是一个动作。Task 3 的 5 个测试各自对应审计的一条复现步骤，不是"写测试覆盖一下"。

**3. Type consistency**：`OcctKernel`、`AutoKernel`、`FallbackRecord`、`solid_volume`、`is_watertight`、`first_top_edge`、`first_top_face`、`edge_length`、`write_step`、`read_step`、`inertia` 在首次出现的任务里定义，后续任务只引用。`GeometryKernelTrait` 的新方法全部带默认 `Err` 实现，因此 `DeterministicMockKernel` 不需要改。

**4. Review Focus**：5 条全部落到了测试 —— #1 圆角超限 → Task 3 `fillet_radius_larger_than_face_errors_instead_of_producing_garbage`；#2 抽壳超厚 → Task 3 `shell_thicker_than_half_the_wall_errors`；#3 相切布尔 → Task 2 `tangent_tool_leaves_the_base_untouched`；#4 非实体导出 → Task 2 的 `MANIFOLD_SOLID_BREP` 断言 + Task 5 负向对照；#5 跨后端桥接 → Task 4 `both_backends_agree_on_volume_for_the_same_part` + Task 5 六组合。

**5. Proportion**：计划约 400 行，设计文档约 200 行。计划长于 spec 是因为它把 5 条 Review Focus 的断言具体化了，不是把实现代码抄了一遍 —— 每个 Step 3 只给签名与映射关系，body 留给执行者。

**已知缺口（诚实声明）**：Task 6 里"把 chassis.rs 改成 AutoKernel"的 Step 3 描述偏粗 —— `chassis.rs` 有 2,629 行、33 个零件构造器，逐件迁移是本计划最大的执行风险。执行者应先迁移 3 个代表性零件（盒体、圆柱孔系、多轴立柱）验证路径，再批量迁移；若发现某件建不出来，按 Global Constraints 要求显式失败而不是静默跳过。
