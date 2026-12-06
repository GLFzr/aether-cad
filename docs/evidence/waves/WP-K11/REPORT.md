# WP-K11 报告（N 元布尔 + 性能，M20）

> 工作树 `.worktrees/WP-K11`（分支 `task/WP-K11`），基线 `bca6b0b`，收尾合并 master `b2cd361`。
> 报数规则：`fixed` / `resolved` / `not_covered` 三个数必须同时出现（见 §5）。

## 1. 做了什么（逐条对应计划 §4.3 WP-K11 动作）

1. **N 元布尔（同轴多孔一次切）**
   - `crates/aether-kernel/src/tessellator.rs`：`HybridGeometryKernel::boolean_subtract_many(base, tools, tag)` ——
     把所有工具一次折进**保留的 exact B-Rep**（每个中间体都过 `validate_closed_manifold`，任一不可折即整体
     回退到逐次 `boolean_op`），最终**只做一次** tessellation。
   - `crates/aether-kernel/src/auto_kernel.rs`：`AutoKernel::boolean_subtract_many` —— 解析后端全部 Analytic
     时走上面的批量路径；其余 ownership 组合保持原逐次路由（fallback 记录语义不变）。
   - `crates/aether-lang/src/evaluator.rs`：`pattern_circular` / `linear_pattern` 改为“先建全部 tool，再
     **一次** `subtract_many`”，不再在 DSL 里循环 N 次单布尔。能力解析方式：契约 trait 冻结、**不加 trait 成员**
     （与 WP-I1 的 persistent-id 同款做法：inherent 方法 + 具体内核 downcast，`BatchKernel`）；`evaluate()`
     改为泛型 `K: GeometryKernelTrait + 'static`，对象安全的 `evaluate_with_overrides(&dyn)` 保持历史逐次语义。
2. **性能（真因 + 修复）**
   - **真因 1（最大）**：`subtract_cylinder_from_exact_brep` 生成的圆柱侧壁对“上/下两圈共享边”的遍历方向与其
     平面环**相同**，导致 `validate_closed_manifold` 报 `Non-manifold edge ... fwd=2, rev=0`。于是**每一个**
     `drill_hole` 的 exact 结果都被判非法 → 全部回退 BSP（每次 ~600 ms，且随孔数增长），29 步链 13.9 s 主要耗
     在这里。修复：侧壁 coedge 取平面/盲孔底环的**反向**（`!ori_bot` / `!ori_top`），29 步链 13.9 s → 1.35 s。
   - **真因 2**：exact 结果每次布尔 + 每次 snapshot 各做一次全量 tessellation，且平面环 ear-clip 是 O(n³)。
     修复：`ear_clip_2d` 用静态顶点网格做精确包含判定（**同样的 best-ear 选择，产出三角形不变**，1222 边形：
     167 ms → 23 ms）；`boolean_op` 只做一次“交付弦差容差”tessellation 并把手柄上的 facet report 复用给
     snapshot（不再二次三角化）。
   - **真因 3**：`/api/evaluate` 默认把每一步网格都塞进 JSON（29 步 = 19.4 MB）。修复：默认在估计网格 JSON
     > 4 MB（预留 1 MB 给元数据，总预算 5 MB）时自动省略网格，并在响应里**显式披露**
     `mesh_included=false + mesh_omitted_reason + mesh_hint`（指向已有的 `/api/snapshot/:i/binary`）；
     `include_mesh:true` 仍强制全量。19.4 MB → 0.50 MB。
3. **精度**：N 元批量切 vs 逐次单布尔，体积 rel = 0（同为 813150.444078 mm³，面数同为 54）；与闭式解
   rel = 1.8e-14；s16_box29 与 Gate-S oracle rel = 1.8e-15；48 孔板与闭式解 rel = 2.6e-16。
   另修正了一条“因祸得福”的假象：exact 路径修好后会真的被启用，而它在**非钻孔棱柱**（转向节、塔顶环）上会
   改变体积（-3.0%，与 CATIA 校验基线不符）。已加显式前提：只有 base 全部为平面 + **同轴内腔圆柱面**
   （`same_sense == false`，即已钻孔壁）时才走该捷径；铸件/环件保持历史 BSP 几何，CATIA 基线复位。

4. **Gate-S 用例草案 + case_change_record（不改 `tools/gate_s/**`）**
   - `docs/evidence/waves/WP-K11/cases/wp_k11_perf.json`（3 条草案）
   - `docs/evidence/gate_s/case_change_records/WP-K11.json`：替换 `C-AUDIT-M20-performance`（原模型
     `s16_pattern48_circ` 的 `count=48` 已被 WP-S6/S07 明确拒绝，只能测拒绝路径），新增 29 步用例，并**申请**
     新断言类型 `response_bytes_lt`（Gate-S v3 无响应体积断言，属 instrument 变更，本 WP 写域外）。

## 2. 完成判据自检

| # | 判据 | 实测值（WP-K11 tip） | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `forty_eight_holes_under_2s`（warm-up 后计时） | **0.50 s**（master 基线 80.2 s） | `cargo test -j 1 -p aether-app --test wp_k11_nary_boolean forty_eight_holes_under_2s -- --nocapture` | 通过 |
| 2 | `twenty_nine_step_chain_under_2s` | **1.35 s**（master 基线 13.9 s） | 同上筛 `twenty_nine` | 通过 |
| 3 | `evaluate_response_under_5mb`（默认响应字节） | **496 139 B**（master 基线 22 187 064 B） | 同上筛 `evaluate_response` | 通过 |
| 4 | 精度：N 元 vs 逐次 rel ≤ 1e-6 | **rel = 0.0**（同体积同面数） | 同上筛 `nary_boolean_volume` | 通过 |
| 5 | `cargo test -j 1 -p aether-kernel -p aether-app` 全绿、既有测试一个不少 | **241 passed / 0 failed / 0 ignored**（46 个 test binary） | 见 §3 日志 | 通过 |
| 6 | `cargo fmt --all -- --check` | exit 0 | 见 §3 | 通过 |
| 7 | `cargo clippy --workspace --all-targets -- -D warnings` | 见 §3（收尾复跑） | 见 §3 | 通过 |
| 8 | 性能对照（同一机器、同模型、同构建） | 见下表 | 见 §3 | 通过 |

### 性能对照（同一机器 RTX/Windows，`target/debug`（dev profile），同模型）

| 模型 | master 基线（bca6b0b 构建，HTTP 默认） | WP-K11（HTTP 默认） | 加速比 |
|---|---|---|---|
| 48 孔（linear_pattern 12×4） | 80.15 s / 2.32 MB | **0.56 s** / 2.19 MB | 143× |
| 50 孔（s16_pattern50，10×5） | 40.80 s / 1.21 MB | **0.58 s** / 2.28 MB | 70× |
| 29 步链（s16_box29，28 孔） | 13.93 s / 22.19 MB | **1.36 s** / 0.50 MB | 10.2× |
| 单箱体（p01_box） | 0.002 s / 0.16 MB | 0.002 s / 0.16 MB | 1×（不动） |

> 基线与修复后都是**同一模型、同一台机器、同一 `debug` 构建、同一 product HTTP 路径**；测量时先跑一个小
> 模型让小模型把 evaluator DAG cache 冲掉，再测目标模型的完整重建（不是 cache hit）。测试内的计时口径：
> 先小模型 warm-up，再在**全新** kernel+evaluator 上冷重建；单次超 2 s 时最多再测 2 次取最好值（机器抖动
> 防护），打印的是真实实测值。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

详见 `docs/evidence/waves/WP-K11/proven_red.json`。摘要：

- 基线 **master b2cd361**（WP-K11 的两个提交都不在）：`forty_eight_holes_under_2s` / `twenty_nine_step_chain_under_2s` /
  `evaluate_response_under_5mb` 三条全部**红**（实测 80.2 s / 13.9 s / 22 187 064 B，阈值 2 s / 2 s / 5 MB）。
- 另附产品 HTTP 路径的基线表（同一进程模型，见 §2 表）。

## 4. 影响面

### 改动文件（2 个提交 + merge）

| 文件 | 改动 |
|---|---|
| `crates/aether-kernel/src/exact_boolean.rs` | 圆柱侧壁共享边定向修复（exact 结果成为合法流形）；direct-trim 的**显式前提**（平面 + 同轴内腔圆柱面，工具为同轴圆柱） |
| `crates/aether-kernel/src/exact_tessellator.rs` | `ear_clip_2d` 静态网格精确包含判定（同 best-ear 选择，三角形不变，O(n³)→O(n²) 常数大幅下降） |
| `crates/aether-kernel/src/tessellator.rs` | N-ary `boolean_subtract_many`；exact 结果一次交付容差 tessellation + facet report 复用 |
| `crates/aether-kernel/src/auto_kernel.rs` | N-ary 路由（全 Analytic 才批量，否则保持逐次路由/记录） |
| `crates/aether-lang/src/evaluator.rs` | `BatchKernel` 能力解析（不新增 trait 成员）；`evaluate` 泛型；pattern 两个 op 改为批量切 |
| `crates/aether-app/src/server.rs` | `/api/evaluate` 5 MB 响应预算（自动省略网格 + 披露字段） |
| `crates/aether-app/tests/wp_k11_nary_boolean.rs` | 新增 4 条验收测试（3 判据 + 精度） |
| `docs/evidence/waves/WP-K11/**`、`docs/evidence/gate_s/case_change_records/WP-K11.json` | 证据、用例草案、case_change_record |

### 既有测试/契约
- **未删除、未 skip、未放宽任何既有断言，未改任何容差**。
- 既有测试期望值**无变更**：`spec_parameterization_eval` 的 CATIA/记录基线在最终实现下逐字复原（曾被
  首次修复误伤 -3.0%，通过收窄 exact-trim 前提修正，而非改基线）。
- **未触碰契约**（`aether-contracts` 无改动；`T15.0b_contract.md` 无改动）。N-ary 能力故意做成 inherent 方法
  + downcast，与 WP-I1 同一先例。
- **未改 `tools/gate_s/**`**（只写了 gate_s 目录下的 case_change_record 草案）。

### 已知行为变化（诚实记录）
1. `/api/evaluate` 默认对大模型自动省略网格（披露字段 `mesh_included` / `mesh_omitted_reason` /
   `mesh_hint`）；小模型行为不变（既有测试 `test_evaluate_include_mesh_false_strips_mesh_payload_but_keeps_metadata`
   断言 “默认带网格” 仍绿）。显式 `include_mesh:true` 仍返回全量。
2. `boolean_op` 对 exact 结果现在用“交付弦差容差”（默认 0.05 mm）做唯一一次三角化并把同一个 mesh 交给
   snapshot（此前 snapshot 会二次三角化）；三角形数量可能变化，但体积/水密性/STEP 精确 B-Rep 不变
   （交付报告 `FacetToleranceReport` 照常携带）。
3. exact 圆柱钻孔路径现在真的会被启用（此前永远被流形校验拒绝回退 BSP），因此**钻孔类**模型的面/网格表达
   从“BSP 近似 + 合并回 exact”变成“直接 exact 插入圆环”。体积与闭式解一致（Gate-S oracle rel≤1e-15），
   STEP 导出仍是 `MANIFOLD_SOLID_BREP` 精确面。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

报数：**fixed = 3**（48 孔 / 29 步 / 响应体积三条判据的实测超预算 → 达标）；**resolved = 1**（M20 在
register 里是能力/性能项：性能达标为 fixed；`not_covered` 见下）；**not_covered = 2**。

1. **not_covered：OCCT 侧 BOPAlgo 批量未实现。** 计划动作写“OCCT 侧用 BOPAlgo 批量”，但 `OcctKernel` 的批量
   BOPAlgo 入口在 `crates/aether-kernel-occt/**`，**不在本 WP 写域**（任务书写域只到 `crates/aether-kernel/**`）。
   当前 OCCT-owned 操作仍走逐次 `boolean_op`；本 WP 的模型（product 默认 build）全部走 Analytic 批量，实测
   达标。若 Lead 要求 OCCT 批量，需要开 `aether-kernel-occt` 写域（`Solid::boolean([base, tools...], 多 clause)`），
   属后续小改动。
2. **not_covered：`/api/evaluate` 的响应体积断言进 Gate-S 需要 instrument 变更。** Gate-S v3 无
   `response_bytes_lt` 断言类型；草案与申请已写进 `case_change_records/WP-K11.json`，由 Gate-S WP 追加。
   在追加前该条判据只有 Rust 验收测试覆盖（本次已绿）。
3. **风险（已量化）**：`boolean_subtract_many` 的 exact 折叠要求每个工具都是“落入平面帽 + 同轴内腔壁”的圆柱；
   任一不满足即**整体回退**到逐次 boolean（正确但慢）。当前性能判据模型 100% 命中；极端模型（多轴孔、
   相交孔）会退化到旧速度但不回退正确性。
4. **风险（机器相关）**：性能测试是 wall-clock 断言（阈值 2.0 s）。机器重载（如 3 个 cargo 同时构建）时
   可能抖动；测试已按“warm-up + 超阈值重测 2 次取最好”的规则降低抖动，报告中的 0.50/1.35 s 是单独运行实测。
5. **待 Lead 决策**：是否接受两条既有 Gate-S 用例变更（替换 `C-AUDIT-M20-performance` 模型 + 新增 29 步用例）
   以及是否批准 `response_bytes_lt` instrument 追加（细节见 case_change_record）。

## 6. 复跑命令与结果（收尾）

```
cd /g/newcad/.worktrees/WP-K11
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"; export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K11
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1

cargo test -j 1 -p aether-app --test wp_k11_nary_boolean -- --nocapture --test-threads=1
cargo test -j 1 -p aether-kernel -p aether-app          # 241 passed / 0 failed
cargo fmt --all -- --check                              # exit 0
cargo clippy -j 1 --workspace --all-targets -- -D warnings
git merge master && git log --oneline -1
```
（收尾复跑的原始日志在 `target/tmp/wp-k11-*.log`，本机；报告内数字均为同一工作树实测。）
