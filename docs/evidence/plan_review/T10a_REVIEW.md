# T10a 独立审查（crate 内 feature gate：`cadrum` 改为 optional）

## 结论：PASS

**审查对象**：worktree `G:\newcad\.worktrees\t10a`（分支 `task/t10a`），提交 **`783f3ac`**（`feat(kernel-occt): make cadrum optional behind the occt feature`，父提交 `2350272`）；已合入 master 的 merge commit **`58f9087`**（merge parents = `d22f90f 783f3ac`）。`git status --porcelain` 为空，`git diff HEAD -- crates/aether-kernel-occt docs/evidence/T10a.log` 为空 → 本次全部门禁跑的就是被审 commit 本身。
**审查时间**：2026-12-05 00:07–00:28（Asia/Shanghai）。
**审查者立场**：未参与 T10a 实现。以下所有数字均由审查者在**私有 target 目录**上独立重跑得到，未采信实现者日志里的任何数字（只把实现者的数字当作"待核对声明"）。
**测量环境**（与实现者不同，刻意隔离）：

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"                       # Rust 1.99.0 (b940084d7 2026-09-28)
export TMP='G:\newcad\target\tmp'; export TEMP='G:\newcad\target\tmp'
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target/t10a-review-private        # ★ 私有 target，首次完全冷构建
cd /g/newcad/.worktrees/t10a
# 所有 cargo 均 -j 1
```

---

## 复现结果（命令 + 真实输出片段 + 用的 target 目录）

> **target 目录**：全部结果来自 `G:/newcad/target/t10a-review-private`（私有、冷启动；未使用实现者的 `G:/newcad/target`，也未与其它 worktree 共享）。首次 `cargo test -p aether-kernel-occt` 在该目录冷编 2m10s 即为证。

### 0. 写域核对（`git show --stat 783f3ac` / `--numstat`）

```text
crates/aether-kernel-occt/Cargo.toml |  17 +-      numstat: 13  4
crates/aether-kernel-occt/src/lib.rs | 225 +-       numstat: 224 1
docs/evidence/T10a.log               | 360 +       numstat: 360 0
3 files changed, 597 insertions(+), 5 deletions(-)
```

- 与 T10a 写域 `crates/aether-kernel-occt/{Cargo.toml,src/lib.rs}` + `docs/evidence/T10a.log` **逐字一致，零越界**。
- 根 `Cargo.toml`、`Cargo.lock`、其它 crate、契约 `T15.0b_contract.md`、plan/handover **均未改动**（同一 commit 的 name-only 列表只有上述 3 个文件）。
- `lib.rs` 的**唯一删除行**是模块级文档的一行（`//! solid instance lives. [topology::FaceIndex] ...` → 去掉 intra-doc 链接，避免关 feature 时 rustdoc 断链）；**没有删除任何代码/测试/断言**。

### 1. 依赖声明（Cargo.toml:19-25）

```text
19:[features]
20:default = ["occt"]
21:occt = ["dep:cadrum"]
25:cadrum = { version = "=0.9.2", optional = true }
```

`cargo metadata --no-deps` 解析结果（独立解析，不看源码）：

```json
"features": {"default": ["occt"], "occt": ["dep:cadrum"]}
cadrum dep: {"optional": true, "req": "=0.9.2", "uses_default_features": true, "features": [], "kind": null}
```

→ `cadrum` 确为 `optional = true`；`default=["occt"]`、`occt=["dep:cadrum"]` 与 T10a brief 逐字一致。

### 2. 契约 D13.4：**没有**启用 cadrum 的 `source` feature

```text
$ cargo tree -e features -p aether-kernel-occt | grep -i source
（无输出）
$ grep -ci source /tmp/t10a_tree_features.txt
0
$ grep -n "cadrum feature" /tmp/t10a_tree_features.txt
56:└── cadrum feature "default"
417:    └── cadrum feature "png"
```

cadrum 0.9.2 注册表原件（`~/.cargo/registry/.../cadrum-0.9.2/Cargo.toml`）：

```toml
[features]
default = ["png"]
png = ["dep:tiny-skia"]
pure = []
source = ["dep:cmake", "dep:flate2"]
```

→ 实际生效的 cadrum feature 只有 `default`（= `png`），**`source` 未启用**。

**易踩的假阳性（已排除）**：`cargo tree` 里确实能看到 `cmake v0.1.58` / `flate2 v1.1.11`，但前者来自 cadrum **非 optional 的 build-dep** `minreq → rustls → aws-lc-sys`，后者来自 `png → flate2`；它们不是 cadrum 自身的 optional build-deps。判断 `source` 是否启用的正确判据是 `-e features` 的 feature 边（=0）与 metadata 的 `features: []`，不是 `grep cmake`。本项判 **合规**。

### 3. 空壳形态（`--no-default-features`）

#### 3.1 构建（私有 target 冷启动）

```text
   Compiling serde_derive v1.0.229
   ...
   Compiling aether-contracts v0.1.0 (G:\newcad\.worktrees\t10a\crates\aether-contracts)
   Compiling aether-kernel-occt v0.1.0 (G:\newcad\.worktrees\t10a\crates\aether-kernel-occt)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.58s
RC=0
```

（第二次同命令为增量 `Finished ... in 0.07s`，`RC=0`。构建输出 0 条 `warning`。）

#### 3.2 不链接 cadrum

```text
$ cargo tree -p aether-kernel-occt --no-default-features
aether-kernel-occt v0.1.0 (...)
└── aether-contracts v0.1.0 (...)
    ├── serde ...
    └── serde_json ...
$ test "$(cargo tree -p aether-kernel-occt --no-default-features | grep -c cadrum || true)" -eq 0 && echo NO_CADRUM_OK
NO_CADRUM_OK          # 计数 0；写了 || true，未假失败

$ cargo tree -p aether-kernel-occt | grep -c "cadrum"        # 默认形态
1
```

#### 3.3 空壳 `OcctKernel` 仍 `Send + Sync`

- 空壳定义 `lib.rs:97-100`：`pub struct OcctKernel { _marker: PhantomData<()> }`（无任何 cadrum 类型）。
- 决定性证据：`cargo test -j 1 -p aether-kernel-occt --no-default-features --no-run` → **RC=0**，5 个测试二进制全部编译成功，其中 `tests\send_sync.rs` 含
  `assert_send_sync::<aether_kernel_occt::OcctKernel>()`，且 `impl GeometryKernelTrait` 的超 trait 就是 `Send + Sync`（`aether-contracts/src/lib.rs:269`）。两条独立约束同时编译通过 → 空壳 `OcctKernel: Send + Sync` 成立。

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.59s
  Executable unittests src\lib.rs (...)
  Executable tests\boolean_step.rs (...)
  Executable tests\primitives.rs (...)
  Executable tests\send_sync.rs (...)
  Executable tests\watertight.rs (...)
RC=0
```

#### 3.4 `impl GeometryKernelTrait`：20/20 全部显式 `Err`，**三个默认 `Ok(base)` 的静默 no-op 被逐个覆写**

用脚本对 trait 方法名与空壳 impl 方法名做集合比对（不做人工目测）：

```text
trait methods: 20
apply_chamfer apply_fillet apply_shell boolean_op create_box create_cylinder edge_metadata
export_snapshot extrude_polygon face_metadata loft_sections mirror_solid query_selector read_step
revolve_profile solid_mesh solid_metrics sweep_profile translate_solid write_step
shell methods: 20   （集合完全相同）
diff → 空（输出 ALL_20_TRAIT_METHODS_OVERRIDDEN）
```

空壳 impl 块（`lib.rs:387-533`）内：

```text
$ grep -c "Err(BUILT_WITHOUT_OCCT.into())"   （从 387 行起）
20
$ grep -n "Ok("                                （从 387 行起）
NO_OK_IN_SHELL
```

即 **20 个方法体全部是无分支的单行 `Err(BUILT_WITHOUT_OCCT.into())`**（`BUILT_WITHOUT_OCCT = "built without occt feature"`，`lib.rs:385`），不存在任何继承 trait 默认实现的路径。重点三条（trait 默认实现会返回 `Ok(base_handle)`，见 `aether-contracts/src/lib.rs` 的 `apply_chamfer` / `mirror_solid` / `translate_solid`）在空壳里的位置：

- `lib.rs:436 fn apply_chamfer` → `Err(...)`
- `lib.rs:470 fn mirror_solid` → `Err(...)`
- `lib.rs:481 fn translate_solid` → `Err(...)`

→ **静默 no-op 漏洞不存在**。

#### 3.5 没有靠 `#[allow(dead_code)]` 掩盖

`git show 783f3ac -- lib.rs | grep "allow(dead_code)"` 只命中注释行 `+// The shell needs no #[allow(dead_code)]...`；`take` / `put_back` 上原有的两处 `#[allow(dead_code)]` 是 T1 遗留、位于 **仅在 feature 开时编译** 的 `impl OcctKernel` 内（`lib.rs:108-181`），本次既未新增也未删除。空壳形态构建 0 warning。

### 4. 默认形态回归（与改动前行为完全一致）

```text
$ cargo test -j 1 -p aether-kernel-occt
    Finished `test` profile ... in 2m 10s      # 私有 target 冷编（OCCT/cadrum 首次编译）
running 3 tests  -> test result: ok. 3 passed; 0 failed   (lib: metrics×2 + io×1)
running 9 tests  -> test result: ok. 9 passed; 0 failed   (tests/boolean_step.rs)
running 3 tests  -> test result: ok. 3 passed; 0 failed   (tests/primitives.rs)
running 2 tests  -> test result: ok. 2 passed; 0 failed   (tests/send_sync.rs)
running 2 tests  -> test result: ok. 2 passed; 0 failed   (tests/watertight.rs)
Doc-tests        -> 0 passed
RC=0      （3+9+3+2+2 = 19 passed / 0 failed；0 条 warning）
```

19 个测试名逐项列出（全部 `... ok`，无 ignored/无 filtered）：
`metrics::watertight_shell_cases::an_open_top_shell_is_watertight` / `a_sealed_shell_reports_a_false_negative` /
`io::read_step_multi_solid::a_payload_with_two_solids_is_refused` /
`duplicate_solid_union_is_an_error_not_a_panic` / `disjoint_union_is_reported_not_silently_truncated` /
`read_step_refuses_a_payload_with_no_solid` / `subtract_that_consumes_everything_is_an_error` /
`externally_tangent_tool_leaves_volume_exactly` / `intersect_gives_300` / `subtract_gives_700` / `union_gives_1700` /
`step_roundtrip_preserves_volume` / `rotated_cylinder_is_placed_correctly` / `cylinder_volume_is_exact` /
`box_volume_is_exact` / `occt_kernel_is_send_and_sync` / `handle_table_survives_a_thread_boundary` /
`the_watertight_proxy_documents_its_false_negative` / `a_closed_box_is_watertight`。

"逐项一致"的结构性保证：`git diff --stat 2350272 783f3ac` 只有 3 个文件，**没有任何测试文件被改**；默认形态下 `occt` 恒为开（`default=["occt"]`），代码路径与改动前等价（改动只有 cfg 属性 + 新增空壳 + 一行 doc 链接改写）。

### 5. workspace 门禁：197 = 既有 178 + T10a crate 19

```text
$ cargo test -j 1 --workspace
RC=0
test result 行: 39 个，全部 "ok"
grep "^test result" | 汇总: passed=197 failed=0
grep -v "^test result: ok" → NO_NON_OK_LINES（无 error / 无 FAILED / 无 ignored 增量）
```

`aether-kernel-occt` 的 5 个测试二进制在 workspace 运行中单独求和：`3 + 9 + 3 + 2 + 2 = 19`；故 **既有测试 = 197 − 19 = 178，全绿**。

### 6. rlib 大小对比（"不链接 cadrum"的独立旁证）

同一私有 target 下两种形态的产物：

| 形态 | 文件名 | 大小 |
|---|---|---|
| `--no-default-features`（空壳） | `libaether_kernel_occt-343bafebb1d6c65b.rlib` | **123,346 B**（≈120 KiB） |
| 默认（`occt` 开） | `libaether_kernel_occt-c18a1f1d1af4c29f.rlib` | **4,187,574 B**（≈3.99 MiB） |

- 比值 ≈ **34×**，与实现者报的 123,326 B / 4,185,774 B 落在同一量级（差异 <0.05%，属构建环境/元数据差异）；**两个 artifact hash（`343bafeb…` / `c18a1f1d…`）与实现者日志完全相同**，交叉印证。
- 空壳 rlib 的 `strings` 中 `cadrum` / `TopoDS` / `BRep` 均为 0 命中；结合 `cargo tree` 计数 0 + 该 rlib 可脱离 cadrum 被外部 `rustc --extern` 链接（实现者 §4.1 的做法；我以 `--no-run` 编译测试目标达到同等证明力）→ **确实不链接 cadrum**。

### 7. 两个 `#[cfg]` 定义的互斥性与完备性

```text
lib.rs:82   #[cfg(feature = "occt")]          → 82-88 pub struct OcctKernel { solids, next_id }
lib.rs:97   #[cfg(not(feature = "occt"))]     → 97-100 pub struct OcctKernel { _marker }
lib.rs:108  #[cfg(feature = "occt")] impl OcctKernel
lib.rs:183  #[cfg(not(feature = "occt"))] impl OcctKernel
lib.rs:198  #[cfg(feature = "occt")] impl GeometryKernelTrait
lib.rs:387  #[cfg(not(feature = "occt"))] impl GeometryKernelTrait
impl Default for OcctKernel（无条件）→ 调用两种形态都提供的 new()
```

`feature = "occt"` 与 `not(feature = "occt")` 是**严格互补**的谓词，特征状态只有开/关两种 → 任一时刻**恰好存在一个 struct、一个固有 impl、一个 trait impl**，不可能"两个都在"或"两个都不在"；两种形态均已实际编译验证（§3.1、§4）。`impl Default` 在两个形态下都调用本地 `new()`，无悬空。

### 8. 证据日志（`docs/evidence/T10a.log`）

- 在 commit 里：`git show --stat` 显示 360 行新增；`git show 783f3ac:docs/evidence/T10a.log` 与 merge `58f9087` 及 master HEAD 的文件**逐字节相同**。
- 含原始输出：§0 基线（19 测试）、§2.1/2.2/2.3/2.4/2.5/2.6 各门禁的原始 `cargo` 输出、§3 rlib 大小/耗时、§4.1 20 方法探针输出、§4.3 fmt/clippy、§5 诚实项、§6 结论。
- **没有把 crate 级 `default=["occt"]` 与契约 D14 的产品默认关闭混淆**：§5.6 明确写"crate 自己的 default 只为让现有消费者无感；workspace 级 opt-in 由 T10b1 把 `aether-kernel-occt` 改成 optional 并加 `aether-kernel/occt` feature 完成"；`Cargo.toml:10-14` 注释也写"on by default **for this crate**"。本任务没有改根 `Cargo.toml`/其它 crate（§0 已证）。
- 交叉核对：日志 §2.6 的 "39 binaries / 197 passed" 与我独立跑出的 `39 / 197 / 178` 一致；§3 的 rlib hash 与我的产物 hash 一致。

### 9. 附带检查

```text
$ cargo fmt --all -- --check
FMT_RC=0
```

- 默认形态编译 0 warning、空壳形态编译 0 warning（`grep -c "^warning"` = 0/0）。
- 未放宽任何断言：没有改测试文件；`Cargo.toml` 只动 feature 声明；`lib.rs` 只有 cfg 属性与新增空壳。

---

## 问题清单

**PASS：无阻塞问题，无需改动。** 以下 4 条为非阻塞观察，供 Lead / T10b1 / T10b2 参考：

1. **（证据日志措辞，非代码问题）** `docs/evidence/T10a.log` §0 写 "src/lib.rs 单测…来自 metrics.rs 的内联单测"，并把 "T2 的 14" 归为 "metrics.rs 内联单测 3"。实际 3 个 lib 单测 = `metrics::watertight_shell_cases` 2 个 + `io::read_step_multi_solid` 1 个（`io.rs:80`）。**计数 3 是对的**，仅模块归属表述不精确；建议以后证据日志写全名，避免"3 个都来自 metrics"的误导。
2. **（可复现性建议）** `T10a.log` §4.1 的 20 方法探针源码在仓库外（`C:\Users\zsfzr\AppData\Local\Temp\t10a_shell_probe.rs`），**无法从 commit 复现**。本次审查用静态核对（20/20 方法体均为无分支 `Err`）+ `--no-default-features --no-run` 编译（含 `assert_send_sync::<OcctKernel>()`）达到同等强度，结论不受影响；建议今后把这类探针落成仓库内 `#[cfg(not(feature="occt"))]` 单测或 `docs/evidence/` 下的脚本。
3. **（跨任务残余风险，不属于 T10a 写域）** `crates/aether-kernel-occt/tests/*` 未加 `#[cfg(feature = "occt")]` 守护，因此 `cargo test -p aether-kernel-occt --no-default-features`（以及 workspace 级同参数）会**编译通过但运行期失败**（空壳按设计全部 Err）。T10a brief 只要求 `cargo build`，且测试目录不在 T10a 写域，D14.3 也允许"单独跑 `--features occt` 的 CI job"；建议 T10b2 在 CI 里明确用 `--features occt` 或给测试文件补 cfg 守护。
4. **（注释措辞，非缺陷）** `Cargo.toml:10-14` 注释 "every current consumer builds with it"：当前仓库里**还没有**任何 crate 依赖 `aether-kernel-occt`（只有 workspace 成员身份；消费者由 T10b1 引入）。该句在"未来消费者"意义上成立，但字面上略超前；且 T10b1 brief 已明确要求每级依赖写 `default-features = false` + `features = ["occt"]`，所以不会造成产品默认误开 OCCT。

---

## 我无法判断的

1. **实现者声称的 clippy 命令是否真的按日志参数跑过**：日志 §4.3 只给了 `CLIPPY_DEFAULT_RC=0 / CLIPPY_NOFEAT_RC=0` 的摘要行，没有贴原始 clippy 输出；我独立复现的是"两种形态编译 0 warning" + `cargo fmt --check` RC=0，未重跑 clippy。若 Lead 要求"双形态 clippy -D warnings"逐字可复现，需要实现者补原始输出。
2. **`197 = 178 + 19` 的"178"是算术与结构推断，不是我重跑旧基线得到**：我证明的是（a）commit 未改任何测试文件（`git diff --stat 2350272 783f3ac` 只有 3 个产品/文档文件），（b）workspace 39 个二进制共 197 passed / 0 failed，（c）kernel-occt 5 个二进制合计 19。由此既有 178 必然全绿；我没有在父提交 `2350272` 上单独重跑一遍 178 做逐项 diff（那需要另一套 target 与 ~5 分钟）。
3. **T10b1 的传播是否正确**：`crate 级 default=["occt"]` 要求 T10b1 在把本 crate 变成 `aether-kernel` 的 optional 依赖时必须写 `default-features = false`，否则产品路径会静默带上 OCCT。T10b1 brief 已写明这一点，但实际执行不在 T10a 范围内，我无法从本 commit 判断。
4. **其它 worktree 是否也在改同一个 crate**：本次只用私有 target 验证了 `task/t10a` 的 commit；共享 target 下的"互相覆盖"风险按提示词已用私有 target 规避，但我没有审计其它 worktree 的同时期改动（不在审查范围）。
5. **OCCT 预编译目录的内容完整性**：我使用了预置的 `occt-prebuilt/occt-8_0_1_rev4-...`，默认形态冷编 2m10s 成功即说明它可用；我没有逐文件校验该目录与官方 37 MiB 资产的一致性（契约 D13 已在 T1 审过）。

---

**给 Lead 的结论：PASS。**

最关键的一条理由：**空壳形态的静默 no-op 漏洞已被真正堵死**——`GeometryKernelTrait` 的 20 个方法在 `--no-default-features` 下被**逐一显式覆写为无分支的 `Err("built without occt feature")`**（集合比对 20/20，块内 `Ok(` 出现 0 次），其中包括 trait 会默认 `Ok(base_handle)` 的 `apply_chamfer` / `mirror_solid` / `translate_solid`（`lib.rs:436/470/481`）；配合私有 target 独立复现的 `cargo build --no-default-features` RC=0、`cargo tree` 中 cadrum 计数 0/`NO_CADRUM_OK`、空壳 rlib 123,346 B vs 默认 4,187,574 B（≈34×，artifact hash 与实现者一致），以及默认形态 19/19、workspace 197/197（既有 178）、写域零越界、无新增 `#[allow(dead_code)]`、无测试/断言改动——T10a 的声明全部成立，可以放行。
