# T3b 独立审查报告（重派；前审查者崩溃未产出）

## 结论：CHANGES_REQUIRED

**审查对象**：worktree `G:\newcad\.worktrees\t3b`（分支 `task/t3b`），提交 **`f5b1a26`**
（父提交 `63c5d37`）；已合并为 master 的 merge commit `f8499cd`，master 现状 `e9aab1c`。
**审查时间**：2026-12-05 12:53–13:2x（Asia/Shanghai）。
**审查者立场**：未参与 T3b 实现。全部门禁在**私有 target** 独立冷/热编译重跑；产品代码只在
「破坏性验证」窗口内临时改过并已逐字节还原（§2.3 有哈希证据），最终 `git status` 干净。

**一句话结论**：P2（退化边毒死 `edge_metadata`）与 P3（OCCT 非法 `Ok`）这两个**目标缺陷本身**
都真实复现、修好、并且断言真的在起作用（破坏性验证三条不变量逐条打靶成功）。**但是** P3 新增的
「体积不得增大」不变量**过宽**：它会误杀合法的**凹边圆角/倒角**（加材料），而且这是**本 commit
单独引入**的受控回归（A/B 实验，§4.1），并已使合并后 master 上 T6.5 的 row 3「凹圆角必须加材料」
能力静默失效（测试因接受 `Err` 分支而仍绿）。`T3b.log` §5.2 用「全仓 `apply_fillet` 调用点均选
凸边、本阶段没有这样的产品路径」解释该限制，**该陈述在合并后的树上是错的**。故要求一处窄改动。

---

## 0. 审查对象、写域与「无放宽」核对

### 0.1 提交与写域

```
$ git -C .worktrees/t3b show --numstat f5b1a26
139  30  crates/aether-kernel-occt/src/features.rs
 78   9  crates/aether-kernel-occt/src/metrics.rs
132   1  crates/aether-kernel-occt/tests/fatal_defects.rs
135   0  crates/aether-kernel-occt/tests/mesh_metadata.rs
365   0  docs/evidence/T3b.log
$ git -C .worktrees/t3b status --porcelain      # 空
$ git -C .worktrees/t3b rev-parse HEAD          # f5b1a26d1a0cab5f4e406ea85956b6c774757c9c
```

- 恰好 5 个文件，与任务书声明的写域**完全一致**，无越界；契约/计划/交接文档、`aether-contracts`、
  `Cargo.toml`、`selector.rs`、`mesh.rs`、`topology.rs` 均不在 diff 中。
- 合并完整性：`git merge-base --is-ancestor f5b1a26 f8499cd` = true；
  `git diff --stat f5b1a26 e9aab1c -- crates/aether-kernel-occt` = **空**（合并没有再改，master 上
  OCCT 内核行为 = 本 commit 行为）。

### 0.2 没有放宽/删除断言、没有 `#[ignore]`、没有硬编码通过值

- 删除行共 40 处（`features.rs` 30 + `metrics.rs` 9 + `fatal_defects.rs` 1），逐行核对**全部**是重构
  （`with_solid` 闭包改成返回元组、`polyline_midpoint`/`edge_midpoint` 签名改 `Result<Option<…>>`）
  与 1 行 `use` import 扩展；**没有任何被删的 `assert`/`should_panic`/容差**
  （`git show f5b1a26 -- crates/ | grep -E '^-[^-]' | grep -i 'assert\|ignore\|should_panic'` 为空）。
- `#[ignore]` 全 crate = 0；新增行里没有 `#[allow]`。
- 测试数静态核对（父 vs 本 commit）：`fatal_defects` 8→10、`mesh_metadata` 5→6，其余 5 个 test 文件
  一字未改 → 该 crate 58→61，与 `T3b.log` §7.3 的「基线 58 → 61，新增恰好 3 条」一致。
- 3 条新测试全部是**性质断言 + `println!` 实测值**，没有把打印值写成断言常量；P3 的 `Ok` 分支
  直接 `panic!` 并把实测体积/bbox/watertight 打出来（见 §2.2 Variant-A 输出），是**负向对照**
  而不是「一刀切拒绝」的假绿。
- `docs/evidence/T3b.log` **在 commit 里**（365 行），且 §3 有**修复前的完整量值表**；该表的数字
  被我的 Variant-A 破坏性实验逐位复现（§2.2），不是事后编的。

---

## 1. 复现结果（命令 + 真实输出片段 + target 目录）

**环境**：`cargo 1.99.0`；`TMP/TEMP=G:\newcad\target\tmp`；
`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；
工作目录 `G:\newcad\.worktrees\t3b`；私有 target：
**`CARGO_TARGET_DIR=G:/newcad/target/t3b-review-private2`**（未用 Lead 的 `t11-final`）。
原始日志：`G:/newcad/target/t3b-review2-gates.log`、`t3b-review2-occt-gates.log`。

| # | 命令 | 结果 | 与 T3b.log 对比 |
|---|---|---|---|
| 1 | `cargo fmt --all -- --check` | `FMT_EXIT=0` | 一致 |
| 2 | `cargo clippy -j 2 -p aether-kernel-occt --all-targets -- -D warnings` | `CLIPPY_CRATE_EXIT=0`（无 warning） | 一致 |
| 3 | `cargo test -j 1 -p aether-kernel-occt` | **61 passed / 0 failed / 0 ignored**（9 套：6+9+10+6+3+23+2+2+doc0） | 一致（58→61） |
| 4 | `cargo test -j 1 --workspace` | **239 passed / 0 failed / 0 ignored**（45 套） | 一致（239 = 既有 178 + 61） |
| 5 | `cargo test -j 1 -p aether-kernel --features occt` | **66 passed / 0 failed**（10 套，含 T5 的 `auto_kernel` 15 条） | 一致 |
| 6 | `cargo test -j 1 -p aether-app --features occt --test export_roundtrip_gate` | **3 passed / 0 failed** | — |
| 7 | `cargo test -j 1 -p aether-app --features occt --test occt_capability_eval` | **本分支无此 target**；在 master `e9aab1c` 上另跑：**7 passed / 0 failed**，但 row 3 行为变了（见 §4.1 P1） | 见下 |

**流程性事实（不是 T3b 的缺陷，但影响复现口径）**：任务书要求的 gate 7 `occt_capability_eval`
是 **T6.5 的产物**（`0b9dc83` 合并），它在 T3b 分叉点 `63c5d37` **之后**才进入 master，所以
`f5b1a26` 树上根本没有这个测试文件（`error: no test target named occt_capability_eval`）。
为回答「合并后是否误杀合法特征」，我在**合并后的 master `e9aab1c`** 上跑它，
私有 target `G:/newcad/target/t3b-review2-master`，日志
`G:/newcad/target/t3b-review2-master-capability.log`。

**T3 关键数字逐字不变（`--nocapture --test-threads=1` 实测）**：

```
T3 fillet_is_a_true_arc: removed=618.053289415349 volume=399381.946710585
T3 chamfer_is_really_applied: removed=640.000000000 volume=399360.000000000
T3 shell_is_inward_and_matches_the_analytic_volume: volume=49792.000000000
T3 inertia: ... translated_Iyy=4.416666666667e11
T3 fillet_r49...: r49 volume=448474.099031727
T4.5 two selectors: V_B=68.672587713 (analytic 68.672587713)
→ 与 T3.log / T3b.log §7.3 逐字一致；既有无一条断言被放宽。
```

**P2/P3 实测（同一 crate，`--nocapture`）**：

```
[T3b] 100x80x6 plate + fillet(edges(convex), r=2): volume=47372.058808537 mm^3,
      edges=56, zero-length edges=2 (dense ids [55, 56])
[T3b] r=2 accepted: volume=47372.058808537 mm^3
      bbox=[-1.000000004440892e-7,...]..[100.0000001, 80.0000001, 6.0000001] watertight=true
[T3b] r=3.5 rejected: ... measured volume 62272.606821 ... input volume 48000.000000 ...
[T3b] r=4 rejected:   ... measured volume 77758.787505 ...
[T3b] r=5 rejected:   ... measured volume 76544.989551 ...
```

与 `T3b.log` §2.1/§4 逐字一致（含 56 条边、2 条零长度边、dense id [55,56]）。`r=2` 正对照确为
`Ok`、`warning=None`、体积 **47372.0588 < 48000**、bbox 在盒内（±1e-7）、`watertight=true`。

---

## 2. 两条不变量的阈值评估 + 破坏性验证结果

### 2.1 阈值与裕度评估（`features.rs:43-54, 167-204`）

| # | 不变量 | 实现阈值 | 合法侧实测 | 非法侧实测 | 结论 |
|---|---|---|---|---|---|
| 1 | 体积不得增大 | `v <= in*(1+1e-9) + 1e-6 mm^3`（`features.rs:175`） | 6 条既有合法路径全部**小于**输入：`r=2`@48,000→47,372.06；`r=6`@400,000→399,381.95；`r=49`@**500,000**（100×100×50 夹具）→448,474.10；`d=4`@400,000→399,360.00；`shell -2`@400,000→49,792.00；`shell→r=1`@49,792→49,781.27 | 62,272.61 / 77,758.79 / 76,544.99（比输入**多** 14,272–29,759） | 阈值本身**裕度极大**（4 个数量级），抓 P3 没问题；**语义过宽**（见 §4.1 P1） |
| 2 | bbox 不得超出 | 每侧 `1e-5 mm`（`features.rs:46,184-194`） | 合法圆角/倒角 bbox 实测在 `[-1e-7 … 尺寸+1e-7]`，被输入 bbox 完全包含 | 三轴伸出 16.93 / 19.35 / 24.18 mm | 合理（契约 D12 要求容差、禁止「完全相等」），裕度 6 个数量级 |
| 3 | 水密不得退化 | 仅 `true → false` 判违规（`features.rs:196-204`） | 6 条既有合法路径实测全 `watertight=true`（T3b.log §5.1 表） | P3 三档全 `false` | 设计正确：输入本来 `false`（D6.1 多壳假阴性）不参与比较，不会误拒合法特征 |

> 注：`fillet_r49` 用例的夹具是 **100×100×50 = 500,000 mm³** 的板（`fatal_defects.rs:315-337`），
> 所以 448,474 是「去材料后的合法结果」，而且它**走的是 `apply_fillet`**——这恰好说明不变量 1
> 在合法大半径圆角上没有误杀（若把输入误当 400,000 就会误判成「体积变大」，特此澄清）。

### 2.2 破坏性验证：三条不变量逐条打靶（临时改 → 跑 → 还原）

用一个只跑 P3 负向测试的脚本：`G:/newcad/target/tmp/t3b_review_probes.sh`，
日志 `G:/newcad/target/t3b-review2-probes.log`。

**Variant-0（未改）**：P3 测试 `ok`，三条都走「体积」分支报 `invalid fillet result`。

**Variant-A：把 `features.rs:90` 的 `ensure_feature_result_is_valid("fillet", …)?` 注释掉**
（chamfer 仍保留）：

```
thread 'fillet_that_occt_accepts_but_produces_invalid_geometry_is_rejected' panicked at
crates\aether-kernel-occt\tests\fatal_defects.rs:181:17:
OCCT returned Ok for r = 3.5 on a 48,000 mm^3 plate: handle 2 has volume 62272.60682084879 mm^3,
bbox [-16.928785567224462, -17.19045939672628, -19.015299993889524]..
      [116.92878555343184, 96.41305543892172, 24.540148861924298], is_watertight=false;
handover §2.2 item 7 forbids forwarding an unverified Ok
test result: FAILED. 0 passed; 1 failed
```

→ **断言确实在起作用**：不变量一去掉，`r=3.5` 立刻变回 `Ok` + 非法几何（体积/bbox/水密与
`T3b.log` §3 修复前表逐字一致：62272.606821、`[-16.928785567…]`、`false`）。

**Variant-B：只把体积上限改成 `+∞`（bbox + 水密仍生效）**：

```
[T3b] r=3.5 rejected: invalid fillet result: the bounding box grew on axis 0
      ([-0.0000001, 100.0000001] mm -> [-16.9287856, 116.9287856] mm); ...
[T3b] r=4 rejected: ... bbox ... -> [-19.3471835, 119.3471835] mm ...
[T3b] r=5 rejected: ... bbox ... -> [-24.1839794, 124.1839796] mm ...
test result: ok. 1 passed
```

**Variant-C：体积 + bbox 都关掉（只剩水密）**：

```
[T3b] r=3.5 rejected: invalid fillet result: the input is a single closed shell but the result is
      not, so the fillet broke the body; ...
test result: ok. 1 passed
```

→ **不变量 2、3 也都是独立的、可触发的**，不是摆设；且三条对 P3 的三种缺陷面（体积/外伸/破壳）
各有一层拦截。额外确认：`chamfer` 走同一个函数（`features.rs:129`）。

### 2.3 还原证据（纪律要求）

```
$ git -C .worktrees/t3b rev-parse HEAD
f5b1a26d1a0cab5f4e406ea85956b6c774757c9c
FEAT_SHA_NOW=d7720cf9229844cdf7ea4cc6d4f16dc261148a33
FEAT_SHA_IN_HEAD=d7720cf9229844cdf7ea4cc6d4f16dc261148a33   ← 逐字节相同
$ git -C .worktrees/t3b status --porcelain    # 空（临时探针测试文件已删除）
```

临时改动只有 `features.rs`（3 个变体，每次都被 `git checkout HEAD --` 覆盖），最终哈希与
HEAD blob 相同，`git status` 干净。

---

## 3. P2 占位是否诚实（是否只是「掩盖」）

**结论：诚实，不是掩盖。** 证据来自我自己的独立探针（`--nocapture`，跑完即删），不是采信实现者描述。

### 3.1 退化边到底长什么样（`100×80×6` 盒 + `fillet(edges(convex), r=2)`）

`edge_metadata` = 56 条边；**adjacency 直方图 = {1 邻面: 8, 2 邻面: 48}**。其中 8 条 1 邻面
（=OCCT 的 seam/退化边）全在圆角与平面的相切角点，逐条实测：

```
id=17 len=3.140185e-16 adj=[6]  mid=[1.9999999999999993, 1.9999999999999996, 0.0] tan=[0,0,0] dih=180 SmoothTangent
id=19 len=3.140185e-16 adj=[7]  mid=[1.9999999999999993, 1.9999999999999996, 6.0] ...
id=27 len=2.220446e-16 adj=[10] mid=[1.9999999999999996, 78.0, 0.0] ...
id=32 len=2.220446e-16 adj=[12] mid=[1.9999999999999996, 80.0, 4.0] ...
id=53 len=2.220446e-16 adj=[22] mid=[98.0, 1.9999999999999996, 0.0] ...
id=54 len=2.220446e-16 adj=[23] mid=[98.0, 1.9999999999999996, 6.0] ...
id=55 len=0.0          adj=[25] mid=[98.0, 78.0, 0.0]  ← T3b 新判为「退化」
id=56 len=0.0          adj=[26] mid=[98.0, 80.0, 4.0]  ← T3b 新判为「退化」
```

关键事实：**这 8 条边全都是 1 邻面边**，而 `metrics.rs:277` 对「1 邻面」**本来就**报
`(180.0, SmoothTangent)`；`edge_tangent`（`metrics.rs:577-586`）对无方向边**本来就**报零向量。
所以 T3b 给退化边填的 `tangent=[0,0,0] / dihedral=180 / SmoothTangent`，**和旁边 6 条数值上
几乎同样退化的兄弟边（长度 2.2e-16）走旧分支得到的输出逐字段相同**——它不是新编的语义，
只是把「旧的 1 邻面约定」照搬到采样恰好为 0 的那两条上。这也解释了为什么占位值在下游不会
产生新的凸凹语义：`SmoothTangent/180` 在这 6 条近零边上**早在 T3b 之前就是这个值**。

### 3.2 `adjacent_face_ids` / `midpoint` 仍正确

- `adjacent_face_ids` 来自独立的 `EdgeFaceAdjacency`（`metrics.rs:238` 构建），与中点/tangent 无关；
  实测 8 条 1 邻面边分别指向 8 个不同的 face id（6,7,10,12,22,23,25,26），非空且**互不相同**，
  与「每个角点面一条 seam」自洽。不是编出来的 id。
- `midpoint`：退化边取 `Edge::start_point()`（起终点重合，**起点即中点**）。实测
  `[98.0, 78.0, 0.0]` / `[98.0, 80.0, 4.0]`，与相邻 6 条近零边投影得到的中点
  （`[98, 1.999…, 0]` 等同族坐标）同一点系、有限，不是 NaN/0。
- **D7.3 稠密索引没有被跳过**：`export_snapshot` 实测 `edges=56`、`edge_polylines` 浮点数
  **392 = 7×56**；退化边的两条 stride-7 记录确实存在且两端点相同：
  `[98.0, 78.0, 0.0, 98.0, 78.0, 0.0, 55.0]`、`[98.0, 80.0, 4.0, 98.0, 80.0, 4.0, 56.0]`。
  `snapshot.is_watertight=true`、`volume=47372.058808536785`。→ 通道是真的通了，不是把边过滤掉。

### 3.3 下游会不会误判（`EdgeConvexity` 等）

- **选择器 `EdgeConvexity` 根本不读 `edge_metadata`**：它走 T4 的 `probe_edge_convexity`
  在 `Solid` 上做双探针（`selector.rs:246`），与元数据通道无关 → 不会因占位值误选边。
- 真正消费元数据的是：`dfm.rs`（只看 `Concave && |tangent_z|>0.85 && dih<170`，占位值三条都不满足
  → 不会误报 DFM 缺陷）、`aether_mcp` 的 `aether_decompile_step_to_dsl`（用
  `AttributedAdjacencyGraph::from_contracts` 建 AAG，退化边作为 `length=0` 的 `SmoothTangent` 弧
  进入，消费者手里有 `edge_length_mm` 可以过滤）、GUI 元数据面板。
- 残余（**不构成缺陷，但应记录**）：判「退化」用的是**精确 0**（`total == 0.0` /
  `(end-start).length() == 0.0`），所以另外 6 条数值上同样退化的边仍报 `2.2e-16` / `3.1e-16` 而不是 `0.0`；
  这是 T3b 之前就有的口径，不是回归，但「零长度」上报并不一致。若将来把 `length==0` 当过滤条件，
  这 6 条会漏掉。

---

## 4. 问题清单

### P1（阻断，必须处置）：体积不变量过宽，误杀合法**凹边圆角**（本 commit 引入的回归）

**位置**：`crates/aether-kernel-occt/src/features.rs:175`（`ensure_feature_result_is_valid`
的不变量 1，经 `:90` 的 `apply_fillet` 调用生效）；也可对照 `:155-157` 的文档断言。

**事实**：凹边圆角（rolling ball 填内角）**合法地增加材料**，被 `result_volume <= input*(1+1e-9)+1e-6`
判为 `invalid fillet result`。我用**只改 `features.rs` 的 A/B 受控实验**证明这是本 commit 单独造成的：

```
A) 当前树（f5b1a26）：
   [PROBE-B] L-shape before=225000 concave_edges_selected=1 analytic_gain=42.920367320510344
   [PROBE-B] CONCAVE FILLET Err: invalid fillet result: measured volume 225042.920367 mm^3
             against the input volume 225000.000000 mm^3 ...
B) 只把 features.rs 换回父提交 63c5d37（其余文件不动）：
   [PROBE-B] CONCAVE FILLET Ok warning=None after=225042.92036732048 gain=42.920367320475634
```

B 的 gain 与解析公式 `50*(4−π)=42.920367320510` 相对差 8.1e-13 → 这个凹圆角**几何是正确的**，
不是「另一个非法 Ok」。A/B 里除 `features.rs` 外全部相同，回归唯一归因于本 commit。

**合并后（真正要验收的 master）上的后果**（`G:/newcad/target/t3b-review2-master-capability.log`）：

```
[T6.5] row 3: OCCT refused the concave fillet (accepted but recorded):
       apply_fillet: the analytic fallback changed nothing (empty selection or no machinable edge);
       refusing to report it as a successful fillet (contract D15.5)
test result: ok. 7 passed; 0 failed
```

对比 `T6.5.log:177` 合并前的记录：

```
[T6.5] row 3: concave fillet gain=42.920367320534 expected=42.920367320510 before=225000 after=225042.920367321
```

即：**T6.5 的 row 3「凹圆角必须加材料而不是静默 no-op」这一条 OCCT 能力在合并后消失了**，
但因为 `occt_capability_eval.rs:19` 的表里写着「an OCCT `Err` is also accepted but must be recorded」，
测试走 Err 分支照样 `ok` → 门禁全绿、能力静默退化。这不是「纸面能力」，`T6.5.log` 独立验证过、
`T11.log` §5 也把该套件计为 7 passed。

**为什么它算「产品路径」而不是边角料**：

1. DSL 的 `fillet/chamfer` 支持显式 `target=`（`evaluator.rs:768,775` 的 `get_selector`，
   不传才默认 `edges(convex)`），parser 明确支持 `concave`（`parser.rs:688`）→
   `fillet(target = edges(concave && …), radius = …)` 是合法产品程序；
2. `aether-assembly/src/dfm.rs:55` 的自动修复片段**推荐的正是**
   `|> fillet(target = edges(concave && parallel(+Z)), radius = 3.0mm)`；
3. T6.5 把凹圆角当成一条独立验收行（静默 no-op 缺陷的修复证据）。

**建议的最小改法**（仍在 T3b 写域内）：把「不得加材料」限定到**所选边全为凸边**时才生效。
`crates/aether-kernel-occt/src/selector.rs:246` 的 `probe_edge_convexity(solid, edge_id)` 是 `pub`，
在 `apply_fillet`/`apply_chamfer` 的 `with_solid` 闭包里对解析出的 `edge_ids` 逐条探一次，
把 `may_add_material: bool` 传给 `ensure_feature_result_is_valid`，仅当 `!may_add_material` 时执行
不变量 1（不变量 2/3 对凹边同样成立，可保持无条件）。预期效果：P3 的 `r=3.5/4/5`（全凸选择器）
仍然 `Err`，凹圆角恢复 `Ok`，T6.5 row 3 恢复 Ok。
**若 Lead/用户决定接受该能力损失**，则必须一并做到：(a) 改掉 §4 的 **P2（证据不实）** 条列的**错误论据**；
(b) 在 T6.5 的 row 3 里**显式断言**新的 Err（让损失可见，而不是被「Err 也接受」吞掉）；
(c) `T11.log` §7.8 的限制措辞改为「显式 `edges(concave)` 目标会被误拒」，而不是「产品路径只有
`edges(convex)`」。这三项都不在 T3b 写域，需要 Lead 决策。

### P2（中，证据不实）：`T3b.log` §5.2 与 `features.rs:155-157` 的论据是错的

`T3b.log:180-189`：

> 不变量 1 的语义前提是「选择器选的是凸边」…**本阶段没有这样的产品路径**（`grep` 全仓
> `apply_fillet` 的调用点均选凸边；`tests/selector.rs` 的凹边圆角测试直接调 `Solid::fillet_edges`，
> 不经过 `apply_fillet`）

事实：T3b 分叉时该 grep 或许成立，但**合并后的 master 上至少有两处反例**：T6.5 的
`crates/aether-app/tests/occt_capability_eval.rs:457`（`apply_fillet` + `Concave`，就是 row 3），
以及 §4.1 说的 DSL `target=` 路径。`features.rs:155-157` 的
「outside every Phase 15A product path, whose default selector is `edges(convex)`」同样把
「默认选择器」偷换成「唯一可能的选择器」。**这句话必须改**，否则它会被下一轮审查/验收当依据。

### P3（低，文档）：`FEATURE_VOLUME_ABS_TOL_MM3` 的注释与常量自相矛盾

`features.rs:51-54`：常量是 `1e-6`，注释写「1 mm^3 is ~2e-5 of the smallest fixture here and still
three orders of magnitude below the ~14,000+ mm^3」。按常量应是 `1e-6 mm^3`、比 14,000 小 **10 个**
数量级、比 48,000 小 10.7 个。功能无影响（`T3b.log` §5 表写的是对的），但注释是错的。

### P4（低，测试覆盖）：`chamfer` 那一半不变量没有负向测试，我也找不到能触发它的夹具

`apply_chamfer` 加了不变量（`features.rs:129`），但新增的 3 条测试只打 `fillet`。
我用探针扫了 `100×80×6` 全凸边 `d=0.5/1/2/2.5/3/3.5`：合法档 0.5–2.5 全 `Ok`（体积
47,907.67 / 47,633.33 / 46,554.67 / 45,758.33，bbox 不变、`watertight=true`），`d>=3` 被 OCCT
自己拒绝（`Chamfer failed: distance=… does not fit the local geometry on 12 edge(s)`）。
所以**没有找到「chamfer 返回非法 Ok」的实例**——该分支是防御性代码，缺反向测试。
不是阻断项，但应在日志里如实写成「chamfer 侧只验证了合法档不被误杀」。

### P5（很低，健壮性）：bbox 不变量没显式拒绝非有限 bbox

`features.rs:184-194` 用 `<` / `>` 比较；若 `bounding_box()` 返回 NaN，两个比较都为 false
→ 该轴放行。`volume` 侧写了 `!result_volume.is_finite()`，bbox 侧没写。建议加
`!result_bbox[i].is_finite() → Err`。

### P6（信息，非缺陷）：P3 的 Err 在**解析基**路由上会进 D15.2 回退，用户看到的错误不是真正的因

`AutoKernel::apply_fillet`（`auto_kernel.rs:543-562`）把「解析基 + OCCT Err」一律当 OCCT 失败去做
解析自愈；新不变量返回的 `invalid fillet result` 也算 Err。合并后 master 的 row 3 输出就是这种：
真正原因是「OCCT 返回了非法 Ok」，最终抛给用户的是
`apply_fillet: the analytic fallback changed nothing …`（误导）。这是既有 D15.2 设计的副作用，
不是 T3b 违规，但会让 §4.1 的现象更难排障，建议 Lead 知悉。

### P7（很小，口径）：P2 的「零长度」判定是精确 0

见 §3.3 残余：8 条数值退化边里只有 2 条被报成 `0.0`，另 6 条报 `2.2e-16`。不是回归（T3b 前就
如此），但要把「过滤 length==0」当下游规则就必须知道这个口径。

---

## 5. 我无法判断的

1. **凹边圆角能力是否属于 Phase 15A 必须保住的验收项**：契约 D4.3/D16 只把 shell/fillet 的
   「不许静默假成功」写死，没有写「必须支持凹边」。所以 §4.1 的处置是**工程判断**：
   我的立场是「一个曾经被 T6.5 独立验证过、且 DSL/DFM 都推荐的合法特征，被一条为另一个目的加的
   不变量误杀，且证据日志的论据是错的」——这必须由 Lead/用户明确裁决，而不是默认吞掉。
2. **T5.5 审查记录的 `r=3.5 → 78274.33` 与本任务 `62272.61` 的差异**：`T3b.log` §3 的解释
   （T5.5 走 `AutoKernel` + STEP 桥，T3b 走 `OcctKernel::create_box`，自交非法体的收尾拓扑随输入
   顺序变）**在我这里只单向验证**：我复跑的直接 `OcctKernel` 路径确为 62272.60682084879，与
   T3b 表逐字一致；但我没有在桥接 `AutoKernel` 路径上复现 78274.33。该差异不影响不变量有效性
   （两种非法体都被拦），故不作为问题，只登记为未复现。
3. **T3b.log §7.2 声称的 `cargo clippy --workspace --all-targets -- -D warnings` = 0**：我只跑了
   任务书要求的 crate 级 clippy（0 warning），workspace 级是附加非门禁项，未独立复跑。
4. **性能**：`apply_fillet/chamfer` 现在每次多算 1 次输入 `volume/bbox/sew` 与 1 次结果 `volume/bbox/sew`
   （`is_watertight` 是一次 `Solid::sew`）。我没有做 82 件/大件的耗时对比，不能判断是否有可见
   perf 回归（T11 的 82 件走解析路径，大概率不受影响）。
5. **2 邻面的退化边会怎样**：本夹具里 8 条退化/seam 边**全部是 1 邻面**，所以占位值恰好等于
   旧分支的诚实值。若某个 OCCT 结果出现「2 邻面的零长度边」，代码会报 `180/SmoothTangent`
   而**没有做双探针**——那是未测量的断言，但本夹具不产生这种边，我无法实测其下游影响。

---

## 给 Lead 的最终一段话

**CHANGES_REQUIRED（差一处窄改动）。** T3b 的两个目标缺陷都真实修好了：P2 我复现了 56 条边 /
2 条零长度边的诚实上报、`edge_polylines` 392=7×56 与 `export_snapshot` 恢复，且退化边的
`tangent/dihedral/convexity` 与旁边 6 条近零边**旧分支**输出逐字段相同（不是掩盖）；
P3 的三条不变量我用 Variant-A/B/C 逐条打靶：拿掉调用 `r=3.5` 立刻回到 `Ok` + 体积 62272.61 /
bbox 外伸 / 非水密，保住调用则三条各自都能独立拒绝；门禁 61 / 239 / 66 / 3 全绿、T3 数字逐字不变、
无放宽断言、无 `#[ignore]`、`T3b.log` 在 commit 里且修复前表可复现。

**但** P3 的「体积不得增大」不变量写成了对**任何**选择器生效，于是一个合法的**凹边圆角**被误杀：
同一 L 形体、同一 `edges(concave)` 选择器、`r=2`，只把 `features.rs` 换回父提交就从
`Ok(gain=42.920367320475634)` 变成 `Err(invalid fillet result: 225042.92 vs 225000)`（解析值
42.920367320510，相对差 8e-13，几何是对的）。合并后的 master 上，T6.5 的 row 3 已因此从
`Ok(gain=42.92)` 变成 `Err(analytic fallback changed nothing)`，而该测试允许 Err 分支所以照样绿——
**门禁看不见这次能力退化**；`T3b.log` §5.2 用来解释的「全仓 `apply_fillet` 调用点均选凸边、本阶段
没有这样的产品路径」在合并树上是**错的**（DSL 支持 `target=edges(concave)`，`dfm.rs:55` 自己就在
推荐这种程序，T6.5 的 row 3 也在用）。

请求处置（二选一，二者都不大）：
**(a) 推荐** 在 T3b 写域内把不变量 1 限定为「所选边全为凸边」（`selector::probe_edge_convexity`
逐条探，`may_add_material` 传进去），不变量 2/3 保持不变 → P3 仍拦、凹圆角恢复；同时改掉
`T3b.log` §5.2 与 `features.rs:155-157` 的论据。
**(b)** 若明确接受该能力损失：把 T6.5 row 3 改成**显式断言**新的 Err（让退化可见）、
修正 `T6.5.log` §4.3 与 `T11.log` §7.8 的措辞、并改 `T3b.log` §5.2。这需要你/用户裁决。
除此之外的 T3b 产物我认为可以合并。
