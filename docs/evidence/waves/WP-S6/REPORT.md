# WP-S6 报告（参数校验：S07 / S08 / S14；含 Lead 批准的扩范围）

- 分支 `task/WP-S6`，基线 `0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`（master）
- 修复提交：`b836ca1`（批次 1）+ `2454364`（批次 2，含扩范围四项）+ 夹具声明/台账提交（批次 3，仅 docs）+ 生成器去重提交（批次 4，仅 docs）+ 最终提交（批次 5：解析内核 `create_cylinder` 负 height 拒绝 + merge master `78b17e3` + 最终证据）
- 最终提交（含审查整改）：`99e4aaa6ce6f3ce1d236a0f5a910d43404697cf4`
- 合并 1：`8e695bb Merge branch 'master' into task/WP-S6`（master `78b17e3`，含 WP-S1/S3/S5/K3/gate-s；`ledger.jsonl` 解决为 2 行 WP-S3 + 10 行 WP-S6 = 12 行）
- 合并 2：`7216580 Merge branch 'master' into task/WP-S6`（master 其后前进到 `dca095a`，含 WP-S10；`ledger.jsonl` 再解决为 **2 行 WP-S3 + 3 行 WP-S10 + 10 行 WP-S6 = 15 行**，append-only，逐行 JSON 校验无丢失）
- 环境：cargo 1.99.0、`-j 1`；target：`G:/newcad/target/wt/WP-S6`（lang/kernel/mcp）、`G:/newcad/target/wt/WP-S6-occt`（occt）
- 证据：`docs/evidence/waves/WP-S6/`（`proven_red.json` + `raw/*.txt`）

## 1. 做了什么（逐条对应任务书动作编号 + Lead 裁决四项）

1. **`pattern_circular` / `linear_pattern` 超限 → `Err`，不再夹取。**
   `crates/aether-lang/src/evaluator.rs` 新增 `pattern_count()`：count 必须是 `1..=32`（圆阵）/`1..=16`（线阵 count_x、count_y）内的整数，错误文本给请求值与上限；删除 `.clamp(1, 32)` / `.clamp(1, 16)`。
2. **负/零尺寸 → `Err`（三层）。**
   - evaluator 层：新增 `positive_dimension()` / `non_negative_dimension()`，在调内核前校验 box、extrude、revolve、sweep、cylinder、boolean_union 工具体、boolean_intersect、drill_hole/hole_wizard/boolean_subtract 孔径与 depth、counterbore、pattern、rib、fillet、chamfer、shell、sheetmetal_flange、loft 的尺寸参数。
   - 解析内核层：`crates/aether-kernel/src/tessellator.rs` 的 `HybridGeometryKernel::{create_box,create_cylinder,extrude_polygon}` 入口拒绝非有限/非正尺寸；`create_cylinder` 的 **height ≤ 0 也拒绝**（审查 P2：analytic 后端没有“反向”约定，负 height 会产出 signed volume 为负的静默错件——修复前实测 `create_cylinder(10,-50,..) -> Ok, signed_vol=-15643.45`）。OCCT 后端的签名 height 语义保留（见 §5.6）。
   - OCCT 层（Lead 第 4 项）：`crates/aether-kernel-occt/src/primitives.rs::create_box` 负 extent → `Err`（原来负 extent 会经 `Solid::cube` 反向挤出成负体积体；0 仍拒）。
3. **`thread="M8"` → `Err` + 替代路径提示。**
   `build_drill_tool()` 对非空 `thread` 直接 `Err`，文本点名 `thread` 与请求值，并提示“改显式 `diameter` 的光孔 + 图纸标注，或机械特征螺纹路线”；删除 M4…M12→4.5/6.6/9.0/11.0/13.5 的静默降级表。
4. **rollback 越界 → 显式错误（Lead 第 1 项，扩范围）。**
   `crates/aether-mcp/src/tools.rs`：`step_index > last` 时返回 `tool_unsupported`（`supported:false, status:"unsupported"`），reason 给**请求值 + 实际步数 + 合法区间 `0..=last`**；不再 `requested.min(last)` 夹取。合法请求返回 `clamped:false` 并精确回滚。
5. **`chamfer safe_d` 静默缩径 → `Err`。**
   `crates/aether-kernel/src/healing.rs::apply_chamfer_geometry`：distance 须有限正数；`> 0.95×max_safe` 时 `Err`，错误给请求值、上限（95% 相邻面跨度）与建议上限，不再 `min(requested, max_safe*0.95)`。
6. **S08 补齐（Lead 第 2 项）。**
   - ① **未知单位**：`crates/aether-lang/src/lexer.rs` 的 `parse_unit_suffix` 改为 `Result`；只接受 `mm/cm/m/in/deg/rad/N/MPa` 与空后缀（无量纲合法），其它 → 语法错误（点名后缀并说明不再按 mm 处理）。
   - ② **重名参数**：`evaluator.rs::validate_module_params` 在求值前查重 → `Err`（含参数名）。
   - ③ **`@param` min/max 生效**：`ast.rs::ParamDecl` 新增 `min_declared/max_declared`（`#[serde(default)]`），parser 记录是否显式声明；evaluator 只对**显式声明**的界做强制（裸 `param x = ...` 的合成 min/max 仍是 UI 提示，避免误伤 `param base_z = 0.0mm` 这类合法默认值）；超界 → `Err`（含参数名/值/界）；顺带校验 min≤max、界有限。
   - ④ **非 ASCII 标识符**：`lexer.rs` 对注释/字符串之外的 ≥0x80 字节给出明确诊断——“Identifiers must be ASCII: unexpected non-ASCII character 'X' (U+XXXX) ...”，不再只报字节级 `Unexpected character`。
7. **合法输入行为不变（回归已证）。**
   - `cargo test -j 1 -p aether-lang -p aether-kernel`：基线 62 passed/0 failed → **72 passed/0 failed**（+10 新测试），无删改/跳过/放宽既有测试。
   - 每条判据测试都带相邻合法输入回归：count=32、count_x=16、无 `thread` 光孔、正向 box 体积 400000 mm³、合法 chamfer 2.0 仍减材、已知单位/无量纲数仍可解析、in-range `@param` 仍求值、in-range rollback 仍精确回滚。
8. **既有断言变更（1 条，Lead 已批准）。** 见 §4。
9. **夹具与新校验冲突（Lead 第二次裁决：改声明、不动几何）。** 修正 4 个既有文档夹具的 `@param` 声明，使其与实际取值一致（min 40→35、min 2→1 ×2、max 2.2→3）；两个 composite assembly 夹具另删除 base/cover 拼接产生的**逐字相同的重复 `param` 声明**（不改任何取值）。逐位证明 4/4 夹具几何零变化，且 4/4 在默认构建下求值成功（不再 Err）。台账：`docs/evidence/baseline_changes/ledger.jsonl`、`docs/evidence/gate_s/case_change_records/WP-S6.json`；证明日志 `raw/fixture_geometry_proof.txt`。
10. **composite 夹具的重名参数升级为“生成器去重”（Lead 第三次裁决）。** 升级既有生成器 `docs/evidence/independent_audit/tools/build_asm.py`（拼接后按语义去重 `param` 声明；同名不同声明 → 报错；新增 `--variant plain|inj|inj2` 把原先一次性参数替换固化为可复现变体）；仓库与 git 历史中不存在 GBX-45 组装脚本，新建 `docs/challenge_exam/tools/gen_gbx_asm.py`（`--no-dedupe` 可逐字节复现两份 tracked 文件内容，是忠实重建而非新模型）。重新生成 4 个夹具：`htc180_asm.aether`（−4 行重复声明）、`htc180_asm_inj.aether`（−4）、`asm_interference_nominal.aether`（−6）、`asm_interference_injected.aether`（−6）；另把此前手工去重的 `htc180_asm_inj2.aether` 用生成器重生成（内容逐字节相同，消除手工漂移）。5 文件几何逐位相同（55/55/55/57/57 snapshots）且默认构建求值成功；日志 `raw/composite_fixture_geometry_proof.txt`。残余 `p_inter_asm_simple.aether` 无生成器（一次性变体源码不在仓），见 §5.2。
11. **审查整改（Lead 审查裁决 2026-12-06）。**
    - P1 台账 add/add：已 `git merge master`（`78b17e3`），冲突解决为 12 行（2 WP-S3 + 10 WP-S6），逐行校验无丢失；
    - P1-2 Gate-S 记录：`docs/evidence/gate_s/case_change_records/WP-S6.json` 已按最终事实整文件重写（8 文件、4 行声明值替换 + 28 行逐字重复声明删除 = 32 行 diff；LF 归一 sha256；几何摘要全同；生成器幂等证据）；
    - P2：解析内核 `create_cylinder` 负 height → `Err`（见动作 2），新增判据测试 `negative_cylinder_height_is_error` 并有 proven-red；
    - P3：`non_ascii_ident_is_error` 明确定性为“诊断质量改进（基线已拒绝，仅报字节级消息）”；`@param` 单位丢弃/非字面量界写入 §5 后续小 WP；
    - 证据可复跑：两个几何证明 harness 已提交到 `docs/evidence/waves/WP-S6/harness/`（含 README 复跑 recipe），并已按 README 重放验证（日志 `raw/harness_replay_declaration.txt`、`raw/harness_replay_composite.txt`）。

## 2. 完成判据自检

| # | 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `pattern_count_over_32_is_error` | 1 passed / 0 failed，Exit 0 | `cargo test -j 1 -p aether-lang --test wp_s6_param_validation pattern_count_over_32_is_error -- --exact` | 通过 |
| 2 | `negative_dimension_is_error`（DSL+kernel 两层） | 1 passed / 0 failed，Exit 0；kernel 孪生测试同绿 | 同上，测试名替换 | 通过 |
| 3 | `thread_is_rejected_with_hint` | 1 passed / 0 failed，Exit 0 | 同上，测试名替换 | 通过 |
| 4 | `unknown_unit_is_error` | 1 passed / 0 failed，Exit 0 | 同上，测试名替换 | 通过 |
| 5 | `duplicate_param_is_error` | 1 passed / 0 failed，Exit 0 | 同上，测试名替换 | 通过 |
| 6 | `param_bounds_enforced` | 1 passed / 0 failed，Exit 0 | 同上，测试名替换 | 通过 |
| 7 | `non_ascii_ident_is_error`（**诊断质量改进**：基线已拒绝非 ASCII，只报字节级 `Unexpected character`；不是行为修复） | 1 passed / 0 failed，Exit 0 | 同上，测试名替换 | 通过（性质已明示，非产品级行为判据） |
| 8 | 扩范围：`rollback_out_of_range_is_error` | 1 passed / 0 failed，Exit 0 | `cargo test -j 1 -p aether-mcp rollback_out_of_range_is_error` | 通过 |
| 9 | 扩范围：OCCT `negative_or_zero_box_extent_is_error` | 1 passed / 0 failed，Exit 0 | `cargo test -j 1 -p aether-kernel-occt --features occt negative_or_zero_box_extent_is_error -- --exact` | 通过 |
| 10 | 三条测试命令全绿（merge master 后） | lang+kernel **77 passed/0 failed**；mcp **31 passed/0 failed**；occt **80 passed/0 failed**；全部 Exit 0 | 见下表 | 通过 |
| 11 | 所有判据都有 proven-red（基线 0f8e5cc） | 13 条用例在基线代码上红（Exit 101），见 §3 | 见 `proven_red.json` | 通过 |
| 12 | 既有测试一个不少 | merge 前分支 72/29/64；merge master 增加 4 条 lang+kernel 与 16 条 occt 测试；本次再加 `negative_cylinder_height_is_error` → 77/29/80；0 failed；无删除/跳过/放宽 | 三条命令 | 通过 |
| 13 | 4 个夹具改声明后默认构建求值成功（不再 Err） | 4/4 Ok（snapshots 9/55/30/42），且改前/改后几何逐位相同 | committed harness `harness/fixture_geometry_proof.rs`，日志 `raw/fixture_geometry_proof.txt`、复跑 `raw/harness_replay_declaration.txt` | 通过 |
| 14 | 4 个 composite 夹具由生成器重新生成后求值成功且几何逐位不变 | 4/4 Ok（55/55/57/57 snapshots）；`htc180_asm_inj2` 重生成内容逐字节相同；GBX 生成器 `--no-dedupe` 逐字节复现 tracked | committed harness `harness/composite_fixture_proof.rs`，日志 `raw/composite_fixture_geometry_proof.txt`、复跑 `raw/harness_replay_composite.txt` | 通过 |
| 15 | fmt / clippy 绿 | `cargo fmt --all --check` Exit 0；`cargo clippy -p aether-lang -p aether-kernel -p aether-mcp --all-targets -- -D warnings` Exit 0；`cargo clippy -p aether-kernel-occt --features occt --all-targets -- -D warnings` Exit 0 | 日志 `raw/fmt_check.txt`、`raw/clippy_lang_kernel_mcp.txt`、`raw/clippy_occt.txt`、`raw/generator_reproducibility.txt` | 通过 |
| 16 | 解析内核 `negative_cylinder_height_is_error`（审查 P2） | 1 passed / 0 failed，Exit 0；修复前 `create_cylinder(10,-50,..) -> Ok, signed_vol=-15643.45`，现 Err；正 height 体积回归不变 | `cargo test -j 1 -p aether-kernel --test wp_s6_param_validation negative_cylinder_height_is_error -- --exact` | 通过 |
| 17 | 证据可复跑（审查 P3-6） | 按 `harness/README.md` 从 git 取旧文本，两个 harness 均 `1 passed`，几何逐位相同 | 日志 `raw/harness_replay_declaration.txt`、`raw/harness_replay_composite.txt` | 通过 |

三条测试命令原文与计数（merge master 后）：
- `cargo test -j 1 -p aether-lang -p aether-kernel` → 77 passed / 0 failed / Exit 0（`raw/full_suite_after_s08.txt`）
- `cargo test -j 1 -p aether-mcp` → 31 passed / 0 failed / Exit 0（`raw/mcp_suite.txt`，含 master/WP-S10 新增 2 条）
- `cargo test -j 1 -p aether-kernel-occt --features occt` → 80 passed / 0 failed / Exit 0（`raw/occt_suite.txt`）

## 3. proven-red

基线 commit `0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`；批次 1 在干净基线 worktree 上跑红；批次 2 的 4 条 S08 + rollback + OCCT 用例采用“测试文件来自修复提交、被改生产源 checkout 回 0f8e5cc”的方式跑红（输出中即基线行为）。全部 Exit 101。

| 用例 | 修复前输出摘要 | 证据 |
|---|---|---|
| `pattern_count_over_32_is_error` | `pattern_circular(count = 48) must be an explicit error...`；同次运行只出现 `pat_hole_0..31`（48→32 夹取） | `raw/proven_red_lang_run.txt` |
| `negative_dimension_is_error` | `box(dx = -100mm) must be an explicit error...`；日志 `signed_vol=-400000.00`；kernel `create_box(-100,80,50) -> Ok(1)` | `raw/proven_red_lang_run.txt`、`raw/proven_red_run.txt` |
| `thread_is_rejected_with_hint` | `drill_hole(thread = "M8") must be an explicit error...`（基线 M8→Ø9 光孔） | `raw/proven_red_lang_run.txt` |
| `unknown_unit_is_error` | `an unknown unit suffix must be a parse error: ... unit: Dimensionless`（`10furlong` 被当无量纲/mm） | `raw/proven_red_unknown_unit_is_error.txt` |
| `duplicate_param_is_error` | `a duplicate @param name must be an explicit error, but the evaluation reported success` | `raw/proven_red_duplicate_param_is_error.txt` |
| `param_bounds_enforced` | `@param w default above max must be an explicit error, but the evaluation reported success` | `raw/proven_red_param_bounds_enforced.txt` |
| `non_ascii_ident_is_error` | 基线已拒但只报 `Unexpected character 'é'`（无 ASCII 规则）：`the error must state the ASCII-only identifier rule` 失败 | `raw/proven_red_non_ascii_ident_is_error.txt` |
| `rollback_out_of_range_is_error` | `... got: {"active_step_index":1,"clamped":true,...,"requested_step_index":9999,...,"status":"ok","supported":true}` | `raw/proven_red_rollback_out_of_range_is_error.txt` |
| `chamfer_safe_d_silent_shrink_is_error` | `apply_chamfer(distance=48)` 返回 `Ok(handle 2)`（被缩到 46.55mm 仍成功） | `raw/proven_red_run.txt` |
| `kernel_primitive_negative_or_zero_extent_is_error` | `create_box(-100,...) -> Ok(1)`，`signed_vol=-400000.00` | `raw/proven_red_run.txt` |
| `linear_pattern_count_over_16_is_error` | `linear_pattern(count_x = 100000) must be an explicit error...`（基线 clamp 16） | `raw/proven_red_lang_run.txt` |
| `negative_or_zero_box_extent_is_error`（OCCT） | OCCT `create_box(-100,80,50) -> Ok(1)`（`Solid::cube` 反向挤出） | `raw/proven_red_occt_negative_box_extent.txt` |
| `negative_cylinder_height_is_error`（审查 P2） | 基线解析内核 `create_cylinder(10, -50, ..) -> Ok`，watertight 警告 `signed_vol=-15643.45`（负体积静默错件） | `raw/proven_red_negative_cylinder_height_is_error.txt` |

机器可读版：`proven_red.json`（含每条的 commit/命令/exit code/摘要/红绿证据路径）。

覆盖数字：**fixed = 10**（S07 四项、S08 四项、S14、S15 三层）、**resolved register ids = 4**（S07/S08/S14/S15）、**not_covered = 2**（S08 混合单位边界语义；4 个既有文档夹具越过自身声明界，见 §5）。

## 4. 影响面

改动文件（批次 1+2 代码/测试 9 个文件；批次 3 夹具声明 4 个文件；批次 4 生成器 2 个 + 重生成夹具 5 个；批次 5 解析内核 1 个 + 测试 1 个；证据 harness 3 个；台账 2 个；另有 3 个新测试文件、证据目录）：

| 文件 | 变更 |
|---|---|
| `crates/aether-lang/src/evaluator.rs` | +参数校验助手（positive/non_negative/pattern_count/validate_module_params）；thread 拒绝；各算子尺寸/计数校验（含 S08 重名/边界） |
| `crates/aether-lang/src/lexer.rs` | 未知单位后缀 → 语法错误；非 ASCII 字符 → 明确 ASCII 标识符诊断 |
| `crates/aether-lang/src/ast.rs` | `ParamDecl` 新增 `min_declared`/`max_declared`（`#[serde(default)]`，向后兼容） |
| `crates/aether-lang/src/parser.rs` | `@param` 记录 min/max 是否显式声明；裸 `param` 置 false |
| `crates/aether-kernel/src/tessellator.rs` | `HybridGeometryKernel` 三个图元入口正尺寸守卫；批次 5（审查 P2）：`create_cylinder` **height ≤ 0 → Err**（解析后端无反向语义，负 height 会产负体积静默错件） |
| `crates/aether-kernel/src/healing.rs` | `apply_chamfer_geometry` 超限 → `Err`（不再静默缩径） |
| `crates/aether-mcp/src/tools.rs` | rollback 越界 → `tool_unsupported`（请求值 + 合法区间）；合法路径 `clamped:false` |
| `crates/aether-mcp/src/server.rs` | 既有断言更新 1 处 + 新增 `rollback_out_of_range_is_error` 测试 |
| `crates/aether-kernel-occt/src/primitives.rs` | OCCT `create_box` 负 extent → `Err` |
| `crates/aether-lang/tests/wp_s6_param_validation.rs` | 新增 8 条测试（3 必需 + 4 S08 + 1 linear） |
| `crates/aether-kernel/tests/wp_s6_param_validation.rs` | 新增 3 条测试（kernel 负尺寸、chamfer safe_d、negative cylinder height） |
| `crates/aether-kernel-occt/tests/primitives.rs` | 新增 1 条 OCCT 门测试 |
| `docs/challenge_exam/models/gbx45_shaft.aether` | `@param body_r` 声明 min 40mm→35mm（仅声明，取值不变） |
| `docs/evidence/independent_audit/models/htc180_asm_inj2.aether` | 批次 3：`@param lip_inset` min 2mm→1mm + 删除重复声明；批次 4：用生成器 `--variant inj2` 重生成（内容逐字节相同，消除手工漂移） |
| `docs/evidence/independent_audit/models/htc180_asm.aether` | 批次 4：由 `build_asm.py` 重新生成，仅删除 4 行重复 `@param` 声明 |
| `docs/evidence/independent_audit/models/htc180_asm_inj.aether` | 批次 4：由 `build_asm.py --variant inj` 重新生成，仅删除 4 行重复 `@param` 声明 |
| `docs/challenge_exam/models/asm_interference_nominal.aether` | 批次 4：由新建 `gen_gbx_asm.py --variant nominal` 重新生成，删除 6 行重复声明 |
| `docs/challenge_exam/models/asm_interference_injected.aether` | 批次 4：由新建 `gen_gbx_asm.py --variant injected` 重新生成，删除 6 行重复声明 |
| `docs/evidence/baseline_changes/ledger.jsonl` | 批次 3+4 新增 10 行 WP-S6 台账（夹具声明 6 + 生成器去重 4，`rel_delta:0`）；merge master 后与 WP-S3 的 2 行合并为 **12 行**（append-only，无丢失） |
| `docs/evidence/independent_audit/models/htc180_base_gw3.aether` | `@param groove_w` max 2.2mm→3mm（仅声明，取值不变） |
| `docs/evidence/independent_audit/models/p_inter_asm_simple.aether` | `@param lip_inset` min 2mm→1mm；删除 cover 段逐字相同的重复 `param` 声明（无生成器，手工修正稳定、不会被重生成还原，见 §5.2） |
| `docs/evidence/gate_s/case_change_records/WP-S6.json` | 批次 5 按最终事实整文件重写：8 文件、4 行声明值替换 + 28 行逐字重复声明删除 = 32 行 diff；LF 归一 sha256；几何摘要全同；生成器幂等证据 |
| `docs/evidence/waves/WP-S6/harness/{README.md,fixture_geometry_proof.rs,composite_fixture_proof.rs}` | 批次 5：把原临时几何证明 harness 提交入仓（含复跑 recipe），并已按 README 重放验证（`raw/harness_replay_*.txt`） |
| `docs/evidence/independent_audit/tools/build_asm.py` | 批次 4：升级生成器——拼接后按语义去重 `param` 声明（同名不同声明 → 报错，杜绝 last-wins）；新增显式 `--variant plain|inj|inj2` 与 `--all` |
| `docs/challenge_exam/tools/gen_gbx_asm.py` | 批次 4：新建 GBX-45 housing+cover 组装生成器（原仓无此脚本，`--no-dedupe` 逐字节复现 tracked 文件内容后加入去重） |

**既有断言变更：1 条（Lead 已批准；未删测试、未放宽容差）：**
- 测试：`crates/aether-mcp/src/server.rs::tests::test_dispatch_17_real_tools_structure`
- 原断言：调用 `aether_rollback_to_feature(step_index = 9999)` 后 `assert!(flag(&result["clamped"]))`，并断言 `active_step_index = step_count-1`（即断言“越界被夹取”行为）。
- 新断言：该测试改用**合法** `step_index = 1`，断言 `requested_step_index == 1`、`active_step_index == 1`、`step_count == 2`、`clamped == Some(false)`；越界行为移到新测试 `rollback_out_of_range_is_error` 断言为显式错误。
- 依据：Lead 2026-12-06 裁决第 1 项——越界请求必须显式错误、不许静默夹取；被删掉的旧断言正是“夹取”这一被禁止的行为，故只能改期望值，不能保留。

- **契约：未触碰**（未改 `aether-contracts`、未改 `T15.0b_contract.md`、未加 trait 方法）。
- **依赖/Cargo.toml/Cargo.lock：未改**；未动 `tools/gate_s/**`、`docs/evidence/waves/W0/**`；未提交 master。
- **scope 说明**：Lead 已批准扩到 `crates/aether-mcp/src/tools.rs`（+其测试）与 `crates/aether-kernel-occt/src/primitives.rs`；S08 所需文件（`lexer.rs`、`ast.rs`、`parser.rs`）随 S08 一并改动；任务书原写的 `crates/aether-kernel/src/primitives.rs` 不存在，解析内核守卫落 `tessellator.rs`（Lead 已批准）。`healing.rs` 仅改 chamfer 校验，未动几何主流程。
- 与其它 WP：`evaluator.rs` 只动参数校验分支（WP-S5 的拔模分支未触碰）；`healing.rs` 与计划中的 WP-S2 有潜在交叠；`aether-kernel-occt` 与 WP0.3（io.rs/Cargo）不同文件，冲突面小。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **已解决（Lead 第二次裁决）：4 个既有文档夹具与新校验的冲突按“改声明、不动几何”处理完毕。**
   - `docs/challenge_exam/models/gbx45_shaft.aether`：`@param body_r` min 40mm→35mm；
   - `docs/evidence/independent_audit/models/htc180_asm_inj2.aether`：`@param lip_inset` min 2mm→1mm + 删除 cover 段逐字相同的重复 `param` 声明（width/depth/wall/draft_deg）；
   - `docs/evidence/independent_audit/models/htc180_base_gw3.aether`：`@param groove_w` max 2.2mm→3mm；
   - `docs/evidence/independent_audit/models/p_inter_asm_simple.aether`：`@param lip_inset` min 2mm→1mm + 删除 cover 段重复声明。
   覆盖证明：已把 harness 提交到 `docs/evidence/waves/WP-S6/harness/fixture_geometry_proof.rs`（含复跑 recipe），对每个夹具比较“改前文本（关闭新边界校验 + 按旧求值器 last-wins 语义在内存中去掉逐字相同的重复声明）”与“改后文本（新校验全开）”：4/4 体积/bbox/watertight/面边计数/完整表示哈希**逐位相同**，且 4/4 在默认构建下求值成功（9/55/30/42 个 snapshot）。日志 `raw/fixture_geometry_proof.txt`、复跑 `raw/harness_replay_declaration.txt`；台账 `docs/evidence/baseline_changes/ledger.jsonl`（merge master 后 12 行 = 2 行 WP-S3 + 10 行 WP-S6，`rel_delta:0`）与 `docs/evidence/gate_s/case_change_records/WP-S6.json`（最终事实版，LF 归一 sha256）。
2. **已解决（Lead 第三次裁决）：composite 夹具的重名参数升级为生成器去重。**
   实际生成链（grep/`git log -S` 确认）：`docs/challenge_exam/tools/build_asm.py` **不存在**；唯一既有生成器是 `docs/evidence/independent_audit/tools/build_asm.py`，它确定性地生成 `htc180_asm.aether`（重生成与 tracked 逐字节一致）。`htc180_asm_inj/inj2` 是“生成 + 单个参数替换”的一次性变体（`inj` 仅 `lip_inset=3.30mm`，`inj2` 为 `lip_inset=1.0mm` 且声明 min 改为 1mm），该替换已固化为生成器 `--variant`。GBX-45 的两份 composite（`asm_interference_nominal/injected`）在仓库与 git 历史中都**没有生成脚本**，只有一次性产物；新建 `docs/challenge_exam/tools/gen_gbx_asm.py` 从 `gbx45_housing.aether` + `gbx45_cover.aether` 显式重建该组装（cover 装到 z=160、`base_z=160`、spigot 半径按变体取值），其 `--no-dedupe` 输出与原 tracked 文件内容逐字节一致（验证后加入去重），因此是“忠实重建缺失生成器”，不是新模型。
   去重规则：同名 + 同声明（value/unit/min/max/group/step，注释忽略）→ 保留一份；同名 + 不同声明 → 生成器报错（不再静默 last-wins）。重新生成结果：4 个夹具分别删除 4/4/6/6 行重复声明，几何逐位不变（55/55/57/57 snapshots），默认构建全部求值成功；此前手工去重的 `htc180_asm_inj2.aether` 也用生成器重生成，内容逐字节相同。生成器幂等与 GBX legacy 逐字节兼容证据：`raw/generator_reproducibility.txt`。几何证明 harness 已入库（`harness/composite_fixture_proof.rs`），复跑日志 `raw/composite_fixture_geometry_proof.txt`、`raw/harness_replay_composite.txt`。
   残余：`docs/evidence/independent_audit/models/p_inter_asm_simple.aether` 仍是一次性组装产物（其 cover 段是仓库中不存在的变体源码，结构与 `p_cover_nofillet.aether` 不同，无法忠实重建生成器）；该文件此前的**手工**去重不会被任何现存生成器还原，已求值通过，作为已知残余记录在此。
3. **后续小 WP（不扩本 WP 范围）：`@param` 边界语义两个洞**（审查 P3-5）：
   - parser 只取 `Expr::Number` 的数值、**丢弃注解单位**（`min = 5cm` 会被当 5mm）；evaluator 只能按参数自身单位的原始数值比较。彻底修需 parser/AST 保留 min/max 单位；
   - 非字面量界（如 `min = 2 * 5`）当前让 `min_declared` 保持 false → 声明界**静默不生效**，与“显式声明的界必须强制”的语义相悖。建议 parser 对非字面量 min/max 直接报错或求值（另开小 WP）。
4. **`non_ascii_ident_is_error`：明确定性为“诊断质量改进”（不是产品级行为修复）。** 基线**已经拒绝**非 ASCII 标识符，但只报字节级 `Unexpected character 'é'`；本 WP 判据钉的是“报错文本必须写明 ASCII 标识符规则”，故 proven-red 只红在诊断质量。审查 P3-1 已指出；本 REPORT/`proven_red.json` 均按此定性，若 Gate-S 补录“拒绝非 ASCII”用例，应知该用例在基线也 PASS（非判别性），合并记录以此为准。
5. **回归范围**：按裁决只跑三条命令（lang+kernel、mcp、occt）。`aether-app` 等其它 crate 未跑（不在规定命令内）：其测试若把参数改写越过显式 `@param` 界、或使用未知单位/重名参数，现在会 Err；静态扫描仓库内 `.aether` 夹具已无未知单位、无边界越界，原 4 个 composite 重名夹具已由生成器去重解决（仅 `p_inter_asm_simple.aether` 为无生成器的一次性产物，见 §5.2），app 侧风险主要在“参数拖拽越过声明的 min/max”这条新语义上，最终以 Lead 全量门禁为准。
6. **解析内核 `create_cylinder` 负 height（审查 P2，已修 + 表述已改正）。** 解析后端**没有**“负 height=反向”的约定：修复前 `create_cylinder(10,-50,..)` 返回 `Ok` 且 signed volume 为负（`-15643.45`，静默错件）。现已按“与 `create_box` 一致”改为 `height ≤ 0 → Err`，新增判据测试 `negative_cylinder_height_is_error`（proven-red：基线 `Ok`+负体积）。OCCT 后端 `crates/aether-kernel-occt/src/primitives.rs` 的签名 height 语义保留（其文件注释声明该方向约定，负 height 得到正体积的反向实体）；因为 `AutoKernel::create_cylinder` 先在解析后端尝试、失败后回落 OCCT，所以负 height 在 AutoKernel 上最终会由 OCCT 返回**合法的反向实体**并记录回落——这是刻意的后端差异，不再是“analytic 静默负体积”。DSL 层（evaluator `positive_dimension`）仍先拒绝负 height。
7. **性能备注**：`pattern_count_over_32_is_error` 内含一条 count=32 的合法路径（32 次布尔），单测约 10–13s；复合夹具几何证明 harness 全跑约 2 分钟；属既有内核性能。
8. **合并状态（审查 P1 已解决）**：已 `git merge master`（`78b17e3`，含 WP-S1/S3/S5/K3/gate-s）；唯一冲突 `docs/evidence/baseline_changes/ledger.jsonl` 解决为 **12 行（2 WP-S3 + 10 WP-S6）**，逐行 JSON 校验、无丢失；合并后三条测试套件 77/31/80 全绿。`evaluator.rs` 与 WP-S5 的改动自动合并（不同分支区域），未动拔模/几何主流程。审查报告原件已随本 WP 提交到 `docs/evidence/waves/WP-S6/REVIEW.md`。
9. **审查 P3 其余项（不阻塞，未在本次改动内）**：误导性错误文本（`drill_hole(diameter=-10)` 报的是半径 `-5`；counterbore 同理）建议后续 UX 小修；`case_change_records/` 目录是仓内新目录，格式需 Lead/ Gate-S 确认接受（本 WP 已按“原内容/新内容/依据/影响面/证据”组织并提供 `generator_upgrade` 段）。
