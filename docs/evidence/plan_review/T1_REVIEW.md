## 结论：PASS

**审查对象**：worktree `G:\newcad\.worktrees\t1`（分支 `task/t1`），提交 **`ff9feaf`**（父提交 `e4c6c2e`；`git log -1` = `ff9feaf`，`git status --porcelain` 为空）。
**审查时间**：2026-12-04 23:19–23:4x（Asia/Shanghai）。
**审查者立场**：未参与 T1 实现；下面所有门禁均由审查者在本机**独立重跑**（未采信实现者贴图），惯量语义另用自建探针 crate 独立验证，未改动任何产品代码。

---

## 复现结果（命令 + 真实输出片段）

### 0. 写域核对（`git show --stat ff9feaf`）

17 个文件，逐一对照 T1 写域：

| 文件 | 在 T1 写域内？ |
|---|---|
| `Cargo.toml`（根，+1 行 workspace member） | ✅ |
| `crates/aether-contracts/src/lib.rs`（+88） | ✅ |
| `crates/aether-kernel-occt/**`（Cargo.toml、8 个模块、2 个 tests、+1017） | ✅ |
| `crates/aether-kernel/src/tessellator.rs`（+69/−2，删除的 2 行只是 import 重排） | ✅ |
| `docs/evidence/T1.log`（+329） | ✅ |
| `Cargo.lock`（+610/−1） | 额外提交；按指示单独审计（见下） |

**`crates/aether-kernel/src/lib.rs` 未改**（写域允许但不强制），不越界。
**无越界文件**：没有改任何既有测试文件、没有改 `step_parser.rs`/`step_io.rs`/`brep.rs`。

`Cargo.lock` 是否夹带无关升级——用脚本对比父提交与本次的 `(name, version)` 包集合：

```
removed packages: 0
added   packages: 67      # aether-kernel-occt + cadrum 依赖树（cxx/cc/cmake/tar/lzma-rust2/minreq/
                          # tiny-skia/walkdir/ring/rustls/windows-sys 0.52 等）
```

- **removed = 0** ⇒ 没有任何既有包被升级/降级/删除。
- 全 diff 中唯一的依赖边改动是 `wgpu` 依赖列表里的 `"windows-sys"` → `"windows-sys 0.61.2"`——这是新增 `windows-sys 0.52.0` 后 cargo 对同名多版本依赖的**消歧写法**，不是版本升级。
- lock 里 `aether-kernel-occt` 的依赖恰为 `aether-contracts` + `cadrum`，与 `Cargo.toml` 一致。
→ **结论：lock 变化全部由新增 workspace member 引起，无夹带。符合任务说明里"额外提交 Cargo.lock 合理"的例外。**

### 1. 主门禁（审查者自己跑，命令与真实输出）

环境前缀按要求逐条 export（`PATH`/`TMP`/`TEMP`/`OCCT_ROOT`/`CARGO_TARGET_DIR`），`cd /g/newcad/.worktrees/t1`：

```
$ cargo fmt --all -- --check
FMT_EXIT=0
```

```
$ cargo clippy -j 2 -p aether-kernel-occt -p aether-contracts -p aether-kernel --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.32s
CLIPPY_EXIT=0
```
（workspace 全日志无 `warning:`/`error[`/`FAILED` 行。）

```
$ cargo test -j 1 -p aether-kernel-occt
Running unittests src\lib.rs ...  test result: ok. 0 passed
Running tests\primitives.rs ...   test result: ok. 3 passed; 0 failed; 0 ignored
Running tests\send_sync.rs ...    test result: ok. 2 passed; 0 failed; 0 ignored
Doc-tests ...                     test result: ok. 0 passed
OCCT_TEST_EXIT=0                  # 3 + 2 = 5 passed ✔
```

```
$ cargo test -j 1 --workspace
（37 个 "test result:" 行，逐行求和）
passed = 183, failed = 0, ignored = 0
WORKSPACE_TEST_EXIT=0
```

### 2. "既有 178 仍全绿"——按**测试名**核对，不按总数

不能只靠 `183 − 5 = 178`，所以做了名字集合对比：

- 基线：`docs/evidence/plan_review/R6_workspace_test.log`（T0/R6 基线）——**178 个 `test ... ok` 名字**、16 个 target、`0 failed`。
- 本次 workspace 日志：**183 个 `test ... ok` 名字**。
- 集合差：

```
current − baseline = ['box_volume_is_exact', 'cylinder_volume_is_exact',
                      'handle_table_survives_a_thread_boundary',
                      'occt_kernel_is_send_and_sync',
                      'rotated_cylinder_is_placed_correctly']      # 恰好 5 个新测试
baseline − current = []                                            # 没有任何既有测试消失/改名
```

- `ignored = 0`（没有 `#[ignore]`；`grep -rn "#\[ignore\]" crates/aether-kernel-occt/` = 无结果）。
- 新增源码里只有 2 处 `#[allow(dead_code)]`（`lib.rs:110/116` 的 `take`/`put_back`，注释写明留给 T3 的"锁内 remove → 解锁执行 → 锁内 insert"），不是放宽断言。
→ **既有 178 全绿这一条成立，且不依赖总数推断。**

### 3. 独立惯量探针（重点）

自建独立 crate `G:\newcad\target\review-probe-t1`（独立 `[workspace]`，只依赖 worktree 的路径 crate + `cadrum = "=0.9.2"`；不触碰产品代码），实跑输出（节选，均为真实输出）：

```
PASS OcctKernel: Send + Sync (compile-time)
PASS origin box volume_mm3: actual=3.999999999999999e5 expected=4.000000000000000e5 rel=2.910e-16
PASS origin box surface_area_mm2: actual=3.400000000000000e4 expected=3.400000000000000e4 rel=0.000e0
origin inertia matrix = [[1186666666.6666665, -799999999.9999998, -499999999.9999999],
                         [-799999999.9999998, 1666666666.6666665, -399999999.9999999],
                         [-499999999.9999999, -399999999.9999999, 2186666666.6666665]]
PASS origin Ixx/Iyy/Izz（与 m(b²+c²)/3 等解析值相对差 ≤2e-16）
PASS origin Ixy=-8.0e8, Ixz=-5.0e8, Iyz=-4.0e8（= −m·(a/2)·(b/2) 等解析值）
PASS symmetry: Ixy == Iyx
--- translate(+1000,0,0) ---
PASS translated centroid x/y/z = 1050 / 40 / 25
translated inertia matrix = [[1186666666.6666665, -16799999999.999996, -10499999999.999998],
                             [-16799999999.999996, 441666666666.66656, -399999999.9999999],
                             [-10499999999.999998, -399999999.9999999, 442186666666.66656]]
PASS translated Ixx (unchanged about world axes) actual=1.186666666666667e9 rel=0.000e0
PASS translated Iyy (world origin, parallel axis) actual=4.416666666666666e11 expected=4.416666666666667e11 rel=2.764e-16
PASS translated Izz actual=4.421866666666666e11 rel=2.761e-16
PASS translated Iyy vs brief literal 4.4166666667e11
PASS translated Iyy vs centroid-only 4.166666666666667e8：world-origin term present
```

这正是任务要求的判别量：**平移 +1000 后 `Iyy = 4.4166666667e11`（世界原点、含平行轴），而不是质心惯量 `1.6667e9` / `4.1667e8` 量级**。`Ixx` 不受 x 方向平移影响也保持 1.1866666667e9，进一步说明是相对世界原点积分而非"换了个原点"的假值。
（实现者 T1.log §4 里也贴了 `TRANSLATE(+1000x) inertia diag = [..., 4.416666666667e11, 4.421866666667e11]`，与我的实测一致——**平移盒他们测过**，不是只测原点盒；提交的 `tests/primitives.rs` 里则按 brief 只断言原点盒，平移对照留给 T3，符合分工。）

**列主序判断（只能读代码）**：`crates/aether-kernel-occt/src/metrics.rs:42-50` 用

```rust
let cols = m.to_cols_array_2d();        // glam: 第一维是列
*value = cols[col][row];                // 输出 rows[row][col]
```

即把"第 `col` 列的第 `row` 个元素"放进新矩阵的第 `row` 行第 `col` 列 = **正确的行主序 `[row][col]`**，没有把列当行。由于惯量张量对称，转置在数值上不可区分，所以这一条只能靠代码阅读下结论（我读了）。
另核对 cadrum 上游：`cadrum-0.9.2/src/ffi.cpp:685-708` 明确 `I_world = I_com + m(|d|² I − d⊗d)`、`props.Mass()` 即体积（密度 1）、`shape_center_of_mass` 用 `CentreOfMass`——**API 语义就是世界原点 + 单位密度**，实现是对 `Solid::inertia()` 的直接消费。

### 4. 其余"容易出错的点"逐条核对（代码级）

| 检查点 | 结论 | 证据 |
|---|---|---|
| `OcctKernel: Send + Sync` | ✅ | `lib.rs:50-53` 是 `Mutex<HashMap<u64, Solid>> + AtomicU64`；独立探针在**另一个 crate** 里 `assert_send_sync::<OcctKernel>()` 编译通过；`tests/send_sync.rs` 同断言实跑通过 |
| `&Solid/&Edge/&Face` 是否借出锁 | ✅ 没有 | `with_solid<T>(&self, f: impl FnOnce(&Solid) -> T)` 的 `T` 不携带闭包借用生命周期，引用不可能逃逸；全部调用点只有 3 处：`clone_solid`（返回 owned clone）、`metrics`（闭包返回 owned contract）、`mirror_solid` merge（`build_vec()` 在闭包内完成，返回 owned `Vec<Solid>`）。`topology::FaceIndex::from_solid(&Solid)` / `longest_top_edge_id(&Solid)` 是给 T4/T3 在锁内调用的纯函数，只返回 owned 数据 |
| 惯量是否真来自 `Solid::inertia()`、世界原点/单位密度 | ✅ | `metrics.rs:28` `Some(inertia_row_major(solid.inertia()))`；探针平移实验见 §3；cadrum ffi 源码佐证 |
| `DMat3` 列主序是否转置错 | ✅ 转置正确 | `metrics.rs:42-50`（只能读代码判断，见 §3） |
| `is_watertight` = `sew(iter_face(),1e-6).is_ok()`；文档写多壳假阴性 | ✅ | `metrics.rs:29` 实现；`metrics.rs:16-18` 模块文档、`aether-contracts/src/lib.rs:170-196` 结构体字段文档都写明"多壳（带内腔）→ false 假阴性，不是水密完整定义，真门禁是 STEP 往返（D6）" |
| `topology.rs` u64→u32：1 基 / 不截断 / 0 非法 | ✅ | `topology.rs:34-38` `u32::try_from(order.len()+1)` 溢出报错（不截断）；`:46-51` `index == 0 → None`；`:19-21` `order[i]` 拥有 id `i+1`；tests 未直接覆盖（brief 未要求），代码可判 |
| 解析内核 `solid_metrics.inertia` 恒 `None`、不许全零矩阵 | ✅ | `tessellator.rs:400` `inertia_world_origin_unit_density: None`；探针实测 `analytic inertia is None (not an all-zero matrix)` |
| 解析内核 `read_step` 防线 `volume<=0 || faces.is_empty()` | ✅ **且实测触发** | `tessellator.rs:426-447`；我用 cadrum 真写了一份 15,361 B 的 STEP 喂给解析内核，实跑输出：`read_step: the analytic parser produced an empty solid (volume_mm3=0, faces=0); refusing to report a successful import (contract D9 decision 3)`（T1.log §6.1 自述"该分支未在 T1 直接触发"，本次审查补上） |
| 有没有放宽/删除断言、`#[ignore]`、硬编码刚好通过的值 | ✅ 没有 | diff 里非 lock 文件的删除行只有 2 行 import（重排）；既有测试文件零改动；`#[ignore]` 无；新测试期望值全部由 `m(b²+c²)/3`、`2(ab+ac+bc)`、`πr²h` 等解析公式现算，没有"先跑一遍把返回值抄进断言"的痕迹 |
| `tests/primitives.rs` bbox 容差 ≤1e-5 | ✅ | `tests/primitives.rs:15` `BBOX_TOL_MM = 1e-5`；所有 bbox 断言走 `assert_bbox` 用它；实测 bbox 比真值每边大 1e-7（松盒），余量合理 |
| `create_cylinder` 的 `center` = 底面圆心（解析语义） | ✅ | `primitives.rs:29-34` 文档 + `:69-70` `Solid::cylinder(r, +Z*h)`→`rotate_from_z`→`translate(base)`；`tests/primitives.rs:106-131` 用 `[100,-5,-5]..[140,5,5]` 反证（若把 center 当几何中心会得 `[80,120]`），该测试通过；我的探针实测 bbox `[99.9999999,-5.0000001,-5.0000001]..[140.0000001,5.0000001,5.0000001]`；另核对解析内核 `brep.rs:1551-1574` 确实是 `base = center`、`top = base + z*height`，两后端一致 |
| `mirror_solid` / `translate_solid`（D16 #9/#10 必须真实现） | ✅ | `primitives.rs:97-149`；探针确认 base handle 保持可用、新 handle 有效；merge_union 对不相交几何返回 `Err`（不取第一个），与 D3 一致 |
| trait 6 个新方法都带默认 `Err`（不破坏既有实现） | ✅ | `aether-contracts/src/lib.rs:374/382/393/401/406/415` 全部 `Err("... not implemented")`；既有 trait 方法零改动（该文件 diff 88 行**全是新增、0 删除**）；workspace 183 全绿 |
| `Cargo.toml` 只加 member、`cadrum = "=0.9.2"` 精确 pin 且未开 `source` feature | ✅ | 根 `Cargo.toml` 只 +1 行；`crates/aether-kernel-occt/Cargo.toml:16` `cadrum = "=0.9.2"`，无 `features = ["source"]`；全程构建无 OCCT 下载（我的多次重新构建都秒级复用共享 target） |

### 5. `docs/evidence/T1.log` 核对

- **在 commit 里**：`git show ff9feaf:docs/evidence/T1.log` 可取到，+329 行。
- **含失败测试的原始输出**：§5.5 负向对照（故意把 `dz*2`、把 cylinder 的 `translate(base)` 改成 `translate(base − dir*h*0.5)`），贴了 3 个 FAILED 的 panic 原文与 `test result: FAILED. 0 passed; 3 failed`；断言失败的行号（`tests/primitives.rs:19:5`、`:27:9`）与当前测试文件对得上。我核对仓库无残留：`grep -rn "NEGATIVE-CONTROL" .` = 无结果，`git status` 干净，`tests/t1_probe.rs` 未提交。
- **含实测数字**：§4 有 volume/area/centroid/bbox/inertia 全矩阵、平移 +1000 的惯量、mirror 三种情形、stub 错误文本。这些数字与我的独立探针**逐项一致**（例：原点对角 `1.186666666667e9 / 1.666666666667e9 / 2.186666666667e9`；平移 `Iyy 4.416666666667e11`；盒体积 `3.99999999999999884e5`；旋转圆柱 bbox `[99.9999999,…]..[140.0000001,…]`）。
- **诚实清单**：§6 主动列出与 brief 的偏差（4 个"解析专属"方法用显式 D16 错误文本而非 `T<N>: not implemented yet`；Cargo.lock 必须提交；`inertia` 非对角为负；退化输入两后端不同；mirror 不相交返回 Err）——这些判断我复核后**都成立**，且 §6 的偏差不违反契约（4 个方法按 D16 #3/#4/#6/#7/#8 本就只归解析后端，写显式错误文本比"待办"更诚实）。

### 6. 非阻断的实测细节（供后续任务参考）

- 负向对照/断言活性：新测试的期望值全部解析式现算，且 `assert_rel_eq` 用 `relative < 1e-12`（体积）——不是"刚好通过"的硬编码。我没有改产品代码做二次注入，但读断言表达式即可判定其对错误尺寸/错误放置敏感（T1.log 的负向对照也佐证了同一行会 panic）。
- `OcctKernel` 句柄从 1 开始（`AtomicU64::new(1)`），与解析内核命名空间**故意独立**，符合 D10"只有 `AutoKernel` 能混"。

---

## 问题清单

**无阻断项，`CHANGES_REQUIRED` 不适用。** 以下 3 条是**非阻断**观察，不影响 T1 验收，留给 T2/T3/T4 参考：

1. **`topology.rs:125-151` 的 `longest_top_edge_id` 闭合段启发式对非周期曲线边会高估长度**（文件:125-151，具体 `:136-141`）：它对任何 `points.len() > 2` 的边都加一个"首尾点距离"作为闭合段。对整圆边是对的（补上周期边可能缺的闭合弧段），但对**非周期圆弧/样条边**，折线首尾距离会被重复计入，长度最多高估约一个弦长。影响面：该函数是 T3 的临时取边工具（`// TEMP-SELECTOR:`，T4.5 删除），只用于"挑最长边"，盒体边是 2 点直线不受影响；T3 若在曲面上用它选边需注意。建议（非现在改）：用"首尾点距离 ≪ 折线长"判定疑似闭合再加，或直接按 `Edge` 端点比较。
2. **`create_cylinder` 零轴向量的回退阈值与解析内核差 4 个数量级**：`primitives.rs:61` 用 `raw_axis.length() <= 1e-12` 回退 `+Z`，解析内核 `brep.rs:1553` 用 `norm_squared() > 1e-16`（即 length ≤1e-8 回退）。仅对"长度介于 1e-12 与 1e-8 之间"的病态轴向量有语义差（OCCT 侧会归一化一个近乎随机的微小方向，解析侧回退 +Z）。属退化输入，D16 未规定；T1.log §6.5 已声明"仅在非法输入上两后端不同"，但这一条不在其列举里，建议 T5 写桥/路由测试时避开或由 Lead 判是否要统一阈值。
3. **`create_box` 不拒绝负尺寸，两个后端在非法输入上体积符号不同**（探针实测）：`create_box(-10,10,10)` 两后端都返回 Ok 且几何都是 `[-10,0]×[0,10]×[0,10]`，但解析侧 `volume_mm3 = -1000`（有符号）、OCCT 侧 `+1000`；`create_box(0,10,10)` 解析侧 Ok（体积 0、2 面）而 OCCT 侧 Err。因 D16 #1 是"解析主后端、仅解析 Err 才回退"，正常路径不会触发该差异；仅提醒后续若有"批量校验/两后端对拍"测试，负尺寸盒会被判为不一致。

---

## 我无法判断的

1. **T1.log §1 的"冷构建 2m02s"无法独立复现**：复现它需要清空/分离共享 target 里的 `cadrum` 编译产物（`cargo clean -p cadrum` 会影响其他并发任务），我没有做。能确认的只有：`OCCT_ROOT` 在我的多次构建里生效（构建秒级完成、全程无 OCCT 下载/解包），配方与 D13 一致；但"2 分 02 秒"这个数字本身未验。
2. **T1.log §5.5 负向对照的失败转录无法证明不是手写**：我只验证了回滚干净（无 `NEGATIVE-CONTROL` 残留、`git status` 干净、probe 文件未提交）且转录里引用的 panic 行号与当前测试文件一致；没有自己再注入一次错误（纪律要求不改产品代码）。不过该测试的断言表达式是解析公式 + 1e-12 相对容差，逻辑上足以对错误尺寸失败。
3. **`StepPart21Writer::new(true)` 产出的 AP242 是否能被外部 CAD 正确读回**：属 T6 的导出往返门，不在 T1 范围；我只验证了"解析 `write_step` → 解析 `read_step`"在本仓内能往返（体积相对差 1.5e-16）。
4. **`inertia` 非对角符号约定对下游 T3 断言的影响**：实测为 `Ixy = −8e8`（= −∫xy dm，标准惯量张量符号），对称且与解析式一致；但契约 D5 没有写死符号约定，T3 写惯量断言时只能像 T1.log §6.4 建议的那样断言对角（或按此符号），这属于 T3 的合同细化，我无法替其决定。
