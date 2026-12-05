# WP-S3 报告：凸性标签（A02 / M24 的假阳性部分）

WP-S3 是「四件套」里的代码+测试+证明红+报告交付。本报告对应 `docs/NEXT_ROUND_PLAN_V3.md` §4.2 的 WP-S3 行。
基线：master @ `0f8e5cc`（`docs/evidence/waves/WP-S3/proven_red.json` 记录的红证据即在该 commit 上采集）。

## 1. 做了什么（逐条对应 §4 动作编号）

### 动作 1：定位 brep.rs 判据在布尔后的符号翻转根因（90° vs 外二面角 270° 的口径混用）

- **复现**：走产品路径 `HybridGeometryKernel::boolean_op(box, cylinder, Subtract)`（DSL `drill_hole` 就是这条：
  `aether-lang/src/evaluator.rs:667-671`），得到 **15 条边 = 12 箱棱 + 2 孔口整圆 + 1 柱面缝边**。
  2 条孔口边长 75.398 = 2π·12（**每个孔口是 1 条整圆边**）。这组拓扑只可能来自 exact B-Rep → `BRepSolid`
  的转换：BSP 路径（`brep.rs::build_brep_solid_from_polys`）会按多边形逐段出边——同一夹具强制 BSP 回退实测
  **204 条边**（`raw/bsp_fallback_check.log`）。
- **判据实际位置**：产品路径的凸性/二面角判据在
  `crates/aether-kernel/src/exact_tessellator.rs:1595-1618`（0f8e5cc 行号）；
  `crates/aether-kernel/src/brep.rs:849-865` 是同一公式的第二份拷贝，只服务 BSP 回退路径。
- **根因**：exact 路径把 `d0`（exact 曲线的参数切向）直接代入 `n1 × t`。公式要求 **t = face-1 的边界行进方向**
  （face-1 的环按外法向 `n1` 逆时针绕行时，`n1 × t` 才是面内指向 face-1 内部的方向）。exact 曲线的参数方向
  与 face 的绕行方向无关，符号一半概率相反 → 外二面角被镜像（270° ↔ 90°）→ 箱棱被判 `Concave / 90°`。
  哪些边翻转只取决于该边曲线的参数化朝向：审计夹具错 6/12，本 WP 夹具错 5/12（id 7,9,10,12,14）——子集不同、
  根因一致。
- **90° vs 270° 口径**：材料楔角 90° ⇒ 外二面角 = 180 + 90 = **270° = Convex**；旧判据吐出的 90° 就是 t 取反后
  的镜像值。
- brep.rs 的方向**本来就是对的**（它用首个相邻多边形自身的绕序方向 `(a1, b1)`，天然带正确朝向），因此按 Lead
  裁决只加注释、不改公式；BSP 回退实测 204 条边全 Convex / 0 Concave，佐证方向正确。

### 动作 2：修复判据，使凸/凹标签在布尔后与解析几何一致

- `TopoOrientedCoEdge::orientation`（`crates/aether-kernel/src/exact_brep.rs:838`；语义见
  `ExactManifoldSolidBRep::validate_closed_manifold`：`true` = 该面环沿边的 `start → end` 方向）给出 face-1 的
  边界方向：`t_f1 = if orientation { +d0 } else { -d0 }`，再算 `n1 × t_f1`。
- 改动 3 个功能点（exact_tessellator.rs）：① `edge_to_faces` 的值加上 `orientation`；② push 时带上
  `ce.orientation`；③ 叉乘前按 `orientation` 定符号（+ 注释）。brep.rs：仅注释。
- 修复后同一夹具：**15 边 = 14 Convex（12 箱棱 + 2 孔口圈）+ 0 Concave + 1 SmoothTangent（缝边）**。

### 动作 3：加「盒+孔」回归测试（期望值按口径推导，不是直接写 12）

- 新增 `crates/aether-kernel/tests/wp_s3_convexity.rs::box_with_hole_convex_edge_count_matches_analytic`。
- 期望值按口径**推导**：`BOX_OUTER_EDGES = 12`，`HOLE_RIM_EDGES = 2 * 1`（2 圈，每圈在 exact B-Rep 里是 1 条
  闭合圆边），`expected_convex = BOX_OUTER_EDGES + HOLE_RIM_EDGES`；文件头注释写完整解析推导（材料楔角 /
  外二面角）。**分节断言**箱棱（12 条、270°、按长度 4×100/4×80/4×50）、孔口圈（2 条、周长 2πr、270°）与缝边。
- **缝边显式处理**（不混进凸计数、不悄悄删出分母）：断言恰好 1 条 `SmoothTangent`、长度 = 孔高 50 mm、外二面角
  180°；分母口径写死为 `12 + 2 + 1 = 15`（注释标明 12 箱棱 + 2 孔口圈 + 1 缝边）。
- 额外断言语义选择器口径：`edges(convex)` 解析出 14 条且与 metadata 的 Convex 集合相同，`edges(concave)` 为空集。

### 动作 4：与 OCCT 后端对齐

- 新增 `crates/aether-kernel/tests/wp_s3_convexity.rs::two_backends_convexity_agree`（`#[cfg(feature = "occt")]`）：
  同一夹具分别用 analytic / `OcctKernel` 构建，比对边数、逐类计数（Convex/Concave/SmoothTangent）与
  `edges(convex)` 选择数量。
- 新增 OCCT 侧独立回归 `crates/aether-kernel-occt/tests/wp_s3_box_hole_convexity.rs::
  box_with_hole_occt_edge_convexity_matches_analytic`，让 occt crate 自己的套件也固定该口径。
- `crates/aether-kernel-occt/src/topology.rs`、`selector.rs` **核过无需改**：topology.rs 只有 dense id 重映射
  （无凸性代码）；OCCT 凸性来自 `selector.rs::probe_edge_convexity` 的两侧 `contains` 探针（contract D7.5），
  实测该夹具即为 14 Convex / 0 Concave / 1 SmoothTangent（`raw/occt_probe_reference.log`），解析侧修好后两者一致。

## 2. 完成判据自检

| # | 判据 | 命令 | 实测 | 结论 |
|---|---|---|---|---|
| 1 | `box_with_hole_convex_edge_count_matches_analytic` 绿（默认构建） | `cargo test -j 1 -p aether-kernel --test wp_s3_convexity -- --nocapture` | `1 passed; 0 failed`；`[WP-S3] analytic box+hole: 15 edges, convex 14, concave 0, smooth 1` | 通过 |
| 2 | 同上（occt 构建） | `cargo test -j 1 -p aether-kernel --features occt --test wp_s3_convexity -- --nocapture` | `2 passed; 0 failed`（含 #3）；同一行输出 | 通过 |
| 3 | `two_backends_convexity_agree` 绿 | 同 #2 命令 | `[WP-S3] two-backend agreement: analytic 15 edges (convex 14), occt 15 edges (convex 14); seam SmoothTangent in both` | 通过 |
| 4 | 两条判据都有 proven-red（修复前红） | 见 §3 / `proven_red.json` | 0f8e5cc 上两条均 `FAILED`（exit 101）；`got 9` vs 期望 14 | 通过 |
| 5 | `cargo test -j 1 -p aether-kernel` 全绿 | `cargo test -j 1 -p aether-kernel` | `52 passed; 0 failed`（11 个 test binary；基线 51 + 本 WP 新增 1） | 通过 |
| 6 | `cargo test -j 1 -p aether-kernel-occt --features occt` 全绿 | `cargo test -j 1 -p aether-kernel-occt --features occt` | `64 passed; 0 failed`（10 个 test binary；基线 63 + 本 WP 新增 1） | 通过 |
| 7 | 既有测试一个不少 / 不删不 skip / 不放宽断言 / 不改容差 | `git diff` 只含本 WP 文件；无既有测试断言/容差被改 | 既有测试断言逻辑 0 改动、0 删除、0 `#[ignore]`、0 容差放宽；仅 2 个基线体积按 Lead 批准重采（见 §4.1 + 台账），其它 80/82 件逐位不变；新增测试文件 2 个 + 产品文件 2 个（1 个仅注释） | 通过 |
| 8 | 工作区默认套件不回归 | `cargo test -j 1 --workspace` | `243 passed; 0 failed`（48 个 test binary）；基线 241 + 本 WP 新增 2（kernel box 测试 + occt crate 测试）= 243，逐一对上 | 通过 |
| 9 | T12.2 基线套件（含 2 个重采体积）全绿 | `cargo test -j 1 -p aether-app --test spec_parameterization_eval` | `9 passed; 0 failed`（含 `default_specs_reproduce_the_recorded_baseline_assemblies`） | 通过 |
| 10 | 格式 | `cargo fmt --all -- --check` | exit 0 | 通过 |
| 11 | 静态（本 WP 触碰的两个 crate，含 occt 特性） | `cargo clippy -j 1 -p aether-kernel --all-targets --features occt -- -D warnings`；`cargo clippy -j 1 -p aether-kernel-occt --all-targets -- -D warnings` | 两个均 exit 0 | 通过 |

**审计 E45 纠错（Lead 要求，独立推导，不依赖被修代码）**：审计 E45 表把 2 条孔口圆边标为「实为凹」，
register A02 的 why 写「`box+hole` 的 `edges(convex)` 选中数 = 12」。这两处都不对，应为 **凸、14**。独立论证：

1. **材料楔角**：孔口局部材料 = {顶面下方} ∩ {孔外}。在垂直于孔口边线的截面里这是**一个象限**（材料角
   90°），与长方体箱棱的局部构型完全相同 ⇒ 外二面角 180°+90° = **270° ⇒ Convex**。物理旁证：孔口倒角/锪孔/
   去毛刺都是**去材料**，这正是凸棱特征。
2. **两侧探针判据本身（与实现无关）**：孔口处 n1 = +Z（顶面），n2 = −r̂（孔壁外法向指向孔内）。
   d = normalize(n1 − n2) = normalize(+Z + r̂)；P ± εd 分别落在「顶面之上」和「孔内」，两侧都是 void
   ⇒ void 楔 > 180° ⇒ 材料角 < 180° ⇒ **Convex**（这正是 contract D7.5 的判据）。
3. **独立后端实测**：OCCT `probe_edge_convexity`（另一套实现）在同一夹具上给出 14 Convex / 0 Concave
   （`raw/occt_probe_reference.log`）。
⇒ 期望口径 = 12 箱棱 + 2 孔口圈 = **14**。register A02 的「=12」应随本轮更正（见 §5 决策项）。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

全部在 `0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`（产品代码未改，仅有新测试文件）上运行：

| 用例 | 命令 | 退出码 | 修复前输出摘要 |
|---|---|---|---|
| `box_with_hole_convex_edge_count_matches_analytic` | `cargo test -j 1 -p aether-kernel --test wp_s3_convexity -- --nocapture` | 101 | `FAILED. 0 passed; 1 failed`；`expected 12 convex box edges + 2 convex hole rims = 14 convex edges, got 9`；边表 `(7,50.0,90.0,Concave),(9,50.0,90.0,Concave),(10,80.0,90.0,Concave),(12,100.0,90.0,Concave),(14,80.0,90.0,Concave)` |
| `two_backends_convexity_agree` | `cargo test -j 1 -p aether-kernel --features occt --test wp_s3_convexity -- --nocapture` | 101 | `FAILED. 0 passed; 2 failed`；两个用例都挂，`two_backends...` 先命中解析侧同一条 `got 9` 断言（OCCT 侧探针给 14，两后端当时差 5 条） |

原始日志：`docs/evidence/waves/WP-S3/raw/proven_red_default.log`、
`docs/evidence/waves/WP-S3/raw/proven_red_occt.log`；机读记录：`docs/evidence/waves/WP-S3/proven_red.json`。

## 4. 影响面

- **改动文件（产品代码 2 个）**：
  - `crates/aether-kernel/src/exact_tessellator.rs`：修复本体（+18/−7 含注释；3 个功能点：edge→faces 映射带
    `orientation`、push 带 `ce.orientation`、叉乘前按 `orientation` 定 `t_f1` 符号）。该文件由 Lead 批准加入本 WP
    写范围，改动仅限这 3 点，未做其他重构。
  - `crates/aether-kernel/src/brep.rs`：**仅注释**（+8/−1），公式未动（方向本就正确；实测 BSP 回退 204 边全凸）。
- **新增测试文件 2 个**：`crates/aether-kernel/tests/wp_s3_convexity.rs`（2 个用例，其中
  `two_backends_convexity_agree` 由 `#[cfg(feature = "occt")]` 门控）、
  `crates/aether-kernel-occt/tests/wp_s3_box_hole_convexity.rs`（1 个用例）。
- **证据**：`docs/evidence/waves/WP-S3/{proven_red.json, REPORT.md, raw/*.log}`。
- **契约**：未触碰 `crates/aether-contracts`、`docs/evidence/T15.0b_contract.md`。
- **未动**：`tools/gate_s/**`、`docs/evidence/waves/W0/**`、`crates/aether-kernel-occt/src/topology.rs`、
  `crates/aether-kernel-occt/src/selector.rs`（核过不需要改）。
- 提交：`task/WP-S3` 分支，未提交 master。三个 commit（顺序：修复 → 基线重采/台账/报告/证据 → clippy 清理与
  自检记录，最后一个是分支 HEAD）：`5015f1a`（修复本体 + 3 个新测试 + brep.rs 注释）、`c80d0ea`（2 个基线体积
  重采 + 行为基线台账 + 本报告 + `raw/` 证据日志）、HEAD（口径常量 clippy 清理 + fmt/clippy 自检记录）。
  合入前 Lead 可 `git diff 0f8e5cc..HEAD --stat` 核对改动面。

### 4.1 行为基线变更（Lead 批准的唯一「既有期望值」变更；台账见 `docs/evidence/baseline_changes/ledger.jsonl`）

本修复按设计改变了「布尔之后 `edges(convex)` 选哪些边」，因此两个在**布尔结果上**再选边做倒角/圆角的既有
T12.2 基线件的体积必然变化。这是修复的必然结果，不是回归；按 Lead 裁决只重采这 2 个件的体积数值，测试断言
逻辑、容差（`SPEC_DRIFT_REL_TOL = 1e-7`）、件数/水密/`FACETED_BREP` 断言一律未动：

| 件（`crates/aether-app/tests/fixtures/spec_baseline_volumes.json`） | 原值 | 新值 | 相对变化 |
|---|---|---|---|
| `porsche911/01_Chassis_Monocoque.stp` | `257327600.00000015` | `257147233.33333346` | `−7.009224e-4` |
| `porsche911/21_Brake_Caliper_6Piston.stp` | `732842.6184250963` | `727848.7890443214` | `−6.814327e-3` |

`git diff` 该文件 = 2 行数值变化、无其它字段（证据：`git diff crates/aether-app/tests/fixtures/`）。

**因果证据 1（旧值精确复现）**：把两个产品文件回退到 `0f8e5cc` 后重跑
`cargo test -j 1 -p aether-app --test spec_parameterization_eval default_specs_reproduce_the_recorded_baseline_assemblies`
→ `test result: ok. 1 passed`（旧 fixture 通过）；再用探针打印无条件精度体积：这 2 件的旧重建值与
fixture **逐位相等**（rel `0.000e+00`），其它 80/82 件在修复前后**逐位相同**。
证据：`raw/causality_buggy_reproduces_baseline.log`、`raw/volume_probe_buggy.log` vs `raw/volume_probe_fixed.log`、
机读汇总 `raw/selection_and_volume_diff.json`（`volumes_82_parts.others_bit_identical = 80`）。

**因果证据 2（选边差异）**：用同一构造（`porsche911.rs` 的输入图元）重建这两件在倒角/圆角前的实体，打印
每条边的凸性标签与 `edges(convex && axis_extreme)` 选中集（修复前/后）：

| 件 | 选择的轴/特征 | 修复前选中 | 修复后选中 | 差异 |
|---|---|---|---|---|
| chassis（4 盒 union 后 chamfer 10 mm） | `convex && axis_min(-Z) top_k=4` | `{1,2,3,89}` | `{1,2,3,4}` | +4（3660 mm 底棱），−89（46 mm 竖棱） |
| caliper（box − slot 后 fillet r=10） | `convex && axis_max(+Z) top_k=4` | `{5,6,8,10}` | `{4,5,6,9}` | +4（155 mm 顶棱）、+9（62 mm 顶棱），−8（26 mm）、−10（20 mm） |

同一探针对两件共 166 条边做**独立**材料象限判定（只用输入图元做点包含测试，不用任何内核标签）：
修复前标签与独立判定不一致 **79 条**，修复后 **0 条**（`raw/selection_and_volume_diff.json` 的
`edge_counts`）。**抽 1 条边独立证明**（chassis edge 4，修复前 `Concave/90°` → 修复后 `Convex/270°`）：
- 几何：floor 盒 = `x∈[480,4140], y∈[−560,560], z∈[120,166]`；该边是 `y=560, z=120` 沿 X 的底棱（长 3660），
  相邻面 = face 1（底面 `z=120`, 外法向 `n1=(0,0,−1)`）与 face 7（侧面 `y=560`, 外法向 `n2=(0,1,0)`）。
- 材料楔角法：该处材料 = `{y<560 ∧ z>120}` = **一个象限** ⇒ 材料角 90° ⇒ 外二面角 270° ⇒ **凸**。
- 两侧探针法（contract D7.5，与实现无关）：`d=normalize(n1−n2)=(0,−1,−1)/√2`；
  `m±εd` 分别落在 `z=120−ε/√2`（底面之下）与 `y=560+ε/√2`（侧面之外），**两侧都是 void** ⇒ 材料角 <180°
  ⇒ **凸**。修复前的 `Concave/90°` 与该图元的解析几何直接矛盾。
- 体积算术自洽：10 mm 倒角每毫米棱长去除 `10²/2 = 50 mm²`；+3660 mm 与 −46 mm 棱 ⇒ 预测多去除
  `50×(3660−46) ≈ 180,700 mm³`，实测 180,366.67 mm³（差 0.18%，来自角部重叠），符号/量级吻合。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **本 WP 的 fixture 变更必须在合并时由 Lead 逐行复核**：`docs/evidence/baseline_changes/ledger.jsonl` 的两行是
   本轮第一个正式行为基线变更；后续 WP-K5 还会有成批同类变更，格式标准见该目录 `README.md`。
2. **曲面-曲面边的法向近似（残留风险，未在本 WP 修）**：exact_tessellator 的相邻面法向用的是**面级**法向
   （三角法向和归一；整张圆柱面会相互抵消、退回到某个 uv 种子处的曲面法向）。对「平面-圆柱」孔口边这是
   成立的（任何径向法向都 ⟂ 平面法向，符号一致），本 WP 夹具已实测正确；但对曲率方向随边变化的曲面-曲面边
   （圆柱-圆柱、球-平面掠射等）面级法向不是逐边局部法向，可能给出错的二面角。诚实修法是按边中点从
   `face.surface.evaluate_d1(u,v)` 取局部法向；那超出 Lead 批准的「~3 行」范围，留给档 2/3 的容差/曲面 WP
   （K8/K9）处理。测试夹具（平面-圆柱）不受影响。
3. **非流形边**：adjacent 记录 >2 时仍取前两条（既有行为，本 WP 未改）。
4. **`register.json` 的 A02 文字口径需要更正**：register 的 `why` 写「`edges(convex)` 选中数=12」、审计 E45 把
   孔口圈说成凹；按 §2 的独立推导应为 **凸、14**。`docs/evidence/plan_audit/register.json` 不在本 WP 写范围，
   本 WP 未改，建议 Lead 更正（否则 Gate-S 用例若按 12 断言会与两后端实测冲突）。
5. **Gate-S 行未填**：WP0.2（Gate-S 仪器）尚未交付，本 WP 无法产出 Gate-S 用例/pass 计数；本报告以 crate 套件 +
   proven-red 举证。
6. **`two_backends_convexity_agree` 的门控**：它是 `#[cfg(feature = "occt")]`，必须用
   `cargo test -j 1 -p aether-kernel --features occt` 才会执行；Lead 的 §8 occt 门禁命令
   （`-p aether-app -p aether-kernel -p aether-kernel-occt --features occt`）已覆盖它。
7. **缝边口径**：缝边不属于真实几何棱，测试里**显式断言且不计入凸/凹**（SmoothTangent、180°、长 50 mm），
   分母 12+2+1=15 写在测试注释里；两后端都给 SmoothTangent，无「标签不实」。
