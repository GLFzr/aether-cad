# WP-K11 报告（N 元布尔 + 性能，M20）—— **M20 结项：partial（部分达成）**

> 工作树 `.worktrees/WP-K11`（分支 `task/WP-K11`），基线 `bca6b0b`；收尾已两次 `git merge master`
> （`b2cd361` → `b6c7ab8`；`ce63ed1` → `6c7cda2`；审查修复后再合并 Lead 指定的 `aaf2bcf` → `adc01d5`）。
> 所有数字为同一台机器、同一 `debug` 构建、同一模型实测；原始日志在 `target/tmp/wp-k11-*.log`（本机）。
> 报数规则：§5 同时给出 `fixed` / `resolved` / `not_covered`，并按 Lead 审查意见把 M20 记为 **partial**。

## 1. 做了什么（逐条对应计划 §4.3 WP-K11 动作编号）

### 动作 1：N 元布尔（同轴多孔一次切，不让 DSL 循环 N 次单布尔）

| 层 | 改动 |
|---|---|
| kernel | `HybridGeometryKernel::boolean_subtract_many(base, tools, tag)`：把所有 tool 一次折进**保留的 exact B-Rep**（每个中间体过 `validate_closed_manifold`，任一不可折则整体回退逐次 `boolean_op`），最终**只做一次** tessellation；结果保留**最后一个 tool 的 ghost 体**（与逐次路径的 `ghost_tool_mesh` 语义对齐，不再静默丢） |
| router | `AutoKernel::boolean_subtract_many`：base+全部 tool 都是 Analytic 时走批量路径；其它 ownership 组合保持历史逐次路由与 fallback 记录 |
| DSL | `pattern_circular` / `linear_pattern` 改为“先建全部 tool，再**一次** `subtract_many`”（此前是 for 循环里 N 次 `boolean_op`） |

**能力暴露方式（不改契约）**：`GeometryKernelTrait` 冻结，**不新增 trait 成员**；N-ary 是具体内核的 inherent
方法，evaluator 通过 `BatchKernel`（`std::any` downcast 具体 `&K`）解析——与 WP-I1 的 persistent-id accessor
同一先例。`evaluate()` 改为泛型 `K: GeometryKernelTrait + 'static`（product `/api/evaluate` 走它，命中批量）；
对象安全的 `evaluate_with_overrides(&dyn)` / `evaluate_assembly_inputs(&dyn)` 保持历史逐次语义。

### 动作 2：性能（三个真因，按贡献诚实归因）

1. **真因 A（必要但非全部）**：`subtract_cylinder_from_exact_brep` 生成的圆柱侧壁，对上/下两圈**共享圆边**的
   遍历方向与相邻平面环**相同**（`fwd=2, rev=0`），`validate_closed_manifold` 因此拒绝**每一个** exact 钻孔
   结果 → 全部回退 BSP（每次 ~600 ms 且随孔数增长）。修复：侧壁 coedge 取平面环/盲孔底环的**反向**
   （`!ori_bot` / `!ori_top`）。
   **归因修正（Lead 复核）**：只回退 A（保留 B）实测 **7.83 s**（Lead 测量；本机 B-only 也在 7.4–8.1 s 区间），
   即 **A 把 13.9 s 降到 ~7.8 s，是必要条件但不是全部**。
2. **真因 B（与 A 同为必要）**：平面带孔多边形 ear-clip 是 O(n³)（每个候选耳重扫全部活跃顶点），且 exact 结果
   每次布尔、每个 snapshot 各全量三角化一次。修复：`ear_clip_2d` 改为**静态顶点网格**的精确包含判定
   （保持“最优耳”选择不变，产出三角形不变；1222 边形面 167 ms → 23 ms）；`boolean_op` 只做一次“交付弦差容差”
   tessellation，并把实测 facet report 存在句柄上供 snapshot 复用（不再二次三角化）。
   **A+B 一起才把 7.8 s 降到 1.34 s。**
3. **真因 C**：`/api/evaluate` 默认把每步网格塞进 JSON（29 步 = 19.4 MB）。修复：默认预算 5 MB——估计网格 JSON
   >4 MB（+1 MB 元数据余量）时自动省略网格，并**显式披露** `mesh_included=false` +
   `mesh_omitted_reason` + `mesh_hint`（指向已有的 `GET /api/snapshot/:i/binary`）；显式 `include_mesh:true`
   仍返回全量。

### 动作 3：精度 & 回归防护

- N 元批量切 vs 逐次单布尔：体积 **rel = 0.0**（813150.444078 mm³，面数同为 54），**ghost 通道也对齐**
  （两者 `ghost_tool_mesh` 均 1404 个坐标）。
- 与闭式解/Gate-S oracle：48 孔板 rel = 1.8e-14；s16_box29 rel = 1.8e-15；disc32 = 305111.4785166407。
- **代价定位**：exact 圆柱路径修好后会真的被启用；它在“孔穿过无关曲面材料”的零件（转向节、塔顶环）上会改变
  体积（首次修复后转向节 -3.0%，与 CATIA 校验基线不符）。已加**显式前提**：base 全部为平面或**同轴内腔**圆柱面
  （`same_sense == false`，即已钻孔壁）且 tool 为同轴圆柱，才走该捷径；铸件/环件保持历史 BSP 几何，
  `spec_parameterization_eval` 的 CATIA 基线逐字复原（**未改基线，未放宽容差**）。

### 动作 4：Gate-S 用例草案 + case_change_record（不改 `tools/gate_s/**`）

`docs/evidence/waves/WP-K11/cases/wp_k11_perf.json` + `docs/evidence/gate_s/case_change_records/WP-K11.json`：

1. 替换 `C-AUDIT-M20-performance`：原模型 `s16_pattern48_circ(count=48)` 已被 WP-S6/S07 明确拒绝，只能测拒绝
   路径；新模型 `wp_k11_pattern48_linear.aether`（box + `linear_pattern` 12×4 = 48 孔）。
2. 新增 29 步用例 `C-AUDIT-M20-chain29`（冻结模型 `s16_box29`）。
3. **新增 disc 族用例 `C-AUDIT-M20-disc32-performance`**（disc + `pattern_circular(count=32)`，阈值 2.0 s，
   **当前实测 6.62 s = FAIL**；独立审查代理在 master `60db96a` 实测 21.52 s，本 WP 已改善 3.3× 但仍未达标）：
   诚实暴露 disc 族残余缺陷，不让 box 模型自证。
4. 申请新断言 `response_bytes_lt`（Gate-S v3 无响应体积断言；属 instrument 变更，由 Gate-S WP 实施）。
5. 全部草案 `build: both`（原用例是 `analytic`；只写 `default` 会静默丢掉 analytic 门禁覆盖）。

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

| # | 判据 | 实测值（WP-K11 tip） | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `forty_eight_holes_under_2s`（warm-up 后计时） | **0.522 s**（合并 aaf2bcf 后复跑；基线 b2cd361：80.106 s；审查代理独立复跑 0.511 s） | `cargo test -j 1 -p aether-app --test wp_k11_nary_boolean -- --nocapture --test-threads=1` | 通过（box+linear 族） |
| 2 | `twenty_nine_step_chain_under_2s` | **1.350 s**（合并后复跑；基线：14.079 s；审查代理独立复跑 1.418 s） | 同上 | 通过 |
| 3 | `evaluate_response_under_5mb`（默认响应字节） | **495 264 B**（合并后复跑；基线：22 062 649 B；审查代理独立复跑 496 164 B） | 同上 | 通过 |
| 4 | 精度：N 元 vs 逐次 rel ≤ 1e-6 + ghost 通道一致 | **rel = 0.0**；体积/面数/ghost 全一致 | 同上（`nary_boolean_volume_matches_sequential_subtract`） | 通过 |
| 5 | disc 族性能（M20 原始模型族） | **disc32 = 6.62 s > 2 s**（disc24 = 6.19 s） | `wpk11_disc_probe.py`（HTTP，product build） | **不通过（残余缺陷，已披露）** |
| 6 | `cargo test -j 1 -p aether-kernel -p aether-app` 全绿；既有测试一个不少 | **274 passed / 0 failed / 0 ignored（53 个 test binary，合并 master aaf2bcf 后；无删除/跳过）** | 见 §6 | 通过 |
| 7 | analytic 构建可编译（Lead 阻塞项） | `cargo test -j 1 -p aether-app --no-default-features --no-run` **exit 0** | 见 §6 | 通过 |
| 8 | `cargo fmt --all -- --check` / `cargo clippy -j 1 --workspace --all-targets -- -D warnings` | 均 exit 0（最终合并树上复跑） | 见 §6 | 通过 |

### 性能对照（同机、同 `debug` 构建、同模型，product HTTP 路径 `POST /api/evaluate`）

| 模型 | 基线 bca6b0b 构建 | WP-K11 tip | 加速 |
|---|---|---|---|
| 48 孔（box + linear_pattern 12×4） | 80.153 s / 2.32 MB | **0.544 s** / 2.23 MB | **147×** |
| 50 孔（s16_pattern50，10×5） | 40.800 s / 1.21 MB | **0.562 s** / 2.28 MB | **72.6×** |
| 29 步链（s16_box29，28 孔） | 13.927 s / 22.19 MB | **1.32 s** / 0.50 MB | **10.5×** |
| 小模型对照（p01_box，1 孔） | 0.002 s / 0.155 MB | 0.014 s / 0.092 MB | 绝对 +12 ms（§5 风险 4） |
| **disc32（M20 原始模型族，count=32）** | 21.52 s（独立审查代理在 master `60db96a` 实测） | **6.62 s** / 1.78 MB | 改善 3.3×，但仍**未达标（残余缺陷）** |

测量口径：先投一个小模型把 evaluator DAG cache 冲掉，再测目标模型的完整冷重建（不是 cache hit）。测试内计时：
小模型 warm-up 后，在**全新** kernel+evaluator 上冷重建；单次超 2 s 时最多再测 2 次取最好（机器抖动防护）。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

基线 **`b2cd361`（master，不含 WP-K11 提交）**，把 WP-K11 的新验收测试文件拷过去跑：三条判据全红。

| 用例 | 退出码 | 基线实测 | 阈值 | 输出摘要 |
|---|---|---|---|---|
| `twenty_nine_step_chain_under_2s` | 101 | 14.079 s（14.079/14.480/14.324） | 2 s | `must rebuild in <= 2 s after warm-up, measured 14.079 s` |
| `evaluate_response_under_5mb` | 101 | 22 062 649 B / 14.945 s | 5 MB | `default /api/evaluate response must be <= 5 MB, got 22062649 bytes` |
| `forty_eight_holes_under_2s` | 101 | 80.106 s（83.492/80.389/80.106） | 2 s | `48 holes must rebuild in <= 2 s after warm-up, measured 80.106 s` |

完整记录（含 HTTP 路径 before/after 表、修复后实测、审查修复项）见
`docs/evidence/waves/WP-K11/proven_red.json`。

**审查修复（Lead 2026-12-06 审查）**：
- **阻塞项**：测试文件无条件 import occt-gated 的 `AutoKernel` → `--no-default-features` 编译失败。已加
  `#![cfg(feature = "occt")]`，并本地验证 `cargo test -j 1 -p aether-app --no-default-features --no-run` exit 0。
- **ghost 静默丢**：批量切原先 `ghost: None`；已保留最后一次折叠的 ghost 并 tessellate 到结果句柄，精度测试新增
  ghost parity 断言（batched=Some(1404) vs sequential=Some(1404)）。
- **夹具与冻结模型对齐**：29 步夹具改为逐字复现 `s16_box29.aether`（8+8+8+4 = 28 孔，x=10..115 步长 15，
  y=10/25/40/55）。
- **Gate-S 草案**：`build` 改为 `both`（analytic 门禁也跑）；删除对不存在的 `0010-…json` 的引用（实为
  `case_change_records/WP-K11.json`）；新增 disc 族 FAIL 用例。

## 4. 影响面

### 改动文件

| 文件 | 改动 |
|---|---|
| `crates/aether-kernel/src/exact_boolean.rs` | 圆柱侧壁共享边定向修复；direct-trim 的显式前提（平面 + 同轴内腔圆柱面 + 同轴圆柱 tool） |
| `crates/aether-kernel/src/exact_tessellator.rs` | `ear_clip_2d` 静态网格精确包含判定（同 best-ear 选择，三角形不变） |
| `crates/aether-kernel/src/tessellator.rs` | N-ary `boolean_subtract_many`（含 ghost 对齐）；exact 结果一次交付容差 tessellation + facet report 复用 |
| `crates/aether-kernel/src/auto_kernel.rs` | N-ary 路由（全 Analytic 才批量，其余保持逐次路由） |
| `crates/aether-lang/src/evaluator.rs` | `BatchKernel` 能力解析（不新增 trait 成员）；`evaluate` 泛型；两个 pattern op 改批量切 |
| `crates/aether-app/src/server.rs` | `/api/evaluate` 5 MB 响应预算 + 披露字段 |
| `crates/aether-app/tests/wp_k11_nary_boolean.rs` | 新增 4 条验收测试（`#![cfg(feature = "occt")]`；含 ghost parity 与冻结模型对齐的夹具） |
| `docs/evidence/waves/WP-K11/**` | `REPORT.md`、`proven_red.json`、4 条 Gate-S 用例草案、2 个模型夹具 |
| `docs/evidence/gate_s/case_change_records/WP-K11.json` | Gate-S 用例变更记录（草案，待 Lead 批准） |

### 既有测试 / 契约 / 容差

- **未删除、未 skip、未放宽任何既有断言；未改任何容差。**
- 既有测试期望值**无变更**：`spec_parameterization_eval` 的 CATIA/记录基线在最终实现下逐字复原（首次修复曾
  误伤 -3.0%，通过**收窄 exact-trim 前提**修正，而不是改基线）。
- **未触碰契约**：`aether-contracts` 无改动、`T15.0b_contract.md` 无改动。
- **未改 `tools/gate_s/**`**（只写了 case_change_record 草案）。

### 已知行为变化（诚实记录）

1. `/api/evaluate` 默认对大模型自动省略网格（披露字段 `mesh_included` / `mesh_omitted_reason` / `mesh_hint`）；
   小模型默认仍带网格（既有测试“默认带网格”断言仍绿）。显式 `include_mesh:true` 始终全量。
2. 每个 exact 布尔结果现在以“交付弦差容差”（默认 0.05 mm）做唯一一次三角化并把同一 mesh 交给 snapshot
   （此前 snapshot 二次三角化）。三角形数量可能变化，但体积/水密性/STEP 精确 B-Rep 不变，`FacetToleranceReport`
   照常携带（A06/A07 通道不变）。
3. exact 圆柱钻孔路径现在真的启用（此前永远被流形校验拒绝回退 BSP）：钻孔类模型由“BSP 近似 + 合并回 exact”
   变为“直接 exact 插入圆环”，体积与闭式解一致（rel ≤ 1e-15），STEP 仍为 `MANIFOLD_SOLID_BREP`。
4. 批量 pattern 步的 `ghost_tool_mesh` 与逐次路径对齐（最后一次折叠的 tool ghost），审查前曾静默丢，已修。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

**M20 结项口径：partial。** 报数：**fixed = 3**（三条可执行判据：48 孔 box+linear、29 步链、响应体积）；
**resolved = 0**（M20 不按 resolved 结项：disc 族未覆盖）；**not_covered = 3**：

1. **disc + circular 48 孔不可表达（not_covered）**：WP-S6/S07 把 `pattern_circular` 的 count 上限设为 32，
   审计原始模型 `s16_pattern48_circ(count=48)` 现在只会返回 422 拒绝；48 孔 disc 在 DSL 中**不存在合法表达**。
   替代的 48 孔证明只能用 box+linear（本 WP 的 `C-AUDIT-M20-performance-v2`）。
2. **disc 族 32 孔仍 6.62 s > 2 s（残余性能缺陷，not_covered；master `60db96a` 为 21.52 s，已改善 3.3× 但未达标）**：
   disc 是实心圆柱，外壁 `same_sense == true`，
   被 direct-trim 前提（只接受“平面 + 同轴内腔圆柱面”）排除，批量切整体回退逐次 BSP，每孔 ~200 ms。
   已加 Gate-S 用例 `C-AUDIT-M20-disc32-performance`（阈值 2.0 s，当前 FAIL）使其诚实暴露；修复方向：把
   “2 平面帽 + 1 个同轴外圆柱、且 tool 完全位于该半径内”的实心盘纳入 direct-trim 前提（未做，避免再碰 CATIA 基线）。
3. **OCCT 侧 BOPAlgo 批量未实现（not_covered，写域外）**：`OcctKernel` 的批量 BOPAlgo 入口在
   `crates/aether-kernel-occt/**`，不在本 WP 写域。当前 product 默认 build 的判据模型全部 Analytic-owned、走批量
   路径并达标；OCCT-owned 批量切（`Solid::boolean([base, tools...], 多 clause)`）需另开写域小任务。
4. **instrument 变更（流程项）**：响应体积断言 `response_bytes_lt` 需要 Gate-S WP 追加（本 WP 写域外）；追加前
   该判据只有 Rust 验收测试覆盖（已绿）。
5. **风险（已量化）**：`boolean_subtract_many` 的 exact 折叠要求每个 tool 都是“穿平面帽 + 同轴内腔壁”的圆柱；
   任一不满足即**整体回退**逐次 boolean（正确但慢）。多轴/相交孔/实心盘模式会退化到旧速度，但不会回退正确性。
6. **风险（小模型固定开销 +12 ms）**：1 孔小模型 HTTP 2 ms → 14 ms（响应反而更小 92 KB），来自 exact 路径的
   一次交付容差三角化 + 流形审计。绝对量可忽略，且正是它换来 10–147× 的批量加速。
7. **风险（时钟抖动）**：性能判据是 wall-clock 断言（2.0 s）。重载机器上可能抖动；测试已按“warm-up +
   超阈值重测 2 次取最好”降低抖动，报告中 0.52/1.34 s 是单独运行实测。
8. **待 Lead 决策**：①批准 4 条 Gate-S 用例草案（替换 48 孔用例 + 新增 29 步 + disc FAIL 用例 + 响应体积待
   instrument）；②是否批准 `response_bytes_lt` instrument 追加；③是否把 OCCT BOPAlgo 批量与 disc 族修复另开
   写域小任务（本 WP 按 partial 结项）。

## 6. 复跑命令与结果（收尾）

```bash
cd /g/newcad/.worktrees/WP-K11
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K11
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1

# 三条判据 + 精度 + ghost parity（全部绿）
cargo test -j 1 -p aether-app --test wp_k11_nary_boolean -- --nocapture --test-threads=1
#   forty_eight_holes_under_2s ............ 0.522 s
#   twenty_nine_step_chain_under_2s ........ 1.350 s
#   evaluate_response_under_5mb ............ 495264 bytes (1.368 s), mesh_included=false, 29 snapshots
#   nary_boolean_volume_matches_sequential_subtract: 813150.444078 == 813150.444078, 54 == 54 faces,
#       ghost parity batched=Some(1404) sequential=Some(1404)

# 既有套件（零删除、零跳过）
cargo test -j 1 -p aether-kernel -p aether-app                 # 274 passed / 0 failed (53 binaries)

# analytic 构建（Lead 阻塞项）
cargo test -j 1 -p aether-app --no-default-features --no-run   # exit 0

# 门禁
cargo fmt --all -- --check                                     # exit 0
cargo clippy -j 1 --workspace --all-targets -- -D warnings     # exit 0

# 合并基线 master（审查后为 aaf2bcf）
git merge master    # aaf2bcf -> adc01d5
```

> 收尾状态：分支 `task/WP-K11`（最终 tip 见提交），已合并 Lead 指定 master；未提交 master。
> **M20 = partial**（fixed 3 / resolved 0 / not_covered 3），disc 族残余缺陷由 Gate-S 草案
> `C-AUDIT-M20-disc32-performance` 持续暴露。

## 7. Follow-up（2026-12-07）：WP-S8 审查 B1/B2 修复

WP-S8 补审查（`docs/evidence/waves/WP-S8/REVIEW.md`）把一条产品交付通道回归（B1，owner=WP-K11）与一条
交付语义缺口（B2）指向本 WP。处理结果（完整证据：`FIX_delivery_regression.md` + `raw/`）：

- **B1 已修**：`delivery_tessellation` 的缓存复用增加“stored mesh 就是 facet report 描述的那张交付网格”校验
  （三角数相等 + 散度积分体积 1e-9 相对），不再把历史 20-tri loft 蒙皮当作 604-tri 交付网格交给
  `/api/export/stl`。四形状产品通道两两一致（三角数相等、体积 rel ≤2.4e-9；修复前 loft +10.38%、cylinder +0.19%）。
- **B2 not_covered（带证据+显式披露）**：B-spline/loft 交付网格仍非水密（304 boundary edge）。曾实现边界一致
  + 容差驱动 Steiner 的修法（loft 变水密 1196 tri/0 boundary），但触发底盘车体干涉冻结基线失败
  （`chassis_boundary_eval` car-fit 0→6 WARN，证据 `raw/b2_attempt_chassis_regression.log`），按写域与
  指令回退；改为 `representation_honesty.degraded=true`（reason 含真实 boundary 数）显式披露，不假装水密。
- **新增产品通道级回归测试** `crates/aether-app/tests/wp_k11_delivery_consistency.rs`（2 tests，四形状，
  default + analytic 构建均 PASS）。
- **K11 性能判据未回退**：48 孔 0.510 s / 29 步 1.354 s / 响应 495,221 B；`cargo test -j 1 -p aether-kernel
  -p aether-app` = 334 passed / 0 failed（57 binaries）；WP-S8 交付一致性测试 4 passed。
  **合并最新 master `1550024`（`fd96bbd`）后复跑**：0.565 s / 1.425 s / 505,148 B（仍全部达标）、
  359 passed / 0 failed（59 binaries）、fmt/clippy exit 0、交付回归测试 2 passed。
