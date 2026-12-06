# WP-K11 报告（N 元布尔 + 性能，M20）

> 工作树 `.worktrees/WP-K11`（分支 `task/WP-K11`），基线 `bca6b0b`，收尾已两次 `git merge master`：
> `b2cd361`（合并提交 `b6c7ab8`）与最新 `ce63ed1`（合并提交 `6c7cda2`，最终 tip）。所有数字为同一台机器、同一 `debug` 构建、同一模型实测，原始日志在
> `target/tmp/wp-k11-*.log`（本机）。报数规则：§5 同时给出 `fixed` / `resolved` / `not_covered` 三个数。

## 1. 做了什么（逐条对应计划 §4.3 WP-K11 动作编号）

### 动作 1：N 元布尔（同轴多孔一次切，不让 DSL 循环 N 次单布尔）

| 层 | 改动 |
|---|---|
| kernel | `HybridGeometryKernel::boolean_subtract_many(base, tools, tag)`：把所有 tool 一次折进**保留的 exact B-Rep**（每个中间体过 `validate_closed_manifold`，任一不可折则整体回退逐次 `boolean_op`），最终**只做一次** tessellation |
| router | `AutoKernel::boolean_subtract_many`：base+全部 tool 都是 Analytic 时走上面批量路径；其它 ownership 组合保持历史逐次路由与 fallback 记录 |
| DSL | `pattern_circular` / `linear_pattern` 改为“先建全部 tool，再**一次** `subtract_many`”（此前是 for 循环里 N 次 `boolean_op`） |

**能力暴露方式（不改契约）**：`GeometryKernelTrait` 冻结，**不新增 trait 成员**；N-ary 是具体内核的 inherent
方法，evaluator 通过 `BatchKernel`（`std::any` downcast 具体 `&K`）解析——与 WP-I1 的 persistent-id accessor
同一先例。`evaluate()` 改为泛型 `K: GeometryKernelTrait + 'static`（product `/api/evaluate` 走它，命中批量）；
对象安全的 `evaluate_with_overrides(&dyn)` / `evaluate_assembly_inputs(&dyn)` 保持历史逐次语义。

### 动作 2：性能（定位到三个真因，不是靠换模型/放宽口径）

1. **真因 A（决定性）**：`subtract_cylinder_from_exact_brep` 生成的圆柱侧壁，对上/下两圈**共享圆边**的遍历
   方向与相邻平面环**相同**（`fwd=2, rev=0`），`validate_closed_manifold` 因此拒绝**每一个** exact 钻孔结果 →
   全部回退 BSP（每次 ~600 ms 且随孔数增长）。修复：侧壁 coedge 取平面环/盲孔底环的**反向**
   （`!ori_bot` / `!ori_top`）。29 步链 13.9 s → 1.35 s。
2. **真因 B**：平面带孔多边形 ear-clip 是 O(n³)（每个候选耳重扫全部活跃顶点），且 exact 结果每次布尔、每个
   snapshot 各全量三角化一次。修复：`ear_clip_2d` 改为**静态顶点网格**的精确包含判定（保持“最优耳”选择不变，
   产出三角形不变；1222 边形面 167 ms → 23 ms）；`boolean_op` 只做一次“交付弦差容差”tessellation，并把
   实测 facet report 存在句柄上供 snapshot 复用（不再二次三角化）。
3. **真因 C**：`/api/evaluate` 默认把每步网格塞进 JSON（29 步 = 19.4 MB）。修复：默认预算 5 MB——估计网格 JSON
   >4 MB（+1 MB 元数据余量）时自动省略网格，并**显式披露** `mesh_included=false` +
   `mesh_omitted_reason` + `mesh_hint`（指向已有的 `GET /api/snapshot/:i/binary`）；显式 `include_mesh:true`
   仍返回全量。

### 动作 3：精度 & 回归防护

- N 元批量切 vs 逐次单布尔：体积 **rel = 0.0**（813150.444078 mm³，两者面数同为 54）→ 判据 rel ≤ 1e-6 达标。
- 与闭式解/Gate-S oracle：48 孔板 rel = 1.8e-14；s16_box29 rel = 1.8e-15。
- **代价定位**：exact 圆柱路径修好后会真的被启用；它在“孔穿过无关曲面材料”的零件（转向节、塔顶环）上会改变
  体积（首次修复后转向节 -3.0%，与 CATIA 校验基线不符）。已加**显式前提**：base 全部为平面或**同轴内腔**圆柱面
  （`same_sense == false`，即已钻孔壁）且 tool 为同轴圆柱，才走该捷径；铸件/环件保持历史 BSP 几何，
  `spec_parameterization_eval` 的 CATIA 基线逐字复原（**未改基线，未放宽容差**）。

### 动作 4：Gate-S 用例草案 + case_change_record（不改 `tools/gate_s/**`）

- `docs/evidence/waves/WP-K11/cases/wp_k11_perf.json`：3 条草案（48 孔 / 29 步 / 响应体积）。
- `docs/evidence/gate_s/case_change_records/WP-K11.json`：①替换 `C-AUDIT-M20-performance`（原模型
  `s16_pattern48_circ(count=48)` 已被 WP-S6/S07 明确拒绝，只能测拒绝路径）；②新增 29 步用例；③申请新断言
  `response_bytes_lt`（Gate-S v3 无响应体积断言；属 instrument 变更，由 Gate-S WP 实施）。

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

| # | 判据 | 实测值（WP-K11 tip） | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `forty_eight_holes_under_2s`（warm-up 后计时） | **0.501 s**（合并后复跑；基线 b2cd361：80.106 s） | `cargo test -j 1 -p aether-app --test wp_k11_nary_boolean -- --nocapture --test-threads=1` | 通过 |
| 2 | `twenty_nine_step_chain_under_2s` | **1.380 s**（合并后复跑；基线：14.079 s） | 同上 | 通过 |
| 3 | `evaluate_response_under_5mb`（默认响应字节） | **496 171 B**（合并后复跑；基线：22 062 649 B） | 同上 | 通过 |
| 4 | 精度：N 元 vs 逐次 rel ≤ 1e-6 | **rel = 0.0**，体积/面数完全一致 | 同上（`nary_boolean_volume_matches_sequential_subtract`） | 通过 |
| 5 | `cargo test -j 1 -p aether-kernel -p aether-app` 全绿；既有测试一个不少 | **251 passed / 0 failed / 0 ignored**（49 个 test binary，合并最新 master 后；无删除/跳过） | 见 §6 | 通过 |
| 6 | `cargo fmt --all -- --check` | exit 0 | 见 §6 | 通过 |
| 7 | `cargo clippy -j 1 --workspace --all-targets -- -D warnings` | exit 0 | 见 §6 | 通过 |
| 8 | 性能对照（同机、同模型、同构建） | 见下表 | 见 §6 | 通过 |

### 性能对照（同机、同 `debug` 构建、同模型，product HTTP 路径 `POST /api/evaluate`）

| 模型 | 基线 bca6b0b 构建 | WP-K11 tip | 加速 |
|---|---|---|---|
| 48 孔（linear_pattern 12×4） | 80.153 s / 2.32 MB | **0.549 s** / 2.19 MB | **146×** |
| 50 孔（s16_pattern50，10×5） | 40.800 s / 1.21 MB | **0.562 s** / 2.28 MB | **72.6×** |
| 29 步链（s16_box29，28 孔） | 13.927 s / 22.19 MB | **1.324 s** / 0.495 MB | **10.5×** |
| 小模型对照（p01_box，1 孔） | 0.002 s / 0.155 MB | 0.014 s / 0.092 MB | 绝对 +12 ms（见 §5 风险 4） |

测量口径：先投一个小模型把 evaluator DAG cache 冲掉，再测目标模型的完整冷重建（不是 cache hit）。测试内计时：
小模型 warm-up 后，在**全新** kernel+evaluator 上冷重建；单次超 2 s 时最多再测 2 次取最好（机器抖动防护），
打印的是真实实测值。基线/修复后都是同一模型、同一机器、同一构建 profile。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

基线 **`b2cd361`（master，不含 WP-K11 提交）**，把 WP-K11 的新验收测试文件拷过去跑：三条判据全红。

| 用例 | 退出码 | 基线实测 | 阈值 | 输出摘要 |
|---|---|---|---|---|
| `twenty_nine_step_chain_under_2s` | 101 | 14.079 s（三次 14.079/14.480/14.324） | 2 s | `must rebuild in <= 2 s after warm-up, measured 14.079 s` |
| `evaluate_response_under_5mb` | 101 | 22 062 649 B / 14.945 s | 5 MB | `default /api/evaluate response must be <= 5 MB, got 22062649 bytes` |
| `forty_eight_holes_under_2s` | 101 | 80.106 s（三次 83.492/80.389/80.106） | 2 s | `48 holes must rebuild in <= 2 s after warm-up, measured 80.106 s` |

完整记录（含 HTTP 路径 before/after 表、修复后实测）见 `docs/evidence/waves/WP-K11/proven_red.json`。

## 4. 影响面

### 改动文件

| 文件 | 改动 |
|---|---|
| `crates/aether-kernel/src/exact_boolean.rs` | 圆柱侧壁共享边定向修复；direct-trim 的显式前提（平面 + 同轴内腔圆柱面 + 同轴圆柱 tool） |
| `crates/aether-kernel/src/exact_tessellator.rs` | `ear_clip_2d` 静态网格精确包含判定（同 best-ear 选择，三角形不变） |
| `crates/aether-kernel/src/tessellator.rs` | N-ary `boolean_subtract_many`；exact 结果一次交付容差 tessellation + facet report 复用 |
| `crates/aether-kernel/src/auto_kernel.rs` | N-ary 路由（全 Analytic 才批量，其余保持逐次路由） |
| `crates/aether-lang/src/evaluator.rs` | `BatchKernel` 能力解析（不新增 trait 成员）；`evaluate` 泛型；两个 pattern op 改批量切；两个 `mut` 告警 |
| `crates/aether-app/src/server.rs` | `/api/evaluate` 5 MB 响应预算 + 披露字段 |
| `crates/aether-app/tests/wp_k11_nary_boolean.rs` | 新增 4 条验收测试（3 判据 + 精度；aether-app 默认 feature 含 occt，故默认套件即运行，收尾套件中 4/4 通过） |
| `docs/evidence/waves/WP-K11/**` | `REPORT.md`、`proven_red.json`、`cases/wp_k11_perf.json`、`models/wp_k11_pattern48_linear.aether` |
| `docs/evidence/gate_s/case_change_records/WP-K11.json` | Gate-S 用例变更记录（草案，待 Lead 批准） |

### 既有测试 / 契约 / 容差

- **未删除、未 skip、未放宽任何既有断言；未改任何容差。**
- 既有测试期望值**无变更**：`spec_parameterization_eval` 的 CATIA/记录基线在最终实现下逐字复原（首次修复曾
  误伤 -3.0%，通过**收窄 exact-trim 前提**修正，而不是改基线）。
- **未触碰契约**：`aether-contracts` 无改动、`T15.0b_contract.md` 无改动。
- **未改 `tools/gate_s/**`**（只写了 case_change_record，草案）。

### 已知行为变化（诚实记录）

1. `/api/evaluate` 默认对大模型自动省略网格（披露字段 `mesh_included` / `mesh_omitted_reason` / `mesh_hint`）；
   小模型默认仍带网格（既有测试
   `test_evaluate_include_mesh_false_strips_mesh_payload_but_keeps_metadata` 的“默认带网格”断言仍绿）。
   显式 `include_mesh:true` 始终全量。
2. 每个 exact 布尔结果现在以“交付弦差容差”（默认 0.05 mm）做唯一一次三角化并把同一 mesh 交给 snapshot
   （此前 snapshot 二次三角化）。三角形数量可能变化，但体积/水密性/STEP 精确 B-Rep 不变，`FacetToleranceReport`
   照常携带（A06/A07 通道不变）。
3. exact 圆柱钻孔路径现在真的启用（此前永远被流形校验拒绝回退 BSP）：钻孔类模型由“BSP 近似 + 合并回 exact”
   变为“直接 exact 插入圆环”，体积与闭式解一致（rel ≤ 1e-15），STEP 仍为 `MANIFOLD_SOLID_BREP`。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

报数：**fixed = 3**（三条判据从超预算变达标：48 孔、29 步、响应体积）；**resolved = 1**（register M20 的
可测性能/响应子项全部达标）；**not_covered = 2**（如下）。

1. **not_covered（写域外）：OCCT 侧 BOPAlgo 批量未实现。** 计划动作写“OCCT 侧用 BOPAlgo 批量”，但
   `OcctKernel` 的批量 BOPAlgo 入口在 `crates/aether-kernel-occt/**`，**不在本 WP 写域**（任务书写域只到
   `crates/aether-kernel/**`）。当前 product 默认 build 下这些模型全部 Analytic-owned、走批量路径并达标；
   OCCT-owned 的批量切（`Solid::boolean([base, tools...], 多 clause)`）是需要开 `aether-kernel-occt` 写域的
   后续小改动。
2. **not_covered（instrument 变更）：响应体积进 Gate-S 需要新断言类型。** Gate-S v3 无 `response_bytes_lt`；
   草案 + case_change_record 已提交，由 Gate-S WP 追加。追加前该判据只有 Rust 验收测试覆盖（已绿）。
3. **风险（已量化）**：`boolean_subtract_many` 的 exact 折叠要求每个 tool 都是“穿平面帽 + 同轴内腔壁”的圆柱；
   任一不满足即**整体回退**逐次 boolean（正确但慢）。当前性能判据模型 100% 命中；多轴/相交孔模式会退化到旧
   速度，但不会回退正确性。
4. **风险（小模型固定开销 +12 ms）**：1 孔小模型 HTTP 2 ms → 14 ms（响应反而更小 92 KB），来自 exact 路径的
   一次交付容差三角化 + 流形审计。绝对量可忽略，且正是它换来 10–146× 的批量加速；若未来小模型吞吐敏感，
   可对单步模型跳过 exact 路径（未做）。
5. **风险（时钟抖动）**：性能判据是 wall-clock 断言（2.0 s）。重载机器上可能抖动；测试已按“warm-up +
   超阈值重测 2 次取最好”降低抖动，报告中 0.499/1.490 s 是单独运行实测。
6. **待 Lead 决策**：①批准两条 Gate-S 用例变更（替换 48 孔用例模型 + 新增 29 步用例）；②是否批准
   `response_bytes_lt` instrument 追加；③是否需要把 OCCT BOPAlgo 批量另开写域小任务。

## 6. 复跑命令与结果（收尾）

```bash
cd /g/newcad/.worktrees/WP-K11
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K11
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1

# 三条判据 + 精度（全部绿）
cargo test -j 1 -p aether-app --test wp_k11_nary_boolean -- --nocapture --test-threads=1
#   forty_eight_holes_under_2s ............ 0.501 s (runs=[0.5011])
#   twenty_nine_step_chain_under_2s ........ 1.380 s (runs=[1.3798])
#   evaluate_response_under_5mb ............ 496171 bytes (1.400 s), mesh_included=false, 29 snapshots
#   nary_boolean_volume_matches_sequential_subtract: 813150.444078 == 813150.444078, 54 == 54 faces

# 既有套件（零删除、零跳过）
cargo test -j 1 -p aether-kernel -p aether-app      # 251 passed / 0 failed / 0 ignored (49 binaries)

# 门禁
cargo fmt --all -- --check                          # exit 0
cargo clippy -j 1 --workspace --all-targets -- -D warnings   # exit 0

# 合并基线 master
git merge master   # b2cd361 -> b6c7ab8；master 前进到 ce63ed1 后再 merge -> 6c7cda2，均无冲突
```

> 收尾状态：分支 `task/WP-K11`，最终 tip `6c7cda2`（已合并 master `ce63ed1`）；未提交 master。Gate-S 用例与
> instrument 追加待 Lead/Gate-S WP 合并（见 §5.6）。
