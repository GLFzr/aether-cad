# WP-S6 报告（参数校验：S07 / S08 / S14）

- 分支 `task/WP-S6`，基线 `0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`（master）
- 环境：cargo 1.99.0、`-j 1`、`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S6`
- 证据目录：`docs/evidence/waves/WP-S6/`（`proven_red.json` + `raw/*.txt`）

## 1. 做了什么（逐条对应任务书动作编号）

1. **`pattern_circular` / `linear_pattern` 超限 → `Err`，不再夹取。**
   `crates/aether-lang/src/evaluator.rs` 新增 `pattern_count()`：count 必须是 `1..=32`（圆阵）/`1..=16`（线阵，count_x、count_y 各查）内的整数，否则错误信息同时给出**请求值**与**上限**。删除 `.clamp(1, 32)` / `.clamp(1, 16)`。
2. **负/零尺寸 → `Err`（两层都挡）。**
   - evaluator 层：新增 `positive_dimension()` / `non_negative_dimension()`，在调用内核前校验 box(dx,dy,dz)、extrude(distance/width/depth)、revolve(inner/outer/height)、sweep(width/height/length)、cylinder(radius/height)、boolean_union 的工具体 dx/dy/dz、boolean_intersect(radius/depth)、drill_hole/hole_wizard/boolean_subtract 的孔径与 depth、counterbore 四参数、pattern 的 pcd/hole_diam/depth、rib、fillet(radius)、chamfer(distance)、shell(thickness)、sheetmetal_flange(length/width/thickness)、loft(width/depth/height)。
   - kernel 层：`crates/aether-kernel/src/tessellator.rs` 的 `HybridGeometryKernel::create_box` / `create_cylinder` / `extrude_polygon` 入口拒绝非有限/非正尺寸（`create_cylinder` 保留内核 trait 既有的“负 height = 反向”语义，只拒 radius≤0、height=0）。
3. **`thread="M8"` → `Err` + 替代路径提示。**
   `build_drill_tool()` 先读 `thread`：非空即 `Err`，文本点名 `thread`、请求值 `M8`，并提示“螺纹建模未实现，改用显式 `diameter` 的光孔 + 图纸标注（或机械特征螺纹路线）”。删除 `M4/M6/M8/M10/M12 → 4.5/6.6/9.0/11.0/13.5` 的静默降级表。
4. **`rollback` 越界 → 未做（越界，见 §5）；`chamfer safe_d` 静默缩径 → `Err`。**
   `crates/aether-kernel/src/healing.rs::apply_chamfer_geometry`：distance 须为有限正数；`distance > 0.95 × max_safe` 时返回 `Err`，错误信息给出**请求值、上限（=95% 相邻面跨度）与建议请求值**，不再 `min(requested, max_safe*0.95)`。
5. **合法输入行为不变（回归已证）。**
   - 全量 `cargo test -j 1 -p aether-lang -p aether-kernel`：基线 **62 passed / 0 failed** → 修复后 **68 passed / 0 failed**（+6 为新增测试），无删改/跳过既有测试。
   - 每条新增测试都同时断言相邻合法输入仍成功：count=32、count_x=16、无 `thread` 的光孔、正向 box 体积 400000 mm³、合法 chamfer 2.0 仍减材。

## 2. 完成判据自检

| # | 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `pattern_count_over_32_is_error` 绿 | `1 passed; 0 failed`，Exit 0 | `cargo test -j 1 -p aether-lang --test wp_s6_param_validation pattern_count_over_32_is_error -- --exact` | 通过 |
| 2 | `negative_dimension_is_error` 绿 | `1 passed; 0 failed`，Exit 0 | 同上，测试名替换为 `negative_dimension_is_error` | 通过 |
| 3 | `thread_is_rejected_with_hint` 绿 | `1 passed; 0 failed`，Exit 0 | 同上，测试名替换为 `thread_is_rejected_with_hint` | 通过 |
| 4 | 三条都有 proven-red（基线 commit 上红） | 4 条 lang 测试 + 2 条 kernel 测试在 `0f8e5cc` 上 `0 passed; 4/2 failed`，Exit 101 | `cargo test -j 1 -p aether-lang -p aether-kernel --test wp_s6_param_validation`（基线 worktree） | 通过 |
| 5 | 全量套件全绿、既有测试一个不少 | 68 passed / 0 failed（基线 62），Exit 0 | `cargo test -j 1 -p aether-lang -p aether-kernel` | 通过 |

逐条原始输出：
- 判据 1/2/3：`raw/criterion_pattern_count_over_32_is_error.txt`、`raw/criterion_negative_dimension_is_error.txt`、`raw/criterion_thread_is_rejected_with_hint.txt`
- 判据 4：`raw/proven_red_lang_run.txt`、`raw/proven_red_run.txt`
- 判据 5：`raw/full_suite_after_fix.txt`（基线：`raw/baseline_test.txt`）

## 3. proven-red

基线 commit：`0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`（未修复代码上先写测试后跑）。

| 用例 | 修复前输出摘要 | 证据 |
|---|---|---|
| `pattern_count_over_32_is_error` | Exit 101，`pattern_circular(count = 48) must be an explicit error, but the evaluation reported success`；同次运行只出现 `pat_hole_0..pat_hole_31`（48 被静默夹到 32） | `raw/proven_red_lang_run.txt` |
| `negative_dimension_is_error` | Exit 101，`box(dx = -100mm) must be an explicit error ...`，且日志有 `signed_vol=-400000.00` 的负体积成功体；kernel 层 `create_box(-100,80,50) -> Ok(1)` | `raw/proven_red_lang_run.txt`、`raw/proven_red_run.txt` |
| `thread_is_rejected_with_hint` | Exit 101，`drill_hole(thread = "M8") must be an explicit error ...`；基线代码 `M8 => 9.0` 静默出 Ø9 光孔 | `raw/proven_red_lang_run.txt` |
| `linear_pattern_count_over_16_is_error`（补充） | Exit 101，`linear_pattern(count_x = 100000) must be an explicit error ...`（基线 clamp 16） | `raw/proven_red_lang_run.txt` |
| `chamfer_safe_d_silent_shrink_is_error`（补充） | Exit 101，`apply_chamfer(..., distance=48)` 返回 `Ok(handle 2)`（被缩到 46.55mm 仍报成功） | `raw/proven_red_run.txt` |
| `kernel_primitive_negative_or_zero_extent_is_error`（补充） | Exit 101，`create_box(-100,...)` 返回 `Ok(1)`，`signed_vol=-400000.00` | `raw/proven_red_run.txt` |

机器可读版：`proven_red.json`（含 commit、命令、exit code、输出摘要、红/绿证据路径与覆盖三项数字）。

覆盖数字：**fixed = 5**（S07 的 pattern/linear/chamfer 三项 + S14 thread + 附带 S15 负尺寸两层）、**resolved = 4**（S07 三处夹取 + S14 语义降级）、**not_covered = 2**（S07 的 rollback 越界；S08 全部，见 §5）。

## 4. 影响面

改动文件（3 个源文件 + 2 个新测试文件 + 本 WP 证据）：

| 文件 | 变更 |
|---|---|
| `crates/aether-lang/src/evaluator.rs` | +3 个校验助手；`build_drill_tool` 加 thread 拒绝；上述各算子分支加尺寸/计数校验（约 160 行 diff） |
| `crates/aether-kernel/src/tessellator.rs` | `HybridGeometryKernel` 的 `create_box`/`create_cylinder`/`extrude_polygon` 入口加正尺寸守卫（+34 行） |
| `crates/aether-kernel/src/healing.rs` | `apply_chamfer_geometry` 的 safe_d 夹取改为 `Err`（+18 行） |
| `crates/aether-lang/tests/wp_s6_param_validation.rs` | 新增 4 条测试 |
| `crates/aether-kernel/tests/wp_s6_param_validation.rs` | 新增 2 条测试 |

- **既有测试改动：0 条**（没有删除/跳过/放宽/改容差；未改任何既有期望值）。
- **契约：未触碰**（未改 `aether-contracts` / `T15.0b_contract.md`；未新增 trait 方法）。
- **依赖/Cargo.toml/Cargo.lock：未改**；未动 `tools/gate_s/**`、`docs/evidence/waves/W0/**`。
- **两处 scope 路径更正（需 Lead 在合并时确认）**：
  1. 任务书写的 `crates/aether-kernel/src/primitives.rs` **在本仓库不存在**（仅 `crates/aether-kernel-occt/src/primitives.rs` 存在）。解析内核的图元入口在 `crates/aether-kernel/src/tessellator.rs`（`HybridGeometryKernel`），故“kernel 层”守卫落在该文件；OCCT 层未改（见 §5）。
  2. `chamfer safe_d` 唯一实现点在 `crates/aether-kernel/src/healing.rs`（`apply_chamfer_geometry`），故该文件因此次动作被改；不涉及几何主流程。
- 与其它 WP 的冲突面：`evaluator.rs` 仅动参数校验分支（未动拔模/几何求值主流程，WP-S5 的拔模分支未被触碰）；`tessellator.rs`、`healing.rs` 当前无其它在跑 WP 同时修改（WP-S2 计划未来会碰 `healing.rs`）。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **需要 Lead 决策：`rollback` 越界（S07 的第 4 项）未做。**
   - 位置：`crates/aether-mcp/src/tools.rs:661-685`，`step_index=9999` 时 `requested.min(last)` 夹取并返回 `clamped:true`；既有测试 `crates/aether-mcp/src/server.rs:348-353` 明确断言 `clamped`。
   - 原因：`aether-mcp` 不在本 WP 写范围（只许改 evaluator/primitives/新测试/证据），且 `aether-mcp` 不在规定测试命令 `-p aether-lang -p aether-kernel` 覆盖内，改了**无法按规证明红→绿**；改 `Err` 还必须同步改上面那条既有测试（属于“既有断言变更”，需 Lead 批准）。
   - 选项：(a) 另派一个 WP（或允许本 WP 扩 scope 到 `aether-mcp/src/tools.rs` + `server.rs` 那一处测试），把越界改 `unsupported`/`Err` 并留 `clamped` 字段仅用于合法取整；(b) 维持现状（工具已返回 `requested_step_index` 与 `clamped:true`，不是完全静默），在 register 里把该子项标注为“已知/部分”。
2. **S08（非几何输入校验）未被本 WP 覆盖**：未知单位按 mm、重名参数覆盖、`@param min/max` 不生效、非 ASCII 标识符诊断，均不在任务书动作清单内（动作只列 S07/S14 与负尺寸）。register 里 S08 仍为 open；任务书标题含 S08 但动作没有对应项，需 Lead 决定是否补一个 WP。
3. **OCCT 层未加负尺寸守卫（风险已知）**：`crates/aether-kernel-occt/src/primitives.rs` 的 `create_box` 只拒绝 0 与非有限（负 extent 仍会进 `Solid::cube`）；`create_cylinder` 已拒绝 radius≤0、height=0。默认测试命令不构建 `aether-kernel-occt`（需 OCCT 资产/feature），本 WP 无法按规跑其测试，故未改；建议作为后续小 WP（两处 `<= 0` 判定 + 该 crate 测试）处理。
4. **回归范围**：按规定只跑 `-p aether-lang -p aether-kernel`（基线与修复后各一次）。其它 crate 的测试未跑；已用静态检索确认仓库内没有负/零尺寸字面量、没有 `pattern_circular`/`linear_pattern` 的既有测试使用，且 app 侧既有 chamfer 请求值（2.0/2.5/4.0/10.0）均远低于各盒面的 safe 上限（42.8–46.55mm），预期不受影响；但最终以 Lead 跑全量门禁为准。
5. **性能备注**：`pattern_count_over_32_is_error` 内含一条 count=32 的合法路径，需执行 32 次布尔，单测耗时约 13s（新增测试总耗时约 14s）；这是既有内核性能，不是本 WP 引入的回归。
6. **提示文本语言**：错误信息为英文（代码库惯例）；`thread` 的替代路径提示为“plain hole + drawing annotation”，未写出具体 `hex_bolt_threaded_brep` 函数名（避免在 DSL 层暴露内部实现），如 Lead 要求点名可再改。
