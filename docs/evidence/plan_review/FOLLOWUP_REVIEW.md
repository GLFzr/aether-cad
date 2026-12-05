# Phase 15A 收尾修复 — 独立审查报告（commit `7a183f8`）

- **被审提交**：`7a183f8` `feat(kernel-occt): seam edges are smooth, shell rejects impossible thickness; close Phase 15A follow-ups`（`master`）
- **基线**：`2a674e6`（父提交）
- **审查者**：独立审查子代理（未参与实现），本报告写于 `G:\newcad`
- **环境**：Windows · Rust 1.99.0 · `-j 1`（clippy `-j 2`）· `OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`
- **私有 target**：`G:/newcad/target/followup-review-private`（未复用共享 target；日志 `gate_*.log` 在该目录）
- **纪律**：未提交任何 git 改动；临时探针/临时改产品代码均已还原并删除；审查结束 `git status --porcelain` 为空、HEAD 仍 `7a183f8`。

---

## 结论：CHANGES_REQUIRED

门禁与数字全部独立复现（`240 / 187 / 25`、fmt/clippy 全绿，与 `T11_final_gates.log` 逐项一致）；缝边语义、CI sha256 两项判定为**正确**；但**缺陷 A 的修法把合法的开顶抽壳误杀**，是本 commit 引入的功能回归（OCCT 与解析后端双方都证明那些请求合法），必须修正后才能 PASS。另有 `aether-kernel-occt` 的 kernel 文档仍写旧缝边 `Err` 语义等文档问题。

---

## 复现结果（命令 + 输出片段 + target 目录）

全部使用私有 `CARGO_TARGET_DIR=G:/newcad/target/followup-review-private`、`TMP/TEMP=G:\newcad\target\tmp`、`OCCT_ROOT` 预置；日志已落盘。

| # | 命令 | 结果 | 证据文件 |
|---|---|---|---|
| 1 | `cargo fmt --all -- --check` | **EXIT=0** | — |
| 2 | `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | **CLIPPY_DEFAULT_EXIT=0**（1m32s） | `gate_clippy_default.log` |
| 3 | `cargo test -j 1 --workspace` | **46 套件 / 240 passed / 0 failed / 0 ignored / EXIT=0** | `gate_default.log` |
| 4 | `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt` | **32 套件 / 187 passed / 0 failed / EXIT=0** | `gate_occt.log` |
| 5 | `cargo test -j 1 -p aether-mcp --features occt` | **2 套件 / 25 passed / 0 failed / EXIT=0** | `gate_mcp_occt.log` |
| 6 | （补）`cargo clippy -j 2 -p aether-app -p aether-mcp -p aether-kernel -p aether-kernel-occt --all-targets --features occt -- -D warnings` | **CLIPPY_OCCT_EXIT=0**（验证报告/证据里的 gate 3 声明） | `gate_clippy_occt.log` |

与 `docs/evidence/T11_final_gates.log` 的对照：

```text
T11_final_gates: 46 suites / 240 passed   |  实测: 46 / 240  ✅
T11_final_gates: 32 suites / 187 passed   |  实测: 32 / 187  ✅
T11_final_gates:  2 suites /  25 passed   |  实测:  2 /  25  ✅
T11_final_gates: FMT/CLIPPY_DEFAULT/CLIPPY_OCCT = 0 | 实测全 0 ✅
```

另独立复核了两条 T11 断言：

- **既有 178 个测试名一个不少**：从 `docs/evidence/plan_review/R6_workspace_test.log` 抽 178 个名字，与本次 `--workspace` 输出比对 → `baseline_named=178, current_named=240, missing=0, added=62`，与 `T11_final_gates.log` 的 “missing=0 / 新增 62” 一致。
- **`capability_boundary_eval` 在 `--features occt` 下确实在跑**：`tests\capability_boundary_eval.rs` → `1 passed`（7.62–7.77s），不是被 cfg 悄悄跳过。

`T11.log` 顶部表与 `T11_final_gates.log` 数字一致，但 `T11.log` 正文仍是旧数（见问题 P4）。

---

## 四处改动逐条判定

### 1) 缝边语义（勘误 #7 / 缺陷 C）—— 行为正确，但 kernel 文档未同步，分支比注释宽

**解析后端一致性：独立确认成立。**

- `crates/aether-kernel/src/selector.rs:152-154`：
  `EdgeConvexity(tag) => Ok(*tag == Any || edge.convexity == *tag)` —— **没有 Err 路径**。
- `crates/aether-kernel/src/brep.rs:822-832`：单邻面（`adj.len()==1`）的边界边被写成
  `dihedral_angle_deg: 180.0, convexity: EdgeConvexityTag::SmoothTangent, adjacent_face_ids: vec![fid]`。
- 运行时探针（临时，已删）：`make_cylinder_brep(12,50)` 上
  `EdgeConvexity(Convex) -> Ok(80 个 id)`、`Concave -> Ok([])`、`SmoothTangent -> Ok([])`、`Any -> Ok(80)`，**无 Err**。
  注：解析缸的 80 条网格边实际上全是 2 邻面（探针输出 `non-two-face-adjacent edges: 0`），不存在 OCCT 那种周期性 seam 边；所以“解析后端对同类边也不 Err”是结构性的（谓词无 Err 分支），`SmoothTangent` 约定则与 `brep.rs:830` 一致。结论：OCCT 新语义（seam 不选中 / `SmoothTangent` 选中）与解析后端**可观测行为一致**。

**测试强度：够，不是删断言式改写。** 新测试 `seam_edges_are_smooth_not_an_error`（`crates/aether-kernel-occt/tests/selector.rs:803`）断言：`Convex` 必须成功、非空且真子集；`SmoothTangent` 恰好 1 条（seam）；`Concave` 空；且 `convex + smooth + concave == all`（每条边恰好分类一次）。比旧测试的“断言 Err 文本”更强（旧行为不存在后不可能保留旧断言；新断言是有信息量的正分类）。

**问题（必须修文档）**：`crates/aether-kernel-occt/src/selector.rs` 的模块文档与函数文档仍是旧语义，至少 7 处与实现相反：
`:24`（"**Err** for a seam/boundary edge"）、`:46`、`:67`、`:94`（"**Seam edges** … are **`Err`**"）、`:243-245`（`probe_edge_convexity` "Errors exactly like the predicate does: … a seam/boundary edge"）、`:489`（"Every other tag needs exactly two adjacent faces"）、`:908-909`（"exactly what `EdgeConvexity` reports as undecidable"）；`crates/aether-kernel-occt/tests/selector.rs:7` 也还写 "the seam-edge `Err`"。
契约 **D7.5(b) 明确要求“选 (b) 必须在 kernel 文档写清探针 ε、符号约定、缝边处理”**——现在 kernel 文档写的是被本 commit 推翻的行为，属于契约级文档不一致。（契约 `T15.0b_contract.md` 正文未改、用 handover §12b 勘误 #7 解释，这是项目既定机制，可接受；但 kernel 文档不能留旧。）

**错误处理是否松口：是，但不严重。** 新分支是 `len() != 2`（`selector.rs:507`），注释却说“fewer than two adjacent faces”。因此 **0 邻面**与 **>2 非流形**边也从旧 `Err` 变成 `SmoothTangent`。合法 OCCT 实体的边由 `iter_edge()` 给出、且必然被至少一个 `Face::iter_edge()` 列出，0 邻面实际不可达；>2 非流形边在合法 solid 上也不可达，但它与本 crate 自己的 `edge_metadata` 通道不一致（`metrics.rs:274-281`：>2 面时报 `Err`，拒绝猜）。建议收窄为 `len() == 1 → SmoothTangent`，其余非 2 → `Err`（保留 D7.5 对真正不可判拓扑的拒绝）。

**破坏性验证**：临时把该分支还原成旧 `Err` 后，
`--test selector seam_edges_are_smooth_not_an_error` 立即 FAIL（"a seam edge must not abort a Convex query"），
`--features occt --test capability_boundary_eval` 也立即 FAIL 并复现原始故障
`range end index 64 out of range for slice of length 30`；还原后两者 PASS（见下节）。说明撤销 `capability_boundary_eval` 的 `cfg` 门是有本 commit 的修复作为支撑的，不是裸撤门。

### 2) 缺陷 A（`apply_shell` 几何前条件）—— **错误：误杀合法开顶抽壳（CHANGES_REQUIRED 主因）**

修复对“它要修的 case”有效，但前提式本身不成立。

**修复的检测力（破坏性验证通过）**：临时把 `features.rs:317` 的条件改成 `false && …` 后，`occt_capability_eval` 的 row 4 立即 FAIL（`expect_err` 拿到 `Ok`，panic 于 `occt_capability_eval.rs:592`），且产品路径（`AutoKernel` 的解析体过 STEP 桥）复现 T5.5 记录的缺陷值：
`bridge t=-40: Ok volume=349629.629629630 fallbacks=[]`；还原后该测试 7/7 通过，t=-40 返回 `impossible thickness`。→ 断言确实咬得住。

**但它同时误杀合法几何（在 pristine 代码上实测）**：

- 直接 `OcctKernel` 建 `100×80×50` 盒、`top_face` 开顶、pristine 代码：
  `t=2 Ok`、`t=24 Ok`、`t=25 Ok`、**`t=30/35/39 → Err "apply_shell: impossible thickness: …"`**；
  `t=40/45/49` 仍在 no-op 守卫处得到 `"changed nothing"`。
- 同一代码只临时注掉该前条件后：
  ```text
  PROBE open-top t=30.0: Ok volume=384000.000000 analytic_if_cavity=384000.000000 bbox_max=[100.0000001, 80.0000001, 50.0000001] watertight=true
  PROBE open-top t=35.0: Ok volume=395500.000000 analytic_if_cavity=395500.000000 … watertight=true
  PROBE open-top t=39.0: Ok volume=399516.000000 analytic_if_cavity=399516.000000 … watertight=true
  PROBE open-top t=40.0: Err shell changed nothing; OCCT returned the original solid …
  ```
  这 3 个体积正是开顶壳的解析闭式 `400000 − (100−2t)(80−2t)(50−t)`，bbox 不变、watertight=true，即**合法几何**。
- 解析后端独立佐证（`HybridGeometryKernel`，临时探针）：
  `t=25/26/30/35/39 → Ok 362500/367744/384000/395500/399516（watertight=true）`，只有 `t=40/45 → Err … collapsed`。
  即**真实塌陷阈值是 t=40（y 轴 80−2t=0），不是 min_extent/2=25**。
- 产品路径（`AutoKernel`，解析体桥到 OCCT，pristine）同样误杀：
  `bridge t=-30.0: Err apply_shell: impossible thickness …；bridge t=-40.0: Err …`；
  注掉前条件后 `t=-30 → Ok 384000.000000`（合法），`t=-40 → Ok 349629.629629630`（缺陷值）。

**根因**：`apply_shell` 的公开 API 要求 `open_faces` 非空（D15.5：空选择器 `Err`），所以**所有可达抽壳都有开面**；而新前条件用“全局最小包围盒尺寸 × 双向 offset”的封闭壳公式。本夹具的最小尺寸 50 正是**开顶方向**，该轴只有单侧壁，内腔高 `50−t` 而非 `50−2t`。正确的必要条件应按轴分“两端闭合/一端开启”：闭合轴 `2t < extent`，开启轴 `t < extent`（解析后端 `healing.rs` 的 `open_axes` 就是这么做的）。本夹具正确界：`t<40`（y 闭合 80）、`t<50`（z 开）、`t<50`（x 闭合 100）。

**附带影响**：`AutoKernel` 对 `apply_shell: impossible thickness: ` 前缀**不回退解析**（`auto_kernel.rs:729`）。在误杀区间里，OCCT 本已返回合法 `Ok`，被前条件改成 `Err` 后又被前缀拦截、连解析兜底（解析实测 t=30 可以做成）也不走，于是从“路由问题”升级为**用户可见的功能回归**。

**阈值边界还被 bbox 容差模糊**：OCCT bbox 是公差放大的（实测 `50.0000001`），`t=25` 时 `2t=50 < 50.0000001`，所以 **t=25 实际是被接受且合法的**（内腔 `50×30×25`）；任务书/文档假设的“t=25 应拒绝”在本夹具上不成立，真正被拒的是 `t > 25.00000005`。同时提醒修法时的坑：若改成按闭合轴 y 的 `2t<80` 判断，naive 用容差放大的 `80.0000001` 会放行 `t=40`（`80 < 80.0000001`），**缺陷 A 的 t=-40 控制会重新变绿/变红失败**——必须做容差补偿（例如 `2t >= extent − tol` 判塌陷），否则修 A 会引入新漏洞。

**建议修法**：从 `resolve_face_ids` 的结果（开面法向/位置）推导每轴的开/闭端，按上述分轴界判定；补两条回归测试：① `100×80×50` 开顶、`t=30` 必须 `Ok` 且体积 384000；② 桥接 `t=-40` 必须仍 `Err`（控制项不掉）。同步修改 handover §12b/§12c、report §5、`T11_final_gates.log` 的“`2|t| < 最小尺寸`”措辞。如果 Lead 想把厚壁抽壳定为“不支持”，必须在契约里写成明确限制并给**不同**的错误文案（不能声称“几何必然塌陷”）。

### 3) T3b 阻断项（凹圆角）—— 实现正确，但**不在本 commit** 的 diff 里

- `git show --stat 7a183f8` 的 12 个文件**不含** `features.rs` 的 `selection_is_all_convex`，也**不含** `tests/fatal_defects.rs`；这两个改动在 `ee5b7de`（`fix(kernel-occt): gate the volume invariant on a provably convex selection`），并且 `2a674e6` 基线已包含。因此任务书“这批 4 项”里的第 3 项是**基线前已完成的修复**，本 commit 只是把它写进 `T11_final_gates.log` 的“本轮修复”（同样的还有第 5 项 mcp 门停收窄，来自 `2639d35`）。代码本身已在本 commit 的“交付树”里，所以不阻塞，但**提交范围/归因要写准**。
- 实现复核：`features.rs` 仅在 `selection_is_all_convex` 为真（所有选中边 `probe_edge_convexity` 测得 `Convex`）时启用“体积不得增大”，bbox/watertight 两条保持无条件；默认 DSL fillet 选择器是 `edges(convex)`（`aether-lang/src/evaluator.rs:295-299`），而 seam 现在是 `SmoothTangent` → 默认路径不会因 seam 关掉体积界。
- 期望值 `(4−π)·20 = 17.168146928204…` 是反射角圆角的**解析闭式**（单位长度增料 `r²−πr²/4`，r=2、L=20），正确；occt 套件里 `fatal_defects` 11/11 通过（含该回归）。
- **残余风险（评估，不阻塞）**：`probe_edge_convexity` 对缝边/边界边/浅二面角/双探针不一致仍返回 `Err` → `selection_is_all_convex=false` → **整条选择**的体积界关闭。默认 `edges(convex)` 已排除 seam，故产品默认路径无风险；但用户 `edges(any)`/`edges(smooth)` 在桥接体上混入 seam 时，只剩 bbox+watertight 两道防线，理论上存在“自交但 bbox 不涨、单壳代理仍为 true”的漏检形态。没有现有夹具证明可达；建议至少加一条“seam+凸边混合选择”的回归，或在文档里把这写进已知限制。

### 4) CI sha256 —— 正确（并做了独立资产复核）

- 值 `93ab1605…e406` 与 `docs/evidence/T10b2.log:727/729` 完全一致。
- **我独立从 release URL 重新下载**了 Linux asset：`21,748,928` B，
  `sha256sum = 93ab160564adf0c2716a78d6c86053725c31df8a9b0117a69a673bdda953e406`；
  `tar -tJf` 顶层单目录 `occt-8_0_1_rev4-x86_64_unknown_linux_gnu`、`OCCT-8_0_1/include/lib/share` 齐全、`20` 个 `.a`（与 T10b2 §6 一致）。
- YAML：PyYAML 解析通过（`on:`→`True` 是 YAML 1.1 已知怪癖，不影响 GitHub Actions）、0 tab、20 个 `run` 块全部 `bash -n` 通过。
- `echo "${OCCT_ASSET_SHA256}  ${archive}" | sha256sum -c -`：**两个空格**（标准 `hash␠␠file`）；`set -euo pipefail` 下 mismatch 会 fail 该 step；`OCCT_ASSET_SHA256: ""` 时只走 `::warning::`，不失败——符合注释与任务书要求。镜像换字节时需两个 job 都置空，注释已写明。
- 唯一无法做的是 GitHub Actions 实跑（与文档“未实跑”一致）。

---

## 破坏性验证结果

两次临时改产品代码，均用 `git checkout -- <file>` 还原；临时探针文件已删除。最终 `git status --porcelain` 为空、HEAD 仍 `7a183f8`。

| 实验 | 改动 | 期望 | 实测 |
|---|---|---|---|
| 缝边语义 | `selector.rs:507` 临时还原为旧 `Err` | 相关测试变红 | `seam_edges_are_smooth_not_an_error` **FAIL**（"a seam edge must not abort a Convex query"）；`capability_boundary_eval`（`--features occt`）**FAIL**，复现原始 panic `range end index 64 out of range for slice of length 30`。还原后两者 **PASS**（1 passed / 7.62s） |
| 缺陷 A 前条件 | `features.rs:317` 改成 `if false && …` | row 4 变红且 t=-40 桥接回到 Ok 349629.63 | `a_shell_that_changes_nothing_is_an_error_not_a_success` **FAIL**（panic `occt_capability_eval.rs:592`，`expect_err` 得到 Ok）；`AutoKernel` 桥 `t=-40 → Ok volume=349629.629629630`。还原后 **7/7 PASS**，t=-40 返回 `impossible thickness` |
| 误杀取证 | 临时注掉前条件（见上） | OCCT 对 t=30/35/39 返回合法值 | `t=30→384000`、`t=35→395500`、`t=39→399516`，`watertight=true`、bbox 不变；解析后端同请求也 Ok（闭式一致） |

---

## 问题清单

| # | 严重度 | 问题 | 位置 | 修法 |
|---|---|---|---|---|
| **P1** | **阻断** | 缺陷 A 新前条件 `2|t| >= min_extent → Err` 误杀合法开顶抽壳（t≈25.00000005–40 @ 100×80×50），错误文案还声称 "OCCT returned Ok for a collapsed offset"；且 `AutoKernel` 前缀不回退让解析兜底也走不到 | `crates/aether-kernel-occt/src/features.rs:302-325`、`crates/aether-kernel/src/auto_kernel.rs:717-732` | 按开面推导分轴开/闭端：闭合轴 `2t<extent`、开启轴 `t<extent`；容差补偿保证 t=-40（y 轴 80）仍判塌陷；补 t=30 Ok(384000) 回归；改文档措辞 |
| **P2** | 高（文档契约） | `aether-kernel-occt` 的 kernel 文档/函数文档 7 处仍写 seam→`Err`，与实现相反；D7.5(b) 要求 kernel 文档写清缝边处理；`tests/selector.rs:7` 头注释也旧 | `crates/aether-kernel-occt/src/selector.rs:24/46/67/94/243-245/489/908-909`、`tests/selector.rs:7` | 同步为“1 邻面边 = SmoothTangent，0/>2 仍 Err（如按 P3 收窄）”，并说明这是勘误 #7 |
| **P3** | 中 | `len() != 2` 分支把 0 邻面与 >2 非流形也从 `Err` 放宽成 `SmoothTangent`；与 `edge_metadata`（>2 报 Err）不一致；注释“fewer than two”与代码不符 | `selector.rs:495-510` | `len()==1 → SmoothTangent`；其余非 2 → `Err` |
| **P4** | 中 | 证据文档内部不自洽：`T11.log` 顶部表改成 240/187/25，但正文 §2/§3/§5/§7/§10 仍 239/185、§7 仍列 C/A“未修”、注里引用不存在的 “§9”、§4 说“门禁 3 的 239 个测试”（门禁编号已被新增的 clippy 行移位）；`PHASE15_HANDOVER.md` §12a 的 T11 行仍 `239/0 · 185/0 · @2639d35`；`PHASE15A_REPORT.md` §0 仍说缝边限制存在、§7“下一步”仍列“裁决 C / 修 A”、第 4 行快照仍 `2639d35`、第 40 行“门禁 3”已错位；`T6.5_assertion_ownership.md` G3 仍写模块级门停（代码已是逐函数门停，`server.rs` 25 条在跑）；`occt_capability_eval.rs:41` 的 “Known defect recorded by this file” 段落仍把缺陷 A 描述为未修 | 见左 | 统一按最终树更新；`T11.log` 要么整体标成历史快照（正文不改、明确写“正文为 f8499cd 运行”），要么整体改到最终数；report §0/§7/第 4/40 行改掉 |
| **P5** | 低（范围/归因） | 提交 12 文件均在合理范围、无越界无关文件；但任务书“4 项”中的第 3 项（凹圆角）与 `T11_final_gates.log` 第 5 项（mcp 门停）**不在本 diff**（来自 `ee5b7de` / `2639d35`），文档里的“本轮修复”混了多个提交 | `T11_final_gates.log` “本轮修复”列表 | 写明每项的引入 commit，避免后人误以为 7a183f8 含全部 5 项 |
| **P6** | 低（测试强度） | row 4 的 t=-40 新断言只查 `!error.is_empty()`，未校验错误必须点出塌陷/不可能；t=45 行有 `contains("collaps")` | `occt_capability_eval.rs:591-599` | 建议加 `contains("impossible thickness") || contains("collaps")`（不放宽，只收紧） |
| **P7** | 信息 | `probe_edge_convexity` 文档仍说 “Errors exactly like the predicate does”，而谓词现在对 seam 不 Err（探针仍 Err，因为它要求恰好 2 邻面） | `selector.rs:243-245` | 至少改文档；是否统一语义由 Lead 裁决 |

---

## 我无法判断的

1. **GitHub Actions 实跑**：本机只能验证资产身份/脚本语义（已独立下载校验），无法证明 ubuntu runner 上 cadrum 预编译的编译/链接/测试；文档也如实说“未实跑”。
2. **t∈(25,40) 厚壁开顶抽壳的真实产品用途**：仓库内没有这种调用；但“是否合法”已由 OCCT 原始返回（解析闭式体积、watertight、bbox 不变）和解析后端双双证实，与用途无关。
3. **0 邻面 / >2 非流形边在 OCCT 实体上的可达性**：无夹具；按拓扑常识合法 solid 不可达，但代码层面的放宽是事实（P3）。
4. **契约 D7.5 是改正文还是继续用 handover §12b errata**：这是流程裁量，不是我能定的；但无论哪种，`aether-kernel-occt` 的 kernel 文档都必须与实现一致（P2）。
5. **`probe_edge_convexity` 是否也应把 seam 报成 `SmoothTangent`（而不是继续 Err）**：它现在是“诊断入口”，与谓词语义不一致；改与不改都能自圆其说，取决于 Lead 想让它对齐谓词还是对齐 `edge_metadata`（后者对 1 邻面是 `SmoothTangent`/180）。

---

## 给 Lead 的一段话

**CHANGES_REQUIRED。最关键的一条理由：缺陷 A 的新几何前条件 `2|t| >= 最小尺寸 → Err` 用错了不变量——公开 `apply_shell` 只接受带开面的请求（D15.5），而它按“封闭壳、每轴双向 offset”判断。实测 `100×80×50` 开顶盒 `t=30/35/39` 在 OCCT 上返回精确解析体积 `384000/395500/399516`、`watertight=true`、bbox 不变，解析后端对同样请求也都 `Ok`（真实塌陷阈值 t=40），却被本 commit 判 `Err("…OCCT returned Ok for a collapsed offset")`，且 `AutoKernel` 的前缀不回退把解析兜底也堵死——这是用户可见的功能回归，不是保守估计。修的时候按“闭合轴 2t<extent / 开启轴 t<extent”分轴判定，并做容差补偿，否则 t=-40（y 轴 80−2·40=0）会重新通过、缺陷 A 复活；同时补 `t=30 → Ok(384000)` 与 t=-40 控制两条回归。**
其余三项：缝边语义的**行为**正确（解析后端确认无 Err、`brep.rs:830` 同为 SmoothTangent）、破坏性验证也证明测试与 `cfg` 撤销是配套的，但 `aether-kernel-occt` 的 kernel 文档 7 处仍写 seam `Err`（D7.5(b) 要求文档写清缝边），必须同步；T3b 凹圆角实现与闭式正确，但它在 `ee5b7de`/基线里、不在本 diff，归因要改；CI sha256 的值、写法、空值告警均正确，我独立重下载校验了 `21,748,928 B / 93ab…e406`。门禁数字我这边与 `T11_final_gates.log` 完全一致（240/187/25，fmt/clippy 全 0），没有发现放宽断言、`#[ignore]` 或硬编码通过值。

---

## 第二轮复核（2026-12-05，HEAD `66b2a3a`，复核 `7a183f8..66b2a3a`）

> 首轮 `CHANGES_REQUIRED` 的两条代码问题已按建议修改。本轮只复核这两条 + 文档同步，并**只复跑相关套件与针对性探针**（未重跑全套）。
> 环境沿用私有 target `G:/newcad/target/followup-review-private`；临时探针已删除，复核结束 `git status` 为空、HEAD 仍 `66b2a3a`。

### 复核结论

| # | 首轮问题 | 本轮判定 |
|---|---|---|
| 1 | **缺陷 A**：`apply_shell` 前条件误杀合法开顶抽壳 | **PASS**（分轴 + bbox 公差补偿；`t=30/35/39` 恢复 `Ok` 且体积等于解析闭式，`t=40`/`t=-40` 仍 `Err`，`t=45` 仍走解析塌陷回退） |
| 2 | 邻面数分支 `!= 2` 把 0/≥3 邻面也放宽 | **PASS（代码）**：`==1 → SmoothTangent`，`!=2 → Err`；`tests/selector.rs` 23/23 通过。**但其 kernel 文档同步仍不完整（见下）** |

### 1) 缺陷 A 的分轴前条件 —— PASS

代码（`crates/aether-kernel-occt/src/features.rs`）：
- `:271-296` 在 `with_solid` 闭包里由 open faces 的 `face.project(face.center()).1` 求法向、取主轴得到 `open_axis: [bool; 3]`；
- `:326-363` 在 no-op 守卫之后逐轴判定：`extent = bbox 跨度 − 2·SHELL_BBOX_TOL_MM`（=2e-5，公差补偿），`margin = open ? |t| : 2|t|`，`margin > extent − SHELL_MIN_CAVITY_MM(1e-6)` → `Err("apply_shell: impossible thickness: …")`；
- `AutoKernel` 仍只对该前缀不回退解析，`t=45` 的 OCCT no-op 仍按 D16 回退解析并得到 "collapsed" 诊断。

**直接 `OcctKernel` 探针（临时，已删；100×80×50，顶面开）：**

```text
t=2.0  Ok volume=49792.000000    (解析 49792)
t=24.0 Ok volume=356736.000000   (解析 356736)
t=25.0 Ok volume=362500.000000   (解析 362500)
t=30.0 Ok volume=384000.000000   (解析 384000)
t=35.0 Ok volume=395500.000000   (解析 395500)
t=39.0 Ok volume=399516.000000   (解析 399516)
t=40.0 Err apply_shell: shell changed nothing; OCCT returned the original solid …
t=45.0 Err apply_shell: shell changed nothing; OCCT returned the original solid …
```

（另测 +X 面开：`t=10 → Ok 238000`、`t=20 → Ok 368000`，均等于 `400000−(100−t)(80−2t)(50−2t)`；`t=25 → "changed nothing"`。说明主法向轴判定对侧向开面也成立。）

**产品路径（`AutoKernel`，解析体桥到 OCCT）探针：**

```text
t=-40.0 Err apply_shell: impossible thickness: a 40.000000 mm inward shell cannot leave a cavity in this body
        (axis 1 spans 79.999980 mm, 2 side(s) offset, so the walls would need 80.000000 mm of it);
        OCCT returned Ok for a collapsed offset, refusing to accept it    fallbacks=[]
t=-30.0 Ok volume=384000.000000000
t=-25.0 Ok volume=362500.000000000
t= 25.0 Ok volume=362500.000000000
t= 40.0 Err 与 t=-40 相同（axis 1 spans 79.999980 …）                      fallbacks=[]
t= 45.0 Err Shell offset thickness collapsed or inverted solid interior
        fallbacks=[FallbackRecord { feature: "apply_shell", reason: DegradedResult("… changed nothing …") }]
```

→ 首轮的两条失败签名都消失：合法厚壁开顶壳被接受且数值精确；`t=-40` 桥接仍被 `impossible thickness` 拒绝（缺陷 A 没有复活）；`t=45` 的既有回退路径未被改变。

**聚焦测试：**

```text
cargo test -j 1 -p aether-kernel-occt --features occt --test fatal_defects   → 12 passed / 0 failed（含新 open_top_shell_feasibility_is_per_axis）
cargo test -j 1 -p aether-kernel-occt --features occt --test selector        → 23 passed / 0 failed
cargo test -j 1 -p aether-app --features occt --test occt_capability_eval    → 7 passed / 0 failed
cargo test -j 1 -p aether-kernel-occt --features occt                        → 63 passed（逐套件合计）
cargo test -j 1 -p aether-kernel --features occt                             → 66 passed
cargo test -j 1 -p aether-app --features occt                                → 59 passed
   → 63 + 66 + 59 = 188，与 T11_final_gates.log 的 188/0 一致
cargo fmt --all -- --check                                                   → EXIT=0
cargo clippy -j 2 -p aether-kernel-occt -p aether-kernel --all-targets --features occt -- -D warnings → EXIT=0
```

### 2) `==1` / `!=2` 分支 —— PASS（代码）

代码（`crates/aether-kernel-occt/src/selector.rs:507-525`）：`Any` 先短路；`adjacent_faces == 1` → `Ok(tag == SmoothTangent)`；`adjacent_faces != 2`（0 或 ≥3）→ `Err(...)`（注释与错误文案都改成“非流形/无法判定”）。`seam_edges_are_smooth_not_an_error` 仍通过（23/23 套件）。0/≥3 分支无公开夹具可构造，本项只做了代码核对（行为与注释一致）。

**遗留（文档，不是行为）**：kernel 模块文档与测试头注释仍有多处旧语义（“seam → Err”）：

- `crates/aether-kernel-occt/src/selector.rs:46-48`（"A seam/boundary edge (≠2 adjacent faces) … are still an `Err`"）；
- `:93-96`（"**Seam edges** (one adjacent face) … are **`Err`**"）；
- `:243-245`（`probe_edge_convexity` 文档 "Errors exactly like the predicate does: … a seam/boundary edge"；谓词现在对 seam 不 `Err`，探针仍 `Err`）；
- `:489-490`（"Every other tag needs exactly two adjacent faces"）；
- `:919-920`（Adjacency 文档 "exactly what `EdgeConvexity` reports as undecidable"）；
- `:982`（`adjacent_face_normals` 错误文案仍写 "seam or boundary edge is undecidable"；该函数现在只会经诊断入口 `probe_edge_convexity` 在 seam 上报错）；
- `crates/aether-kernel-occt/tests/selector.rs:7`（"… and the seam-edge `Err`"）；
- 另：`selector.rs:517` 的错误字符串中间有 18 个连续空格（`only                  defined`），是字符串排版瑕疵（不影响行为，`cargo fmt` 不会改写字符串）。

### 3) 文档同步抽查 —— 部分完成，仍有下列不一致（file:line + 正确值）

| 文件:行 | 现状 | 应为 |
|---|---|---|
| `docs/evidence/T11.log:3` | “最终树复跑 @ `2639d35`” | 最终树是 `66b2a3a`（本轮收尾后） |
| `docs/evidence/T11.log:16` | 默认 `240 passed` | **241 passed**（同文件 §2/§5 已是 241） |
| `docs/evidence/T11.log:17` | OCCT `187 passed` | **188 passed** |
| `docs/evidence/T11.log:19` | 新增 `62` | **63** |
| `docs/evidence/T11.log:48` | `fatal_defects 13 + mesh_metadata 7 + … = 63` | 逐套件实为 `lib 6 + boolean_step 9 + fatal_defects 12 + mesh_metadata 6 + primitives 3 + selector 23 + send_sync 2 + watertight 2 = 63`（现写法漏了 watertight 2，且 fatal/mesh 各多 1，凑巧仍得 63） |
| `docs/evidence/T11.log:100` | “在 **gate 3** 的 241 个测试里通过” | 门禁编号表里默认构建是 **gate 4**（gate 3 已是 clippy-occt） |
| `docs/evidence/T11.log:107` | `aether-kernel-occt 61` | **63**（否则 `61+66+59=186 ≠ 188`，与第 110 行“合计 188”自相矛盾） |
| `docs/evidence/T11.log:135` | “§2/§5（**185 passed**）” | **188 passed** |
| `docs/evidence/T11.log:146-152` | §7 正文仍把 C/A 写成未解决（虽加了“已在 §9 修复”的注） | 建议直接把 C/A 从“仍未解决”列表移到 §9，避免读者两边读 |
| `docs/PHASE15A_REPORT.md:4` | 快照 `master @ 2639d35` | `66b2a3a`（或“收尾后”） |
| `docs/PHASE15A_REPORT.md:47` | “在**门禁 3** 中通过” | **门禁 4** |
| `docs/PHASE15A_REPORT.md:135` / `docs/PHASE15_HANDOVER.md:966` | A 条仍写旧单轴公式「向内抽壳需 `2·|t| <` 最小尺寸 / `2|t| < 最小尺寸`」 | 代码与同包其它文档已是**分轴**：开放轴 `|t|<extent`、闭合轴 `2|t|<extent`（含 bbox 公差补偿） |
| `docs/evidence/T6.5_assertion_ownership.md:98/108/120-126` | §4 标题仍为“发现但没有掩盖的真缺陷（**写域外，未修复**）”，缺陷 A 写“Phase 15A 未修”，缺陷 C 仍写“建议修法…属 T4 写域” | A、B（T3b）、C 均已修，建议把 §4 标为历史记录或逐条加“已修”注（G1/G3 行已改，§4 未改，读者会得到相反结论） |

（`docs/evidence/T11.log:180` 的 “occt 套件 186 → **187**” 描述的是 C 修复单项的增量；最终 188 来自本轮新增的 `open_top_shell_feasibility_is_per_axis`，建议在该行补一句说明，避免与 188 对不上。）

### 4) 残余风险（不阻塞本轮 PASS）

- **`open_axis` 是“开面法向主轴”启发式，不验证该开面是否真的横跨该轴**。对**小开面/斜开面**，分轴界可能过松（把该轴当单侧），也可能过紧（只标了一个轴而实际多轴开放）。我构造了一个 `100×200×200` 盒 + `10×10` 小盲孔（开面 = 孔底，法向 +X）的探针：`t=10/30/49 → Ok`（体积随 t 单调、可解释），`t≥50` 被 OCCT no-op 捕获后回退解析并 `Err`，**没能复现出“被接受的自交体”**；但该启发式不是充分证明，建议在 handover 里登记为已知限制，或改为“开面在 bbox 极值上是否覆盖该轴截面”的判定。
- 0/≥3 邻面边仍无测试夹具（`!=2 → Err` 分支只经代码核对）；不阻塞，但若未来有非流形夹具应补一条。

### 给 Lead 的复核小结

**两条代码修复 PASS**：`t=30/35/39` 的合法开顶壳恢复 `Ok`（体积精确等于解析闭式），`t=40`/`t=-40` 两条路径分别给出 `changed nothing` / `impossible thickness … axis 1 spans 79.999980 …`，`t=45` 的解析塌陷回退未变；`==1`/`!=2` 分支行为正确且 `seam_edges_are_smooth_not_an_error` 仍通过。**剩下的只是文档同步**（上表 13 行，另加 `selector.rs` 文档 7 处；其中 `T11.log:48/107` 是实打实的数字错误，`selector.rs` 的 6 处旧语义 + `tests/selector.rs:7` 是首轮 P2 只修了表头、其余未跟上）。把这些文档行改完后可以整体 PASS；代码侧本轮未发现新的功能问题。
