## 结论：PASS

**审查对象**：worktree `G:\newcad\.worktrees\t2`（分支 `task/t2`），提交 **`d218e4c`**（父提交 `ff9feaf` = T1 的 commit；`git status --porcelain` 为空），已合入 master 的 merge commit **`2350272`**（`git merge-base --is-ancestor d218e4c 2350272` = YES；`git diff 2350272 d218e4c -- crates/aether-kernel-occt docs/evidence/T2.log` 为空 → 被审提交与 master 树在被审路径上逐字节相同）。
**审查时间**：2026-12-04 23:48–2026-12-05 00:05（Asia/Shanghai）。
**测量状态**：所有门禁都跑在 `d218e4c` 的 worktree 上，其 crate/证据树与 merge `2350272` 逐字节相同（见上一行 diff），所以下面的 **197 = 178 + 19** 对应的是"T2 合并后的 workspace 状态"。审查期间 master 已前移到 `3685201`（Lead 合并了 T3），此后 workspace 总数会更大，与本次 197 无关。
**审查者立场**：未参与 T2 实现。下面所有门禁均由审查者在本机**强制重编后独立重跑**，未采信实现者贴的任何数字；未改任何产品代码/测试/断言（只 `touch` 了 mtime 用于强制重编，并写了本文件）。

---

## 复现结果（命令 + 真实输出片段）

### 0. 写域核对（`git show --name-status d218e4c`）

7 个文件，全部落在 T2 写域或 Lead 事前授权的两处越界内：

| 文件 | 状态 | 增/删 | 判定 |
|---|---|---|---|
| `crates/aether-kernel-occt/src/boolean.rs` | M | +113/−8（删的 8 行只是 T1 的 stub 与旧 doc） | ✅ 写域 |
| `crates/aether-kernel-occt/src/io.rs` | M | +122/−7（删的 7 行只是 T1 的两个 stub） | ✅ 写域 |
| `crates/aether-kernel-occt/src/lib.rs` | M | **+13/−0**，只有 `with_two_solids`（`lib.rs:103-114`） | ✅ 授权越界① |
| `crates/aether-kernel-occt/src/metrics.rs` | M | **+109/−0**，只有文件末尾追加的 `#[cfg(test)] mod watertight_shell_cases`（`metrics.rs:53-160`） | ✅ 授权越界② |
| `crates/aether-kernel-occt/tests/boolean_step.rs` | A | +283 | ✅ 写域 |
| `crates/aether-kernel-occt/tests/watertight.rs` | A | +51 | ✅ 写域 |
| `docs/evidence/T2.log` | A | +352 | ✅ 写域 |

没有 `Cargo.toml`/`Cargo.lock`/其他 crate/契约 `T15.0b_contract.md`/plan/handover 的改动；没有改任何既有测试文件（所以"放宽既有断言"在结构上不可能）。`metrics.rs` 的追加位置确认为文件末尾（`mod` 从第 53 行到文件尾 160 行），没有插入/改动 T1 的 `solid_metrics` 本体。

### 1. 反污染：强制重编 + 产物来源核对（本节是后续所有数字的前提）

```bash
cd /g/newcad/.worktrees/t2
touch crates/aether-kernel-occt/src/*.rs crates/aether-kernel-occt/tests/*.rs
cargo test -j 1 -p aether-kernel-occt 2>&1 | tee /tmp/t2_gate.log
```

```
   Compiling aether-kernel-occt v0.1.0 (G:\newcad\.worktrees\t2\crates\aether-kernel-occt)
...
$ grep -c "Compiling aether-kernel-occt" /tmp/t2_gate.log
1
$ grep -o "\.worktrees.t[0-9a-z]*" /tmp/t2_gate.log | sort -u
.worktrees\t2
$ grep -o "\.worktrees.t[0-9a-z]*" /tmp/t2_gate.log | grep -vc "t2"
0
```

**没有串到别的 worktree**：编译行只有一条、路径只有 `.worktrees\t2`、没有 t3 的 `features.rs:177` 那条污染警告。`cargo test -j 1 --workspace` 的日志（`/tmp/t2_workspace.log`）同样只有 `.worktrees\t2`（1 次）、`Compiling aether-kernel-occt` 计数 = 1。

### 2. 门禁（全部由审查者独立跑）

| 门禁 | 命令 | 真实输出 | 判定 |
|---|---|---|---|
| fmt | `cargo fmt --all -- --check` | 无输出，`FMT_EXIT=0` | ✅ |
| clippy | `cargo clippy -j 2 -p aether-kernel-occt --all-targets -- -D warnings` | `Checking aether-kernel-occt v0.1.0 (G:\newcad\.worktrees\t2\...)` / `Finished dev profile ... in 0.67s` / `CLIPPY_EXIT=0`，无 warning | ✅ |
| crate 测试 | `cargo test -j 1 -p aether-kernel-occt` | `3 + 9 + 3 + 2 + 2 = 19 passed`，每个目标 `0 failed; 0 ignored`，doc-test 0 | ✅ **19 passed**（与实现者声明一致） |
| workspace | `cargo test -j 1 --workspace` | `total passed = 197`、`test result` 行 39 条、非零 failed 行 0 条、`0 ignored` 全 39 条、`real 1m39.876s`、无 `warning:`/`error` | ✅ **197 = 178 + 19** |

既有 178 的锚点：`git show 0909777:docs/evidence/T0b_baseline.log` 里 33 个 `test result` 求和 = **178**；197 − 19（`aether-kernel-occt` 全部）= 178，一致。

### 3. 实测数值（`--nocapture --test-threads=1` 的原始 `[T2]` 行，非"通过"二字）

```
[T2] subtract volume_mm3 = 7.000000000000000e2
[T2] intersect volume_mm3 = 2.999999999999999e2
[T2] union volume_mm3 = 1.700000000000000e3
[T2] disjoint union error = boolean produced 2 disjoint solids (op=BooleanUnion, base=1, tool=3); the trait returns a single handle, so the result is not truncated to its first solid (contract D3.2)
[T2] duplicate union error = duplicate solids: handles 1 and 1 describe the same geometry (identical volume and bounding box), which OCCT's boolean builder rejects (cadrum: Boolean operation failed: BOPAlgo_CellsBuilder reported errors); de-duplicate before the boolean (contract D3.3)
[T2] consumed subtract error = boolean produced no solid (op=BooleanSubtract, base=1, tool=3): the tool consumed the base and the trait returns a single handle
[T2] STEP bytes = 18988
[T2] roundtrip volume before = 3.960730091830127e5, after = 3.960730091830126e5, relative diff = 2.939239e-16
[T2] tangent subtract volume_mm3 = 3.999999999999999e5, relative change = 2.910383e-16, watertight = true
[T2] closed box volume_mm3 = 3.999999999999999e5, is_watertight = true
[T2] open-top shell volume_mm3 = 4.979200000000000e4, is_watertight = true
[T2] sealed shell volume_mm3 = 6.438399999999988e4, is_watertight = false
[T2] read_step(empty bytes) error = read_step: got an empty STEP buffer (0 bytes); refusing to import nothing
[T2] read_step(no solid) error = read_step: the STEP payload (165 bytes) produced no solid; cadrum reports an empty entity list as Ok(vec![]) and that must not become a handle (contract D11)
[T2] two-solid STEP parsed into 2 solid(s), 29286 bytes
[T2] read_step(two solids) error = read_step: the STEP payload contains more than one solid (2); the trait returns a single handle and the first solid is not silently taken (contract D11)
```

与 `docs/evidence/T2.log` §4 的对照：**逐条一致**——STEP 字节数 **18988** ✓、往返相对差 **2.939239e-16**（日志写 2.939239e-16，"2.94e-16"）✓、外切体 `3.999999999999999e5` / `2.910383e-16` ✓、开顶抽壳 `49792` + `true` ✓、封闭双壳 `64384`（末位 6.438399999999988e4，日志 §7.5 已自述两次运行末位抖动 ≈5e-16） + **`false`** ✓、双实体 29286 B → cadrum 解析出 2 个 Solid ✓。没有发现任何编造/对不上的实测值。

### 4. 逐条契约核对

| # | 检查项（任务/契约要求） | 证据 | 判定 |
|---|---|---|---|
| 1 | 只走 `build_vec()`，**从不调 `build()`** | `boolean.rs:64` `Solid::boolean([base, tool], clauses).build_vec()`；`grep -n "build("` 在 boolean.rs 只命中第 3/4 行**注释** | ✅ |
| 2 | **不取第一个** | `boolean.rs:87-101`：`match parts.len()`，`1` 才取（`expect` 有 `len==1` 前置），`0`/`n` 直接 `Err`，无截断 | ✅ |
| 3 | `len==0` 错误文本含 `"no solid"` | `boolean.rs:92-95`；实测文本见 §3 第 7 行 | ✅ |
| 4 | `len>1` 错误文本含 `"disjoint"` + 数字 | `boolean.rs:96-100`；实测 `boolean produced 2 disjoint solids (op=…)` | ✅ |
| 5 | `union(a,a)` 不 panic 且错误含 `"duplicate"` | `boolean.rs:74-80`；测试 `boolean_step.rs:102-121` 用 `catch_unwind` 包住并断言 `contains("duplicate")`；实测 `catch_unwind` 返回 Ok + `duplicate solids: handles 1 and 1 …` | ✅ |
| 6 | 重复判定（体积+bbox 相等）**不会把合法不同实体误判成重复** | 读代码论证：`is_duplicate_geometry`（`boolean.rs:111-122`）**只在 `build_vec()` 已经返回 `Err` 的分支里被调用**（`boolean.rs:69-84`），成功路径根本不碰它 → 它最多给一个**已经发生**的失败贴标签，不可能把一次合法运算变成错误。两个"体积相同但位置不同"的体 bbox 不同 → 返回 `false`，不会被贴 duplicate。代码注释也主动声明"体积+bbox 相等是必要不充分条件，所以绝不用于合并/去重"。 | ✅ |
| 7 | 去重是"检测后报错"，**不是静默去重返回 base**（D3.3） | `boolean.rs:74-80` 返回 `Err(...)`；OcctKernel 全文件没有任何"返回 base_handle"的路径（唯一 return 是 `Ok(kernel.insert_new(solid))`，而 `solid` 来自 `build_vec()` 的 `len==1`）。真正的去重（返回 base）留给 T5 `AutoKernel`，与 D3.3 两层分工一致。 | ✅ **不是**违规的静默去重 |
| 8 | `read_step` 拒绝空 `Vec`（cadrum 的 `Ok(vec![])`） | `io.rs:43-45`（0 字节）+ `io.rs:67-71`（`solids.len()==0`）；实测 165 B 合法空 DATA STEP 走了 `len==0` 分支（错误文本是 "produced no solid"，不是 "could not be read"，也不是 stub） | ✅ |
| 9 | `read_step` 拒绝 `len>1`，不得取第一个 | `io.rs:72-75`；测试 `io.rs:110-130` 先断言 `parsed.len()==2`（证明 payload 真有 2 体）再断言 `read_step` 返 `Err` 含 `more than one` | ✅ |
| 10 | `read_step` 单实体也做独立不变量复核（不许"OCCT Ok 就当对"） | `io.rs:57-64`：`volume <= 0.0 || face_count == 0` → `Err("degenerate solid …")` | ✅ |
| 11 | 往返相对差断言 **`< 1e-12`**（不是 1e-6） | `boolean_step.rs:193` 字面量 `relative < 1e-12`（没有 `1e-9`/`1e-6` 的偷换）；实测 2.94e-16 | ✅ |
| 12 | STEP 文本**同时**含 `MANIFOLD_SOLID_BREP` 且**不含** `FACETED_BREP` | `boolean_step.rs:174-181` 两条独立断言；实测通过 | ✅ |
| 13 | 外切几何真的是 **x=110**（不是 x=100 嵌入 10 mm） | `boolean_step.rs:210` `create_cylinder(10.0, 60.0, [110.0, 40.0, -5.0], [0,0,1], …)`：圆柱 x∈[100,120]、基体 x∈[0,100] → 真外切；文件 `:202-204` 注释钉死"x=100 会嵌入 10 mm" | ✅ |
| 14 | 外切体体积断言 **400000、相对 1e-9** | `boolean_step.rs:224` `(v-400_000.0).abs()/400_000.0` + `:229-233` `< REL_TOL`，`REL_TOL=1e-9`（`:16`）；实测 3.999999999999999e5 / 2.910383e-16，并额外断言 `is_watertight` | ✅ |
| 15 | 开顶抽壳 `-2` → 体积 **49792** 且 **`true`** | `metrics.rs:104-129`：`OPEN_TOP_VOLUME_MM3=49_792.0`（`:71`，解析值 400000−96·76·48=350208 ✓）、`REL_TOL=1e-9`（`:76`）、bbox 容差 1e-5（`:78`）、`assert!(metrics.is_watertight)`（`:126`）；实测 4.9792e4 / true | ✅ |
| 16 | 封闭双壳 `-2` → 体积 **64384** 且 **`false`（假阴性）** | `metrics.rs:132-160`：`SEALED_VOLUME_MM3=64_384.0`（`:73`，400000−96·76·46=335616 ✓）、`assert!(!metrics.is_watertight, …)`（`:155`）；实测 6.438399999999988e4 / false | ✅ |
| 17 | **断言文档里写了"假阴性"**（不是只写测试） | `tests/watertight.rs:41-51` 用 `include_str!("…/src/metrics.rs")` 断言源码含 `"false negative"` 或 `"假阴性"` **且** 含 `"single closed-shell"`；`metrics.rs:16-18` 的 `solid_metrics` doc 确实写着 `a single closed-shell proxy` + `a known false negative, not a bug` | ✅（"读文档"不是"只写测试"） |
| 18 | 有没有断言被放宽/删除？ | 提交没有改任何既有测试文件（`--name-status` 只有 2 个新 tests + 4 个 src）；`boolean.rs` 删的 8 行 = T1 stub 的 doc+body，`io.rs` 删的 7 行 = T1 的两个 stub doc+body，逐行看过 diff，没有把任何 `assert` 改弱/删掉；`lib.rs +13/−0`、`metrics.rs +109/−0` | ✅ 无 |
| 19 | 有没有 `#[ignore]`？ | `grep -rn "ignore\|todo!\|unimplemented!\|FIXME\|XXX" crates/aether-kernel-occt/` → 无输出；workspace 39 个目标全部 `0 ignored` | ✅ 无 |
| 20 | 有没有硬编码"刚好通过"的值？ | 断言用的全是解析值：`49792 = 400000−96·76·48`、`64384 = 400000−96·76·46`、`400000`、`1700/700/300`、`400000−π·25·50`（`boolean_step.rs:168`）；`STEP bytes = 18988` **只打印不断言**（`boolean_step.rs:172`）。没有把实测值反写成断言 | ✅ 无 |
| 21 | "OCCT 返回 Ok 就当对"的盲区 / 每个 Ok 都有独立量值不变量？ | 逐 Ok 出口：① `boolean_op` 成功 → 4 个测试各断言体积（700/300/1700/400000）；② `write_step` 成功 → 长度打印 + 文本两条结构断言 + 重读体积；③ `read_step` 成功 → 实现内 volume>0 & faces>0 + 测试断言往返体积 & watertight；④ 抽壳两例 → 体积 + bbox + watertight 三重量值；⑤ 闭合盒 → 先断言体积 400000（1e-12）再断言 watertight（`watertight.rs:21-26`）。没有只断言 `is_ok()`/`Ok(_)` 的测试 | ✅ 无盲区 |
| 22 | D12 断言纪律（只断言稳定片段、bbox 用容差） | 错误断言只用自家结构化文本的稳定片段（`disjoint`/`duplicate`/`no solid`/`more than one`）；bbox 断言全部 ≤1e-5（`metrics.rs:91,96`），无"完全相等"；没有断言 cadrum 的 Display 尾句/变体名 | ✅ |

### 5. `docs/evidence/T2.log` 核对

- **在 commit 里**：`git show --name-status d218e4c` 有 `A docs/evidence/T2.log`；`git ls-files docs/evidence/T2.log`（master）= `docs/evidence/T2.log` ✓。
- **含失败测试原始输出**：§2.1 有实现前 8 个测试对 T1 stub 的红灯原始输出（含 `panicked at ...` 行与 `test result: FAILED. 0 passed; 8 failed`）；§2.2 有 `read_step` 两个拒绝测试对 stub 的红灯（用 `git checkout -- src/io.rs` → 跑 → 备份恢复 + `cmp` 校验，方法已写明）。
- **含实测数字**：§4 的 14 行表格里 **STEP 字节数 18988**、**往返相对差 2.939239e-16** 都在，且被我逐条复现（§3）。
- **含环境诚实项**：§7.3 共享 `CARGO_TARGET_DIR` 串产物（我按它的规避法复核有效）、§7.5 封闭双壳体积末位抖动、§7.6 未测试防线、§7.7 T1.log 归属更正、§7.8 未覆盖清单。

### 6. 实现者自报"诚实缺口"是否真被记录

T2.log **§7.6**（"`write_step` 空 buffer 防线 / `read_step` 退化体防线：实现了但**未触发测试**"）确认存在，且与代码一致：
- `write_step` 空 buffer 防线在 `io.rs:31-37`，但 `write_step` 的入参是已存在 handle，正常路径造不出 0 字节 → 确实无测试；
- `read_step` 退化体防线在 `io.rs:57-64`，要触发需要一份"能解析成退化 solid"的 STEP，本任务没构造 → 确实无测试。
两处都在 log 里明写"未写测试（不伪造）"，符合纪律 E5："所有未验证要明确写出"。

---

## 问题清单（若 CHANGES_REQUIRED：文件:行号 + 问题 + 建议改法）

**无阻塞项（CHANGES_REQUIRED 为空）。** 以下是审查中记下的非阻塞观察，不影响本次 PASS，供 Lead 决定是否在后续任务顺手处理：

1. **`crates/aether-kernel-occt/tests/boolean_step.rs:245-283`（`read_step_refuses_a_payload_with_no_solid`）断言偏松**：只断言 `!error.contains("not implemented")`，严格说它在"泛化解析错误"下也会通过，没有把"拒绝 `Ok(vec![])`"这个语义钉死。
   建议改法：把断言加严到 `error.contains("no solid")`（空字节分支可同时断言 `contains("empty STEP buffer")`）。本次不改不影响结论——T2.log §4 #13 与审查者的重跑都显示实际走的是 `len==0` 分支（错误文本是 "produced no solid"，不是 "could not be read"）。
2. **`tests/boolean_step.rs:91` 的 `error.contains('2')` 过松**：任意含字符 `2` 的文本都会过。建议改法：`error.contains("2 disjoint solids")`。与 `:87` 的 `contains("disjoint")` 合看后语义仍被实测数字兜住，故非阻塞。
3. **`docs/evidence/T2.log` §5 的括号说明不精确**：写"`R2_boolean.log` **不在本仓库**（`docs/evidence/plan_review/` 里没有该文件）"。实际上该文件存在于主树 `G:\newcad\docs\evidence\plan_review\R2_boolean.log`（3779 B，2026-12-03 23:26），只是被 `.gitignore` 里 `*.log` + `!docs/evidence/*.log`（只覆盖一层）挡在 git 之外；T2 worktree 里确实没有它。建议 Lead 若在意就改成"未入 git（.gitignore 的否定规则只覆盖 `docs/evidence/*.log`，不覆盖子目录）"。不影响任何结论；我读了该文件头 20 行，内容与契约 D3 一致（见下"我无法判断的"）。
4. **文件所有权提醒（不是 T2 的问题）**：`src/metrics.rs` 末尾现在有 T2 追加的 `#[cfg(test)] mod`，而 plan 给 **T2m** 的写域是"`src/metrics.rs` 的元数据辅助部分"。Lead 派 T2m 前应让它基于当前 master 开工，否则同一文件两头改会冲突。
5. **`src/lib.rs:177` 的注释 `// ---- Pending: T2 (boolean + STEP IO) ----` 已过期**（T2 已实现）。这是 T1 留下的文字，T2 的 lib.rs 授权只有 `with_two_solids`（+13/−0），无权改；属整洁性提醒，留给 T5/T10b1 顺手清。同理 `lib.rs:179-185` 的形参名仍是 `_base_handle`/`_tool_handle`（T1 写法），仅为观感。

---

## 我无法判断的

1. **TDD 红灯是否真跑过，不能 100% 复现**：要独立复现 T2.log §2.1/§2.2 的红灯必须把 `boolean.rs`/`io.rs` 回退成 T1 stub（属改产品代码，本次纪律禁止）。旁证：stub 错误文本是 `T2: not implemented yet`，它既不含 `"disjoint"`、也不含 `"duplicate"`/`"no solid"`，所以那三条负向断言在 stub 下**必然失败**；`read_step` 两测试的 `!contains("not implemented")` 在 stub 下也必然失败。红灯的**逻辑必然性**成立，但原始输出本身我只能采信 log。
2. **`build()` 的对照行为我没有重测**（T2 实现刻意不调用 `build()`，我也没必要改代码去测）。旁证：主树未跟踪的 `R2_boolean.log` 头 20 行写着 `union [1,0,2,0] disjoint build() -> Err NotOne(2)` / `build_vec() -> Ok len=2 volumes=[1000.0, 1000.0]`，与契约 D3 表格一致。也就是说 T2.log §5 那条"诚实补充"的**实质结论**（未重测、且不冲突）成立，只有"文件不在仓库"的措辞不精确（见问题 3）。
3. **`read_step` 多实体/空实体行为是 OCCT 8.0.1 rev4 这台机器的实测**，换 OCCT 版本/换 cadrum 行为可能变（`Ok(vec![])` 是 cadrum 当前实现的特征）。这属于契约 D11 的已知前提，不是 T2 的缺陷。
4. **解析内核 `read_step` 的 `volume>0 && faces 非空` 防线仍无测试**（`crates/aether-kernel/src/tessellator.rs`，T1 写域）。T2.log §7.7 主动更正了 T1.log 的错误归属：T2 的往返是 OCCT→OCCT，**完全不触碰解析内核**，所以那条防线只能由 T5 的 #20 路由测试或 T6 的桥测试覆盖。**这是真实的残余覆盖缺口，但不属于 T2 写域、也不在 T2 brief 内**，需要 Lead 在 T5/T6 复核时点名。
5. **`is_watertight` 的假阳性方向**（拓扑闭合但几何自交 → `sew` 报 `true`）T2 没有构造自交实体，契约已声明该方向会错；T2.log §7.8 自述未覆盖。我同意这是本阶段范围外。
6. **§8 第 1 条的流程项**：`git worktree list` 里 `.worktrees/t2` 仍在（`d218e4c [task/t2]`）。这是 Lead 合并后移除 worktree 的动作，属流程状态，不是被审提交的问题。
7. **共享 target 目录的长期风险**：本次我强制重编后确认零污染，但我无法排除"我跑门禁期间另一个 agent 同时在编译 `aether-kernel-occt`"这种时序竞态；我能保证的是**我这次日志里的产物编译路径全是 `.worktrees/t2`**、且行为与 T2 源码一致（19 个测试、错误文本、实测数字全对得上）。建议 Lead 在 T11 最终门禁时按 T2.log §7.3 的规避法（或清空 worktree 后在主树复跑一遍）再确认一次。

---

## 给 Lead 的最后一段话

**PASS。** 最关键的一条理由：**`boolean_op` 真的只用 `build_vec()`、真的不取第一个**——`boolean.rs:87-101` 对 `len` 做 `1 / 0 / n` 三分支，`0` 出 `"boolean produced no solid …"`、`n` 出 `"boolean produced {n} disjoint solids …"`，唯一取元素的分支有 `len==1` 前置；而且 `OcctKernel` 的重复实体那层是**检测后报错**（`boolean.rs:74-80` 返回 `Err("duplicate solids …")`），**不是**契约 D3.3 明令禁止的"静默去重返回 base"——`is_duplicate_geometry` 只在 `build_vec()` 已经 `Err` 之后给失败贴标签，成功路径根本不经过它，所以不可能把合法运算误判为重复，也不可能把重复体当成功返回。`read_step` 的空 `Vec`/多实体两条拒绝、STEP 往返 `<1e-12`（实测 2.94e-16）、STEP 文本 `MANIFOLD_SOLID_BREP` 且无 `FACETED_BREP`、x=110 外切 400000@1e-9、开顶 49792/true、封闭双壳 64384/false 且"假阴性"写进 `metrics.rs` 文档并被 `include_str!` 测试固定——全部由我在**强制重编、确认只链接 `.worktrees/t2` 产物**之后独立复现：`cargo test -j 1 -p aether-kernel-occt` = **19 passed / 0 failed / 0 ignored**，`cargo test -j 1 --workspace` = **197 passed / 0 failed（178 既有 + 19 新增）/ 39 个目标全 ok**，fmt 与 clippy 均 exit 0。`docs/evidence/T2.log` 在 commit 里，含红灯原始输出与 18988 / 2.939239e-16 两个关键实测，且诚实缺口（write_step 空 buffer、read_step 退化体"实现了但无测试"）确在 §7.6 记录。非阻塞观察 5 条见上（最值得顺手做的是把 `read_step` 无实体测试的 `!contains("not implemented")` 加严成 `contains("no solid")`），可留到 T5/T6 或不在本阶段处理；另请把"解析内核 read_step 防线仍无测试"记进 T5/T6 的复核清单。
