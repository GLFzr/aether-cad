## 结论：PASS

**审查对象**：worktree `G:\newcad\.worktrees\t3`（分支 `task/t3`），被审提交 **`f10e3cd`**（父提交 `ff9feaf` = 只有 T1）；已合并为 master 的 merge commit `3685201`（`git merge-base --is-ancestor f10e3cd master` = true，且 `git diff f10e3cd master -- crates/aether-kernel-occt/{src/features.rs,tests/fatal_defects.rs}` 为空 → 合并后未再被改）。
**审查时间**：2026-12-05 00:07–00:30（Asia/Shanghai）。
**审查者立场**：未参与 T3 实现。所有门禁均由我在**私有 target 目录** `G:/newcad/target/t3-review-private` 下独立冷编译重跑（未采信实现者贴图），`-j 1`（clippy `-j 2`），未改动任何产品代码。

---

## 复现结果（命令 + 真实输出片段 + 用的 target 目录）

**环境**：`rustc 1.99.0`；`TMP/TEMP=G:\newcad\target\tmp`；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；**`CARGO_TARGET_DIR=G:/newcad/target/t3-review-private`**（按任务要求使用私有 target，首次冷编 cadrum，clippy 面约 1m05s）。
**工作树状态**：`git rev-parse --short HEAD` = `f10e3cd`；`git status --porcelain` = 空。

### 0. 写域核对（`git show --name-only f10e3cd`）

```
crates/aether-kernel-occt/src/features.rs
crates/aether-kernel-occt/tests/fatal_defects.rs
docs/evidence/T3.log
```

`git show --stat f10e3cd`：3 files changed, 1385 insertions(+), 18 deletions(-)。逐条对照 T3 写域（`features.rs` / `tests/fatal_defects.rs` / `docs/evidence/T3.log`）**全部命中，无越界**。18 行删除全部是 `ff9feaf` 里 `features.rs` 的 stub 文档与 `_kernel`-参数占位实现（`git diff ff9feaf f10e3cd | grep -E "^-[^-]"` 逐行核对过，没有任何既有测试/断言被删）。
**未被改动的文件**：`src/lib.rs`、`src/topology.rs`、`src/selector.rs`、`Cargo.toml`、`aether-contracts`、契约/计划/握手文档 —— 均不在 diff 中。

### 1. 门禁（审查者独立跑，命令与真实输出）

```bash
cd /g/newcad/.worktrees/t3
cargo fmt --all -- --check                                   # FMT_EXIT=0
cargo clippy -j 2 -p aether-kernel-occt --all-targets -- -D warnings   # CLIPPY_EXIT=0
cargo test -j 1 -p aether-kernel-occt                        # CRATE_TEST_EXIT=0
cargo test -j 1 --workspace                                  # WORKSPACE_EXIT=0
```

clippy（冷编后）：

```
   Compiling cadrum v0.9.2
   Checking aether-kernel-occt v0.1.0 (G:\newcad\.worktrees\t3\crates\aether-kernel-occt)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 05s
```

crate 门禁：**15 passed / 0 failed / 0 ignored**（T1 的 5 + T3 的 10），逐 target 与 T3.log §4.3 一致：

```
Running unittests src\lib.rs ...            running 3 tests -> ok. 3 passed; 0 failed
Running tests\fatal_defects.rs ...          running 7 tests -> ok. 7 passed; 0 failed
Running tests\primitives.rs ...             running 3 tests -> ok. 3 passed; 0 failed
Running tests\send_sync.rs ...              running 2 tests -> ok. 2 passed; 0 failed
Doc-tests aether_kernel_occt ...            running 0 tests -> ok. 0 passed
```

workspace 门禁（38 个 `test result:` 行全部 ok；`grep -c "^test result: FAILED"` = 0）：

```
awk '/^test result:/ {p+=$4; f+=$6; i+=$8} END {printf "SUM passed=%d failed=%d ignored=%d\n",p,f,i}'
SUM passed=193 failed=0 ignored=0
```

193 − 15 = **178 既有测试全绿**（与 T1.log §5.4 / T2_REVIEW 的基线一致）。

### 2. 实测数字（`--nocapture` 原始行，审查者自己跑出来的）

```
T3 temporary picker: edge id 1661874913744 endpoints DVec3(0.0, 0.0, 50.0) -> DVec3(0.0, 80.0, 50.0) length 80.000000000 mm; faces 6 -> fillet 7 / chamfer 7
T3 sealed shell -30: Shell failed: thickness=-30 incompatible with the geometry, or self-intersecting offset (0 open face(s)): result contains no solid
T3 sealed shell -2: volume=64384.000000000 (expected 64384.000000000)
T3 inertia: Ixx=1.186666666667e9 Iyy=1.666666666667e9 Izz=2.186666666667e9 translated_Iyy=4.416666666667e11
T3 fillet_is_a_true_arc: removed=618.053289415349 volume=399381.946710585 area=33778.530904626
T3 chamfer_is_really_applied: removed=640.000000000 volume=399360.000000000 area=33796.548339959
T3 fillet_r49_succeeds_and_r60_errors: r49 volume=448474.099031727 r60 error=Fillet failed: radius=60 does not fit the local geometry on 1 edge(s): BRepFilletAPI_MakeFillet did not complete
T3 shell_that_changes_nothing_is_rejected: error=apply_shell: shell changed nothing; OCCT returned the original solid (thickness -40 mm, volume 400000.000000 mm^3)
T3 shell_is_inward_and_matches_the_analytic_volume: volume=49792.000000000 bbox=[[-1e-7, -1e-7, -1e-7],[100.0000001, 80.0000001, 50.0000001]] area=50512.000000
```

与 `T3.log` §3 的每一条**逐位一致**（edge id 是堆地址，每次运行不同属预期，见契约 D7.3）。

### 3. 独立验算（审查者用纯算术核对，不看实现者结论）

```
80*(36−9π)                = 618.0532894153489   → 400000 − 它 = 399381.9467105846   （测试期望由公式现算，见 fatal_defects.rs:133-139）
圆角面积 34000−2·6·80−2·(36−9π)+(π/2·6)·80 = 33778.53090462617
倒角 80·4²/2 = 640.0；面积 34000−2·4·80−2·8+4√2·80 = 33796.548339959394
开顶抽壳 400000−96·76·48 = 49792
封闭抽壳 400000−96·76·46 = 64384
r49 板 500000−100·(2401−π·2401/4) = 448474.0990317273
惯量 Ixx/Iyy/Izz = 400000·8900/3, 400000·12500/3, 400000·16400/3 = 1.1866667e9 / 1.6666667e9 / 2.1866667e9
平移 +1000 → Iyy = 400000·((1100³−1000³)/(3·100) + 2500/3) = 4.4166666667e11
```

四条要求验算的值全部与测试断言里的解析值**完全一致**；测试代码里没有把 `399381`/`33778`/`4.4166e11` 之类的最终结果硬编码 —— 期望值都是公式现算（见下 §4.7）。

### 4. 逐条查（任务书要求的所有重点）

**4.1 圆角是真圆弧（不是 2 段折面）** —— 三条相互独立的证据：
- 体积断言 `fatal_defects.rs:133-139`：`removed = 80*(6² − π·6²/4)`，期望 `400_000.0 − removed`，容差 `FEATURE_REL_TOL = 1e-6`（`fatal_defects.rs:24`）。实测 618.053289415349 / 399381.946710585。
  **敏感性**：若为 2 段折面，切除量 = `80·(36 − 2·½·6²·sin45°)` = 843.532 mm³，与真圆弧差 **225.5 mm³ = 1e-6 容差带（0.399 mm³）的 564 倍** → 这条断言不可能被折算放过。
- 表面积断言 `fatal_defects.rs:145-153`：`34000 − 2·6·80 − 2·(36−9π) + (π/2·6)·80`，即**四分圆柱侧面** `(π/2)rL`；2 段折面的两平面面积 = 734.752 vs 圆柱 753.982，差 **19.23 mm² = 容差带（0.034 mm²）的 570 倍**。这是"圆柱弧 vs 折面"最直接的一条。
- 面数 +1（`features.rs:530-539`，单元测试 C）：6 → 7，且注释写明"replaces the sharp edge with one cylindrical face"；倒角也 6 → 7（`features.rs:549-558`）。**该单元测试确实在跑**（`cargo test -p aether-kernel-occt` 的 lib target：3 passed）。
（说明：面数 +1 单独不足以区分"圆柱"与"单平面"，但体积 + 面积两条已经把圆柱面钉死。）

**4.2 抽壳向内** —— `features.rs:99-101`：`let signed_thickness = -thickness_mm.abs();`，注释引用 D4.1，确实强制负号，不信任调用方符号。
断言**两条同时存在**（`fatal_defects.rs:210-247`）：体积 `assert_rel_eq(after.volume_mm3, 49_792.0, SHELL_REL_TOL=1e-9)` + bbox 两次（对字面 `[0,0,0]/[100,80,50]` 和 `before.bbox` 各一次，`BBOX_TOL_MM=1e-5`）。
**敏感性**：若向外长（传 `+2`），按契约 D4 实测体积 53776（相对差 8% >> 1e-9），bbox 会到 `[-2…102]`（差 2 mm >> 1e-5）→ "整体大 2 mm" 会被 bbox 断言当场抓住。

**4.3 no-op 不变量** —— `features.rs:116-124`：`|output_volume − input_volume| / input_volume < 1e-6 → Err("apply_shell: shell changed nothing; OCCT returned the original solid …")`。测试 `fatal_defects.rs:264-287` 用开顶盒 `t = -40` 走**公开 trait 方法** `apply_shell`，`expect_err` 且断言文本含 `"changed nothing"`；实测错误文本见 §2。若没有这条不变量，OCCT 会 `Ok(handle)` 原体 → `expect_err` 直接 panic。

**4.4 三个方法拒绝空选择** —— 三个都走 `match`：`Ok(..) => panic!`（不是只看 Err 存在），因此"返回 Ok(base)"会硬失败：
- `apply_fillet`：`features.rs:241-243` 空集 `Err("the selector matched no edges; refusing to return the unmoved solid (contract D15.5)")`；实测文本含 `no edge`。
- `apply_chamfer` 同一条路径（`features.rs:76` → `temp_resolve_edges`）。
- `apply_shell`：`features.rs:270-276` 空集 `Err("apply_shell: the selector matched no faces; refusing a silent closed shell or an unmoved solid (contract D15.5)")`；实测含 `no face`。
- 测试 `fatal_defects.rs:290-333` 还断言三次被拒后 base 体积仍 400000（1e-12）。

**4.5 倒角真的实现** —— `features.rs:64-86` 调 `solid.chamfer_edges(distance_mm, edges)`；`lib.rs:196-204` 把 trait 方法委派给它（trait 默认实现确实是静默 `Ok(base_handle)`，见 `aether-contracts/src/lib.rs:302-311`，我核过原文）。测试 `fatal_defects.rs:335-388`：`assert_ne!(chamfered, base)` + 体积 `before − 80·4²/2 = before − 640`（1e-6）+ 表面积公式（单平面倒角面 `4√2·80`）。实测 removed = 640.000000000。

**4.6 惯量对照** —— `fatal_defects.rs:390-447`：
- 原点盒三条对角线全部按 `m(b²+c²)/3` 等**公式现算**，容差 `INERTIA_REL_TOL = 1e-9`（`fatal_defects.rs:28`）。
- **平移 +1000 有独立断言**：`translate_solid(base,[1000,0,0])` 后 `moved_inertia[1][1]` 对 `m·((1100³−1000³)/(3·100) + c²/3)`，1e-9；另加一条 `|moved − origin| > 1e10` 的存在性断言。实测 `translated_Iyy=4.416666666667e11`。
- **只测原点盒会误通过的缺口已被封死**：质心实现平移后的 Iyy 会是 `m(100²+50²)/12 = 4.1667e8`，与期望 4.4167e11 差 1000 倍，1e-9 容差下必失败。

**4.7 有没有放宽/删除断言、`#[ignore]`、硬编码"刚好通过"的值** —— 没有：
- `tests/fatal_defects.rs` 是**新建**文件，`features.rs` 原来只有 `Err("T3: not implemented yet")` stub；两个被审文件里不存在"既有断言被改"。删除的 18 行已逐行核对为 stub 文档/占位参数。
- 全 crate `grep -rn "#\[ignore\]"` 无输出；`allow(dead_code)` 只有 `lib.rs:110/116` 两处，是 T1 的 `take/put_back`（T3 未改 lib.rs）。
- 测试里的期望值是公式/字面几何常数（`400_000`、`34_000`、`49_792`、`64_384`、`80`、`6`、`4`、`100/80/50`），**没有**把最终结果（399381.9467…、33778.53…、4.4166e11）写成裸数字；`grep` 只在注释里出现这些最终值。倒角/圆角的面积公式修正（T3.log §2.6 自述第一版错了 4.5e-4）我独立复算过：修正后的端面损失项 `r²−πr²/4`（每个端面）与 `d²/2` 是几何真值，不是"拟合实测"。

**4.8 有没有"OCCT 返回 Ok 就当对"的盲区** —— 每个 Ok 后面都有独立量值不变量：
`create_box` → 体积 1e-12；`apply_fillet` → 体积公式 + 面积公式 + handle 换新 + base 未动 + `warning.is_none()`；`apply_fillet r=49` → 体积公式；`apply_shell` → 体积 1e-9 + bbox 1e-5（双份）+ 面积大于原体 + base 未动；`apply_chamfer` → 体积 + 面积 + handle 换新 + base 未动；`translate_solid` → 平移后惯量解析值；封闭壳 `-2` → 体积 64384（1e-9）。无裸 Ok 断言。

**4.9 `features.rs` 两个 `#[cfg(test)]` 单元测试是否真的跑起来** —— 真的跑：`#[cfg(test)] mod tests`（`features.rs:446-565`）在 `cargo test -p aether-kernel-occt` 的 lib target 里执行，我复现出 `running 3 tests`（含 `sealed_box_shell_with_two_mm_is_a_closed_hollow_body`、`sealed_box_shell_with_thirty_mm_collapses`、`temporary_picker_finds_the_80_mm_top_edge_and_true_features_add_a_face`），不是被 `cfg` 掉。实测 `-2 → 64384.000000000`、`-30 → Err(Shell)`、取边端点 `(0,0,50)-(0,80,50)`/长度 80/面数 6→7。

**4.10 `TEMP-SELECTOR` 标注与残余临时逻辑** —— 统计与核对：
- `features.rs` 中 `TEMP-SELECTOR` 共 **26 处字符串**：11 处是区块/函数级注释标记（行 153、169、201、226、256、289、322、359、392、418、435），15 处出现在临时函数的 `Err` 文本里（便于 T4.5 的 `grep TEMP-SELECTOR` 出口判据覆盖）。
- 真正临时逻辑 = 10 个 `temp_` 前缀函数，全部落在 **行 152–444 的标记区块内**：`temp_pick_top_min_x_edge` / `temp_pick_top_face` / `temp_resolve_edges` / `temp_resolve_faces` / `temp_eval_edge_predicate` / `temp_eval_face_predicate` / `temp_face_normal_parallel` / `temp_edge_parallel` / `temp_point_to_edge_distance` / `temp_point_segment_distance`。
- 生产路径上唯一的临时耦合是三个入口对 `temp_resolve_edges`/`temp_resolve_faces` 的调用（`features.rs:52`、`:76`、`:107`）—— 这是计划规定的 T4.5 替换缝，且 T4.5 一旦删掉区块，这三处会**编译失败**，不可能漏换。**没有发现未标注的临时逻辑混在生产路径**；`SHELL_*` 两个不变量是契约要求的永久逻辑。
- 唯一小瑕疵：`POSITION_TOL_MM`（`features.rs:34`）只被临时取边函数使用，但声明在标记区块外（`grep` 不到 TEMP-SELECTOR）。T4.5 删区块时会因它变 dead_code 而触发 `-D warnings`，需一并删/移。非阻塞。

**4.11 契约冲突处理是否诚实** —— 诚实且写清了：
`T3.log:160-176`（§2.3）明确写出"**契约内部不一致**"：D15.5 要求三个公开方法拒绝空选择，而 D4.4 说封闭盒 `-2` 是 `Ok`；解决方式是——公开方法按 D15.5 一律拒空选择，封闭壳的几何事实（`-2 → 64384`、`-30 → Err(Shell)`）用 `features.rs` 内部 `#[cfg(test)]` 单元测试直接调 `shell_core` 固定，并说明 `apply_shell` 也走同一个 `shell_core`。`T3.log:354-362`（§5）再次列为"与契约/计划不一致的地方"并给出实测依据。我核对过：这是契约 D15.5 与 D4.4 的**真实冲突**，且当前实现是"公开 API 按 D15.5、封闭壳事实仍被测试固定"的唯一自洽解，不是回避。

**4.12 负向对照会不会在"修好之前"失败**（读代码论证，纪律禁止我改产品代码回退）：
- 全 stub（`Err("T3: not implemented yet")`）：7 个集成测试里 6 个必然失败（错误文本不含 `no edge`/`no face`/`changed nothing`/`Fillet`，且 `expect("… must succeed")` 直接 panic），T3.log:55-113 有原始红；单元测试同理全部 `not implemented` → 必红。
- 只有倒角用 trait 默认（`Ok(base)`）：`assert_ne!(chamfered, base)` + 体积 −640 双双失败。
- 只有 shell 传 `+thickness`：体积 53776 vs 49792（1e-9）+ bbox 2 mm（1e-5）双双失败。
- 没有 no-op 不变量：`shell_that_changes_nothing_is_rejected` 的 `expect_err` panic。
- 没有空选择拒绝：三个测试的 `Ok(..) => panic!` 分支触发。
- 圆角若退化为 2 段折面：体积差 225 mm³、面积差 19 mm²（见 §4.1），必失败。

### 5. `docs/evidence/T3.log` 核对

- **在 commit 里**：`git show --stat f10e3cd` 含 `docs/evidence/T3.log | 391 +`；`git show f10e3cd:docs/evidence/T3.log` 与工作树文件 `diff` 一致。
- **含失败测试的原始输出**：§1.1（集成测试 RED：`test result: FAILED. 1 passed; 6 failed`，含 6 条 panic 原文）、§1.2（单元测试 RED：`0 passed; 3 failed`，含 `not implemented: T3 RED phase…`）。
- **含通过后的计数与实测数字**：§3 的 `--nocapture` 原始行 + 16 行断言表；§4.3/§4.4 的门禁输出与 `193 = 183 + 10 ⇒ 既有 178` 的推导。
- 我独立复现的数字与它**逐条相等**（§2）。

---

## 问题清单（若 CHANGES_REQUIRED：文件:行号 + 问题 + 建议改法）

**无阻塞项（CHANGES_REQUIRED 为空）。** 以下是审查中记下的非阻塞观察，不影响 PASS，供 Lead 决定后续处理：

1. **计划/握手提示词本身写错了，T3 的偏离是对的（建议 Lead 更新文档，不是改代码）**：`PHASE15_HANDOVER.md:344` 与计划 `T3 brief` Step 3 要求用 T1 的 `topology::longest_top_edge_id` 做临时取边；但 100×80×50 盒的最长边是 **100 mm**（切除量 772.5666），与验收值 618.0532894154（要求 80 mm 边）**数学上不相容**。T3 在 `T3.log:153-158`（§2.2）写明"按验收值执行"，改用确定性几何规则 `temp_pick_top_min_x_edge`，并在 §2.1 用行号表标出全部 TEMP-SELECTOR 位置。**建议 Lead 在握手文档里把这条指令改掉**（否则后续任务照抄会再错），并确认 T4.5 仍按计划删 `longest_top_edge_id`。
2. **`query_selector` 选中边数 == 1 的断言被推迟（T4.5 必须补回）**：握手 §7.3 要求测试 1 断言 `query_selector(...).len() == 1`，但 `query_selector` 属 T4、当前是 stub；T3 用"临时求值器恰好命中 1 条且必须是先验唯一目标边"代替（`features.rs:226-254`，命中数 ≠1 即 Err，不猜），并在 `T3.log:177-181`（§2.4）声明 T4.5 换真选择器时要补回该断言。逻辑上当前测试仍强制"选择器只对应一条边"，故非阻塞；**T4.5 审查时要点名核对**。
3. **计划测试 #4 的落地形态变化（已说明，非缺陷）**：`shell_collapse_is_an_error_not_a_success` 在计划里是集成测试，实际落到 `features.rs:486-499` 的内部单元测试（直接调 `shell_core`），因为 D15.5 让"封闭壳（空 open faces）"无法从公开 `apply_shell` 到达（任何非空 face 选择器都意味着开面）。`T3.log §2.3/§2.5` 有说明。**建议 T4.5/Lead 保留该单元测试**，它是契约 D4.4 事实的唯一固定点。
4. **`features.rs:34` 的 `POSITION_TOL_MM` 在 TEMP-SELECTOR 区块外**：它只被临时取边函数使用，T4.5 删除临时区块后会变成 dead_code 并让 `clippy -D warnings` 失败。建议 T4.5 一并删除/内联。不影响本次结论。
5. **`T3.log:183-187`（§2.5）引用的"任务书正文 6 集成 + 2 单元 = 8 条"无法在仓库文档中核对**：计划 `T3 brief` Step 1 和握手 §7.3 都列 **7 个测试**；"6+2=8"应是 Lead 派发提示词里的文字（不在仓库里）。T3 实际交付 7 集成 + 3 单元 = 10，且逐条说明了第 3 个单元测试是追加、2 个封闭壳测试保持不动。**无实质问题**，只是引用了一个我无法核对的来源。
6. **`features.rs:501-564` 的单元测试 C 直接调 `solid.fillet_edges`/`chamfer_edges` 而非 kernel 方法**：作为"OCCT 真加了一个面"的补充证据是合适的（因为集成测试层拿不到 `&Solid`）；但 T4.5 换选择器时不要误删它（它同时承担"临时取边命中唯一一条"的断言）。
7. **环境观察（不是本提交的缺陷，但值得 Lead 采纳）**：`T3.log §0` 报告共享 `CARGO_TARGET_DIR` 在**相同基准 commit 的并行 worktree** 之间会因 unit hash 相同而互相覆盖同名 rlib，实测导致过 6 个假失败。我这次全程用私有 `t3-review-private` 冷编，复现结果与 T3.log 完全一致 → 该报告可信、且说明本提交本身是干净的。建议后续审查任务都沿用私有 target。

---

## 我无法判断的

1. **RED 原始输出本身**：要独立复现必须把 `features.rs` 回退成 stub（纪律禁止改产品代码）。我用"错误文本不含被断言子串 + `expect`/`expect_err` 必然触发"的代码论证确认了红灯的逻辑必然性（§4.12），但 T3.log §1.1/§1.2 那些原始 panic 行我只能采信日志（其内容与 stub 文案 `T3: not implemented yet` 自洽）。
2. **`T3.log §0` 的共享 target 污染历史**（哪次 rlib 被谁覆盖）无法回溯复现；我能确认的是：在我的私有 target 下，同一 commit 的 15 个 crate 测试、实测数字、错误文本与日志逐条一致，故**被审提交的内容**不受该环境问题影响。
3. **"任务书正文 6+2=8" 的原文**不在仓库里（见问题 5），无法核对 T3 是否准确引述了派发提示词。
4. **封闭壳 `-2`/`-30`、开顶 `-40` no-op 是 OCCT 8.0.1 rev4 这台机器的实测行为**（契约 D4 已把它写成前提）。换 OCCT 版本/换 cadrum 后这些分支行为可能变；这属于契约的已知环境前提，不是 T3 的缺陷。
5. **T4.5 是否真的会把 `temp_*` 全部换成 `selector::resolve_*`、并补回 `query_selector` 计数断言**：这是未来任务的出口判据（计划 §T4.5 已写），我只能确认 T3 把临时逻辑**完整地圈在标记区块内**（§4.10），无法预判 T4.5 的执行质量。

---

## 给 Lead 的最后一段话

**PASS。** 最关键的一条理由：**"圆角是真圆弧"这件事被三条互相独立的证据钉死了，而不是靠一句"OCCT 返回 Ok"**——`tests/fatal_defects.rs:133-139` 用解析式 `400000 − 80·(36−9π)` 在 1e-6 相对容差下断言体积（实测 399381.946710585），`:145-153` 用**四分圆柱侧面积** `(π/2)rL` 的解析式断言表面积（实测 33778.530904626），`features.rs:530-539` 再要求面数 6→7；我独立验算过这两条解析值，且算出 2 段折面会在体积上差 225.5 mm³（容差带的 564 倍）、在面积上差 19.23 mm²（570 倍）——折面不可能混过去。其余六条重点同样成立：shell 真的传 `-thickness.abs()`（`features.rs:101`）且 bbox(≤1e-5) 与体积 49792(1e-9) 双断言；`-40` 的 OCCT 静默 no-op 真的转成含 `"changed nothing"` 的 `Err`；三个方法用 `match` 强制拒绝空选择（`Ok(..) => panic!`）；倒角确实走 `chamfer_edges`（trait 默认是静默 `Ok(base)`，我核过 `aether-contracts/src/lib.rs:302-311`）且切除 640；惯量有"平移 +1000 → Iyy=4.4166666667e11@1e-9"的平行轴对照，只测原点盒会误通过的设计缺口已被封死；`TEMP-SELECTOR` 11 处标记圈住了全部 10 个 `temp_` 函数、生产路径唯一的临时耦合是计划规定的 T4.5 替换缝。门禁我在 `G:/newcad/target/t3-review-private` 私有 target 下冷编独立复现：fmt/clippy 均 exit 0，crate **15 passed**（3+7+3+2），workspace **193 passed / 0 failed**（= 既有 178 + T3 的 15）；`T3.log` 在 commit 内且含红灯原始输出，我跑出的每个实测数字与它逐条相等。无断言被放宽/删除、无 `#[ignore]`、无裸 Ok 断言。仅 1 条流程提醒：**握手 §7.3 要求用 `longest_top_edge_id` 的指令本身与验收值矛盾（100 mm 边 vs 80 mm 边），T3 按验收值偏离并记录在案是对的，请 Lead 修掉文档里的这条错误指令**，并在 T4.5 审查时点名核对"补回 `query_selector` 计数断言 + 删 `longest_top_edge_id` + 删 `POSITION_TOL_MM`"。
