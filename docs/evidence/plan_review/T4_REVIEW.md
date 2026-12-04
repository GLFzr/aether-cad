# T4 独立审查（OCCT 语义选择器 / `EdgeConvexity` 双探针）

**审查对象**：`G:\newcad\.worktrees\t4`（分支 `task/t4`，HEAD=`3bb2e41`，工作树干净）的两个提交
`324ecb1`（11 谓词语义选择器）+ `3bb2e41`（`EdgeConvexity` 改为双探针）。
**审查者**：独立 subagent，未参与 T4 实现。
**审查时间**：2026-12-05。
**门禁用 target**：`CARGO_TARGET_DIR=G:/newcad/target/t4-review-private`（私有，从零编译 cadrum）。

---

## 结论：PASS

四条门禁在私有 target 下全绿（fmt=0 / clippy=0 / crate 28 passed / workspace **206 passed, 0 failed**），
写域严格等于声明的 3 个文件，无被删除/放宽的断言、无 `#[ignore]`。
`EdgeConvexity` 的追加判据 `d = normalize(n1−n2)` + `m ± ε·d` 经**代数证明（任意二面角）+ 1439 个角度数值扫描
+ 4 个独立 OCCT 几何（含 280.39° 非 90° 凹棱、圆柱曲边、带圆角体）** 复核，符号与实现一致；
`Face::project().1` 的外法向语义在 cadrum 的 `ffi.cpp` 源码中确认（`TopAbs_REVERSED` 会翻转）。
下列 §问题清单 里的 5 条均为**不阻塞的建议/残留风险**，没有一条违反契约 D7 或 T4 任务书。

---

## 复现结果（命令 + 真实输出片段 + target 目录）

### 0. 写域核对

```text
$ git -C /g/newcad/.worktrees/t4 show --stat 324ecb1
 crates/aether-kernel-occt/src/selector.rs   |  776 ++++++++++++++++++-
 crates/aether-kernel-occt/tests/selector.rs | 1078 +++++++++++++++++++++++++++
 docs/evidence/T4.log                        |  560 ++++++++++++++

$ git show --stat 3bb2e41
 crates/aether-kernel-occt/src/selector.rs   | 420 ++++++++++++++++++++----
 crates/aether-kernel-occt/tests/selector.rs | 292 +++++++++++++++++++--
 docs/evidence/T4.log                        | 284 +++++++++++++++++++-----

$ git diff --name-only ff9feaf 3bb2e41        # 两个 commit 的并集
crates/aether-kernel-occt/src/selector.rs
crates/aether-kernel-occt/tests/selector.rs
docs/evidence/T4.log
```

→ **恰好 3 个文件，无越界**；`git status --porcelain` 为空；`docs/evidence/T4.log` 两个 commit 都在里面。
`git diff ff9feaf 3bb2e41 -- tests/selector.rs | grep '^-'`（去掉 `---` 头）**无输出**，说明追加 commit
没有删掉任何既有测试行（只是把旧的 `EdgeConvexity` 恒 `Err` 测试替换成更强的 Convex/Concave/Smooth 断言）。

### 1. 环境

```text
rustc 1.99.0 (b940084d7 2026-09-28) / cargo 1.99.0
OCCT_ROOT exists: 472M   G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD
CARGO_TARGET_DIR=G:/newcad/target/t4-review-private     ← 私有 target，从零编译
HEAD=3bb2e41 branch=task/t4  工作树干净
```

### 2. 四道门禁（原始输出片段）

```text
=== GATE 1: cargo fmt --all -- --check ===
FMT_RC=0

=== GATE 2: cargo clippy -j 2 -p aether-kernel-occt --all-targets -- -D warnings ===
    Checking aether-kernel-occt v0.1.0 (G:\newcad\.worktrees\t4\crates\aether-kernel-occt)
    Finished `dev` profile … in 1m 02s
CLIPPY_RC=0

=== GATE 3: cargo test -j 1 -p aether-kernel-occt ===   (1m 52.9s)
test result: ok. 0 passed; … (unittests src\lib.rs)
test result: ok. 3 passed; … (tests\primitives.rs)      ← T1
test result: ok. 23 passed; … (tests\selector.rs)       ← T4
test result: ok. 2 passed; … (tests\send_sync.rs)       ← T1
test result: ok. 0 passed; … (doc tests)
CRATE_TEST_RC=0

=== GATE 4: cargo test -j 1 --workspace ===             (6m 23.8s)
38 条 test result；逐目标求和：passed_total=206 failed_total=0
WORKSPACE_TEST_RC=0
ALL_RC fmt=0 clippy=0 crate=0 workspace=0
```

总数自洽性：**28 = T1 的 5（3 primitives + 2 send_sync）+ T4 的 23**；本 worktree 从 `ff9feaf`（T1）分出，
**不含 T2 的测试**（`ls crates/aether-kernel-occt/tests/` = 只有 `primitives.rs / selector.rs / send_sync.rs`，
lib unit test 为 0）。所以 28 是正确的自洽值；`206 − 28 = 178` 既有测试全绿。
任务书里"T1 5 + T2 14 + T4 23"的算式不适用于本 worktree（T2 是并行任务，T4.5 之后才合）。

### 3. `EdgeConvexity` 独立复核（本次审查的核心）

#### 3.1 代码判据 = 任务书要求的判据（逐条对照 `src/selector.rs`）

| 检查点 | 代码位置 | 结论 |
|---|---|---|
| 两个相邻面的**外法向** | `adjacent_face_normals`：`Face::project(midpoint).1`，各归一化（L951-976） | ✅ |
| `d = normalize(n1 − n2)` | `probe_edge`：`let direction = normal_delta.normalize()`（L1028/1041） | ✅ |
| 探针点 `m ± ε·d` | `solid.contains(midpoint + direction*epsilon)` / `-`（L1053-1054） | ✅ |
| 双双 false → Convex；双双 true → Concave | `match (plus_inside, minus_inside)`（L1055-1059） | ✅ |
| 一真一假 → **Err** | `measured=None` → `eval_edge_convexity` 返回 `Err(…refusing to guess…)`（L502-509） | ✅ |
| 邻面 ≠ 2（缝边/开边）→ **Err** | `if adjacent.len() != 2 { Err(...) }`（L953-960） | ✅ 实测圆柱缝边 |
| `|n1−n2| ≈ 0` → **SmoothTangent**（不是硬判） | `is_smooth`：`|n1-n2| ≤ 1e-9 || n1·n2 > 1−1e-9`，`SmoothTangent` 分支只比法向不探测（L947-949, L495-500, L1029-1040） | ✅ |
| 退化法向 → Err | `!normal.is_finite() || normal.length() <= 1e-12`（L966-972） | ✅ |
| 二面角过浅 → Err | `clearance = ε·|n1-n2|/2 ≤ 1e-6` → Err（L1043-1052） | ✅ |
| kernel 文档写清 ε / 符号约定 / 缝边 | `selector.rs` 模块文档 L50-97（含 ε 公式、凸=材料角<180° 的符号约定、缝边 Err、薄壁分辨率声明） | ✅ 满足 D7.5 决策 (b) 的附加要求 |

#### 3.2 一般二面角的代数证明（我自己推的，不依赖它的测试）

设垂直截面上材料楔为角度区间 `(0, θ)`，面 1 的射线在 0°、面 2 在 θ°。material 在面 1 的逆时针侧、
在面 2 的顺时针侧 → 外法向分别为 **−90°** 与 **θ+90°**：

```
n1 = (0, −1)                     = 角 270°
n2 = (cos(θ+90), sin(θ+90))      = (−sinθ, cosθ)
n1 + n2 = (−sinθ, cosθ−1) = −2 sin(θ/2)·(cos(θ/2), sin(θ/2))  → 方向 θ/2 + 180°  (空腔楔平分线)
n1 − n2 = ( sinθ, −1−cosθ) = 2 cos(θ/2)·(sin(θ/2), −cos(θ/2))
                               → θ<180° 时方向 θ/2 − 90°；θ>180° 时方向 θ/2 + 90°
(n1−n2)·(n1+n2) = |n1|² − |n2|² = 0        ← d 与空腔平分线严格正交（±90°）
```

- 空腔楔角 φ = 360° − θ，半角 φ/2。
  **θ < 180°（凸）**：φ/2 > 90° → 与平分线成 ±90° 的两个方向**都落在空腔内** → 两个 `contains` 都 false → Convex。
  **θ > 180°（凹）**：φ/2 < 90° → ±90° 方向都**落在材料内** → 两个 `contains` 都 true → Concave。
  **θ = 180°**：n1 = n2（d 退化）→ SmoothTangent。
- 独立数值验证（不是它的测试；脚本在 `G:/newcad/target/t4-review/sweep.py`）：
  θ 从 0.25° 到 359.75° 每 0.25° 取一点，共 **1439 个角度，0 个失败**；`angle(d, n1+n2) = 90.000°`。
  典型行：

```text
theta=  45.00  expect=Convex   plus_inside=False minus_inside=False |n1-n2|=1.847759 angle(d,bisector)=90.000
theta=  90.00  expect=Convex   plus_inside=False minus_inside=False |n1-n2|=1.414214 angle(d,bisector)=90.000
theta= 135.00  expect=Convex   plus_inside=False minus_inside=False |n1-n2|=0.765367 angle(d,bisector)=90.000
theta= 181.00  expect=Concave  plus_inside=True  minus_inside=True  |n1-n2|=0.017453 angle(d,bisector)=90.000
theta= 270.00  expect=Concave  plus_inside=True  minus_inside=True  |n1-n2|=1.414214 angle(d,bisector)=90.000
theta= 315.00  expect=Concave  plus_inside=True  minus_inside=True  |n1-n2|=1.847759 angle(d,bisector)=90.000
```

  同一脚本还验证了**实现者"survey 原配方 `n1+n2` 符号不可分"的说法是真的**：沿 `n1+n2` 的探针对
  θ=90° 与 θ=270° 都返回 inside=False（扫描 359 个角度全部相同）→ 原配方恒判"凸"，确实必须改。

#### 3.3 两个具体几何：手算 vs 实测（我重跑 `--nocapture` 的原始打印）

```text
$ cargo test -j 1 -p aether-kernel-occt --test selector -- --nocapture     # 私有 target
box: edges=12 convex=12 concave=0 smooth=0
box edge probe: EdgeConvexityProbe { measured: Some(Convex), midpoint_mm: [0.0, 0.0, 25.0],
  first_normal: [-1.0, -0.0, 0.0], second_normal: [0.0, -1.0, -0.0],
  probe_direction: [-0.7071067811865475, 0.7071067811865475, 0.0], epsilon_mm: 0.01,
  plus_inside: Some(false), minus_inside: Some(false) }
L: edges=28 convex=21 concave=1 smooth=6 (concave ids: [1979654955952])
L reflex edge probe: EdgeConvexityProbe { measured: Some(Concave), midpoint_mm: [20.0, 20.0, 10.0],
  first_normal: [1.0, 0.0, -0.0], second_normal: [-0.0, 1.0, 0.0],
  probe_direction: [0.7071067811865475, -0.7071067811865475, -0.0], epsilon_mm: 0.01,
  plus_inside: Some(true), minus_inside: Some(true) }
L reflex fillet r=2: added volume = 17.168146928205 mm³ (analytic 17.168146928204)
test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

（concave id 每次进程不同，是 `TopoShape` 堆地址，符合 D7.2；测试断言的是几何不是地址。）

**几何 A：盒沿 z 的棱 (x=0,y=0)**。`m=(0,0,25)`，两面为 `x=0`（外法向 −x）与 `y=0`（外法向 −y）：
`n1=(−1,0,0)`、`n2=(0,−1,0)`，`n1·n2=0` → 材料楔 θ=90°；`n1−n2=(−1,1,0)`，
`d=(−0.7071,+0.7071,0)`（与打印一致）。

- `m+εd = (−0.00707, +0.00707, 25)`：**x<0** → 盒 `[0,100]×[0,80]×[0,50]` 之外 → `contains=false` ✅
- `m−εd = (+0.00707, −0.00707, 25)`：**y<0** → 体外 → `contains=false` ✅
- 截面角：材料在第 1 象限（0°..90°）；`d` 在 135°、`−d` 在 315°，**都在空腔 90°..360°** → 双双 false → Convex ✅
  与打印 `false/false` 完全一致。注：`ε=0.01` 是 `probe_epsilon` 的上限钳位（`scale=min(边张成 80,
  sqrt(面 8000)=89)→80`，`1e-3*80=0.08 > 1e-2` 被钳到 1e-2，测试也断言了这个钳位）。

**几何 B：L 形内角竖棱 (20,20)**。`m=(20,20,10)`，两面为 `x=20`（y>20 段，外法向 +x）与
`y=20`（x>20 段，外法向 +y）：`n1=(1,0,0)`、`n2=(0,1,0)`，`d=(0.7071,−0.7071,0)`（与打印一致）。

- `m+εd = (20.00707, 19.99293, 10)`：y<20 → 属于 A=`[0,100]×[0,20]×[0,20]` → **体内** → `true` ✅
- `m−εd = (19.99293, 20.00707, 10)`：x<20 → 属于 B=`[0,20]×[0,100]×[0,20]` → **体内** → `true` ✅
- 截面角：材料 = `¬(x>20 ∧ y>20)` = 270°；`d` 在 315°、`−d` 在 135°，都落在材料里 → 双双 true → Concave ✅
  与打印 `true/true` 一致。凹圆角增材 `17.168146928205` vs 解析 `(r²−πr²/4)·L = (4−π)·20 = 17.168146928204`
  （相对差 ~6e-14）证明 OCCT 真做了圆弧凹圆角，不是 no-op。

#### 3.4 我另建的**独立 OCCT 探针**（不在仓库里，放在 `G:/newcad/target/t4-review/probe/`，只调公共诊断 API）

用 cadrum 公共构造器自建 5 组几何，**不是它的测试 fixture**：

| 几何 | 拓扑 | 逐边探针实测 | 与手算/解析是否一致 |
|---|---|---|---|
| 盒 100×80×50 | 6 faces / 12 edges（全唯一） | **12 convex**, 0 concave, 0 smooth, 0 err | ✅ 12 棱全凸 |
| **圆柱 r=12 h=50** | 3 edges | **2 条圆环边 = Convex**；缝边 = `Err("shared by 1 face(s)")` | ✅ 曲边中点问题已修（见 §3.6） |
| L 形 union（未 clean） | 14 faces / 28 edges | **21 convex + 1 concave + 6 smooth, 0 err** | ✅ 与提交里的 21/1/6=28 完全一致 |
| L 形 union（`clean()` 后） | 8 faces / 18 edges | 17 convex + 1 concave + **0 smooth** | ✅ clean 合掉 6 条共面相切缝边，凹棱仍在 |
| 盒 + 一条 r=2 圆角 | 7 faces / 15 edges | **13 convex + 2 smooth + 0 err** | ✅ 圆角与两邻面的接缝相切→SmoothTangent；其余锐边→Convex，物理上正确 |
| **非 90° 凹棱**：人字形截面 `(0,0)(100,0)(100,100)(50,40)(0,100)` × z=20（`Solid::extrude`） | —— | 凹顶点 (50,40) 内角 **280.39°** → 该竖棱 `Concave`，`d=(−1,0,0)`，`plus=true, minus=true` | ✅ **任意角度的独立实证** |
| 同上，经 `write_step → read_step`（T5 桥路径） | 7 faces / 15 edges（全唯一） | **14 convex + 1 concave, 0 err** | ✅ STEP 桥路径拓扑干净 |

手算非 90° 那一条：顶点 (50,40) 的两邻边方向 `u=(50,60,0)`、`v=(−50,60,0)` 夹角
`cos=(−2500+3600)/6100=0.1803` → 79.61°；多边形 CCW，该顶点是**凹角** → 材料角 = 360−79.61 =
**280.39°**。两外法向 `n1=(−0.7682,0.6402,0)`、`n2=(0.7682,0.6402,0)`（均指向上方、即空腔侧），
`n1−n2=(−1.5364,0,0)` → `d=(−1,0,0)`；`m±εd=(50∓0.01, 40, 10)` 都在缺口下方的材料里 →
`true/true` → Concave。与打印 `probe_direction=[-1,0,0] plus=Some(true) minus=Some(true)` 一致。

**结论：判据在 45°/90°/135°/180°±/225°/270°/280.39° 都被独立证实，符号正确。**

#### 3.5 `Face::project(p).1` 到底是不是**外法向**？

去 cadrum 源码核对（`~/.cargo/registry/src/index.crates.io-*/cadrum-0.9.2/`）：

```cpp
// src/ffi.cpp: face_project_point()
gp_Dir n = props.Normal();
// BRepLProp returns the surface-orientation normal; flip when the
// face is REVERSED in its enclosing shell so the caller always
// sees an outward-pointing direction.
if (face.Orientation() == TopAbs_REVERSED) n.Reverse();
```

→ **是外法向**（对 `TopAbs_REVERSED` 面翻转）。这也与 `CADRUM_API_SURVEY.md` §1.3 的
"`(最近点, 该点外法向)`"一致；盒/L 打印出来的法向确实是外法向（盒棱 −x/−y，L 内角 +x/+y）。

**"若返回内法向会怎样"**：判据对**两个法向同时反向**是**不变**的——因为 `d → −d`，而探针集合
`{m+εd, m−εd}` 在 `d` 变号后是同一个集合，`(plus,minus)` 两个布尔值互换但结论不变。
真正致命的是**两个面朝向不一致**（一个外一个内）——那才会把 Convex/Concave 判反。ffi.cpp 的
`TopAbs_REVERSED` 翻转恰好保证两个法向朝向一致，因此代码对外法向语义的依赖是**安全**的。

#### 3.6 曲面边中点吸附修复（`Edge::project`）确认在代码里、且对三个谓词都生效

- `edge_midpoint` = 折线弧长中点 → `edge.project(candidate)` 求真实曲线最近点（`selector.rs` L723-741，
  文档明确写了"弦中点会落在实体内部，会让探针站错边"）。
- 调用点：`EdgeConvexity` 的 `adjacent_face_normals`（L961）、`within_sphere` 的边域（L422）、
  `AxisExtreme` 的边域打分（L356）**全部走 `edge_midpoint`** → 修复对 `WithinSphere`/`AxisExtreme`
  的代表点同样生效 ✅。
- **独立实测证据**：我用圆柱 r=12 的两条圆环边（曲率 12 mm，折线弦差 ~0.37 mm）直接调
  `probe_edge_convexity`，两条都返回 `Convex`（`false/false`）。若不吸附，探针原点会落在体内
  0.37 mm 处，具体会得到一真一假 → Err/不可判定。**这证明修复真实有效。**

#### 3.7 ε 公式是否合理？薄壁风险定量

```
scale = min(edge_extent, sqrt(min adjacent Face::area))   // edge_extent = 折线 bbox 对角长
ε     = (1e-3 · scale).clamp(1e-5, 1e-2)   [mm]
clearance = ε · |n1−n2| / 2 = ε·|cos(θ/2)|  （探针点到两邻面所在平面的距离）
要求 clearance > 1e-6 mm（= 10 × Precision::Confusion 1e-7）
```

- **下限**：1e-5 mm = **100 ×** Confusion ✅；**上限** 1e-2 mm = 1e5 × Confusion，远大于分类容差。
- **clearance 与法向差的等价性正确**：`|n1−n2| = 2|cos(θ/2)|`（θ 为材料角），所以
  `clearance = ε|cos(θ/2)|` **恰好就是**探针点到每个邻面平面的距离 —— 公式不是瞎凑的。
- **"厚 100 mm 件上 ε=1e-2 探出体外"**：也只探出 0.01 mm，对凸边是体外（正确），对凹边 0.01 mm
  仍在材料里（正确）。clearance 在 θ=90°（盒/圆柱边）为 `1e-2·0.7071 = 7.07e-3 mm`，
  是 Confusion 的 **7.07e4 倍**，分类稳健。
- **"薄壁 0.5 mm 上 ε=1e-2 跨过整个壁"——按算术不成立**：`ε_max = 0.01 mm`，0.5 mm 壁是它的
  **50 倍**；0.1 mm 壁仍有 10 倍；只有壁厚 < ~0.02 mm 才可能跨过。而且 ε 是**自适应**的：
  `ε = 1e-3·min(边张成, sqrt(邻面面积))`，小件上远小于 1e-2（0.5 mm 薄壁件通常 scale≈0.5–2 mm →
  ε≈5e-4–2e-3 mm，余量 250–1000 倍）。
- **万一跨墙也不会判反**：凹边若一个探针穿墙得到 false、另一个 true → 混合 → **Err**（fail-safe），
  不会静默变成 Convex；只有"两个方向都穿出"才会误判凸，那需要材料在 ±d 两个方向都薄于 ε（<0.01 mm 的
  薄片），15A 的 fixture 与真实零件都远不至此。实现已在模块文档声明"薄壁低于探针分辨率时不保证"，
  T4.log §13.3 也写了，**没有假装解决**。
- 结论：**ε 公式合理，风险已量化、有 fail-safe，可接受。**

#### 3.8 L 形 21/1/6 = 28 的自洽性（我重跑对账）

`21 + 1 + 6 = 28 = all_edges`，且测试断言 `convex ∩ concave = ∅`、`concave ∩ smooth = ∅`、
每条凹边端点在 `(20,20)`、凹边总长 20 mm（解析值）。我另建的 L union 探针也得到
`21/1/6, 0 err, 28 edges`，**与提交里的打印完全一致**。物理上也对：L 是两盒 union，6 条 smooth 是
union 把共面面片切开后留下的**相切缝边**（`clean()` 后 smooth 归 0、凸边 17 条，我实测验证了这个
对应关系），唯一的真凹棱是 (20,20) 竖棱。不是硬编码出来的"刚好通过"。

### 4. 其余条款逐项

| 条款 | 结果 | 证据 |
|---|---|---|
| 12 个变体逐个正例+反例 | ✅ | NormalParallel(1/2/1 正 + 对角空 + 曲面 Err)；AxisExtreme(顶面/顶棱 + 反向 −Z 不相交 + top_k=99)；WithinSphere(面/边正 + 盒心空)；SurfaceKind(6/1/2/Any + Cylinder/Sphere/Nurbs 空)；EdgeConvexity(12 凸 / 1 凹 / box 凹空 / smooth / seam Err)；EdgeParallel(4Y/4X + 对角空 + 圆弧 Err)；FromFeature Err；AdjacentToFaces(6 面/8 边 + 空目标集)；AreaRange(4000/8000 + 空 + 边域 Err)；And/Or/Not；`And([])=true`、`Or([])=false` |
| `FromFeature` 错误文本含 `"FromFeature"` **且** `"not supported"` | ✅ | `validate_predicate` 文本 + `tests:875-882` 双断言 |
| `Vertices` 域 `Err` | ✅ | `VERTICES_UNSUPPORTED` 含 "Vertices"+"not supported"，`tests:887-904` |
| `NormalParallel` 曲面 `Err`（非 false） | ✅ | `normal_parallel` 曲面分支 `Err`；`tests:249-272` |
| `EdgeParallel` 圆弧边 `Err`（非 false） | ✅ | `straight_edge_direction` 对闭合/曲边 `Err`；`tests:608-629` |
| `resolve_edges` 签名 | ✅ 完全一致 | `pub fn resolve_edges(solid: &cadrum::Solid, sel: &SemanticSelectorContract) -> Result<Vec<u64>, String>`（`selector.rs:177`） |
| 空集 → `Err` 含 `"no edges"` | ✅ | `selector.rs:186-191`；`tests:1291-1308`（含 `Or([])`） |
| id 稳定性（同一 handle 两次调用完全相同 `Vec<u32>`） | ✅ | `tests:1200-1218`：中间插入 `solid_metrics` 读操作再查，断言两次相等，且面域 = `[1,2,3,4,5,6]` |
| `u32` 走 T1 `FaceIndex`/`EdgeIndex`（1 基、不截断） | ✅ | `FaceIndex::from_solid` / `EdgeIndex::from_solid` 建稠密 1 基映射，`u32::try_from` 溢出即 Err；`tests:157-180` 断言 1..=12 并与 `EdgeIndex::ids()` 逐位交叉 |
| `And/Or/Not` 子谓词 `Err` 不当 false 吞掉 | ✅ | 循环内 `?` 直接传播；`tests:1127-1154` 覆盖 And/Or/Not 三种包裹 |
| 断言被放宽/删除 / `#[ignore]` / 硬编码刚好通过 | ✅ 无 | `git diff` 无删除行；`grep #[ignore]\|#[should_panic]\|#[allow]` 无输出；`grep is_ok()/is_err()/assert!(true)` 无输出；数值断言都用解析值（体积 400000/72000、面积 4000/5000/8000、边长 80/10、圆角增材 (4−π)·20） |
| "OCCT 返回 Ok 就当对" 的盲区 | ✅ 无 | 每条成功都有独立不变量：盒体积 400000、L 体积 72000、面积和/质心位置、凹圆角增材 vs 解析值 6e-14、端点 z 坐标、`EdgeIndex` 交叉 |
| `T4.log` 在 commit 里、含失败测试原始输出 | ✅ | 两个 commit 的 `--stat` 都含它；§7.1 编译失败原文、§7.2 `test result: FAILED. 0 passed; 20 failed` + 逐测试 panic 原文、§10 门禁原文、§13 追加证据 |

---

## 问题清单

**无阻塞项（PASS）。** 以下是 5 条建议/残留风险，按重要性排序，均不违反契约 D7 或 T4 任务书：

### 1）[建议，低风险] 曲线边中点吸附修复**没有提交回归测试**

- 位置：`crates/aether-kernel-occt/src/selector.rs:723-741`（`edge_midpoint` 的 `Edge::project` 吸附）。
- 事实：提交里没有任何测试在**曲边**上断言 `EdgeConvexity`（圆柱只用于 `seam_edges_cannot_be_classified`，
  它期望的本来就是 `Err`，所以把吸附删掉该测试**仍然绿**）。本次审查我用独立探针实测：圆柱两条圆环边
  当前返回 `Convex`，这证明修复存在且有效；但仓库内没有护栏，将来若有人把 `edge_midpoint` 改回
  `polyline_midpoint`，圆环边会**静默降级为 Err**（fail-safe，不会判反），且无测试报警。
- 建议改法（下一任务顺手加，~10 行）：在 `tests/selector.rs` 加一条测试，用 `cylinder_kernel()`，
  遍历 `iter_edge()` 逐条 `probe_edge_convexity`，断言**恰好 2 条**圆环边 `measured == Some(Convex)`
  且 `plus_inside == minus_inside == Some(false)`，缝边仍为 `Err`。这条测试在"吸附被删"时会红。

### 2）[建议，低风险/超出 15A 面] `Adjacency::build` 与 `evaluate_*` 不按 face id 去重

- 位置：`selector.rs:900-913`（`Adjacency::build` 用 `enumerate` 的**下标**区分面）、
  `selector.rs:318-366`（`evaluate_faces`/`evaluate_edges` 直接遍历 `iter_face()`/`iter_edge()`）。
- 事实：cadrum 的 `ffi.cpp::solid_faces` 用 `TopExp_Explorer` **不去重**（注释假设"valid shape 的面在
  Explorer 下已经唯一"）；而 `Solid::extrude` 产出的 in-memory 实体**违反这个假设**：我实测人字形柱体
  `iter_face()` = 7 条但只有 6 个唯一 `Face::id()`（一个端盖 TShape 出现两次），`iter_edge()` = 15/10。
  后果：(a) 这类实体的边被判"shared by 3 face(s)" → `EdgeConvexity`/`AdjacentToFaces` **Err**；
  (b) `query_selector(Faces/Edges)` 会返回**重复的 u32 id**（同一个 `id_to_u32` 结果出现两次）。
- **为什么现在不阻塞**：15A 的产品路径上 `Solid::extrude` **不可达**——T1 的 `OcctKernel::extrude_polygon`
  按契约 D16 直接返 `Err(ANALYTIC_ONLY_EXTRUDE)`（`lib.rs:249-259`），而 T5 的桥是"解析→STEP→`read_step`"，
  我实测 STEP 往返后的拓扑是**干净**的（盒 6/12、L 14/28、人字形柱 7 faces/15 edges 全唯一，分类 0 err）。
  `iter_face` 的重复只出现在 `Solid::extrude` 的**内存结果**上。
- 建议改法（2 行，15C 之前做）：`Adjacency::build` 里按 `face.id()` 去重（用 `HashSet<u64>` 已见过的
  面跳过），`evaluate_faces`/`evaluate_edges` 里对同一个 `element.id` 只 push 一次。这样即便将来
  15C 让棱柱直接走 OCCT，`EdgeConvexity` 也不会因端盖重复而整查询 Err。

### 3）[已知限制，需 Lead 知晓] 含缝边的体（圆柱）上 `EdgeConvexity(Convex/Concave)` 仍整查询 `Err`

- 位置：`eval_edge_convexity` 对谓词树里出现的每条边求值，缝边 `Err` 会经 `?` 让**整个** `query_selector`
  返回 `Err`（我实测圆柱 3 条边：2 条圆环边可判 Convex，但缝边使 `resolve_edges(Convex)` 整体 Err）。
- 影响：DSL 默认 `fillet` = `EdgeConvexity(Convex)`，在**圆柱类** OCCT 句柄上仍会 Err → 回退解析后端的
  折面圆角。这是契约 D7.5(b) 明确允许的（"非恰好两面相邻的边返 Err"），T4.log §12.2 也已写明；但
  "追加 commit 让默认 fillet 走 OCCT"这个目标**只在无缝边的体上成立**。若产品很在意圆柱倒角，后续可
  考虑"逐边跳过不可判定边、只对可判定集合求值"（那会改变 D7 的 Err 语义，属契约层决策，不是 T4 能自行改的）。
- 不需要 T4 返工；提醒 Lead 不要把"默认 fillet 已全面走 OCCT"写进验收结论。

### 4）[残留风险] `Face::project` 在 OCCT 抛异常时是 `assert!` panic，不是 `Result`

- 位置：`Face::project`（cadrum `occt/face.rs:~85`）在 FFI 返回 false 时 `assert!` panic；T4 的
  `EdgeConvexity`（`adjacent_face_normals`）与 `NormalParallel` 都调用它，只能对**返回后的零/非有限法向**
  做检查，无法把 panic 转成 `Err`。
- 评估：该 FFI 只在 OCCT 抛异常或面**无界**时返回 false（有界面总有边界可退回）；退化点（锥顶/球极）
  返回的是**零法向**而不是 false，会被 T4 的 `length() <= 1e-12` 检查转成 `Err`（正确）。所以我未能
  构造出会触发的实体；`CADRUM_API_SURVEY.md` 附录 B7/C11 已把它列为已知风险。属 cadrum 设计，
  15A 不建议为此加 `catch_unwind`。

### 5）[文书性] `T4.log` §0 说"最初按 (a) 恒 Err，Lead 复核后指出"，但 §4 保留的"历史论证"标题
写成了"`EdgeConvexity`：决策 (b)"后又划掉 (a)。这是同一文件里两次决策的叠加叙述，读起来略绕；
不影响事实与证据。若追求可读性可在 §4 顶部加一行"现行决策见 §13；§4 以下划线部分是历史"。

---

## 我无法判断的

1. **合并到 master 后的整体门禁**：任务书给了 merge commit `113aa9c`，但我按指示审的是 `.worktrees/t4`
   分支的两个 commit（HEAD=`3bb2e41`）。我**没有**在 master 上跑门禁，因此无法判断 T2（14 个测试）
   与 T4 合并后的交互（例如 T2m 的 `face_metadata` 与 T4 的 `query_selector` 用同一映射的交叉断言）。
   若 Lead 需要，应在主树用**独立 target** 再跑一次 `cargo test -j 1 --workspace`（预期 220 = 206+14）。
2. **T4.5 的实际产品行为**：`resolve_edges` 会不会真的被 `features.rs::apply_fillet` 用上、DSL 默认
   fillet 是否真的不再回退，属 T4.5 的验收；本任务只保证接口与语义正确。
3. **预修复代码的复现**：T4.log §13.5 声称修复前圆柱圆边会 `plus=true/minus=false`。我验证了**修复后**
   的行为（`false/false`）与几何机理，但没有回滚那一行重建来复现修复前的失败（那属于改产品代码，
   不在审查权限内）。
4. **`Solid::extrude` 端盖重复是 cadrum 的已知/预期行为还是 bug**：我只实测到现象（同一 `Face::id()`
   出现两次、`ffi.cpp` 注释与行为矛盾），没有足够证据断言上游意图；建议 15C 前向上游确认。
5. **`Face::project` panic 路径的实际可达性**：没有构造出触发实体（见问题 4），无法判断严重程度。

---

## 给 Lead 的一段话

**PASS。** 最关键的一条理由：追加 commit 的 `EdgeConvexity` 判据不是"看起来对"——我用代数证明了
`d = normalize(n1−n2)` 与空腔平分线严格成 ±90°，因此 θ<180° 时两个探针必然都在空腔（双双 false →
Convex）、θ>180° 时都必然在材料里（双双 true → Concave），并在 1439 个角度上数值扫描 0 失败；又在
**4 个不来自它测试的 OCCT 几何**上实测对上（盒 12 凸、L 21/1/6、圆柱两条曲边 2 凸且缝边 Err、带圆角体
13 凸+2 相切、以及一个 **280.39° 非 90° 凹棱**判 Concave），并回到 cadrum 的 `ffi.cpp` 源码确认
`Face::project().1` 确实是外法向（`TopAbs_REVERSED` 已翻转）。门禁在私有 target
`G:/newcad/target/t4-review-private` 下全绿：fmt=0、clippy=0、crate **28 passed**、workspace
**206 passed / 0 failed**；写域恰好 3 个声明文件，无删测试、无 `#[ignore]`、无放宽断言。
可以合并。建议（不阻塞）：下一任务顺手补一条"圆柱圆环边 = Convex"的回归测试钉住 `Edge::project` 吸附；
15C 前给 `Adjacency::build` 加按 `Face::id()` 去重，以避免 `Solid::extrude` 端盖重复导致整查询 Err。
