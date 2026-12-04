# T5 独立审查报告（AutoKernel：命名空间 + 能力路由 + 单向桥 + fallback 记录）

- **被审提交**：`033c3ac` `feat(kernel): AutoKernel with ownership-based routing, one-way bridge, fallback records`（分支 `task/t5`，parent `0dfebb3`）
- **合并状态**：已合并为 master `516d793`。`git merge-base --is-ancestor 033c3ac 516d793` = YES；`git diff --stat 033c3ac 516d793` 只含 T2m/handover 的 6 个文件，**不含 T5 的 6 个文件** → master 上 T5 内容与 `033c3ac` 相同。
- **审查者**：`t5-review`（独立 subagent，未参与 T5 实现）
- **日期**：2026-12-05
- **审查基线**：worktree `/g/newcad/.worktrees/t5` @ `033c3ac`；审查结束时 HEAD 仍为 `033c3ac`、`git status --porcelain` 为空（中途的破坏性临时改动已 `git checkout` 还原）。
- **环境**：Rust 1.99.0；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；`TMP/TEMP=G:\newcad\target\tmp`；**私有 target `CARGO_TARGET_DIR=G:/newcad/target/t5-review-private`**（冷编 cadrum，未复用共享 `/g/newcad/target`，避免多 worktree 串产物）。test 一律 `-j 1`、clippy `-j 2`。
- **原始日志（未提交）**：`G:/newcad/target/t5-review-gates.log`（fmt/clippy/66/236/tree）、`G:/newcad/target/t5-review-test-nocapture.log`（15 条测试实测值）、`G:/newcad/target/t5-review-workspace-clean.log`（还原后在干净树上重跑的 workspace 236）。

## 结论：PASS

## 复现结果（命令 + 真实输出片段 + 用的 target 目录）

### 1) 写域与 diff 形状（全部通过）

```text
$ git show --stat 033c3ac
 Cargo.lock                                |   1 +
 crates/aether-kernel/Cargo.toml           |   5 +
 crates/aether-kernel/src/auto_kernel.rs   | 827 ++++++++++++++++++++++
 crates/aether-kernel/src/lib.rs           |   2 +
 crates/aether-kernel/tests/auto_kernel.rs | 780 ++++++++++++++++++++++++
 docs/evidence/T5.log                      | 450 ++++++++++++++++
 6 files changed, 2065 insertions(+)

$ git show --numstat 033c3ac
1 0 Cargo.lock / 5 0 Cargo.toml / 827 0 auto_kernel.rs / 2 0 lib.rs / 780 0 tests/auto_kernel.rs / 450 0 T5.log
```

- 只改任务书允许的 6 个路径，**无越界**；**删除行数全部为 0**（没有任何既有断言/测试被改）。`Cargo.lock` 仅 +1 行（`aether-kernel` 依赖 `aether-kernel-occt`），无版本变动；`lib.rs` 只加 `#[cfg(feature = "occt")] pub mod auto_kernel;`；`Cargo.toml` 只加 **optional** 依赖 + `occt` feature，`default = ["pure-rust-kernel"]` 未动。
- 分支 `0dfebb3..033c3ac` 恰好 1 个 commit；`T5.log` 在 commit 内（worktree 干净 = 文件即 commit 内容）。

### 2) 门禁（本人独立重跑，私有 target）

```text
$ cargo fmt --all -- --check
FMT_EXIT=0

$ cargo clippy -j 2 -p aether-kernel -p aether-kernel-occt --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.32s
CLIPPY_DECLARED_EXIT=0        （日志中 0 条 warning:/error:）
```

> **注意（门禁设计问题，非实现问题，见问题 9）**：这条声明命令没有 `--features occt`，而 `auto_kernel.rs` 被 cfg 门住，所以**它根本没有编译 T5 的 827 行代码**。我补跑了一条覆盖 T5 代码的 clippy：

```text
$ cargo clippy -j 2 -p aether-kernel --features occt --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.00s
CLIPPY_T5_EXIT=0              （T5 代码 + 15 条测试 clippy 干净）
```

```text
$ cargo test -j 1 -p aether-kernel --features occt
   Running unittests src\lib.rs ......... 4 passed
   Running tests\analytic_shell.rs ..... 3 passed
   Running tests\auto_kernel.rs ....... 15 passed     ← T5 新增
   Running tests\boolean_determinism.rs 2 passed
   Running tests\brep_ssi_suite.rs .... 13 passed
   Running tests\exact_boolean_multiaxis 12 passed
   Running tests\sdf_surface_nets.rs ... 9 passed
   Running tests\shell_export_honesty.rs 3 passed
   Running tests\step_ap242_roundtrip.rs 5 passed
   Running unittests src\lib.rs (doc) ... 0 passed
KERNEL_OCCT_EXIT=0     → 合计 66 passed / 0 failed（与 T5.log §9.3 一致）
```

```text
$ cargo test -j 1 --workspace        # 在还原后的干净树上重跑（GIT_STATUS 为空）
GIT_STATUS:            （空）
test result: ok. ×43   suites=43  passed=236  failed=0  ignored=0
WORKSPACE_CLEAN_EXIT=0
```

- 逐套件：`aether-kernel-occt` crate = 6(lib)+9(boolean_step)+8(fatal_defects)+5(mesh_metadata)+3(primitives)+23(selector)+2(send_sync)+2(watertight) = **58**；`236 − 58 = 既有 178 全绿`。
- 默认构建下 `tests\auto_kernel.rs`：`running 0 tests`（文件首行 `#![cfg(feature = "occt")]` 生效），说明默认构建与今天一致。
- 全日志 `grep -c "test result: FAILED"` = **0**；`ignored` 合计 = **0**。

```text
$ cargo tree -p aether-kernel | grep -c cadrum              → 0
$ cargo tree -p aether-kernel | grep -c aether-kernel-occt   → 0
$ cargo tree -p aether-kernel --features occt | grep -c cadrum → 1
```

### 3) T5 的 15 条测试实测值（`--nocapture`，与 T5.log §6 逐条一致）

```text
TEST15_EXIT=0；test result: ok. 15 passed; 0 failed
T5 clean_box volume=400000.000000000
T5 fillet_goes_to_occt_first: volume=399381.946710585 removed=618.053289415431
T5 fillet_r60 fallback: requested_value_mm=60.000000000000 fallback_value_mm=48.013683593750
T5 fillet_r60 OCCT error = Fillet failed: radius=60 does not fit the local geometry on 1 edge(s): BRepFilletAPI_MakeFillet did not complete
T5 fillet_r60 healed volume=432478.921715770
T5 mixed_handles union volume=399381.946710585 records=1 (directions: [("boolean_op", Analytic, Occt)])
T5 chamfer_60 error = Chamfer failed: distance=60 does not fit the local geometry on 1 edge(s): BRepFilletAPI_MakeChamfer did not complete
T5 duplicate_union volume=400000.000000000 backend=Some(Analytic)
T5 bridge: analytic_volume=335999.999999999884 occt_volume=335381.946710584743 expected=335381.946710584452 volume_rel_err=8.678e-16
T5 handles: analytic=1 (vol 1000.000000000) occt=4 (vol 399381.946710585)
T5 read_step analytic side = Err: ... the analytic parser produced an empty solid (volume_mm3=0, faces=0) ...
T5 read_step resolved on = Occt, volume=399381.946710585
T5 draft: straight_volume=400000.000000000 drafted_volume=391724.832653100 closed_form=391724.832653100 fallbacks=[]
T5 export_snapshot: before=400000.000000000 after=399381.946710585 delta=-618.053289415
T5 shell_goes_to_occt_first: volume=49792.000000000
T5 transforms: translated volume=399381.946710585 bbox_min=[999.9999999, -1e-7, -1e-7] mirrored volume=399381.946710585
T5 analytic_only extrude error = Extrude polygon requires at least 3 points
```

- 契约 D15.3 的 ≈48 我额外做了独立推算：解析自愈 `max_safe = 50×0.98 = 49`，`[0.05,60]` 上 12 步二分 → `lo = 48.9935546875`，再 `×0.98 = 48.01368359375001`，与实测 `48.01368359375` 差 1e-11；相对契约预测 48.02 的偏差 = **0.0132% < 5%** → D15.3 成立，测试断言的是"差 <5%"，不是硬编码 48.0137。
- 桥误差 `8.678e-16 < 1e-9`（测试断言 `relative < 1e-9`，`tests/auto_kernel.rs:386-389`，且 expected 由 `analytic_volume − FILLET_REMOVED_MM3` 算出，不是硬编码结果）。

### 4) 破坏性验证：路由方向测试真的会红（本任务的核心断言）

在**临时改动**（只改产品文件 `crates/aether-kernel/src/auto_kernel.rs` 的 `apply_fillet` 解析分支，改成 analytic-first 提前返回并打印体积；**测试文件一字未改、断言未放宽**）下：

```text
T5REVIEW analytic-first volume=399156.467529817251489 delta_from_true_arc=-225.479181
thread 'fillet_goes_to_occt_first' panicked at crates\aether-kernel\tests\auto_kernel.rs:113:5:
assertion `left == right` failed: the true-arc fillet result must be owned by OCCT (contract D16 #11)
  left: Some(Analytic)  right: Some(Occt)
test result: FAILED. 0 passed; 1 failed; 0 ignored; ... 14 filtered out
REVERSED_TEST_EXIT=101
```

- 2 段折面近似得到的体积 **399156.4675298173**，与真圆弧值 `399381.9467105846` 差 **−225.479 mm³**，与任务书“2 段折面会差 225.5 mm³”吻合。
- 该测试的 volume 断言容差是 `1e-6` 相对 = **0.399 mm³**，比 225.479 mm³ 小 560 倍 → **即使只看体积断言也会红**；`backend_of == Occt` 断言只是先一步触发。
- 还原：`git checkout -- crates/aether-kernel/src/auto_kernel.rs` → `git status --porcelain` 为空、`git diff --stat` 为空；随后重跑同一测试 **15 passed / 0 failed**。结论：这条测试不是“OCCT 返回 Ok 就当对”的空转，它真实区分解析折面与 OCCT 真圆弧，也真实区分路由方向。

## 20 行矩阵逐行核对结果（逐行读源码，不看 T5.log）

| # | 方法 | 代码位置（`auto_kernel.rs`） | 实读行为 | 判定 |
|---|---|---|---|---|
| 1 | `create_box` | 412-426 | **解析优先**；解析 `Ok`→`alloc(Analytic)`；解析 `Err`→`record(create_box, Analytic→Occt, BackendError)`→`OcctKernel::create_box`→`alloc(Occt)` | ✓ |
| 2 | `create_cylinder` | 428-449 | 同 #1 | ✓ |
| 3 | `extrude_polygon(draft==0)` | 453-484 | **仅解析**；失败→`record(…, Analytic→Analytic, BackendError)`+`Err`；**没有任何 OCCT 调用** | ✓ |
| 4 | `extrude_polygon(draft≠0)` | 462-466, 473-482 | **仅解析**；feature 标签 `extrude_polygon(draft)`；D8 的“禁止调 OCCT”成立 | ✓ |
| 5 | `boolean_op` | 488-513 | ① 先做 D3.3 去重（`:502-504` + `:286-297`，仅 Union；bbox 1e-6 / volume 相对 1e-9）→ 重复则原样返回 base 的 AutoKernel id、不记录；② 双解析→解析 exact boolean，`exact_brep.is_some()` 才接受，`Err`/降级→记录+把两操作数过桥到 OCCT 重做（`:306-335`）；③ 任一是 OCCT→解析操作数逐个过桥（各记 `Unsupported`）、整个 op 在 OCCT（`:337-378`） | ✓ R1 |
| 6 | `revolve_profile` | 600-623 | 仅解析；失败记录+Err | ✓ |
| 7 | `sweep_profile` | 625-638 | 同 #6 | ✓ |
| 8 | `loft_sections` | 640-653 | 同 #6 | ✓ |
| 9 | `mirror_solid` | 657-681 | 跟随归属：解析 base→解析实现；OCCT base→OCCT `mirror_solid`；失败原样 `?` 返回，无回桥 | ✓ |
| 10 | `translate_solid` | 683-696 | 同 #9 | ✓ |
| 11 | **`apply_fillet`** | 517-568 | **OCCT-first**：OCCT base→直接 OCCT，失败 `?`=Err（R2）；解析 base→**先 `bridge_to_occt`(:537) 再 OCCT `apply_fillet`(:538)**，成功返回 OCCT 句柄且不记录（:539-542）；OCCT `Err`→记 `Occt→Analytic BackendError`(:547-552)→解析自愈并把 `Some(warning)` 透传(:553-563)；解析结果几何未变→`Err`(D15.5) | ✓ OCCT-first / R2 / D15 |
| 12 | **`apply_chamfer`** | 572-596 | **OCCT-first**：解析 base 先过桥(:587)→OCCT(:592)；OCCT `Err` 原样 `?` 返回，**无解析回退**（D15.4 静默夹紧通道不存在） | ✓ |
| 13 | **`apply_shell`** | 700-744 | **OCCT-first**：解析 base 先过桥(:717)→OCCT(:718)；OCCT `Err`→记 `Occt→Analytic DegradedResult`(:723-728)→解析 shell(:729-731)，几何未变→`Err`(:732-738)；OCCT base 失败直接 `?`=Err（R2） | ✓ |
| 14 | `query_selector` | 748-753 | 跟随归属 | ✓ |
| 15 | `export_snapshot` | 755-785 | 跟随归属；OCCT 句柄用 `before_volumes` 覆盖 `volume_before/delta`（:769-783），不混算 | ✓ 推论 3 |
| 16 | `solid_metrics` | 787-792 | 跟随归属，解析 `inertia=None` / OCCT `Some` | ✓ |
| 17 | `solid_mesh` | 794-799 | 跟随归属 | ✓ |
| 18 | `face_metadata`/`edge_metadata` | 801-813 | 跟随归属 | ✓ |
| 19 | `write_step` | 815-820 | 跟随归属 | ✓ |
| 20 | **`read_step`** | 384-406, 824-826 | **先解析**，判据写死 `volume_mm3 > 0 && !faces.is_empty()`（:388）才算成功；否则 OCCT `read_step`(:400)；两侧都失败→合并两侧错误文本 `Err`(:402-404)；返回成功侧归属；**不写 FallbackRecord** | ✓ |

**三条总则逐条核对：**

- **R1（任一 OCCT 操作数 → 整个操作在 OCCT）**：`boolean_op` 的 mixed 分支 `boolean_with_occt`（:341-378）把解析操作数逐个过桥、两操作数都交给 OCCT；测试 `mixed_handles_route_by_ownership`（tests:212-270）实测 union 结果 `backend=Occt`、体积 399381.946710585（= filleted box），且 `fallbacks()` 里存在 `("boolean_op", Analytic→Occt)`、**不存在** `Occt→Analytic`。特征方法在 OCCT base 上直接走 OCCT（:529/:582/:710）。单句柄方法（#14–#19）全按归属分派。✓
- **R2（OCCT base 失败直接 Err、不得回桥）**：`apply_fillet` :529-532、`apply_chamfer` :582-585、`apply_shell` :710-715 三处对 OCCT base 都是裸 `?`；全文件只有 `bridge_to_occt`（解析→OCCT，:270-278）一个桥函数，**不存在** `occt.write_step → analytic.read_step` 路径（grep：`self.occt.write_step` 0 处；`write_step` 的 trait 实现是“按归属委托”，不是桥）。✓
- **R3（跨后端切换必记录）**：操作级切换的记录点：#1/#2 :416-423；#3/#4 :475-481；#5 降级/失败 :327、混合归属 :352-357/:364-369；#6–#8 :614-620/:628-634/:644-650；#11 :547-552；#13 :723-728。#20 无记录（契约明文例外）。**#11–#13 的“主路径过桥”（解析 base materialise 到 OCCT）不记录**——这一点与 R3 的字面措辞存在张力，但与任务书对 `fillet_goes_to_occt_first` 的“`fallbacks()` 为空”要求自洽，实现者的解释已写入 T5.log §3 第 2 点，详见问题 6。✓（按任务书口径）

**其余契约点：**

- **D2**：`fallbacks() -> Vec<FallbackRecord>`（:173-175，clone），`BackendKind`/`FallbackReason`/`FallbackRecord` 全仓只定义一次（`auto_kernel.rs:90-133`），`FallbackRecord` 回答 feature/方向/原因。✓
- **D10（唯一句柄分配者）**：trait 的 20 个方法里，所有返回都经 `alloc()`（:207-212，`next_id.fetch_add`），唯一“返回已有 id”的是 #5 去重（:503，返回调用者传入的 AutoKernel 句柄，仍是自己的命名空间）。没有一处把 BackendRef 里的后端 u64 直接返回。负向测试 `handles_never_collide_across_backends`（tests:393-443）实测 analytic h=1（vol 1000）/ OCCT h=4（vol 399381.946710585），`h1 != h2` 且 `solid_metrics` 各答各的、inertia 一边 `None` 一边 `Some`。✓（测试鉴别力的一个细节见问题 10）
- **D3.3（去重）**：`union(a,a)` 在**任何后端被调用前**去重，相等则 `return Ok(base_handle)`（不报错、不记录、不新分配 id）；判据 = volume 相对 1e-9 + bbox 绝对 1e-6（`operands_are_duplicate` :286-297）。测试 `duplicate_union_returns_the_base_and_records_nothing`（tests:304-324）实测体积 400000、`backend=Analytic`、`fallbacks()` 空。去重只对 `BooleanUnion` 生效（subtract/intersect 未定义于契约，见 T5.log §3 第 3 点说明）。✓
- **D9（桥单向）**：`bridge_to_occt` = `self.analytic.write_step` → `self.occt.read_step`（:270-278），无反向；`crates/aether-kernel/src/` 里 `cadrum` 只出现在注释（:47/:49），`crates/aether-kernel/Cargo.toml` 无 cadrum，默认 `cargo tree` 0 个 cadrum（见上）。✓
- **D15（自愈归属）**：OCCT 成功恒 `None` warning（:539-542）；解析回退把 `Some(warning)` 原样透传（:553-563）；`apply_chamfer` 明确无回退（:588-593），OCCT `Err` 文本原样返回（实测含 `BRepFilletAPI_MakeChamfer did not complete`）。✓
- **D15.5（空选择不得 `Ok(base)`）**：OCCT 侧 `resolve_edges`/`resolve_face_ids` 对空集直接 `Err`（`aether-kernel-occt/src/selector.rs:186-191`、`features.rs:182-189`）；解析回退路径用 `analytic_result_is_unchanged`（:258-265，volume/area/bbox 全等）识别“几何未变”并转 `Err`（:556-562、:732-738）。三个方法在两条归属路径上都不会把 `Ok(base)` 交出去。✓
- **D8**：`extrude_polygon` 全程不调 OCCT；draft 标签与记录见 #4。✓

## 问题清单

> 以下**没有一条**导致 CHANGES_REQUIRED；按严重度从高到低列，均不阻塞本任务落地。

1. **[证据-低] T5.log §5 的 RED 摘录计数不自洽。** “`running 12 tests`” + 12 个测试名，但 `failures:` 只列 10 条、汇总为 “`test result: FAILED. 1 passed; 10 failed`”（1+10=11，少 1 条；`export_snapshot_reports_...` 不在 failed 列表里）。另外我在全 `G:/newcad/target` 下 `grep -rl "AutoKernel skeleton" --include="*.log"` **无命中**——RED 原始日志没有留存，只有 T5.log 里的这段转写。建议实现者补一句更正/说明（或从当时 shell 历史补原始日志）。不影响实现与门禁：交接文档 §8.2 要求的是“T5.log 含失败测试的原始输出”，这里严格说只是一段不自洽的摘录。交接 §8.2 的“可复现性”在 RED 这一项上打了折扣。
2. **[证据-低] T5.log §1 的“结构与任务书逐字一致（另加一个只读诊断访问器）”不准确。** 实际还新增了 `before_volumes` 字段（T5.log §1 自己展示了它并标注“裁决 C”）。它由 brief Step 2（“`volume_before/after` 从 `AutoKernel` 自己的记录取”）与 D16 推论 3 支撑，**功能上必要且正确**，只是日志措辞漏了一项。另：“裁决 A / 裁决 C”在本仓库 docs 里只出现在 T5.log，未见正式决策记录（其内容与 D14、D16 推论 3 一致，无冲突）。
3. **[覆盖-低] `apply_shell` 的 OCCT→解析回退分支没有测试（实现者自述 §10.4）。** 判断：**真缺口，但可接受**。理由：(a) 实现者给出了 t=40/42/44/45/46/48 的探测输出，公开 API 下确实找不到“OCCT 拒绝 + 解析接受”的稳定夹具；(b) 该分支是 fillet 回退的镜像（约 20 行，差异只在 `DegradedResult` reason、文案与“改哪个特征”），唯一新增逻辑 `analytic_result_is_unchanged` 已在 fillet 回退测试里被真实执行；(c) 但 `DegradedResult` 这一记录 reason 从未被任何测试断言。建议在 T6（导出往返）或后续任务用“多孔/薄壁件”补一个夹具，并断言 `DegradedResult`。
4. **[覆盖-低] R2 只有代码证据、没有负向测试。** 三条 OCCT-base 失败路径（fillet/chamfer/shell）都是裸 `?`，`mixed_handles` 只在**成功**路径上断言“没有 Occt→Analytic 记录”。建议补一条便宜测试：`create_box→fillet` 拿到 OCCT 句柄后，在该句柄上 `apply_fillet(r=60)` 必须 `Err` 且 `fallbacks()` 仍为空——这能直接钉死“不得回桥”。
5. **[覆盖-低] #1/#2 的 OCCT 回退、#5 的“解析失败/降级→OCCT 重做”没有端到端夹具（实现者自述 §10.2/§10.3）。** 公开 API 下确实难构造（解析 create_box 几乎不失败；解析 exact boolean 现夹具都成功）。可接受，但这三条路由分支目前是“零端到端证据”，只有代码审阅。
6. **[语义-需 Lead 裁定] R3 的字面措辞与 #11–#13 主路径过桥不记录存在张力。** 契约 D16 R3 写“**任何一次操作级跨后端几何转移（桥）都产生一条 `FallbackRecord`**，唯一例外是 `read_step`”；而 `fillet_goes_to_occt_first` 的解析 base 必须先过桥到 OCCT，实现**不记录**（与任务书要求的“`fallbacks()` 为空”一致）。实现者按“矩阵主后端偏差才记录”解释并写进 T5.log §3 第 2 点。我按任务书这道题的口径判定为通过（否则与任务书自己的测试要求矛盾），但**建议 Lead 回写契约 D16 R3 的措辞**（明确“主路径 materialise 不算 fallback/不记录”），否则 T5.5/T6 会再次踩到同一歧义。附带一处粒度不一致：`boolean_with_occt` 对每个被桥接的解析操作数各记 1 条 `Unsupported`，而 `boolean_both_analytic` 降级重做时两操作数只记 1 条。
7. **[语义-低] `FallbackRecord { from == to == Analytic }` 承载“仅解析方法失败”。** D2 的枚举没有“无回退”变体，而 D16 #3/#6–#8 又要求失败时记 `BackendError`，所以这是枚举语义下自洽的选择，代码与 T5.log §3 都写清了“该记录回答为什么失败，不回答换到哪”。可接受；若后续有消费方把“记录”当“切换”，会误读，建议 Phase 15C 前加变体或独立失败日志。
8. **[内存-低/中] 桥接中间 OCCT 句柄不回收（实现者自述 §5）。** 已确认是**内存成本、非正确性问题**：`bridge_to_occt` 建的 OCCT 句柄从不进 `AutoKernel::handles`，任何 trait 方法都无法命中它（不存在 id 泄漏或串实体）；`OcctKernel` 本阶段没有 delete API，写域也禁止改 `aether-kernel-occt/**`。其模式是**系统性**的：每一次“解析 base 上的 OCCT-first 特征”（fillet/chamfer/shell）成功都会永久留下 1 个不可达 `cadrum::Solid`；`boolean` 的降级重做还会额外留下 2 个 OCCT 操作数句柄（外加解析侧的面片结果句柄）。短会话无感，长时间运行的 MCP/服务进程会无界增长。建议开一个后续 `aether-kernel-occt` “remove/GC”任务；本任务不阻塞。
9. **[门禁设计-提示] 声明的 clippy 命令不覆盖 T5 代码。** `cargo clippy -p aether-kernel -p aether-kernel-occt --all-targets -- -D warnings` 没有 `--features occt`，被 cfg 门住的 `auto_kernel.rs` 不会被检查（所以 T5.log §9.2 的“clippy 全绿”对 T5 代码本身是无效证据）。我补跑的 `-p aether-kernel --features occt --all-targets -- -D warnings` = EXIT 0，**T5 代码实际干净**；建议 Lead 后续把 `--features occt` 写进门禁。
10. **[观察] D10 负向测试是契约指定形状，但鉴别力有边界。** `handles_never_collide` 拿到的 OCCT 句柄来自“fillet→write_step→read_step”，桥先占掉 OCCT id 1，所以返回的后端 id 变成 2+，“直接外泄后端 id 的假实现”在数值上也可能碰巧通过 `!=` 与指标断言（只要它另维护 `backend_of`）。真正证明 D10 的是代码审阅：20 个返回全部走 `alloc`。测试作为补充是合格的（契约原文要的就是这个形状），但不要把它当唯一防线。
11. **[观察] `mixed_handles` 的 union 用“完全内含圆柱”做“体积不变”断言。** 若 OCCT 布尔静默 no-op 返回 base，这个体积断言也会通过；路由归属 + 记录 + T2 自己的布尔测试补上了这个盲区，属于可接受设计。
12. **[观察] 解析 base 的桥失败时不走解析回退。** `apply_fillet`/`apply_chamfer`/`apply_shell` 在 `bridge_to_occt` 失败时直接 `Err`（`?`），尽管 R2 语义上“解析 base 允许回退解析”。公开 API 下解析 STEP writer 对合法解析体极少失败，风险低；记录备查。
13. **[观察] D3.3 去重只对 Union 生效。** 契约 D3.3 的括号语义是“并集自己还是自己”，subtract/intersect 未定义；实现者不擅自把 `a-a` 变成 base 是正确的，已在 T5.log §3 第 3 点写明。`intersect(a,a)=a` 本可同样去重，但非契约要求。

## 我无法判断的

1. **RED 历史状态**：T5 的 skeleton 未入库，仓库/target 里也没有当时的 RED 原始日志（见问题 1）。我无法独立复现“先红后绿”的“红”，只能确认最终 15 条测试全绿、T5.log 的 RED 摘录与最终测试名对得上（除计数少 1）。这是本审查**唯一**没有独立证据链的环节。
2. **T5.log §10.4 的 shell 探测输出**（t=40…48 的 OCCT/解析逐项结果）是实现者自测，我没有独立复现（要复现就得临时写探针代码；为避免污染 worktree 未做）。因此“公开夹具确实不存在”我只能接受其记录，不能独立确认。
3. **R3 的最终解释权**：主路径过桥是否必须记录，取决于 Lead/契约的意图（见问题 6）。我按任务书对 fillet 测试“`fallbacks()` 为空”的要求判定实现自洽；若 Lead 认为 R3 字面优先，则需要同时改任务书测试要求，这是契约层决策，不是 T5 代码层能单方面解决的。
4. **“裁决 A/C”的正式记录**：仓库 docs 中只有 T5.log 引用，未见正式决策文件。其内容（optional+feature、AutoKernel 自记 before-volume）与 D14/D16 推论 3 一致，我按“无冲突”处理。
5. **桥接句柄泄漏的实际严重性**：取决于产品（T5.5/MCP server）单会话的操作规模。功能正确性不受影响，但“一个长跑进程做 N 次解析 base 上的圆角就漏 N 个实体”这一点没有 GC 兜底；是否必须在 Phase 15A 内解决属于 Lead 的范围判断。

## 给 Lead 的结论

**PASS。** 最关键的一条理由：**路由方向是本阶段最容易写反、也最容易被“解析后端自己也会成功”掩盖的断言，而它经得起破坏性验证**——把 `apply_fillet` 临时改成解析优先，`fillet_goes_to_occt_first` 立刻变红（实测体积 399156.4675298173，比真圆弧少 225.479 mm³；测试容差 0.399 mm³），还原后 15/15 复绿；同时 `create_box/create_cylinder` 解析优先、`boolean_op` 的 R1 混合归属、R2 三处 `no bridge back`、#20 先解析后 OCCT、D10 唯一句柄分配、D3.3 去重、D9 单向桥都在源码中逐条对上。门禁独立复现：默认 workspace **236 passed / 0 failed（43 suites，aether-kernel-occt 58 → 既有 178 全绿）**、`--features occt` **66 passed**、默认 `cargo tree` **0 cadrum**、fmt/clippy EXIT 0（我另补了覆盖 T5 代码的 clippy，也 EXIT 0），写域 6 文件、删除行 0、无 `#[ignore]`、无断言放宽。问题清单里没有阻塞项；建议 Lead 顺手处理三件事：回写 D16 R3 的“主路径过桥不记录”措辞（问题 6）、要求 T5.log §5 的 RED 摘录补正（问题 1）、把 `--features occt` 加进后续 clippy 门禁（问题 9），并给 OCCT 句柄表排一个 remove/GC 后续任务（问题 8）。
