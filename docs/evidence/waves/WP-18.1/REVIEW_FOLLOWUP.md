# WP-18.1 · 增量复审（第二轮，独立无记忆）

> 复审对象：`8b23955` `test(occt): WP-18.1 review round — singular-point witness + count correction`
> 基线：`476a453`（第一轮通过后的实现提交）｜分支 `task/wp-18-1`｜工作树 `G:/newcad/.worktrees/wp-18-1`
> 复审人：独立审查代理（未参与实现、未参与第一轮），只认代码 / `git diff` / 本机实测输出。
> 环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-1`，`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`（实测 `OCC_VERSION_COMPLETE "8.0.1"`），`RUST_TEST_THREADS=1`，`cargo -j 1`（clippy `-j 2`）。全部命令先落文件再读；本机无 `tee`。

---

## 0. 结论

**有条件可信 —— 1 条阻塞项。**

- 范围、计数、`Cargo.lock`、未删测试、现场复跑（109/0/0）、新用例的**真实性**，全部实测通过；新用例的每一条断言都经**破坏性实测**证明可区分，不是装饰。
- **阻塞**：§5 `not_covered #8` 的理由**不成立**。实现方称「法向有、曲率无」的 `NaN` 分支在 OCCT 8 下不可达 —— 本机实测在**它自己那个锥顶用例的同一个面**上、用普通 `double` 参数即可达（`v = v_max − 1e-7 … v_max − 1 ulp` 共约 9 个数量级的带宽，返回 `Ok` 且 `max/min/H/K` 全为 `NaN`、`point_continuity = G1`）。该分支因此在仓内**可测**，却被记为「不可达、不测」。这不是造假数字，但是**错误的诚实记录**，且正好落在本轮唯一要收口的诚实性主张上。

放行条件见 §7（约 8 行断言即可关闭，代价很低）。

---

## 1. 范围（必核项 1）

```
$ git log --oneline master..HEAD          # master 已合并，故用 476a453 基线
$ git log --format='%H %P %s' -5
8b239550d8c8… ace48774d0cc… test(occt): WP-18.1 review round — singular-point witness + count correction
ace48774d0cc… 476a4532f771… chore(board): merge WP-18.1 after master re-verification
476a4532f771… a6d5fb40d629… 1ff136dcbe54… feat(wp-18.1): cross-platform OCCT FFI build and …
```

```
$ git show --stat 8b23955
 crates/aether-kernel-occt/tests/analysis_bridge.rs | 82 ++++++++++++++++++++++
 docs/evidence/waves/WP-18.1/REPORT.md              | 29 +++++---
 docs/evidence/waves/WP-18.1/raw/clippy_occt.log    |  2 +-
 …/waves/WP-18.1/raw/test_aether_kernel_occt.log    |  9 ++--
 …/evidence/waves/WP-18.1/raw/test_wp_i8_gear.log   |  6 +--
 5 files changed, 110 insertions(+), 18 deletions(-)
```

- 被审提交 `8b23955`：**恰 1 个提交、恰 5 个文件**，全部落在白名单
  （`crates/aether-kernel-occt/**` 1 个、`docs/evidence/waves/WP-18.1/**` 4 个；**未**触碰 `crates/aether-kernel/**`，也**未**触碰 `Cargo.toml`）。
- **越界：无**。
- 披露：`476a453..HEAD` 之间还有 `ace4877`（`docs/evidence/waves/V3_BOARD.md` 1 行，Lead 侧 board 记账），不属于本轮实现提交。按「被审 = `8b23955`」口径为 1 提交 / 5 文件；按「`476a453..HEAD`」口径为 2 提交 / 6 文件，多出的那 1 行是 board 记账，不在白名单但也不在实现写域内。

## 2. 未删测试 / 未削用例（必核项 2）

```
$ git show 8b23955 | grep -E '^-' | grep -vE '^---' | grep -E '#\[test\]|assert'   # 输出为空
```

提交里全部 `-` 行都是文档/日志旧值（`107`→`108`、`10 passed`→`11 passed`、`Finished in 0.4Xs`），**没有**任何 `-#[test]`、**没有**任何 `-assert`。

`#[test]` 计数（逐文件比对 `476a453` 与 `HEAD`）：

```
CHANGED crates/aether-kernel-occt/tests/analysis_bridge.rs: 10 -> 11
tests/ #[test] 合计: 476a453=94   HEAD=95          （只在 analysis_bridge.rs +1）
src/lib.rs 单测: 14（未变）→ crate 合计 94+14=108 → 95+14=109
```

**只增不减，108 → 109。** 与实现方声称一致。

## 3. 计数订正（必核项 3）

`REPORT.md` 全文中 `107`/`108`/`109` 的**全部**出现处（`grep -nE '\b(107|108|109)\b'`）：

| 行 | 原文 | 判定 |
|---|---|---|
| 7 | `cargo test -p aether-kernel-occt` **109 passed 0 failed** | **相符**（实测 109） |
| 133 | 新二进制 **11 passed**；crate 合计 **109**；基线 98 / 19 | **相符**（实测 11、109、98/19） |
| 279 | 「既有 98 条用例全部仍绿（现共 **108**：98 既有 + 10 新增 FFI 用例）」 | **差 1**：本轮后为 109 / 11。属非阻塞口径问题（见 §8-1） |
| 281–282 | 「数字订正：本行此前写 `107`，是首次提交（`4c1af1c`，新增 9 条时）的旧快照；FIX-A 追加 … 后实测为 `108`」 | **相符，且经独立复核** |

旧值 `107` 的来源经我独立验算，**不是凑数**：

```
$ for c in 4c1af1c 1ff136d 92a893e 476a453 HEAD; do git show $c:…/analysis_bridge.rs | grep -c '#\[test\]'; done
4c1af1c -> 9      1ff136d -> 10     92a893e -> 10     476a453 -> 10     HEAD -> 11
tests/ 合计：4c1af1c = 93 → +14 单测 = 107     HEAD = 95 → +14 单测 = 109
```

即：首次提交 `4c1af1c`（9 条新用例）时 crate 确为 **107**；FIX-A 加 `curvature_sign_follows_the_face_orientation` 后 **108**；本轮加第 11 条后 **109**。**订正来源说明属实。**

结论：**计数订正与实测相符（是）**；唯一残留是 L279 的「现共 108」用了现在时（应为「本轮新增用例之前为 108」），非阻塞。

## 4. 现场复跑（全部在本机实测，非引用实现方日志）

```bash
export CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-1
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1
cargo fmt --all -- --check                                   # exit 0，日志 0 字节
cargo clippy -j 2 -p aether-kernel-occt --all-targets -- -D warnings   # exit 0，0 条 clippy 诊断
cargo test -j 1 -p aether-kernel-occt > clean_occt.log 2>&1            # exit 0
cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear    # exit 0
```

```
fmt_exit=0   clippy_exit=0
occt: passed 109  failed 0  ignored 0  binaries 20      （analysis_bridge = 11 passed）
gear: test result: ok. 5 passed; 0 failed; 0 ignored
```

**109 / 0 / 0、`wp_i8_gear` 5 passed —— 与声称完全一致。** 提交内的 raw 日志也与实测自洽（`git show HEAD:…/raw/test_aether_kernel_occt.log | awk` 求和 = **109 / 20 二进制**）。

（口径说明：clippy 日志里仅有的 2 条 `warning:` 是 build script 的 `aether-kernel-occt@0.1.0:` 通知行 —— `Visual Studio toolset … taken from the standard install path` 与 `native bridges built: OCCT_ROOT=…`；**来自 clippy 自身的诊断 0 条**，`-D warnings` 下 exit 0。）

## 5. 新用例是不是真覆盖（必核项 4，本轮最关键）

### 5.1 构造与断言（读码）

`surface_props_at_a_singular_point_refuses_instead_of_a_fake_number`（`tests/analysis_bridge.rs:386-449`）：建 `cone_solid(5, 0, 10, …)` 尖锥 → 取 `SurfaceKind::Cone` 面 → ① 同一面 `v` 中点必须 `Ok` 且两主曲率有限；② 对 `[v_min, v_max]` 两端逐个调 `occt_surface_props`，`Ok` 分支要求曲率**有限**（`NaN` 即红），`Err` 分支要求错误串含 `normal`；③ `refused.len() == 1`；④ 错误串含 `surface_props`。

### 5.2 亲手复跑：锥顶到底是 `Err` 还是 `Ok{0.0}/Ok{NaN}`

我另写了一个**临时探针测试**（用后即删，未进提交）打印实测值：

```
face 1 surface=Cone u=[0.00000000000000000, 6.28318530717958623] v=[0.00000000000000000, 11.18033988749894903]
face 2 surface=Plane …
sqrt(125) = 11.18033988749894903          ← v_max 恰为斜高 5√5
v_min   v=0.0                    -> Ok  point=(-5,0,0) r=5.000000e0 z=0.000000  kmax=0.17888543819998318 kmin=-0.0 K=-0.0 H=0.08944271909999159 cont=G2
v_mid   v=5.59016994374947451    -> Ok  point=(-2.5,0,5)  r=2.500000e0 z=5.000000  kmax=0.35777087639996635 kmin=-0.0 K=-0.0 H=0.17888543819998318 cont=G2
v_max   v=11.18033988749894903   -> Err("surface_props: surface_props: the surface has no defined normal at (u, v)")
```

- **确实走到锥顶**：`v_max = 11.18033988749894903 = √125`，锥顶 `z = 10`、`r → 0`；`v_max − 1e-6` 处返回点 `r = 4.472e-7, z ≈ 10`，证明该参数端就是顶点（`D1u = 0`）。
- **确实拿到 `Err`**，不是 `Ok{0.0}`、也不是 `Ok{NaN}`。
- **`v = 0`（底圆）与中点确为 `Ok` 且两主曲率有限**；且数值有解析 oracle：锥面沿 u 的曲率 `k = cosα / r`，`cosα = 10/√125 = 0.8944272` → 底圆 `0.8944272/5 = 0.17888544`（实测 `0.17888543819998318`）、中点 `0.8944272/2.5 = 0.35777088`（实测 `0.35777087639996635`）。**oracle 不是实现自身。**
- 补充：对 `v ∈ [v_min, v_max]` 采样 2001 点，**恰好 1 点被拒**，且首次被拒点与 `v_max` 的间隙 = `0.0` —— 拒绝区是单参数点，不是一段。

### 5.3 `refused.len() == 1` 到底能不能区分「诚实拒绝」与「一律拒绝」—— 破坏性实测

在 `crates/aether-kernel-occt/src/analysis_ffi.cpp` 上做 5 组临时改坏（每组改完即跑该用例，跑完 `git checkout --` 还原），**逐一变红，且红在预期断言上**：

| 组 | 改坏方式 | 结果 | 红在哪 |
|---|---|---|---|
| A | `if (!properties.IsNormalDefined())` → `if (true)`（**任何 v 都拒**） | **RED** | `analysis_bridge.rs:404` `.expect("the mid-parameter … is a regular point")` —— 说明「一律拒绝」先被**规则点必须 Ok**挡住 |
| B | 条件追加 `\|\| v < 1e-12 \|\| v > 11.0`（**两端都拒**，中点仍 Ok） | **RED** | `analysis_bridge.rs:431` `assert_eq!(refused.len(), 1)`：`refused = [0.0, 11.180339887498949]`，`left: 2 right: 1` |
| C | `if (false)`（不主动拒，让 OCCT 抛） | **RED** | `:423`「the refusal at v = 11.180339887498949 must name the missing normal, got: … failed with status 1 and reported no message」 |
| D | 伪造法向、落进 `NaN` 分支（**`Ok{NaN}`**） | **RED** | `:416`「returned Ok with a non-finite curvature (NaN, NaN); a singular point must be an Err, not a value」 |
| E | `const double undefined = std::nan("")` → `0.0`（**`Ok{0.0}` 伪“平坦”**） | **RED** | `:431` `refused = []`，`left: 0 right: 1` |

还原后：

```
$ git checkout -- crates/aether-kernel-occt/src/analysis_ffi.cpp
$ git hash-object src/analysis_ffi.cpp  → 455aa85428fc417a3c826c14edbe77cab729742b
$ git rev-parse HEAD:…/analysis_ffi.cpp → 455aa85428fc417a3c826c14edbe77cab729742b   （字节级一致）
$ cargo test -p aether-kernel-occt --test analysis_bridge   →  11 passed; 0 failed
$ cargo test -p aether-kernel-occt                          →  109 / 0 / 0
$ git status --porcelain                                     →  （空）
```

**结论：`refused.len() == 1` 可区分（是）。** 它不是「只要有一个 Err 就算过」的空断言：
- 「一律拒绝」→ 被 `regular` 的 `expect` 挡住（组 A）；
- 「两端都拒 / 顶点返 `Ok{0.0}`」→ 被 `refused.len()==1` 挡住（组 B、E）；
- 「返 `Ok{NaN}`」→ 被 `Ok` 分支的 `is_finite` 挡住（组 D）；
- 「不主动拒、只抛异常」→ 被「错误串必须点名 `normal`」挡住（组 C）。

四条不诚实路径全都有独立断言兜住，**该用例是真的覆盖，不是凑数。**

## 6. `not_covered #8` 的理由是否站得住（必核项 5）—— **不成立，阻塞**

实现方的推导（`REPORT.md` §5 #8 与 `8b23955` 提交信息）：`IsCurvatureDefined() == false`（法向有、曲率无）**只在**「脐点且 `|D1v|² < RealEpsilon()`」时返回 false，而此前必须已通过 `CSLib::Normal` 的 `|D1u × D1v| > 1e-7`，两者同时成立需 `|D1u| ≳ 1e7`，**本仓全部图元都构造不出来**。

### 6.1 实测直接推翻结论

在**它自己那个尖锥**上（同一个面、`u = u_mid`），只把 `v` 从锥顶往下挪：

```
delta = v_max - v        返回
1e-1 … 1e-6              Ok   kmax = 20 … 2 000 000，kmin = -0.0，cont = G2
1e-7                     Ok   kmax = NaN  kmin = NaN  K = NaN  H = NaN  cont = G1   ← 法向有、曲率无
1e-8 … 1e-15             Ok   kmax = NaN  …                          cont = G1
v_max - 1 ulp … -8 ulp   Ok   kmax = NaN                             cont = G1
v_max（精确）             Err("… has no defined normal at (u, v)")
```

即：`v ∈ (v_max − 2.24e-7, v_max)` 这一整段返回 `Ok` + `NaN` + `G1` —— 这正是 `analysis_ffi.cpp:541-550` 的 `IsCurvatureDefined()==false` 分支（`point_continuity = 1` 就是它的指纹）。**带宽约 9 个数量级，不是最后 1 个 ulp 的偶然。**

### 6.2 机制（查 OCCT 8.0.1 头文件逐条核对）

`$OCCT_ROOT/inc/GeomLProp_SurfaceUtils.hxx`：

- `IsCurvatureDefined`（L638-697）返回 `false` 的出口**不止一个**：除脐点路径外，还有
  **L672** `if (!theProps.IsTangentUDefined() || !theProps.IsTangentVDefined()) { theCurvStatus = LProp_Undefined; return false; }`
  以及 `ComputeSurfCurvatures` 内部 **L431、L444** 两处 `if (aRoot.NbSolutions() != 2) return false;`。
  → 记录里「只在 `aMaxABC < RealEpsilon() && aG < RealEpsilon()`」**对源码不成立**（漏了 3 个出口）。
- `FindSurfTangentOrder`（L221-251）判定切向是否定义的条件是 `aDerivs[order-1]->SquareMagnitude() > theTolSq`；`theTolSq = theLinTol * theLinTol`（L552 / L572）。
- `theLinTol` 由本桥传入：`analysis_ffi.cpp:488` `BRepLProp_SLProps properties(adaptor, u, v, 2, Precision::Confusion());` → `theLinTol = 1e-7`。
- 故曲率定义的门槛是 **`|D1u| > 1e-7`（锥面上 `|D1u| = r`）**，与实测门槛严丝合缝：`delta=1e-6` 时 `|D1u| = 4.472e-7 > 1e-7` → 定义；`delta=1e-7` 时 `|D1u| = 4.472e-8 < 1e-7` → 未定义。**实测与头文件公式一致到 3 位有效数字。**

### 6.3 记录里的前提本身也对不上实测

- 「`CSLib::Normal` 要求 `|D1u × D1v| > 1e-7`」：**被实测否定**。`delta = 1e-9` 时 `|D1u × D1v| = 4.472e-10 < 1e-7`，法向**仍然定义**（返回 `Ok`）；连 `v_max − 1 ulp`（`|D1u| ≈ 8e-16`）法向都还在。真正的法向门槛远低于 `1e-7`，与 `1e-7` 无关。
- 「需 `|D1u| ≳ 1e7`」：即便按记录自己的乘积模型，`1e-7 / 1.5e-8 ≈ 6.7`，也不是 `1e7`（差 6 个数量级）；按实测门槛 `1e-7` 则差 14 个数量级。

### 6.4 判定

**「有依据的推导」还是「为了免测编的说法」？** —— 它引用了真实存在的 OCCT 标识符与真实存在的一个 `return false` 分支，形式上像推导；但（a）挑的分支经实测并非实际触发的那条；（b）关键前提 `CSLib::Normal > 1e-7` 被实测正面否定；（c）数量级算错 6～14 个数量级；（d）**结论被它自己的夹具推翻**。

→ **结论不成立。该分支在仓内可测（`v = v_max − 1e-9`，实测 `NaN` + `G1`），却被记为「不可达、不编造用例」。这是错误的诚实记录，且正好落在本轮唯一要收口的诚实性主张上 —— 按复审约定，本条为阻塞项。**

补充一句公道：**代码本身没有缺陷**。桥在曲率未定义时确实返回 `NaN`（绝不 `0.0`），`G1` 也如实报告 —— 错的是「不可达」这句话，不是实现。

## 7. 阻塞项与放行条件

**阻塞 1 条：`REPORT.md` §5 #8。**

关闭方式（任选其一，推荐第 1 条，约 8 行）：

```rust
// 加在 surface_props_at_a_singular_point_refuses_instead_of_a_fake_number 末尾
// 锥顶邻域：法向有、曲率无 —— 桥必须报 NaN + G1，绝不 0.0
let near = kernel
    .occt_surface_props(cone, lateral.index, u_mid, lateral.v_max - 1e-9)
    .expect("a point just below the apex still carries a normal");
assert!(near.max_curvature.is_nan() && near.min_curvature.is_nan()
        && near.mean_curvature.is_nan() && near.gaussian_curvature.is_nan(),
        "undefined curvature must be NaN, never a fabricated 0.0: {:?}", near);
assert_eq!(near.point_continuity, Continuity::G1);
```

然后把 #8 从 `not_covered` 移到 `resolved`（就近旁证：实测 `v_max − 1e-9` 处 `|D1u| = 4.47e-10`，比 `Precision::Confusion() = 1e-7` 的门槛低约 200 倍，余量充足；`v_max − 1e-6` 处已回到 `G2`，故该断言钉的是确定的容差带，不是浮点噪声边界）。若坚持不计入覆盖，也必须把理由改写成实测事实（「仅在 `|D1u| < Precision::Confusion()` 的容差带内可达，本 WP 不测」），而不是「不可达」。

其余 7 项 `not_covered` 不受影响。

## 8. 非阻塞项（建议，不阻挡）

1. `REPORT.md:279` 「现共 **108**：98 既有 + 10 新增」—— 现在是 109 / 11。建议改「本轮新增用例之前为 **108**（本轮后 **109**）」，与 L281 的订正说明对齐。
2. `Err` 串双前缀：`surface_props: surface_props: the surface has no defined normal …`（`analysis_bridge.rs` 包装时又加了一次操作名）。`contains()` 断言不受影响，纯观感问题。
3. `ace4877`（`V3_BOARD.md` 1 行）夹在 `476a453..HEAD` 之间，属 Lead 侧 board 记账，非本轮实现；这里只是把「1 提交 / 5 文件」的口径钉死。

## 9. 本轮我跑出的数字（汇总）

| 项 | 实测 |
|---|---|
| 被审提交 | 1（`8b23955`）/ 5 文件 / 越界 0 |
| 删测试 / 削断言 | 0 / 0 |
| `#[test]` | `tests/` 94 → 95（仅 `analysis_bridge.rs` 10 → 11）；crate 108 → **109** |
| `cargo fmt --all -- --check` | exit 0，无输出 |
| `cargo clippy -p aether-kernel-occt --all-targets -- -D warnings` | exit 0 |
| `cargo test -p aether-kernel-occt` | **109 passed / 0 failed / 0 ignored**（20 二进制；`analysis_bridge` 11） |
| `cargo test -p aether-kernel --features occt --test wp_i8_gear` | **5 passed / 0 failed** |
| 新用例 | 锥顶（`v_max = √125`）真 `Err`；`v=0` / 中点真 `Ok` 且曲率有限；`refused.len()==1` 经 5 组破坏性实测可区分 |
| `not_covered #8` | **不成立**（`v_max−1e-9` 起即 `Ok` + `NaN` + `G1`，带宽约 9 个数量级） |
| `Cargo.lock` | `476a453..HEAD` **0 行**；`36b5091..HEAD` 恰 **1 行**（`+ "cc",`） |
| 阻塞项 | **1** |

```
$ git diff 476a453..HEAD -- Cargo.lock        → （空，0 行）
$ git diff 36b5091..HEAD -- Cargo.lock        → 1 处新增：+ "cc",   （hunk 上下文共 12 行输出）
```

---

## 10. 复现命令（供第三方重放）

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
cd /g/newcad/.worktrees/wp-18-1
export CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-1
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1

# 范围 / 计数 / 锁
git show --stat 8b23955
git diff 476a453..HEAD -- Cargo.lock
git diff 36b5091..HEAD -- Cargo.lock
git show 8b23955 | grep -E '^-' | grep -E '#\[test\]|assert'      # 空

# 判据
cargo fmt --all -- --check
cargo clippy -j 2 -p aether-kernel-occt --all-targets -- -D warnings
cargo test -j 1 -p aether-kernel-occt > /tmp/occt.log 2>&1; grep -E "^test result" /tmp/occt.log
cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear

# 单跑新用例
cargo test -j 1 -p aether-kernel-occt --test analysis_bridge -- --exact \
  surface_props_at_a_singular_point_refuses_instead_of_a_fake_number

# 复核 §6 的结论（任选其一）：
#  a) 在 analysis_bridge.rs 里临时加一行探针，打印 v_max-1e-9 处的 SurfaceProps：
#     实测 max/min/mean/gaussian 全 NaN，point_continuity = G1
#  b) 读 $OCCT_ROOT/inc/GeomLProp_SurfaceUtils.hxx 的 L221-251 / L638-697，
#     对照 analysis_ffi.cpp:488 传入的 Precision::Confusion()
```

> 本文件只记录复审，**未修改** `REVIEW.md`、未修改任何实现或测试代码；破坏性实测全部通过 `git checkout --` 还原，工作树在提交前 `git status --porcelain` 为空。

---

# 核销（closure）

> 核销对象：`b055acb` `test(occt): WP-18.1 — the NaN curvature band is reachable, and the report now says so`
> （Lead 已合并为 `1279310`）。本节只记录复跑实测，不改上文结论。

## C.0 结论：**原阻塞项（§5 `not_covered` #8）已关闭。**

实现方的收口方式与我 §7 的建议一致：不辩论、直接补上**可达**的 `NaN` 见证，并把错误记录改成实测事实。三项待核事项逐条实测通过，且新用例的 `NaN` 断言本身经破坏性实测证明**不是装饰**。

## C.1 四项实测：确为 `NaN`，不是 `0.0`（必核 1）

```bash
export CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-1
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1
cargo test -j 1 -p aether-kernel-occt --test analysis_bridge -- --exact \
  surface_props_just_below_a_cone_apex_reports_nan_curvature
# → test result: ok. 1 passed; 0 failed; 0 ignored …   （exit 0）
```

同一锥面的独立探针（临时测试，测完删除，未进提交）打印实测值：

```
BAND    v_max-1e-9 -> Ok r=4.472138e-10 kmax=NaN kmin=NaN H=NaN K=NaN cont=G1 |n|=1.00000000000000000
                      is_nan=[true,true,true,true]  eq_zero=[false,false,false,false]
                      dir=([NaN,NaN,NaN],[NaN,NaN,NaN])
CONTROL v_max-1e-5 -> Ok r=4.472136e-6  kmax=200000.00000482908 kmin=-0.0 H=100000.00000241454 K=-0.0 cont=G2
```

- 带内四点**全部 `is_nan() == true`、`== 0.0` 全部为 `false`** —— 既不是「伪平坦」，也不是伪有限值。
- `point_continuity = G1`、`|normal| = 1`（法向真的存在，所以才不是 `Err`）、两个主方向亦 `NaN`。
- **对照点 `v_max − 1e-5` 确为有限值**：`kmax = 200000.00000482908`，与彼处半径 `r = 4.472136e-6` 的 `cosα/r = 0.89442719 / 4.472136e-6 = 200000` 相符 —— `NaN` 是点的属性，不是面的属性。

**破坏性复核（这条 `NaN` 断言能不能真的挡住 `0.0`）**：把 `analysis_ffi.cpp` 的
`const double undefined = std::nan("")` 临时改成 `0.0`：

```
panicked at crates\aether-kernel-occt\tests\analysis_bridge.rs:490:9:
max_curvature at v = v_max - 1e-9 must be NaN (undefined), got 0.00000000000000000e0
```

→ **RED**，且红在「必须是 `NaN`」这一条上（不是被别的断言顺带挡住）。还原后
`git hash-object src/analysis_ffi.cpp` = `455aa85428fc417a3c826c14edbe77cab729742b` = `HEAD:` 同名 blob，用例复绿。

## C.2 「不可达」的说法是否彻底消失（必核 2）

```bash
grep -n "不可达\|unreachable" docs/evidence/waves/WP-18.1/REPORT.md
212:> **订正记录**：上一版 §5 #8 曾把「法向有、曲率无」的 `NaN` 分支写成**不可达**，并据此计入 …
329:> **本条订正（上一版 #8）**：曾把「法向有、曲率无 ⇒ `NaN`」写成**不可达**。实测证伪—— …
```

**作为主张的「不可达」已删除** —— 命中仅剩 2 处，且都是**撤回声明本身**（L212 在 §4 三数下的订正记录、L329 在 §5 表下的订正段），正文里没有任何一处再主张该分支不可达。§5 的 #8 行已从表中移除（该表现存 7 行，编号 1–7），实测门槛改写为 `IsTangentUDefined` 的 `|D1|² > theLinTol²`（`theLinTol = Precision::Confusion() = 1e-7`，`analysis_ffi.cpp:488`），并写明 `|D1u × D1v| = 4.47e-10` 时法向仍定义 —— 与我上一轮 §6 的实测机制一致。

## C.3 三数一致（必核 2 后半）

| 项 | 报告声称 | 我的实测（表行计数） | 判定 |
|---|---|---|---|
| `fixed` | 7 | §4.0 表 **7** 行 | 一致 |
| `resolved` | 10 | §4.4 表 **10** 行（第 10 行 = `NaN` 语义） | 一致 |
| `not_covered` | 7 | §5 表 **7** 行（1–7，原 #8 已移出） | 一致 |

（沿用上一轮既有口径：§5 的 7 行里第 4 行标「设计取舍」、第 5 行标「技术债」，仍计入 `not_covered` 计数 —— 非本轮引入，仅备案。）

## C.4 `SurfaceProps` doc 三态语义（必核 3）

`crates/aether-kernel-occt/src/analysis_bridge.rs:209-215` 已写明三态表：

```
| Ok + finite curvatures                    | the point has a normal and a curvature |
| Ok + NaN curvatures, point_continuity = G1 | normal defined, curvature not (… cone apex band … below Precision::Confusion()) |
| Err naming the normal                      | not even the normal is defined (e.g. exactly at the cone apex …) |
```

并明确「`NaN` 绝不可当 `0.0`：零是真实答案（平坦点、圆柱轴向），把 `NaN` 折成 `0.0` 会把『未知』变成『平坦』」。**三态语义完整，与实测行为一致。**

## C.5 计数复跑（含 110 → 114 的解释）

```bash
cargo fmt --all -- --check                      # exit 0
cargo test -j 1 -p aether-kernel-occt           # exit 0
cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear   # exit 0
```

```
occt: passed 114  failed 0  ignored 0  binaries 20     （analysis_bridge = 12；lib 单测 = 18）
gear: test result: ok. 5 passed; 0 failed; 0 ignored
```

实测 **114** 而非提交信息里的 110 —— **不是虚报**：本 crate 与 WP-18.4 共享，rebase 到当前 master
后 lib 单测二进制由 14 变 18（+4），故 `98 基线 + 4（WP-18.4 lib）+ 12（本 WP）= 114`。与
`REPORT.md:135` 的构成说明、`:7`/`:287-292` 的「rebase 前 110 / 交付树 114」完全对齐，且提交内的
`raw/test_aether_kernel_occt.log` 逐二进制求和亦为 **114 / 20 二进制**（我独立求和复核）。

## C.6 核销判定

**已关闭。** 上一轮唯一阻塞项（`not_covered` #8 以「不可达」为由免测）已按实测改正：分支可达 →
补了真覆盖 → 记录改为实测事实 → 状态改判 `resolved`。代码侧本来诚实（`NaN` 从不 `0.0`），现在
测试与文档也一并钉住了。无新增阻塞项。
