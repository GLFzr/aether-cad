# T6 独立审查报告（导出往返门 —— 契约 D6.2）

- **被审提交**：`a38900e` `test(app): export roundtrip gate with a negative control`（分支 `task/t6`，parent `5f572b5`）
- **合并状态**：已合并为 master `a638a84`；当前 master 已继续到 `25da9b5`。核验：
  - `git merge-base --is-ancestor a38900e a638a84` → `ANCESTOR_OK`
  - `git diff a38900e a638a84 -- <三个文件>` 为空；`git diff a638a84 25da9b5 -- crates/aether-app/tests/export_roundtrip_gate.rs` 为空
  → **master 上这三个文件与 `a38900e` 逐字节相同**，后续合并没有改过它们。
- **审查者**：`t6-review`（独立 subagent，未参与 T6 实现）
- **日期**：2026-12-05
- **审查基线**：worktree `/g/newcad/.worktrees/t6` @ `a38900e`；审查开始时 `git status --porcelain` 为空，结束时仍为空（临时探针文件已删除，未改任何被提交文件）。
- **环境**：Rust 1.99.0（`/c/Users/zsfzr/.cargo/bin`）；`TMP/TEMP=G:\newcad\target\tmp`；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；**私有 target `CARGO_TARGET_DIR=G:/newcad/target/t6-review-private`（审查开始时不存在，冷编）**；test 一律 `-j 1`，clippy `-j 2`。编译日志中的 crate 路径全部是 `G:\newcad\.worktrees\t6\crates\...`，未串到别的 worktree。
- **原始日志（未提交，均在 `G:/newcad/target/t6-review-logs/`）**：`clippy.log`、`gate.log`、`gate-nocapture.log`、`workspace.log`、`probe1.log`、`probe-inverted.log`、`probe-rest.log`、`whitelist-mutated.log`；fmt 日志 `G:/newcad/target/t6-review-private-fmt.log`。

## 结论：PASS

## 复现结果（命令 + 输出片段 + target 目录）

### 1) 写域 / diff 形状（通过）

```text
$ cd /g/newcad/.worktrees/t6 && git show --stat a38900e
 crates/aether-app/tests/export_roundtrip_gate.rs   | 746 +++++++++++++++++++++
 .../tests/fixtures/faceted_whitelist.json          |   1 +
 docs/evidence/T6.log                               | 237 +++++++
 3 files changed, 984 insertions(+)

$ git show --numstat a38900e
746  0  crates/aether-app/tests/export_roundtrip_gate.rs
1    0  crates/aether-app/tests/fixtures/faceted_whitelist.json
237  0  docs/evidence/T6.log

$ git diff-tree --no-commit-id --name-status -r a38900e
A  .../export_roundtrip_gate.rs   A  .../faceted_whitelist.json   A  docs/evidence/T6.log
```

只新增 T6 写域内的 3 个文件，**删除行数全为 0**，未改任何既有文件/测试/产品代码 → 无越界。`T6.log` 在 commit 内（worktree 干净 = 文件即 commit 内容）。commit 正好 1 笔，parent 为日志声明的 `5f572b5`。

### 2) 四条门禁命令（本人独立重跑，私有 target 冷编）

```text
$ cargo fmt --all -- --check
（空输出）FMT_EXIT=0

$ cargo clippy -j 2 -p aether-app --all-targets --features occt -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 47s
CLIPPY_EXIT=0                 （日志中 0 条 warning/error；含 --all-targets，测试目标也被检查）

$ cargo test -j 1 -p aether-app --features occt --test export_roundtrip_gate
running 3 tests
test the_gate_would_have_caught_the_un_shelled_export ... ok
test every_feature_combination_roundtrips_within_1e_9 ... ok
test a_faceted_export_is_rejected_unless_whitelisted ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
GATE_EXIT=0

$ cargo test -j 1 --workspace
44 个 target 全部 "test result: ok. ..."; 合计 236 passed / 0 failed / 0 ignored；WORKSPACE_EXIT=0
（逐 target 计数 13+1+1+2+1+0+11+2+8+9+28+0+1+4+3+0+2+13+12+9+3+5+6+9+8+5+3+23+2+2+11+5+28+6+0+0+0+0+0+0+0+0+0+0 = 236，与 T6.log §10 的逐行清单逐项一致）
```

补充：默认构建（无 `occt` feature）下 `tests/export_roundtrip_gate.rs` 因首行 `#![cfg(feature = "occt")]` 是 **0 tests** 的空 target（日志第 60 行 `Running tests\export_roundtrip_gate.rs ... running 0 tests`），默认套件总数不受影响。这符合计划 T6 brief 的硬性要求。

### 3) `T6.log` 与我的实测是否一致（一致）

`git show a38900e:docs/evidence/T6.log` 在 commit 内（237 行）。我用 `--nocapture --test-threads=1` 重跑得到的 6 组相对差、STEP 字节数、布尔标签、负向对照差值与 T6.log §9.4 **逐字符一致**（见下一节表格与 `gate-nocapture.log`）。

## 6 个组合的闭式值核对 + 实测相对差

门禁在每个组合导出前，先用**闭式解析值**独立断言内存体积（`export_roundtrip_gate.rs:220-236` 的 `assert_fixture_volume`，在 `:496` 逐组合调用），因此不是"两个同样错的数互相比"。闭式值我按几何独立重算（Python，双精度）：

| # | 组合 | 闭式解析值（独立核算） | 内存体积（实测） | 内存 vs 闭式 | 回读体积（`read_step` 新句柄） | 往返相对差 | STEP 字节 | MANIFOLD / VOIDS / FACETED |
|---|---|---|---|---|---|---|---|---|
| 1 | box | 400000 | 400000.000000000000 | 0 | 399999.999999999942 | **1.455e-16** | 15650 | true / false / false |
| 2 | box-bore（r=5 贯穿 50） | 400000−π·25·50 = 396073.009183012764 | 396073.009183012648 | -2.939e-16 | 396073.009215919184 | **8.308e-11** | 25986 | true / false / false |
| 3 | box-shell（开顶 t=2） | 400000−96·76·48 = 49792 | 49792.000000000000 | 0 | 49792.000000000000 | **0.0** | 30633 | true / false / false |
| 4 | box-fillet（r=6，80 mm 顶边） | 400000−80(36−9π) = 399381.946710584627 | 399381.946710584569 | -1.457e-16 | 399381.946710585267 | **1.749e-15** | 19933 | true / false / false |
| 5 | box-chamfer（d=4，同一条边） | 400000−80·4²/2 = 399360 | 399360.000000000000 | 0 | 399360.000000000000 | **0.0** | 19398 | true / false / false |
| 6 | box-shell-fillet（先抽壳、再竖边 r=1） | 49792−50(1−π/4) = 49781.269908169874 | 49781.269908169801 | -1.462e-15 | 49781.269908169917 | **2.339e-15** | 34819 | true / false / false |

**box-shell-fillet 式子我自己验算过**：抽壳体积 49792 减去一条 50 mm 长、90° 凸棱的 r=1 真圆角切除量 `L·(r²−πr²/4) = 50·(1−π/4) = 10.730091830127586`，得 `49781.269908169874`（与实现常量的**同一表达式**相同），实测内存 49781.269908169801、相对差 1.46e-15，闭式吻合；且该值是 r=1 真圆弧（若是解析后端的 2 面片近似会差到 1e-1 量级）。任务书给的其余值（400000 / 49792 / 399381.9467105846 / 399360）均与测试常量一致；**box-bore 我得到 396073.009183012764，与审查 brief 的 `400000−π·25·50=396073.009183` 一致**（不是 392073）。

- **容差审计（重点）**：全文件只有 **1 个门禁容差常量** `ROUNDTRIP_REL_TOL: f64 = 1e-9`（`:68`），门禁判定 `relative >= ROUNDTRIP_REL_TOL → failure`（`:432`，即通过当且仅当 `< 1e-9`），闭式体积校验也用同一个 1e-9（`:222-235`）。负向对照里另有 2 处**内联 `1e-9`**（`:552`、`:595`），数值与常量相同、不是第二个更松的容差；全文件**没有任何 1e-6** 出现在可执行代码里（1e-6 只出现在注释里解释"为什么不用它"）。选择器的 `angle_tol_deg=0.5` / `radius_mm=10/0.5` 是几何选取参数，与体积容差无关。
- **最大往返相对差 8.308e-11（box-bore）< 1e-9**，比契约容差小一个数量级以上；其余 0 ~ 2.3e-15。与 T6.log 一致。
- **后端归属（事实，非缺陷）**：`AutoKernel` 的 `create_box` 解析优先、两个解析操作数的 `boolean_op` 走解析后端，所以 box / box-bore 的往返实际检验**解析 writer/parser**（box-bore 的 8.3e-11 即解析器带孔体误差）；box-shell / box-fillet / box-chamfer / box-shell-fillet 走 **OCCT** writer + OCCT reader。两条导出路径都被门禁覆盖。
- 小注：`FILLET_REMOVED_MM3` 字面量 `618.053_289_415_403_4` 与 `80*(36−9π)=618.0532894153489` 相差 5.4e-11 绝对（相对 8.8e-14），是 16 位有效数字取整，远小于其自身 1e-9 校验容差，不影响判定，也不是"刚好通过"的调参值。

### 门禁判定链逐条核实（代码级）

| 契约 D6.2 要求 | 实现 | 结论 |
|---|---|---|
| `write_step` 必须成功且非空 | `:407-412` 空字节直接记 failure 并返回 | ✅ |
| STEP 文本是 `MANIFOLD_SOLID_BREP` 或 `BREP_WITH_VOIDS` | `BrepTags::violations` `:261-278` | ✅ |
| **不允许 `FACETED_BREP`**（除非白名单点名） | `:263-270`；正向矩阵另在 `:519-522` 单独硬断言 `!faceted_brep` | ✅ 同时满足"含 MANIFOLD/VOIDS"且"不含 FACETED" |
| `read_step` 失败 = 门禁失败，不是跳过 | `:445-449` 把 Err 记入 failures | ✅ |
| 回读体积必须来自 `read_step` 产生的新句柄 | `gate_exported_handle` → `write_step` → `check_step_payload` → `read_step`（`auto_kernel.rs:824-826` 每次解析分配**新的** AutoKernel handle）→ `solid_metrics(新句柄)` | ✅ 不是原句柄 |
| `|回读−内存|/内存 < 1e-9` | `:430-439` | ✅ |
| 失败 = `failures` 非空（不是 warning） | `passed()` `:357-359`；三个测试都 `assert!(report.passed())` / `assert!(!...)` | ✅ |
| 不通过解析错误偶然失败 | 负向对照断言 failure 文本含 `does not describe the body that was exported`，且 `relative > tol`、回读体积 ≈400000（`:581-605`） | ✅ |

## 负向对照与白名单的独立验证

方法：把 commit 里的测试文件**复制**成临时 `crates/aether-app/tests/t6_review_probe.rs`（不修改被提交文件、不修改产品代码），追加独立探针测试，用同一私有 target 跑；跑完删除，`git status --porcelain` 仍为空。对应日志 `probe1.log` / `probe-inverted.log` / `probe-rest.log`。

1. **"抽壳件 STEP 换成父体 STEP"确实返回 FAIL，且失败原因就是往返体积差**：
   ```
   [PROBE] swapped-step report: step_bytes=15650, tags(manifold=true, voids=false, faceted=false),
           expected_volume_mm3=49792.0, reimported_volume_mm3=Some(399999.99999999994),
           roundtrip_relative_error=Some(7.033419023136245),
           failures=[ "… the STEP file does not describe the body that was exported: the read-back volume is
                       399999.999999999942 mm3 but the in-memory volume is 49792.000000000000 mm3
                       (relative difference 7.033e0 >= 1.0e-9, contract D6.2)" ]
   ```
   - 独立断言 `failures.len() == 1`（不是解析错误、不是表示规则）；`failures[0]` 含往返体积规则文本；回读体积 = 399999.99999999994（≈400000）→ 确系"文件描述的是父体"。
   - **同一份父体 STEP，当期望体积改成 400000 时门禁 PASS** → 证明拒绝来自"体积对不上"，不是载荷不可读。
   - **按任务要求把期望反过来跑**：`assert!(accident.passed())` 的探针运行结果 **exit 101**，panic 文本为 `INVERTED-CONTROL PANIC … the gate did NOT pass the swapped STEP, failures=[…does not describe the body that was exported…]` → 证明负向对照真的会失败，且失败原因正确。
   - commit 内 `the_gate_would_have_caught_the_un_shelled_export` 本身也先做**正向控制**（正确抽壳 STEP PASS 后才判事故 STEP FAIL），我重跑为绿。
2. **`read_step` 返回 `Err` 时门禁失败（不跳过）**：喂 `b"this is not a STEP file"` → `failures` 含 `read_step refused the exported STEP (read_step failed on both backends: analytic: Missing ISO-10303-21 header; occt: … could not read the stream)`，`reimported_volume_mm3=None`、`roundtrip_relative_error=None`；喂 0 字节 → `the export produced 0 bytes`。两条都是失败。
3. **白名单真的被读取并真的生效（不是死代码）**：
   - 读取路径用 `env!("CARGO_MANIFEST_DIR")/tests/fixtures/faceted_whitelist.json`（`:318-329`），文件缺失/不可解析直接 panic；实测文件 15 字节、sha256 `e3eb12da…7750`，内容逐字节 `{"entries": []}`。
   - **临时把该文件改成 `{"entries": ["box"]}`（20 字节）再跑第三个测试**：测试在 `:620` 按预期失败，`left: "{\"entries\": [\"box\"]}"` vs `right: "{\"entries\": []}"` → 证明文件内容确实被运行时消费。随后还原，sha256 与改前一致、`git status` 干净。
   - **"白名单里有该 label"场景**：用真实的 FACETED_BREP 载荷（解析后端 2 面片圆角，volume=399156.467529817310，step 16480 B）走**完整门禁**：
     - 空清单 → FAIL（failure 含 `FACETED_BREP`）；
     - 内存构造 `{"entries": ["analytic-fillet"]}` → `failures=[]`，完整门禁 **PASS**（往返相对差 5.4638e-11 < 1e-9）；
     - `{"entries": ["box-shell-fillet"]}`（错误 label）→ 仍 FAIL。
     → 放行逻辑真的走通，且只放行它点名的零件。commit 内测试只验证到规则层（`violations()`），我在完整门禁层复核通过。
4. **闭式断言是活代码（不是摆设）**：把 box 的内存体积乘 `1+1e-6` 喂给 `assert_fixture_volume` → panic `relative error 1.000e-6 >= 1.0e-9`，说明 1e-6 级错误会被闭式校验抓住，且门禁容差确实是 1e-9 而不是 1e-6。
5. **无 `#[ignore]` / 无跳过组合 / 无删除组合**：`grep "#\[test\]"` = 3；无 `#[ignore]`；`FIXTURES` 恰好 6 个且正向矩阵 `assert_eq!(measured.len(), 6)`（`:527`）；没有"刚好通过"的硬编码实测值（预期值全部是解析公式，STEP 字节数只打印不断言）。

## 问题清单

**无阻塞问题。** 以下是非阻塞观察/建议（都不需要返工，不影响门禁强度）：

1. **`T6.log` 的出处引用不实（文档级）**：§4/§11 写"带孔盒任务书写作 ≈ 392073.00918"，并称任务书 §7.11。我核对了 `docs/PHASE15_HANDOVER.md` §7.11 与计划 `## T6 brief`——两处都**没有**任何体积参考数值；全仓库只有 T6.log 自己出现 392073。审查 brief 与闭式值都是 396073.009183，实现者的实测值正确，所以功能无问题；但"任务书 §7.11 写 392073"这一引用会误导后来者（多半是把派发提示词里的笔误记成了任务书）。建议后续改文档时改成"派发提示词曾误写 392073，实测/闭式为 396073.009183"或删掉该句。
2. **`T6.log` §2 "整个文件只有这一个容差"表述不精确**：实际是"1 个容差常量 + 负向对照里 2 处同值内联 `1e-9`"（`:552`/`:595`），三处同为 1e-9，**没有任何更松的第二容差**。属措辞问题，非代码问题。
3. **白名单逐字节断言 `assert_eq!(raw, "{\"entries\": []}")`（`:620`）比语义空清单更严**：未来有人给该 JSON 加一个换行/空格即使仍是空清单也会红。它 fail-closed、且符合"Phase 15A 清单必须恰好为空、加条目是契约变更"的意图，我判定**合理**，不建议放宽（放宽反而是削弱）。仅记录脆性。
4. **`write_step` 失败 / `solid_metrics` 失败两个分支没有 commit 内负向测试**：代码上是 fail-closed（`:406-412`、`:441-444`、`:464-478`），`read_step Err` 分支我已用探针验证；这两个未覆盖分支是可选加固，不属 T6 brief 的必需要求。
5. **负向对照只断言"失败列表中出现往返体积规则"，没有断言"失败列表恰好只有这一条"**：我的探针确认本环境下恰好 1 条（父体 STEP 表示合法，只会触发体积规则）。可选的更严写法，不是缺陷。
6. **`T6.log` §4 对 box 的后端归属未明说**：box 与 box-bore 实际走解析后端往返（AutoKernel 路由的自然结果），其余 4 个走 OCCT。两种 writer 都被覆盖，属解释性信息，非缺陷。

## 我无法判断的

- 实现者声称的第 1/2 次红灯历史（E0308、白名单死代码 bug）无法事后复核（只有最终状态可验），但最终代码的行为与 T6.log 描述一致，且 commit 只新增文件。
- 派发提示词原文是否真的把 box-bore 写成 392073（仓库文档里没有该数字，我无法看到当时派发内容），因此只能判定"引用错误"，无法判定是谁的笔误。
- D6.2 的"体积 + 表示形式"门禁能否抓住**同体积不同形状**的回归——不能，文件头 §"What it cannot prove" 已诚实声明，且这超出 T6 brief 范围（形状由 T3/T6.5 覆盖）。
- 该门禁是否还应接进产品/CI 的其它位置（T6 写域只有测试文件；CI job 属 T10b2），本次不做判断。
- 未来世界 2 若需要非空白名单，label→零件的身份是否足够（当前白名单身份是调用方传入的 label 字符串）——本阶段清单必须为空，不影响 T6 验收。

---

**给 Lead 的结论：PASS。** 最关键理由：我用**全新私有 target**独立复现了全部声明门禁（fmt exit 0；clippy `--features occt --all-targets -D warnings` exit 0、0 warning；`export_roundtrip_gate` 3/3 绿；`cargo test --workspace` 236/236 绿、44 个 target 全 ok），6 个组合的容差确为**唯一 1e-9**（无 1e-6、无第二容差）、每个组合导出前都先被闭式解析值独立断言，box-shell-fillet 的 `49792−50(1−π/4)` 我按几何独立验算吻合（相对差 1.46e-15），最大往返相对差 8.308e-11；"抽壳件 STEP 换父体 STEP"在临时副本里**期望反过来跑**确实 FAIL（exit 101）且唯一失败原因就是往返体积差 7.033419，`read_step` 拒绝载荷也被实测判为失败而非跳过；白名单文件被真实读取（临时改文件会让测试红），内存构造"点名该 label"的清单能让真实 FACETED_BREP 载荷通过完整门禁、错误 label 仍被拒。只剩 `T6.log` 里一条"任务书 §7.11 写 392073"的**引用**不实（闭式与实测均为 396073.009183，无功能影响），不构成 CHANGES_REQUIRED。
