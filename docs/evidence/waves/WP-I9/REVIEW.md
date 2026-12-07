# WP-I9 独立审查报告（B-Rep 网格 FEA，档 3）

> 审查者：独立审查代理 **rev-i9**（无实现记忆；只以仓库证据、独立复算与实测复跑为据）。
> 日期：2026-12-07（Asia/Shanghai）｜仓库 `G:\newcad`（`/g/newcad`）。
> 审查对象：master 合并 commit **`84c0387`**（`merge task/WP-I9 into master`，parents `9931347` + `08da2b2`；合并树 == `08da2b2` 树，即 `task/WP-I9` 最终 tip 的树）。计划判据：`docs/NEXT_ROUND_PLAN_V3.md:162`（目标「网格生成 + 求解器」，判据 `tet_mesh_converges_on_cantilever`，scope「新 crate」）。
> 环境：`cargo 1.99.0` / `rustc 1.99.0`；`CARGO_TARGET_DIR=G:/newcad/target`（解析构建 `G:/newcad/target/analytic`）、`OCCT_ROOT=…\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`RUST_TEST_THREADS=1`、`cargo -j 1`。
> 红线遵守：**只新增/更新本文件**；未修改产品代码、测试或其它证据；未执行 `checkout/reset/stash/rebase`。审查期间共享主工作树被其它 agent 从 master `8609d58` 切到 `task/WP-X1`（`7d8a462`）；已用 `git diff --stat 8609d58 7d8a462 -- crates/aether-fea docs/evidence/waves/WP-I9 Cargo.toml Cargo.lock docs/evidence/gate_s/case_change_records/WP-I9.json` **确认被审对象 0 改动**，随后复跑在 X1 树上执行、结论同样适用于 `84c0387` 的 WP-I9 内容。
> **复审（2026-12-07 20:15，本文件在 master 重建）**：B1/B2 已由实现代理修复（代码/判据树 `738ecdb`；证据修复 `3248880`/`dd8feed`/`4c608cf`；master 合并 `aafe823`），B3–B10 逐条处置；复核明细见 §10。原版在 `task/WP-X1` 提交（`73decfb`/`1a1450f`），master 此前未含。**复审结论：可信（B1/B2 已修，附复核说明）**。

---

## 1. 判定

**可信（PASS；B1/B2 已修复并复核通过）**。

判据 `tet_mesh_converges_on_cantilever` 的三项实质主张——(a) 从内核 B-Rep 三角化生成网格、(b) 测试独立计算 Euler–Bernoulli 闭式解、(c) 嵌套细化上挠度单调收敛且最细级误差 <5%——经**独立复跑 + 从 raw JSON 复算每一级误差**全部成立；未发现伪造闭式解、挑级固定通过、或把 linear/常应变结果冒充 quadratic 判据结果的路径；越界改动为 0。最细级独立复算误差 **3.410495e-4**（判据 5%，另有 1% 实测门槛），与实现者报告一致；重新生成的 `convergence.json` 与仓库 blob **逐字节相同**。

原审查提出的 2 条【必修】已由实现代理修复并**复核通过**（详见 §10）：B1 的 13 个 raw 日志已全部入库（`.gitignore` 修为 `!docs/evidence/**/*.log`；`git ls-tree` 13 个、15 个被引用的 raw 文件 missing=0）；B2 的两条 mutation 已在干净提交树 `738ecdb` 上重采，日志头带 base-tree sha + 一行 diff + 命令 + exit，`proven_red.json`/`raw/README.md` 的 tree 已改为真实树。B3–B10 已逐条处置（§9、§10），**无剩余阻塞项**。

核心能力（库级 FEA + 判据）与证据链均为真，复审签「可信」。

---

## 2. 审查对象与基线

| 项 | 值 |
|---|---|
| 仓库 / 主工作树 | 初版审查：`G:\newcad`，HEAD = master `8609d58`（含 D-044/D-045）；复审：`G:\newcad\.worktrees\lead-master`，master HEAD `1550024`（含 `aafe823` WP-I9 evidence follow-up 合并） |
| WP-I9 合并 commit | `84c0387`（parents `9931347` master + `08da2b2` branch head；`git rev-list --parents -n1`）；复审跟进 commit `738ecdb`（B3/B5/B8 代码/测试）、`3248880`/`dd8feed`/`4c608cf`（B1/B2/B4/B6/B7/B10 证据/docs） |
| 分支 / 最终 tip | 初版审查时 `task/WP-I9` = `08da2b2`；复审时 `task/WP-I9` = `4c608cf`，WP-I9 代码/判据树 = `738ecdb`（其后仅证据/docs 提交） |
| 合并内容 | 26 files, **+7008 / −0**；新增 `crates/aether-fea/**`（16 个源/测试/示例文件 + `Cargo.toml`，5,468 行含示例与测试）+ 根 `Cargo.toml`（members + `[profile.dev.package.aether-fea]`）+ `Cargo.lock`（+10，只新增 aether-fea 包）+ 证据 5 个文件 |
| 计划行 | `docs/NEXT_ROUND_PLAN_V3.md:162`：B-Rep 网格 FEA（档 3），目标「网格生成 + 求解器」，判据 `tet_mesh_converges_on_cantilever`，前置 WP-K9，scope「新 crate」 |
| 判据测试 | `crates/aether-fea/tests/wp_i9_fea.rs:73::tet_mesh_converges_on_cantilever`（另有 31 个测试） |
| 证据 | `docs/evidence/waves/WP-I9/{REPORT.md,proven_red.json,gate_s_cases_draft.json,raw/*}`、`docs/evidence/gate_s/case_change_records/WP-I9.json` |
| 关键证据状态 | 复审已修复：`.gitignore:22` = `!docs/evidence/**/*.log`；`raw/` 下 16 个文件全部入库（13 个 `*.log` + README + convergence.json/csv）；REPORT/proven_red/README 引用的 15 个 raw 文件 **missing=0**，`git ls-tree -r --name-only HEAD | grep -c 'WP-I9/raw/.*\.log'` = **13** |

---

## 3. 逐条核对表（任务要求 → 证据 → 判定）

| # | 待核事项 | 证据位置 | 判定 |
|---|---|---|---|
| 1 | **判据真实性**：(a) 网格真的来自内核 B-Rep 三角化；(b) 测试独立算 `I=bh³/12`、`δ=PL³/(3EI)`；(c) 断言嵌套细化单调收敛且最细级 <5%，不是挑级/固定通过 | 测试 `wp_i9_fea.rs:74-77` 用 `HybridGeometryKernel::create_box → solid_mesh → TriMesh::from_tessellated_contract_default`；`:103-112` 独立算 oracle 并断言与报告的 I/δ 一致到 1e-12；`:79-96` 固定 4 个网格；`:154-203` 单调、误差逐级降、<5%/<1%；`:184-193` 逐级把「报告相对误差」与独立 oracle 复算值钉到 1e-12。raw 每级误差见 §4 | **pass** |
| 2 | **诚实性**：(a) REPORT 明写判据用 10 节点二次元、4 节点常应变元同网格偏刚；(b) 不存在 linear 冒充 quadratic 的路径；(c) 有测试钉住 linear 不得冒充；(d) 网格体积守恒/无负体积/边界贴合数字与 raw 一致 | REPORT §4.2（`REPORT.md:145-149`）与 §3.1/§3.2 明写；`benchmark.rs:325` 判据只调 `solve_linear_static_quadratic`，linear 只进独立的 `linear_tet_levels`；`wp_i9_fea.rs:369-409` 钉 `linear < 0.95×quad` 且 quad 误差 <1%；raw 与 JSON 逐项核对见 §4/§5 | **pass** |
| 3 | **proven_red**：base 缺失红、mutation A 假收敛、mutation B 伪造闭式解是否真实可复现 | base `ac54ed3` 确有 0 个 aether-fea 路径/成员（`git ls-tree`、`git show ac54ed3:Cargo.toml`）；mutation A 注入点 `benchmark.rs:309` 的 `MeshOptions::new(level…)`→`(0,8)`，重采日志 4 级挠度相同、panic 于 test 第 **160** 行单调性断言；mutation B 注入 `moment_of_inertia_mm4` 的 `/12→/3`，panic 于 test 第 **106** 行独立 oracle 断言；两日志均带 base-tree `738ecdb` + 一行 diff + 命令 + exit=101 | **pass**（B1/B2 已修复并复核） |
| 4 | **越界检查**：产品代码 0 改动；根 `Cargo.toml` 只 members+profile；`Cargo.lock` 只新 crate | `git diff --stat 9931347 84c0387` 只含 26 个新增/证据路径；`git diff … -- crates/aether-contracts crates/aether-kernel crates/aether-kernel-occt crates/aether-lang crates/aether-mcp crates/aether-app tools/` 为空；`Cargo.toml` diff 仅 `members` 一行 + profile 注释/`[profile.dev.package.aether-fea] opt-level = 2`；`Cargo.lock` diff 仅新增 aether-fea 包 | **pass** |
| 5 | **诚实边界**：REPORT 必须有 fixed/resolved/not_covered 三段；not_covered 6 项写清；`prism_split_conformity.log` 的 3-tet 不保形逻辑（T=32 vs E_int=40）抽查 | `REPORT.md:113-119`（fixed=2/resolved=3/not_covered=6）、`:151-160` 逐项；6 项与报告一致；`prism_split_conformity` 复跑输出 `2 32 40 16 false`、8-tet `conforming=true volume=1000.000000`；计数逻辑见 §5.4 | **pass**（B3 已修：prism.rs 模块文档已改为始终 8-tet 并写明原因） |
| 6 | **Gate-S 草案**：6 条只增用例是否符合冻结 schema（loader 对未知 expect key fail-closed）；声明 DRAFT/blocked_on 是否属实；case_change_record 是否一致 | `gate_s_cases_draft.json:4,13-37` 声明 DRAFT + 4 项 instrument 新增（1 工具 + 3 断言）；`model.py:1545-1576` 对未知 expect key **raise**；`model.py:1459-1464` judge 也 fail-closed；`grep` 确认产品/`tools/gate_s` 中无 `aether_fea_analyze`/`fea_*` 断言；`case_change_records/WP-I9.json` 6 个 id、expect、instrument 清单与草案一致，`no_existing_case_touched=true`，`git diff … -- tools/gate_s` 为空；D-044 明确本轮不追加产品接线 | **pass（按 DRAFT 声明；不可运行是已声明边界，不是隐瞒）** |
| 7 | **实测复跑**：`cargo test -p aether-fea`（32 passed）、`--test wp_i9_fea`、analytic 配置、fmt/clippy；记录命令与原文 | 见 §8：全部 exit 0；32 = 27 lib + 5 integration；`wp_i9_fea` 5 passed；解析 target 同样 32；fmt/clippy exit 0；convergence JSON blob 逐字节可复现 | **pass** |

---

## 4. 判据独立复算（不是抄报告）

Euler–Bernoulli oracle（由 `CantileverSpec` 的定义独立复算，非从报告回读）：
`I = b·h³/12 = 10·10³/12 = 833.333… mm⁴`，`δ = P·L³/(3·E·I) = 100·100³/(3·210000·833.333…) = 0.19047619047619047 mm`。`convergence.json` 里的 `moment_of_inertia_mm4 = 833.3333333333334`、`analytic_tip_deflection_mm = 0.19047619047619047`、`analytic_root_bending_stress_mpa = 60.0` 与之一致。

我用 Python 读取 `raw/convergence.json`，用**原始挠度与上面的 δ** 逐级重算误差（不读实现者的 `relative_error`）：

| 级 | (red, layers) | 二次节点/四面体/DOF | 端部挠度 mm（原始） | 报告误差 | 独立复算误差 | PCG 迭代 / 相对残差 |
|---|---|---|---|---|---|---|
| 0 | (0, 8) | 265 / 128 / 795 | 0.1874603714717081 | 1.583305e-2 | **1.583305e-2** | 821 / 9.890e-12 |
| 1 | (1, 16) | 1,721 / 1,024 / 5,163 | 0.18975179527196104 | 3.803075e-3 | **3.803075e-3** | 1,632 / 9.535e-12 |
| 2 | (2, 16) | 6,257 / 4,096 / 18,771 | 0.18988994258713907 | 3.077801e-3 | **3.077801e-3** | 3,445 / 9.498e-12 |
| 3 | (2, 32) | 12,433 / 8,192 / 37,299 | 0.1904112286582182 | 3.410495e-4 | **3.410495e-4** | 3,215 / 9.368e-12 |

- **单调性**：`0.187460… < 0.189751… < 0.189890… < 0.190411…` 严格递增；误差 `1.583305e-2 > 3.803075e-3 > 3.077801e-3 > 3.410495e-4` 严格下降；最细两级相对变化 `2.745201e-3`（<1%）。
- **门槛**：最细级独立误差 3.41e-4 < 0.05（判据）且 < 0.01（实测门槛）；5% 没有被放宽。
- **网格质量（同一 JSON）**：每级体积相对误差 7.3e-16 / 5.6e-15 / 4.7e-14 / 4.4e-14（最差 4.693e-14）；负/零体积 0/0；`is_conforming=true`；边界节点到曲面 0.0 mm；内部节点在实体外 0；最差最小归一化质量 0.04973、最差最小二面角 10.678°（均出现在 level 2；最细级 level 3 为 0.08763 / 18.43°）。
- **另一组网格（`acceptance_tests_nocapture.log`，见 §5.5 说明）**：40×20×15 盒 rel 1.546e-14、minq 0.0294、二面角 14.04°、边界距离 5.617e-15；L 形拉伸 rel 3.486e-14、64 个截面三角形、minq 0.0097、二面角 8.13°、边界距离 5.024e-15。与 REPORT §3.2 一致。
- **可复现性**：用任务书同参数 `cargo run -p aether-fea --example cantilever_convergence -- 0,8 1,16 2,16 2,32` 重生成的 JSON 与 `git show 84c0387:docs/evidence/waves/WP-I9/raw/convergence.json` **逐字节相同**（`cmp` exit 0）；CSV 仅 wall time 不同（8.658 s vs 本机 9.777 s），数据行逐字相同。
- **不挑级的旁证**：额外跑了一个 6 网格超集 `0,8 0,16 1,16 1,32 2,16 2,32`；`monotone=false` 的唯一来源是 (1,32)=0.190304 与 (2,16)=0.189890 两个**互不嵌套**的网格（一个轴向更细、一个截面更细）；判据用的 4 个网格是坐标-wise 单调的嵌套链（截面 0→1→2，层 8→16→32），没有删掉嵌套链上的任何一级。因此没有「挑级」证据；但 REPORT 的「4 级细化」措辞建议改为「4 个嵌套网格（3 级截面 red + 轴向层加密）」（B6）。

---

## 5. 诚实性核对

### 5.1 quadratic vs linear 的公开披露（关键）

- REPORT **明确写了**判据用 10 节点二次元（`REPORT.md:22`、`:54`、`:145-149`），并公开同网格 4 节点常应变元结果：`0.044953 / 0.096845 / 0.113120 / 0.150077 mm`，对应误差 76.4% / 49.2% / 40.6% / 21.2% **偏低**；报告原话是「这是线性四面体元的已知弯曲刚度问题，所以我们把判据落在二次四面体上……不是把线性元的结果冒充判据结果」。**没有藏起来**。
- **不存在 linear 冒充判据的路径**：`run_cantilever_benchmark` 的 `levels` 固定调用 `solve_linear_static_quadratic`（`benchmark.rs:325`）；linear 只在 `spec.measure_linear_tet_reference == true` 时填入**独立的** `linear_tet_levels`（`benchmark.rs:351-386`），判据测试用默认 spec（`benchmark.rs:130`，false）。若把判据路径换成 linear，最细级误差会变成 21.2% > 5%，`wp_i9_fea.rs:194-203` 会变红。
- **有测试钉住**：`constant_strain_tets_are_stiffer_than_quadratic_tets`（`wp_i9_fea.rs:369-409`）断言 `linear_tip < quad_tip * 0.95`，且 quadratic 相对闭式解 <1%；同一网格 linear 9.6845e-2 vs quadratic 1.8975e-1（49.2% vs 0.38%）与报告一致。
- 残余小缺口（B5，复审已修）：判据测试已显式断言 `report.element_type.contains("quadratic")`（`wp_i9_fea.rs:116`），与 Gate-S 草案的 `element_type_contains: "quadratic"` 对齐；数值门槛之外多了一层显式守卫（复跑 5 passed 确认不影响判据）。

### 5.2 数字与 raw 一致性

- §4 已逐项复算；`REPORT.md:62-74` 的收敛表、`:76-85` 的网格表、`:73` 的平衡/能量数字全部与 `raw/convergence.json` 和 `acceptance_tests_nocapture.log` 对得上（差 0）。
- 未发现「把 raw 里没有的数写进报告」或「报告挑一个更好看的级」；最细级即报告用的第 4 级，误差不是从更细级挑的。

### 5.3 not_covered 6 项

`REPORT.md:151-160` 逐项写清，且我核对了对应证据：

| # | 未覆盖项 | 核对结果 |
|---|---|---|
| 1 | 一般非棱柱/曲面 B-Rep 四面体化 | `curved_b_rep_is_refused_explicitly`（`wp_i9_fea.rs:344-363`）拒绝 faceted 球，错误信息逐轴给出实测投影面积；**不会静默套盒**。复跑原文见 §8 |
| 2 | 无自适应/局部加密/边界层 | `MeshOptions` 只有 `refinement_levels/layers/weld_tolerance`；代码无尺寸场；属实 |
| 3 | 仅线性小变形静力 | `fem` 只有 `solve_linear_static*`；无塑性/接触/屈曲/模态；属实 |
| 4 | 无产品通道 → Gate-S 草案 blocked | `grep` 产品 crate/`tools/gate_s` 无 `aether_fea_analyze`；草案 `status: DRAFT`、`blocked_on` 列明；D-044 明确本轮不接线；属实 |
| 5 | 曲面件网格是 faceting 网格、体积参考是 faceting 体积 | `tri_mesh.rs:1-7` 明确说明；faceted 圆柱按 n 边形棱柱接受（`prism.rs` 单测）；属实 |
| 6 | 常应变元应力精度差、不承诺峰值 | `REPORT.md:74` 明写最细级 55.83 MPa = 根部 E-B 60 MPa 的 0.93 倍且为形心读数；属实 |

### 5.4 `prism_split_conformity.log` 的 3-tet 不保形结论

复跑输出（与 `.worktrees/WP-I9/.../prism_split_conformity.log` 除首尾命令行/exit 行外逐行相同）：

```
0 2 1 4 true   (nodes=4)
1 8 8 8 true   (nodes=9)
2 32 40 16 false  (nodes=25)
3 128 176 32 false ...
8-tet two-prism pair: tets=16 conforming=true violations=0 volume_mm3=1000.000000
```

- level 2 截面 `T=32`、`E_interior=40`，满足边计数恒等式 `3T = 2E_int + E_boundary`（96 = 80 + 16）。
- 3-tet 棱柱剖分的一般保形条件（标准方案：每个三角形选一条“最后边”，内部边恰由两侧三角形之一选中）给出必要条件 `E_int ≤ T`；level 2 有 40 > 32，故**不存在**保形的 3-tet 棱柱剖分。该计数是必要条件、不是构造性枚举；REPORT 写「纯计数即证明」在“否定存在性”的意义上成立。B3 已把 `prism.rs` 模块注释改为「始终 8-tet 并写明 3-tet 被计数否决」（复审确认，见 §10）。
- 8-tet 中心点剖分对任意截面三角化保形（对角线只依赖共享节点 id），复跑 `conforming=true`、体积 1000 mm³ 精确；作为“用证据改建议做法”是成立的。

### 5.5 关于 raw 日志（B1，复审已修复）

初版审查时，`raw/README.md:7-23` 列出的 13 个 `*.log` 不在 `84c0387` 树里（被 `.gitignore:18` 的 `*.log` 忽略，且 `!docs/evidence/*.log` 只覆盖顶层）。复审在 master 上核实：Lead 把规则修为 `.gitignore:22` `!docs/evidence/**/*.log`，13 个日志全部入库；`git ls-tree -r --name-only HEAD -- docs/evidence/waves/WP-I9/raw/` = **16 个文件**（13 logs + README + convergence.json/csv），REPORT/proven_red/README 引用的 **15 个 raw 文件 missing=0**。`raw/README.md:25-33` 和 `REPORT.md:111` 已同步说明。

---

## 6. proven-red 核对

### 6.1 base 缺失红（真实，且如实标注为缺失红）

`git ls-tree ac54ed3 crates/aether-fea` 为空；`git show ac54ed3:Cargo.toml` 无 `aether-fea` 成员；`git cat-file -e ac54ed3:crates/aether-fea/tests/wp_i9_fea.rs` 报「not in ac54ed3」。日志 `proven_red_master.log`：`error: package ID specification 'aether-fea' did not match any packages`，`exit=101`。这是**能力缺失红**，REPORT/proven_red 如实这么写（`proven_red.json:26-34`），没有包装成行为红。**pass**。

### 6.2 mutation A（假收敛）

注入点：`benchmark.rs:309` 的 `MeshOptions::new(level.refinement_levels, level.layers)` → `MeshOptions::new(0, 8)`。重采日志显示 4 级 `tip_mm` 全为 `1.874603714717e-1`、`dofs` 全 795，随后 panic：

```
thread 'tet_mesh_converges_on_cantilever' panicked at crates\aether-fea\tests\wp_i9_fea.rs:160:5:
tip deflection is not monotonically increasing under refinement: [0.1874603714717081, …]
```

`wp_i9_fea.rs:160-164` 确为单调性断言（B5 加入 element_type 断言后由 153 顺延到 160）；逻辑上该 mutation 在最终树上必然红。**红结论 pass**（重采 provenance 见 §6.4）。

### 6.3 mutation B（伪造闭式解）

注入点：`benchmark.rs:135-137`（`moment_of_inertia_mm4`）的 `b·h³/12` → `/3`；日志 panic：

```
crates\aether-fea\tests\wp_i9_fea.rs:106:5:
the report's Euler-Bernoulli oracle 0.047619047619047616 disagrees with the independently computed 0.19047619047619047
```

`wp_i9_fea.rs:106-111` 确为独立 oracle 断言；`test` 的独立公式 `I = width·height³/12` 不读实现的 `moment_of_inertia`，所以伪造闭式解无法让 5% 判据通过。**红结论 pass**。

### 6.4 provenance（B2，复审已修复并复核）

- 初版问题：`proven_red.json` 的 `red_runs[*].tree` 与 `raw/README.md:25` 写 mutation 跑在 `d10cd45`，但 mutation B 依赖的独立 oracle 断言由 `88fb551` 才加入，且初版日志 panic 行号 106/153 与**当时**的 test 文件吻合（B5 前；B5 后单调性断言为 160），provenance 与日志内容矛盾。
- 复审核实（修复）：两条 mutation 已在干净提交树 **`738ecdb`** 上重采；每份日志头部记录 base-tree sha、临时一行 diff、命令与 exit code（mutation A panic 于 **160**、mutation B 于 **106**，均与当前 `wp_i9_fea.rs` 断言行号一致）；`proven_red.json` 的 `red_runs[*].tree` 已改为 `738ecdb… (clean committed tree)`，`raw/README.md:29-33` 同步说明；`proven_red.json.review_followups.B2` 记录 FIXED。
- 当前代码仍与 `738ecdb` 一致：`git diff --stat 738ecdb HEAD -- crates/aether-fea/ Cargo.toml Cargo.lock` 为空，故重采红对当前代码有效。**pass**。

---

## 7. 越界与工作区

- `git diff --stat 9931347 84c0387`：新增 26 文件 / +7008 行，全部为 `crates/aether-fea/**`（16 个源/测试/示例文件 + `Cargo.toml`）、根 `Cargo.toml`、`Cargo.lock` 与 5 个证据文件；**无任何既有产品/测试文件被修改或删除**。复审跟进 commit `738ecdb` 只改 `crates/aether-fea/{src/mesher/prism.rs, src/tet_mesh.rs, tests/wp_i9_fea.rs}`（B3/B5/B8），仍属新 crate 范围。
- `git diff --stat 9931347 84c0387 -- crates/aether-contracts crates/aether-kernel crates/aether-kernel-occt crates/aether-lang crates/aether-mcp crates/aether-app tools/`：**空**。产品代码 0 改动。
- 根 `Cargo.toml` diff：`members` 新增 `"crates/aether-fea"` 一行；`[profile.dev.package.aether-fea] opt-level = 2`（8 行注释 + profile 两行，注释明说是 codegen-only、不改断言/容差/算术）；无其它 feature/依赖变化。
- `Cargo.lock` diff：+10 行，只有 `[[package]] name = "aether-fea"` 及其依赖列表（`aether-contracts`, `aether-kernel`, `serde`, `serde_json`）。
- 产品通道：`grep -rn 'aether_fea\|aether-fea\|fea_convergence_report\|fea_mesh_report\|absent_fields' crates/aether-mcp crates/aether-app crates/aether-lang crates/aether-contracts tools/gate_s` 全空；与 REPORT §4.3-4 / D-044 的「无产品通道、Gate-S DRAFT」一致。
- 既有测试：`cargo test -p aether-fea -- --list | grep -c ': test$'` = **32**；无 `#[ignore]`；无既有断言改动（只有新 crate）。`git diff` 中不存在对其它 crate 测试的改动。
- 合并图备注（B4 已修）：初版审查后分支历史为 `c1c5d43`（merge master `95bfa6c`）→ `738ecdb` → `3248880` → `dd8feed` → `4c608cf`；master 以 `aafe823` 合并 WP-I9 follow-up。REPORT 头部已改为「末次合并 `c1c5d43` / 代码判据树 `738ecdb` / 分支最终 tip 以 `git log -1 task/WP-I9` 为准」，不再列陈旧 tip。

---

## 8. 实测复跑（本机，2026-12-07）

统一环境见开头；初版复跑日志在 `target/tmp/rev_i9_*.log`，当时主工作树在 `task/WP-X1`（`7d8a462`），WP-I9 内容与 `84c0387` 0 差异（见 §2 的 diff 检查）。**复审复跑在 master 的 `lead-master` worktree 上执行**，HEAD `1550024`；WP-I9 代码/判据树 `738ecdb`，`git diff --stat 738ecdb HEAD -- crates/aether-fea/ Cargo.toml Cargo.lock` 为空。

| # | 命令 | 结果原文摘要 | 判定 |
|---|---|---|---|
| R1 | `cargo test -j 1 -p aether-fea` | exit 0；lib `27 passed; 0 failed; 0 ignored`（0.32s）；integration `5 passed; 0 failed`（10.51s）；doc `0`；合计 **32 passed** | **pass** |
| R2 | `cargo test -j 1 -p aether-fea --test wp_i9_fea -- --nocapture --test-threads=1` | exit 0；`5 passed; 0 failed`（10.14s）；判据表与 §4 完全一致；`finest-vs-previous relative change: 2.745201e-3`；`max von Mises / Euler-Bernoulli root stress: 0.9305` | **pass** |
| R3 | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-fea --no-default-features` | exit 0；lib 27 + integration 5 = **32 passed**（9.54s） | **pass** |
| R4 | `cargo fmt --all -- --check` | exit 0，无输出 | **pass** |
| R5 | `cargo clippy -j 1 -p aether-fea --all-targets -- -D warnings` | exit 0，无 warning/error（7.67s） | **pass** |
| R6 | `cargo run -j 1 -q -p aether-fea --example cantilever_convergence -- 0,8 1,16 2,16 2,32` | exit 0；stdout JSON 与 `git show 84c0387:...convergence.json` **逐字节相同**（cmp=0）；CSV 仅 wall time 8.658→9.777 s 不同 | **pass** |
| R7 | `cargo run -j 1 -q -p aether-fea --example prism_split_conformity` | exit 0；level 2 `32 40 16 false`；8-tet `conforming=true volume=1000.000000` | **pass** |
| R8 | `cargo check -j 1 --workspace`（默认/产品构建） | exit 0（16.15 s）；有且仅有 1 行 `warning: aether-kernel-occt@0.1.0: ... NURBS bridge built against ...`（既有 build-script 提示，与 WP-I9 无关；B7 复审后 REPORT 已改为「无 compiler warning，仅既有 build-script 提示」） | **pass（附注）** |
| R9 | `cargo check -j 1 --workspace --no-default-features` | exit 0（12.40 s），0 warning | **pass** |
| R10 | `cargo test -j 1 -q -p aether-fea -- --list \| grep -c ': test$'` | **32** | **pass** |
| R11 | 额外 6 网格超集 `-- 0,8 0,16 1,16 1,32 2,16 2,32` | exit 0；`monotone=false` 来自互不嵌套的 (1,32)/(2,16) 对；判据嵌套链本身单调（见 §4） | **pass（旁证）** |

**复审复跑（master，`lead-master` worktree，HEAD `1550024`，2026-12-07 20:10 左右）**

| # | 命令 | 结果原文摘要 | 判定 |
|---|---|---|---|
| R12 | `cargo test -j 1 -p aether-fea` | exit 0；lib `27 passed; 0 failed; 0 ignored`（0.25s）；integration `5 passed; 0 failed`（**8.30s**）；doc `0`；合计 **32 passed** | **pass** |
| R13 | `cargo test -j 1 -p aether-fea --test wp_i9_fea -- --nocapture --test-threads=1` | exit 0；`5 passed; 0 failed`（**9.01s**）；判据表与 §4 完全一致；`finest-vs-previous 2.745201e-3`；stress ratio 0.9305；B5 的 `element_type contains quadratic` 断言通过 | **pass** |
| R14 | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-fea --no-default-features` | exit 0；lib 27（0.22s）+ integration 5（7.63s）= **32 passed** | **pass** |
| R15 | `cargo fmt --all -- --check` / `cargo clippy -j 1 -p aether-fea --all-targets -- -D warnings` | 均 exit 0；clippy 无 warning/error（7.06s） | **pass** |
| R16 | `cargo run -j 1 -q -p aether-fea --example cantilever_convergence -- 0,8 1,16 2,16 2,32` | exit 0；stdout JSON 与 `HEAD:docs/evidence/waves/WP-I9/raw/convergence.json` **逐字节相同**（cmp=0）；CSV 仅 wall time 10.516→7.643 s 不同 | **pass** |

补充：复跑时 `cargo test -p aether-fea` 的 `wp_i9_fea` 5 个测试耗时 10.14s，报告写 7.8–8.5s；属同机负载/缓存差异，不影响判据数值与结论。

---

## 9. 原阻塞项与建议的复审状态

### 原必修项（均已修复并复核通过）

- **B1【必修 → 已修复并复核】raw 证据日志已入库。**
  - 初版证据：`84c0387` 的 `raw/` 只有 README/convergence.json/csv；`raw/README.md:7-23` 列出的 13 个 `*.log` 被 `.gitignore:18` 的 `*.log` 忽略（`!docs/evidence/*.log` 只覆盖顶层），只存在于 `.worktrees/WP-I9/.../raw/`。
  - 修复：Lead commit `ef9a314` 把规则改为 `.gitignore:22` `!docs/evidence/**/*.log`；`dd8feed` 入库全部 13 个日志。复审 `git ls-tree -r --name-only HEAD -- docs/evidence/waves/WP-I9/raw/` = **16 个文件**，`git ls-tree -r --name-only HEAD \| grep -c 'WP-I9/raw/.*\.log'` = **13**；REPORT/proven_red/README 引用的 **15 个 raw 文件 missing=0**；`git check-ignore` 对这些日志为空。
  - 复核：`raw/README.md:25-33` 与 `REPORT.md:111` 已说明入库状态；日志内容与初版在 WP-I9 worktree 读到的逐行一致；`convergence.json` 与重生成结果逐字节相同（§8 R16）。**pass**。

- **B2【必修 → 已修复（重采）并复核】mutation provenance 已改正。**
  - 初版证据：`proven_red.json` 的 `red_runs[*].tree` 与 `raw/README.md:25` 写 `d10cd45`；但独立 oracle 断言由 `88fb551` 加入，`d10cd45` 上无该断言、line 106 不是 oracle；初版 panic 行号 106/153 指向**当时**的 test 文件（B5 前；B5 后为 160/106）。
  - 修复：`3248880` 在干净提交树 `738ecdb` 上重采两条 mutation；每份日志头部记录 base-tree sha、临时一行 diff、命令、exit code（见 §10）；`proven_red.json` 的 `red_runs[*].tree`/`suite_results` 改为 `738ecdb`；`raw/README.md:29-33` 说明重采过程。
  - 复核：重采日志 mutation A panic 于 `wp_i9_fea.rs:160:5`、mutation B 于 `:106:5`，与当前 test 断言行号一致；`git diff --stat 738ecdb HEAD -- crates/aether-fea/ Cargo.toml Cargo.lock` 为空（重采红对当前代码有效）；`proven_red.json.review_followups.B2` = FIXED。**pass**。

### 原建议项（B3–B10，均已处置并复核）

- **B3（已修，复审确认）** `crates/aether-fea/src/mesher/prism.rs:15-22` 的模块文档已删掉「3-tet when 2-colourable」，改为「**every** prism → eight tets」并写明 3-tet 被 `T=32 < E_int=40` 计数否决（`git show 738ecdb -- .../prism.rs`）；实现始终 `tets_per_prism = 8`。
- **B4（已修，复审确认）** `REPORT.md:4` 已改为「末次合并 `c1c5d43`（merge master `95bfa6c`）；代码/判据树 `738ecdb`；其后仅证据补录；最终 tip 以 `git log -1 task/WP-I9` 为准」，并补全历史 merge 链。
- **B5（已修，复审确认）** 判据测试已显式断言 `report.element_type.contains("quadratic")`（`wp_i9_fea.rs:113-119`）；复跑 5 passed，说明未改变判据结果。
- **B6（已修，复审确认）** `REPORT.md:54,181` 已把「4 级细化」改为「4 个嵌套网格（截面 red 0/1/2 + 第 4 级轴向层加密）」；§3.1 表未变。
- **B7（已修，复审确认）** `REPORT.md:96` 与 `raw/README.md:19` 已改为「无 compiler warning；仅 1 行既有 build-script 提示（aether-kernel-occt NURBS bridge）」，与 `raw/workspace_check_default.log:3` 一致。
- **B8（已标注，复审确认）** `tet_mesh.rs:320-326` 的 `negative_tet_count` 文档已写明是**归一化后普查**（`from_raw` 重排后恒 0）；`REPORT.md:86` 说明实质不变量是 `zero_tet_count`/`is_conforming`/体积守恒。
- **B9（接受为 DRAFT 边界，复审确认）** Gate-S 6 条只增用例仍为 DRAFT/blocked_on（无 `aether_fea_analyze` 产品入口；D-044 本轮不接线），草案与 `case_change_record` 均声明；这是已声明边界，不是隐瞒。
- **B10（已修，复审确认）** `REPORT.md:166` 已改为「四个悬臂网格中最差为 level 2 的 0.0497/10.68°；最细 level 3 为 0.0876/18.43°」，与 `raw/convergence.json` 一致；§3.2 的 `≥` 表述不变。

### 复审后仅剩的非阻塞文字小项（不影响「可信」）

1. `crates/aether-fea/src/mesher/prism.rs` 的新模块注释末尾 `... conforms for *any* triangulation;)` 多了一个 `;`（B3 修复时带入的 doc-comment typo；不影响编译、测试、判据）。
2. `raw/README.md:3` 说「first line of each log is the command」，但两条重采 mutation 日志首行是 `# base tree: 738ecdb…`（命令行在第 ~19 行）。建议改为「log header records base tree + diff + command」；不影响证据真实性（命令/exit 均在日志内）。

这两条建议在后续 docs 清理时顺手修即可，**不阻塞**「可信」。

---

## 10. 复审记录（B1/B2 复核与 B3–B10 核实）

**复审基线**：`G:\newcad\.worktrees\lead-master`（master），复审时 HEAD `1550024`（含 `aafe823` merge WP-I9 evidence follow-up）；WP-I9 代码/判据树 `738ecdb`，`task/WP-I9` tip `4c608cf`。`git diff --stat 738ecdb HEAD -- crates/aether-fea/ Cargo.toml Cargo.lock` 为空，故 `738ecdb` 上重采的红与当前代码对应。

| 项 | 命令/证据 | 结果 |
|---|---|---|
| B1 日志入库 | `git ls-tree -r --name-only HEAD -- docs/evidence/waves/WP-I9/raw/`；`git ls-tree -r --name-only HEAD \| grep -c 'WP-I9/raw/.*\.log'` | **16 个文件**，其中 **13 个 `*.log`**；`git check-ignore` 为空；`.gitignore:22` = `!docs/evidence/**/*.log` |
| B1 引用完整性 | Python 抽取 `REPORT.md`/`proven_red.json`/`raw/README.md` 中 `raw/*.log|json|csv` 引用并与 `git ls-tree` 比对 | **15 个引用，missing=0** |
| B2 provenance | `head` 两条 `raw/proven_red_mutation_*.log` | 均有 `# base tree: 738ecdb…` + 一行 mutation diff + `$ cargo test …` + `exit=101` |
| B2 行号 | 当前 test 文件 + 重采日志 | A: `wp_i9_fea.rs:160:5`（单调性）；B: `:106:5`（独立 oracle）——与日志 panic 完全一致 |
| B2 树一致性 | `git diff --stat 738ecdb HEAD -- crates/aether-fea/ Cargo.toml Cargo.lock` | 空 |
| B3–B10 | `git show 738ecdb` / `3248880` / `dd8feed` / `4c608cf` + REPORT/README | 逐项已处置（§9） |
| 复跑 | §8 R12–R16 | 全部 exit 0；默认/解析各 **32 passed**；`wp_i9_fea` 5 passed；fmt/clippy 0；JSON 与 `HEAD` blob 逐字节相同；判据数字与初版一致 |

**复核结论**：B1/B2 的修复真实、可验证且不改变能力结论；B3–B10 处置到位；仅 §9 末尾有 2 条不影响结论的纯文档小项。原「有条件可信」的签署条件已满足。

---

## 11. 结论

**可信（PASS；B1/B2 已修复并复核通过）**。

理由：

1. **判据为真**：`tet_mesh_converges_on_cantilever` 从内核 B-Rep 三角化起，用测试内独立计算的 Euler–Bernoulli 闭式解（`I=bh³/12`、`δ=PL³/(3EI)=0.19047619047619047`）对照 4 个嵌套网格；独立复算每级误差为 1.583305e-2 / 3.803075e-3 / 3.077801e-3 / **3.410495e-4**，严格单调收敛，最细级远低于 5%（另有 1% 门槛）；重新生成的 convergence JSON 与入库 blob 逐字节相同。没有挑级/固定通过/伪造 oracle 的证据。
2. **诚实性成立**：判据所用 10 节点二次四面体与 4 节点常应变元的差距在 REPORT §4.2 明确公开（0.09685 vs 0.18975 同网格），linear 结果只进独立的证据表、不能冒充判据；`constant_strain_tets_are_stiffer_than_quadratic_tets`、显式 `element_type contains "quadratic"` 断言（B5 已补）与 5% 数值门槛共同堵住冒充路径。网格体积/无负零/保形/边界贴合数字与 raw 一致；not_covered 6 项写清且与代码状态一致。
3. **越界为 0**：只新增 `crates/aether-fea` + 根 Cargo members/profile + Cargo.lock 新包 + 证据；产品代码、既有测试、契约、MCP/app、`tools/gate_s/**` 全无改动。Gate-S 6 条只增用例按 DRAFT/blocked 声明，loader 对未知 expect key fail-closed 已核实，case_change_record 与草案一致。
4. **证据链完整（复审后）**：13 个 raw 日志已入库；proven-red 两条 mutation 在干净树 `738ecdb` 上重采并带 provenance；B3–B10 已逐条处置。**无剩余阻塞项**；只余 §9 末尾 2 条纯文档 typo/措辞（`prism.rs` 注释多一个 `;`、`raw/README.md` 对 mutation 日志首行的描述），不影响能力、判据或证据真实性。
