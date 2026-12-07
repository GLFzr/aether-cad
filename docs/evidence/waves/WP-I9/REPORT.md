# WP-I9 报告 — B-Rep 网格 FEA（档 3）

> **WP**: WP-I9（`docs/NEXT_ROUND_PLAN_V3.md` §4.5：目标「网格生成 + 求解器」，完成判据 `tet_mesh_converges_on_cantilever`，前置 WP-K9，scope「新 crate」）。
> **分支**: `task/WP-I9`。**base**: `ac54ed3`（master 分支点）。**实现提交**: `72ef23d`、`8d869a0`、`d10cd45`、`88fb551`（review 跟进 `738ecdb`）。**末次合并**: `c1c5d43`（merge master `95bfa6c`，含 Lead 的 `.gitignore` 证据日志修复 + WP-K9 容差体系；无冲突）；历史合并 `9060c49`(master `167f7b1`)→`09f738b`(master `243043d`)→`e9a3b90`(master `152298d`)→`08da2b2`(master `9931347`)。**代码/判据树**: `738ecdb`；其后只有证据补录提交（review B1/B2：raw 日志入库 + mutation provenance 重采，**无代码/判据改动**），分支最终 tip 以 `git log -1 task/WP-I9` 为准。
> **worktree**: `G:\newcad\.worktrees\WP-I9`｜**私有 target**: `G:/newcad/target/WP-I9`｜cargo 一律 `-j 1`（clippy `-j 2`）。
> **一句话结论**：判据测试 `tet_mesh_converges_on_cantilever` **通过**——4 个嵌套网格端部挠度单调收敛，最细级相对 Euler–Bernoulli 闭式解误差 **3.410e-4（0.034%）**，四面体体积和与实体体积相对误差最差 **4.7e-14**；两构建编译绿、本 crate 32 测试全绿；证据包（proven-red 3 条真红、Gate-S 草案 6 条、case_change_record、raw 日志、收敛 JSON/CSV）齐全。不覆盖项逐条列在 §4.3，没有拿"拒绝"充"修好"。

---

## 1. 目标与范围

**目标**：把 B-Rep/三角化结果变成可求解的四面体网格，并给出一个**诚实可验证**的线性弹性 FEA 求解器，用悬臂梁判据证明网格与求解器一起收敛。

**本轮实际交付（新增 crate `crates/aether-fea`，约 4.9k 行）**：

| 模块 | 内容 |
|---|---|
| `tri_mesh` | 把内核 `TessellatedSolidContract`（`f32`、按三角形重复顶点的三角汤）焊接为共享顶点网格；强制「每条无向边恰好被两个三角形反向使用一次 + 有向外法向（有向体积 > 0）」的闭 2-流形不变式；提供有向体积/面积/bbox/点到曲面距离/广义绕数（winding number）、点是否在实体内 |
| `tet_mesh` | 线性四面体网格：正体积归一化、体积和、**归一化单元质量 `6√2·V/L_max³`**、最小/最大二面角、边界三角形普查、**一致性检查**（内部面被两个单元反向共享、边界自身闭合、无重复面/悬挂边）、边界节点到输入曲面最大距离 |
| `mesher` | **棱柱式**四面体网格生成：对三个主轴做「两平面帽 + 侧面投影为线段」判定（帽面积相等、帽面积 = 体积/长度、侧面投影必须落在截面边界边上且每条边界边恰好 2 个侧面三角形），拒绝非棱柱体并给出逐轴实测理由；帽三角化直接取自 B-Rep 面，均匀 red 细分（面积守恒）；沿轴分层；每三棱柱用**中心点八四面体剖分**（对任意三角化都保形）；报告体积守恒、边界节点贴合、内部节点在实体内、一致性、质量 |
| `fem` | 4 节点常应变四面体（B 矩阵、D 矩阵、单元刚度、应力）；**块 CSR 稀疏组装**（每节点一个 3×3 稠密块，对称只存一次）；Dirichlet 平面（整节点 3 分量固定）；节点力 + 平面面力一致化载荷（三角形 `t·A/3`）；**Jacobi 预条件共轭梯度**（投影消除约束、对自由子空间 SPD；不收敛 → 显式 `SolverNotConverged`，不返回未收敛位移）；支反力/自由节点平衡残差/应变能/单元 von Mises 应力 |
| `fem::quadratic` | **10 节点二次四面体（C3D10 类）**：直边几何（中节点在边中点，等参映射退化为线性、Jacobian 常数）、4 点 Gauss 积分、二次面力一致化载荷（角点 0，每条边中节点 `t·A/3`）、形心应力；这是**判据所用的单元**（见 §2 与 §4.2 的诚实说明：4 节点常应变元在弯曲中明显偏刚） |
| `benchmark` | 悬臂梁收敛基准：从网格 + 材料 + 端面载荷求端面平均挠度，逐级记录自由度/挠度/相对误差/迭代数/体积守恒/质量/平衡；报告可 serde 序列化；`examples/cantilever_convergence.rs` 生成证据 JSON/CSV |

**范围外（本 WP 未做，见 §4.3）**：一般非棱柱体（球/锥/自由曲面）的四面体化；产品通道（HTTP/MCP）；非线性/接触/屈曲/模态；自适应细分；只保证线性小变形、均匀网格。

---

## 2. 实现要点（逐条对应 §4.5 的动作）

### 2.1 动作 1：网格生成

- **输入是内核交付的三角化**（不是精确解析面）：`TriMesh::from_tessellated_contract` 用 1e-6 mm 容差焊接内核 `f32` 重复顶点（解析 B-Rep 面按三角形重复顶点输出，盒件 36 条顶点记录焊成 8 个角点，单测钉住），随后 `validate_closed_and_oriented` 强制闭/定向不变式。
- **形状族判定是"可失败的实测"而不是假设**：对 X/Y/Z 三个轴分别分类三角形（帽=平面且投影面积非零；侧面=投影面积为 0）。候选轴必须同时满足：恰好 2 个帽平面、每个顶点在某一帽平面上、每个侧面三角形 2+1 顶点分布、两帽投影面积相对差 ≤1e-6、帽面积与 `体积/长度` 相对差 ≤1e-6、每个侧面三角形投影落在截面**边界**边上且每条边界边恰好 2 个侧面三角形。任一不满足即拒绝并汇总**逐轴诊断**（真实球面被拒时给出三轴各自的实测投影面积）。
- **截面三角化来自 B-Rep 帽面本身**（盒件即 2 个三角形），再做 `refinement_levels` 次均匀 red 细分（每三角→4，面积在 1e-9 内守恒，内部单测覆盖）；层间节点由 `axis.embed` 生成。
- **棱柱→四面体：中心点八四面体剖分**（每棱柱 2 个帽三角 + 3 个矩形×2 = 8 个边界面三角形，各与棱柱中心连成一个四面体）。体积精确（每棱柱体积 = Σ8 个金字塔）、跨棱柱边界三角形**逐节点相同**、矩形对角线规则只依赖两个共享截面节点 id，因此**对任意截面三角化保形**。
  - **为什么没用题目建议的"每三棱柱 3 个四面体"**（证据：`raw/prism_split_conformity.log`）：3-tet 剖分要跨棱柱保形，必须让每个三角形给自己选一条"最后边"（它在其局部顶点顺序里决定该棱柱在两条矩形上的对角线），且**每条内部边恰好被它两侧三角形中的一个选中**——这是一个匹配条件，不是随便剖就能满足。对两个共享一个侧面矩形的简单棱柱，实测可以**碰巧**匹配（`conforming=true`）；但本 mesher 实际使用的 red 细分截面对 level≥2 已经不满足必要条件：level 2 的截面 `T=32` 个三角形、`E_interior=40` 条内部边，而每个三角形只有一条"最后边"，最多只能覆盖 32 条内部边 → **该截面上不存在保形的 3-tet 棱柱剖分**（纯计数即证明，无需搜索；level 0/1 则 `E_int ≤ T` 可行）。因为判据的 4 级网格同时用到 level 2，统一改用**对任意三角化都保形**的 8-tet 中心剖分；实测 8-tet 同一对棱柱 `conforming=true`、体积 1000 mm³ 精确，整网体积守恒至 1e-14。这是**用证据改掉建议做法**，不是降级。
- **诚实报告的网格量**：`PrismMeshReport` 带体积/参考体积/相对误差、一致性、负/零体积数、边界节点到输入曲面最大距离（本 WP 全部网格 ≈0 或 ≤1e-14）、内部节点数/落在实体外的内部节点数、质量分布。

### 2.2 动作 2：线性四面体 FEM

- **常应变四面体**：`∇N` 由 J⁻¹ 得到，`K_e = V·BᵀDB`（12×12），应力 `σ=DBu`；单元/材料/整体刚度均有独立单测（仿射位移下内部节点残差 <1e-9·尺度 = patch test；单轴应变得 `σxx=D00·εxx`，单轴应力得 `σxx=E·εxx`）。
- **组装**：节点邻接表 → 每行按邻居存 3×3 块（对称、只存上三角位置的全块；`nnz = 9×块数`，判据最细级 2,954,025 个标量非零）。组装时用单元块的局部索引散入邻接块，任何节点对缺失都显式报错（非保形网格无法组装）。
- **约束/载荷**：Dirichlet 平面选节点（整节点 3 分量清零）；面力只施加在**落在平面上的边界三角形**上，三角形 `t·A/3` 分配到节点，总载荷 = `t·A`（单测断言 1 kN 精确）；平面若一个边界面都选不到 → 显式 `InvalidInput`（"matched no boundary face"）；无约束 → `SingularSystem`（说明 3 平移 3 旋转）。
- **求解**：投影到自由子空间做 Jacobi-PCG（`||r||/||f|| ≤ 1e-11`，最大 20,000 次）；`pᵀAp ≤ 0`、对角线非正、或达不到容差都显式报错，不返回未收敛场。恢复整场后计算 `K·u−f`：固定节点得到支反力、自由节点得到平衡残差、`½uᵀKu` 得到应变能。
- **二次四面体（判据所用）**：见 §4.2 的实测理由。实现：边中点节点共享、`∇N_i` 由 `dN/dL` 与线性梯度合成、4 点 Gauss（权重 `V/4`）、形心应力；二次 patch test/轴向杆单测通过。

### 2.3 动作 3：判据测试 `tet_mesh_converges_on_cantilever`

`crates/aether-fea/tests/wp_i9_fea.rs::tet_mesh_converges_on_cantilever`：

- 悬臂：`L=100 mm`、`b=h=10 mm`、`E=210 GPa`、`ν=0.3`、端面均布面力合力 `P=100 N`，`x=0` 面全固定；全部几何来自内核 `create_box` 的 **B-Rep 三角化**（判据测试里不手搓盒子）。
- **闭式解由测试独立计算**：`I = b·h³/12 = 833.3333… mm⁴`、`δ = P·L³/(3EI) = 0.19047619047619047 mm`；断言报告里的 `analytic_tip_deflection_mm` 与独立值一致到 1e-12，并逐级断言「报告的相对误差 == 独立计算的相对误差」（伪造闭式解会被抓住，见 §3 mutation B）。
- 断言：(i) 端部挠度随**4 个嵌套网格**（截面 red 0/1/2 级 + 第 4 级轴向层加密；不是 4 级截面细化）**严格单调递增**；(ii) 相对误差逐级**严格下降**；(iii) 最细级误差 < 5%（判据）且 < 1%（实测可信门槛）；(iv) 自由度逐级严格增大；(v) 最细两级相对变化 < 1%（网格无关性证据）；(vi) 每级体积守恒 < 1e-9、无负/零体积、保形、边界节点贴合 < 1e-6 mm、内部节点全在实体内；(vii) 载荷精确 `+100 N`、支反力 `−100 N`（相对 1e-6）、平衡残差 < 1e-6；(viii) 应力有限且比值合理（只作证据，不作精度承诺）。

---

## 3. 证据（命令 + 输出 + 数字）

### 3.1 判据收敛表（实测，raw/convergence.json + raw/acceptance_tests_nocapture.log）

Euler–Bernoulli 闭式解：`I=833.333333 mm⁴`，`δ_EB = 0.19047619047619047 mm`（= P·L³/(3EI)，测试独立计算）。

| 级 | (red, 层) | 角点/二次节点 | 四面体 | 自由度 | 矩阵非零 | 端部挠度 mm | 相对误差 | PCG 迭代 | 相对残差 | 最大 von Mises MPa |
|---|---|---|---|---|---|---|---|---|---|---|
| 0 | (0,8) | 52 / 265 | 128 | 795 | 52,119 | 0.1874603714717081 | 1.583305e-2 | 821 | 9.89e-12 | 45.238919 |
| 1 | (1,16) | 281 / 1,721 | 1,024 | 5,163 | 384,417 | 0.18975179527196104 | 3.803075e-3 | 1,632 | 9.53e-12 | 52.165109 |
| 2 | (2,16) | 937 / 6,257 | 4,096 | 18,771 | 1,480,617 | 0.18988994258713907 | 3.077801e-3 | 3,445 | 9.50e-12 | 54.615522 |
| 3 | (2,32) | 1,849 / 12,433 | 8,192 | 37,299 | 2,954,025 | **0.1904112286582182** | **3.410495e-4** | 3,215 | 9.37e-12 | 55.828384 |

- 单调性：`0.187460… < 0.189751… < 0.189889… < 0.190411…` **严格递增**；相对误差 `1.58e-2 → 3.80e-3 → 3.08e-3 → 3.41e-4` **严格下降**。
- 网格无关性：最细两级相对变化 `2.745e-3`（<1%）；最细级误差 0.034% 远低于 5% 判据。
- 平衡/守恒：各级 `|reaction+applied|/|applied|` = 2.68e-11 / 2.25e-11 / 3.61e-10 / 2.06e-10；自由节点最大平衡残差 ≤ 8.2e-9 N；应变能 9.37/9.49/9.49/9.52 N·mm（随细化上升，与挠度增大一致）。
- 应力只作如实披露：最细级最大 von Mises 55.83 MPa = Euler–Bernoulli 根部弯曲应力 60 MPa 的 0.93 倍（**形心常应力读数，不是峰值应力**；见 §4.2 边界）。

### 3.2 网格质量（体积守恒 / 无负体积 / 边界节点在实体上）

| 网格 | 参考体积（内核闭式） | 四面体体积和 | 相对误差 | 负/零体积 | 保形 | 边界节点到曲面 | 最小归一化质量 / 最小二面角 |
|---|---|---|---|---|---|---|---|
| 悬臂 L0–L3（每级） | 10,000.000000000 | 10,000.000000000 | 7.3e-16 / 5.6e-15 / 4.7e-14 / 4.4e-14 | 0 / 0 | true | **0.0 mm** | ≥0.0497 / ≥10.68° |
| 40×20×15 盒（red=1, 24 层） | 12,000.000000000 | 12,000.000000000 | **1.546e-14** | 0 / 0 | true | **5.617e-15 mm** | 0.0294 / 14.04° |
| L 形拉伸（600 mm²×20 mm，red=2, 24 层） | 12,000.000000000 | 12,000.000000000 | **3.486e-14** | 0 / 0 | true | **5.024e-15 mm** | 0.0097 / 8.13° |

- 悬臂 4 级内部节点全部在实体内（`interior_nodes_outside_solid=0`）；L 形件 64 个截面三角形，边界面积普查 = 内核表面积到 1e-9（盒件 3400.000000 mm²）。
- 边界面积/边界节点普查也作为"边界顶点落在实体上"的独立证据（`max_boundary_node_surface_distance_mm` 由 `TriMesh::distance_to_surface_mm` 直接测量）。
- 口径说明（评审 B8）：`negative_tet_count` 是**归一化后的**普查——`TetMesh::from_raw` 会把内旋四面体按线性元惯例重排为正，因此该计数恒为 0；"无负/零体积"的实质不变量是 `zero_tet_count`、`is_conforming` 与体积守恒（三者都是对生成结果的真实测量，不是构造器保证的同义反复）。

### 3.3 判据测试与两构建

| 命令 | 结果 | 日志 |
|---|---|---|
| `cargo test -j 1 -p aether-fea --test wp_i9_fea -- --nocapture --test-threads=1` | **5 passed / 0 failed**（7.8–8.5 s），含判据测试 | `raw/acceptance_tests_nocapture.log` |
| `cargo test -j 1 -p aether-fea` | **32 passed / 0 failed / 0 ignored**（27 lib + 5 integration） | `raw/test_default.log` |
| `cargo test -j 1 -p aether-fea --no-default-features` | **32 passed / 0 failed** | `raw/test_analytic.log` |
| `cargo test -j 1 -p aether-fea -- --list \| grep -c ': test$'` | 32（新测试普查） | `raw/test_census.log` |
| `cargo check -j 1 --workspace`（**默认产品构建，aether-app 默认含 occt**） | exit 0；**无 compiler warning**（仅 1 行既有 build-script 提示 `aether-kernel-occt: NURBS bridge built against OCCT … SDK headers`，与 WP-I9 无关），新增 workspace 成员不破坏默认构建 | `raw/workspace_check_default.log` |
| `cargo check -j 1 --workspace --no-default-features`（解析构建） | exit 0（FEA crate 不链接 OCCT） | `raw/workspace_check_analytic.log` |
| `cargo fmt --all -- --check` | exit 0 | `raw/fmt_check.log` |
| `cargo clippy -j 2 -p aether-fea --all-targets -- -D warnings` | exit 0 | `raw/clippy_fea.log` |

补充：`cargo run -p aether-fea --example cantilever_convergence -- 0,8 1,16 2,16 2,32` 输出纯 JSON（`raw/convergence.json`，21.6 kB）与 CSV（`raw/convergence.csv`，含 quadratic 与同一网格 linear 两张表），供独立复核；`raw/convergence_run.log` 记录命令与 exit=0。棱柱剖分选择的实测证据：`cargo run -p aether-fea --example prism_split_conformity`（`raw/prism_split_conformity.log`：3-tet 简单对碰巧保形；level 2 截面 T=32 < E_int=40 使保形 3-tet 不存在；8-tet 同对保形且体积精确）。

### 3.4 proven-red（3 条真红，详见 `proven_red.json` 与 `raw/proven_red_*.log`）

| # | 协议 | 命令 | 红的表现 |
|---|---|---|---|
| 1 | **基线缺失红**：在 base `ac54ed3` 的独立 red worktree 上跑判据 | `cargo test -j 1 -p aether-fea --test wp_i9_fea tet_mesh_converges_on_cantilever` | exit 101：`error: package ID specification aether-fea did not match any packages` —— 能力不存在，如实记为"缺失红"，不包装成行为红 |
| 2 | **mutation A（假收敛）**：让 benchmark 忽略每级参数、永远用 (0,8) 的网格 | 同上 | exit 101：`tip deflection is not monotonically increasing under refinement: [0.1874603714717081, …]`（4 级完全相同）→ 单调性断言抓住"不收敛却报收敛" |
| 3 | **mutation B（伪造闭式解）**：把报告里的 `I=b·h³/12` 改成 `/3` | 同上 | exit 101：`the report's Euler-Bernoulli oracle 0.047619… disagrees with the independently computed 0.190476…` → 测试独立算的闭式解抓住伪造 |

评审 B2 修复后，两条 mutation 均在**干净提交树 `738ecdb`** 上**重采**：每份日志头部记录 base-tree sha、临时一行 diff、命令与 exit code（mutation A 在最终测试文件第 160 行单调性断言处 panic；mutation B 在第 106 行独立 oracle 断言处 panic），随后 `git checkout -- crates/aether-fea/src/benchmark.rs` 复原并在同一棵树上复跑绿（`raw/test_default.log`）。评审 B1 修复后，`raw/` 下全部 13 个 `*.log` 已入库（合并 Lead 的 `!docs/evidence/**/*.log` .gitignore 修复后 `git add`；`git ls-tree -r --name-only HEAD | grep WP-I9/raw/` 可见）。

### 3.5 报数（V3 §1 口径，三个数必须同时出现）

| 指标 | 值 | 说明 |
|---|---|---|
| **fixed** | **2** | 两条能力真做出来并被判据覆盖：①B-Rep 三角化 → 保形四面体网格（体积守恒最差 4.7e-14，无负/零体积，边界节点贴合 ≤1e-14 mm）；②线性/二次四面体 FEA（组装+PCG+约束/载荷+应力），悬臂判据最细级误差 3.410e-4（<5% 判据、<1% 实测门槛）。 |
| **resolved** | **3** | 上两条 + 判据 `tet_mesh_converges_on_cantilever`（3 级以上细化单调收敛 + 独立闭式解 + 逐级严格下降），全部"真做出来"而非用拒绝顶替。 |
| **not_covered** | **6 项** | 见 §4.3：①非棱柱/曲面 B-Rep 四面体化（显式拒绝，带实测理由）；②无自适应细分（仅均匀 red 细分+分层）；③仅线性小变形（无塑性/接触/屈曲/模态/动力）；④无产品通道（HTTP/MCP，Gate-S 用例只能草案）；⑤曲面件的网格是"faceting 的网格"，体积参考为 faceting 体积而非解析体积；⑥常应变元应力精度差（只报形心读数，不承诺峰值应力）。 |

### 3.6 独立审查跟进（`docs/evidence/waves/WP-I9/REVIEW.md`，"有条件可信"）

| 审查项 | 处置（本次） |
|---|---|
| **B1【必修】raw 日志未入库** | **已修**：merge master 取得 Lead 的 `!docs/evidence/**/*.log` 修复，`raw/` 下 13 个 `*.log` 全部入库（README/JSON/CSV 一并），`git ls-tree -r --name-only HEAD \| grep WP-I9/raw/` = 16 个文件 |
| **B2【必修】mutation provenance 错误** | **已修（重采）**：两条 mutation 在干净提交树 `738ecdb` 上重跑，日志头部自带 base-tree sha + 一行 diff + 命令 + exit code；`proven_red.json`/`raw/README.md` 已改到真实树 |
| B3 陈旧 3-tet 注释 | 已改（`prism.rs` 模块文档写明始终 8-tet 及 3-tet 被否的计数证据） |
| B4 合并 provenance 陈旧 | 已改（本文件头部：末次合并 `c1c5d43`=master `95bfa6c`；代码/判据树 `738ecdb`） |
| B5 未显式断言 quadratic | 已加（判据测试显式断言 `report.element_type` 含 `quadratic`） |
| B6「4 级细化」措辞 | 已改（"4 个嵌套网格：截面 red 0/1/2 + 第 4 级轴向层加密"） |
| B7 workspace "0 warning" 措辞 | 已改（无 compiler warning；仅 1 行既有 build-script 提示；解析构建 0 warning） |
| B8 negative_tet_count 同义反复 | 已标注口径（归一化后普查；实质不变量为 zero_tet_count/is_conforming/体积守恒） |
| B9 Gate-S 用例 proven_red 文字说明 | 接受为 DRAFT 边界（无产品入口；D-044 本轮不接线），草案/记录均标明 blocked_on |
| B10 §4.4 最细级/最差级数字混淆 | 已改（最差为 level 2 的 0.0497/10.68°；最细 level 3 为 0.0876/18.43°） |

---

## 4. 诚实边界（fixed / resolved / not_covered、风险、需要 Lead 决策）

### 4.1 fixed（真做出来、有判据证据）

1. **B-Rep → 四面体网格**：对棱柱族（盒/任意多边形拉伸/faceted 圆柱）给出保形、体积守恒网格；非棱柱用逐轴实测理由显式拒绝。证据：§3.1–3.2 三张表 + 两个 cargo 测试。
2. **线性弹性 FEA**：常应变元 + 二次元、块 CSR 组装、Dirichlet/节点力/面力、Jacobi-PCG、支反力/平衡残差/应变能/形心 von Mises。证据：patch test/单轴 Hooke/轴向杆/线性响应/patch test(二次) 等单测 + 判据测试的平衡与残差数字。

### 4.2 resolved（判据已成立，但有前提，前提写在证据里）

- `tet_mesh_converges_on_cantilever` **成立**，前提是：**判据用二次四面体求解**。同一网格上 4 节点常应变元的端部挠度是 0.04495 / 0.09685 / 0.11312 / 0.15008 mm（相对闭式解 76.4% / 49.2% / 40.6% / 21.2% 偏低）；即使把两种单元放在同一网格，线性元也明显偏刚（单测 `constant_strain_tets_are_stiffer_than_quadratic_tets`：linear 0.09685 mm vs quadratic 0.18975 mm）。这是**线性四面体元的已知弯曲刚度问题**，所以我们把判据落在二次四面体上，并把线性元的实测差距作为证据公开（`raw/convergence.csv` 的两张表），**不是**把线性元的结果冒充判据结果。
- 5% 门槛本身**没有被放宽**：最细级独立误差 0.034%，另加 1% 实测可信门槛；闭式解由测试独立计算（mutation B 证明）。若未来只保留一次网格无法复现此门槛，测试会因"级别不足/不单调"失败。
- 数值前提：求解容差 1e-11（相对残差实测 ≤9.9e-12）；本机 `RUST_TEST_THREADS=1`、`-j 1`；判据测试约 8 s、整套 32 测试约 17 s。

### 4.3 not_covered（6 项，逐项给证据/替代）

| # | 未覆盖项 | 证据 | 替代路径/下一步 |
|---|---|---|---|
| 1 | **一般非棱柱/曲面 B-Rep 的四面体化**（球、锥/锥台、自由曲面、复合实体） | 判据测试 `curved_b_rep_is_refused_explicitly`：faceted 球面是闭曲面，但三轴都被拒，错误信息逐轴给出实测投影面积（例如 `+Z: … area 8.103e-2 mm² instead of 0`）；**不会**静默套盒 | 若要支持：约束 Delaunay/四面体推进 + 曲面弦近似层；短期把 faceting 件按棱柱族处理（faceted 圆柱已被接受，其体积参考为 faceting 体积） |
| 2 | **自适应细分 / 局部加密 / 边界层** | 代码与报告只有均匀 `red refinement + layers`；`MeshOptions` 无尺寸场/局部加密参数 | 改为尺寸场驱动的 red-green 细分（需处理悬挂节点）；本 WP 判据用均匀细化已足够 |
| 3 | **非线性/塑性/接触/屈曲/模态/动力** | `fem` 只有线性小变形静力；`Load`/`BoundaryConditions` 无接触、预紧、初应力；报告显式写"linear static small-strain" | 独立 WP；本 WP 不声称任何非线性能力 |
| 4 | **无产品通道 → Gate-S 用例为草案** | `gate_s_cases_draft.json` 6 条 + `case_change_records/WP-I9.json` 标明 blocked_on：无 `aether_fea_analyze` 工具、无 `fea_convergence_report`/`fea_mesh_report`/`absent_fields` 断言；本 WP scope 是"新 crate"，未改 `aether-mcp`/`aether-app`/`tools/gate_s/**` | 需要 Lead 决策：授权一个"product wiring"小 WP（MCP 工具 + 精确工具计数更新，先例 WP-D1/D5/I10），再由 gate-fix 并入 3 个断言；用例已按同一数字（5%/1e-9/1e-12 独立 oracle）写好，未来不得弱化 |
| 5 | **曲面件的网格是"faceting 的网格"** | `tri_mesh` 从 `TessellatedSolidContract` 出发；faceted 圆柱被当作 n 边形棱柱接受，体积/面积参考 = faceting 的体积/面积，与解析 πr²h 有弦差 | 在报告中明示"体积参考 = 输入 faceting 体积"；若需精确曲面 FEA，需曲面贴合网格（未做） |
| 6 | **常应变元应力精度差（不承诺峰值应力）** | §4.2 的线性元实测；判据最细级最大 von Mises 55.83 MPa = E-B 根部弯曲应力 0.93 倍，且是形心读数 | 只把应力作为参考输出并显式标注；峰值应力需二次元/局部加密后处理（未承诺） |

### 4.4 风险 / 需要 Lead 决策

1. **决策（scope）**：WP-I9 scope 写"新 crate"，我按此**没有**做 HTTP/MCP 产品接线。因此 Gate-S 6 条用例（带 `fea_convergence_report`/`fea_mesh_report`/`absent_fields` 3 个新增断言 + `aether_fea_analyze` 工具）**只能是 DRAFT**，和 WP-D5/D6 草案同一性质。若要本轮就让 FEA 进 Gate-S，需要 Lead 授权一个接线小 WP（`crates/aether-mcp/src/tools.rs` + `server.rs` 工具计数、可能还有 `aether-app/src/server.rs`），我可以按本报告 §3 的数字继续做；在此之前，本 WP 的可执行判据是 cargo 测试，**不在报告里假装 Gate-S 已通过**。
2. **风险（工作空间配置）**：新增 workspace 成员需要根 `Cargo.toml` 两处最小改动——`members` 加 `crates/aether-fea`，以及 T9.3 同风格的 `[profile.dev.package.aether-fea] opt-level = 2`（判据求解是 ~37k 自由度稀疏 PCG，dev 默认 -O0 会让测试慢一个数量级；只改代码生成，不改断言/容差/几何）。已在 §4.5 影响面逐行列明。
3. **风险（质量分布）**：中心点八四面体剖分保形且体积精确，但薄层/大长宽比时单元质量偏低（**四个悬臂网格中最差**为 level 2 的归一化质量 0.0497 / 二面角 10.68°；**最细 level 3 为 0.0876 / 18.43°**；L 形件 0.0097 / 8.13°）。判据只断言"无负/零体积、保形、体积守恒、边界贴合"，**没有**承诺工业级网格质量阈值；若要更好质量，需要 3-tet 兼容网格的匹配（本报告已证明一般不可能）或棱柱/六面体混合（未做）。
4. **风险（PCG 规模）**：最细级 37,299 自由度、2.95M 非零，PCG 3,215 次迭代；更大模型（>10^5 自由度）会变慢，但没有用"截断迭代"冒充收敛（不收敛即 `SolverNotConverged`）。

### 4.5 影响面（改了哪些文件、是否动既有测试/契约）

- **新增**（全部在 scope "新 crate" 内）：`crates/aether-fea/{Cargo.toml, src/**, tests/wp_i9_fea.rs, examples/cantilever_convergence.rs}`，约 4.9k 行（含 32 个测试）。
- **根 `Cargo.toml`**（最小侵入，V3 §5 / 派单允许）：`members` 加一行；新增 8 行注释 + `[profile.dev.package.aether-fea] opt-level = 2`（T9.3 先例同性质）。
- **`Cargo.lock`**：workspace 成员带来的 `aether-fea` 包记录（+10 行）。
- **既有测试**：删除 0、跳过 0（全 crate `#[ignore]` = 0）、断言放宽 0、既有期望值改动 0；没有触碰 `crates/aether-contracts/**`、`crates/aether-kernel*`、`aether-mcp`、`aether-app`、`tools/gate_s/**`（`git diff master --stat` 只含上面新增路径与本报告/证据路径）。
- **契约**：0 改动（FEA 不新增契约条目；本 crate 只消费 `TessellatedSolidContract` 与 `GeometryKernelTrait` 既有 API）。

---

## 5. 结论

- **判据 `tet_mesh_converges_on_cantilever` 通过**：4 个嵌套网格（截面 3 级 + 轴向层加密）、端部挠度严格单调收敛、最细级客观误差 **3.410e-4**（判据门槛 5% 未放宽，另加 1% 实测可信门槛），闭式解由测试独立计算并经 mutation 验证不可伪造。
- **网格质量可测**：体积守恒相对误差最差 **4.7e-14**，无负/零体积四面体，全部保形，边界节点到输入曲面 ≤1e-14 mm，内部节点全部在实体内。
- **两构建绿**：本 crate 默认与 `--no-default-features` 各 32 测试全绿；`cargo check --workspace` 在默认（产品/OCCT）与解析两种构建下都 exit 0 —— 新增成员不破坏其它 WP。
- **诚实边界完整**：fixed=2 / resolved=3 / not_covered=6（§3.5、§4.3），其中"3-tet 棱柱剖分不可保形"与"4 节点常应变元在弯曲中偏刚"是**带推导与实测证据的负面结论**，代码里没有假装支持；非棱柱体显式拒绝。
- **未决**：产品通道（Gate-S 用例仍为草案）与网格质量提升需要 Lead 决策 / 后续 WP；本报告不宣称这些已做。
