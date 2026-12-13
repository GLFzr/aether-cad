# WP-21.1b 报告 — Boehm 节点插入的越界 panic（Wave 3 门禁抓到）

> 分支 `task/wp-21-1b`（worktree `G:/newcad/.worktrees/wp-21-1b`，基线 `master @ 6556389`）｜私有 target
> `G:/newcad/target/wt/wp-21-1b`｜`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`
> ｜`RUST_TEST_THREADS=1`、`cargo -j 1`（clippy `-j 2`）｜命令输出先落文件再读。
>
> **诚实三数：`fixed` = 4，`resolved` = 6，`not_covered` = 3**（§4.0 / §4.4 / §5）。
> `fixed` = 被消除的 4 条缺陷（含门禁那条 panic 与一条被它掩盖的**静默几何错误**）；
> `resolved` = 本机实测通过的 6 条验收项；`not_covered` = §5 的 3 条（其中 #1 是**基线既有**的 analytic 构建失败，
> 已用"把我这包的源码改动 stash 掉"证明与本包无关）。

---

## 1. 做了什么（对应派单 1–5）

### (a) 先复现门禁那条 panic，再定位输入

- `cargo test -j 1 -p aether-app --test wp_k11_delivery_consistency` → **exit 101**，
  `panicked at crates\aether-kernel\src\hlr_drafting.rs:437:40: index out of bounds: the len is 3 but the index is 3`
  （`raw/baseline_panic.log`）。
- 临时在 `spline_bezier_paths` 入口打一行 `eprintln!`，把真实输入抓出来：
  **`degree=2 poles=3 knots=[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]`** —— 一个**普通二次 Bézier**
  （两端各 3 重节点、**没有内部节点**）。抓完立刻删掉那行探针（`git diff` 里没有它）。

### (b) 根因：两处，第二处更严重

1. **直接原因（panic）**：分支条件写成 `j <= k - degree`，而 `k` 是"最后一个 `knots[k] <= value`"的下标；
   当 `value` 落在**末端**时 `k` 可以等于 `knots.len()-1`，于是 `k - degree == poles.len()`，
   循环最后一轮 `j == poles.len()` 进第一个分支，`poles[j]` 越界。`k - degree` 本身还可能下溢。
2. **真正原因（为什么末端会被当成内部节点）**：内部节点扫描用
   `knots.iter().take(n + 1).skip(degree + 1)`，**把下标 `count`（也就是定义域末端节点）也算了进去**。
   二次 Bézier 的向量是 `[0,0,0,1,1,1]`，`take(4).skip(3)` 恰好取到下标 3 的 `1.0` —— 那是**末端值**，
   不是内部节点。于是"插入末端节点"这件事被真的执行了。
3. **顺带发现的静默几何错误（比 panic 更坏）**：插入的目标重数原本是 `degree`，
   但**贝塞尔分解需要 `degree + 1`**（每个内部节点抬到 `p+1`，曲线才被切成互相独立的夹持贝塞尔段，
   极点才按 `p+1` 成块），而且原实现用 `poles.windows(p+1)` 取段（相邻段必然重叠）。
   旧写法在含内部节点的样条上得到的是"段数与控制点都不对"的段链，SVG 却把它标成
   `data-aether-exact="spline"` —— 即**标称精确、实际错误**。两处都用变异探针验过（见 §3 的两个 probe）。

### (c) 重写（按派单第 1 条的要求，全部索引 checked / get）

`spline_bezier_paths` → **`pub fn spline_bezier_segments(degree, poles, knots, weights) -> Result<Vec<Vec<Point2<f64>>>, String>`**
（公开是为了让用例能直接验证它；内部 SVG 写入器是唯一调用方），并把 Boehm 单点插入独立成
**`fn insert_knot_once(poles, knots, degree, value) -> Result<Vec<Point2<f64>>, String>`**：

```text
i = 最后一个满足 knots[i] <= value 的下标           // i18n: 区间 [knots[i], knots[i+1])
前置：degree <= i < poles.len()                      // 否则 Err 点名（含 "before the first legal span"）
s  = value 当前重数（knots[0..=i] 里相等的个数）
Q[j] = P[j]                        j = 0 ..= i - degree        // 判断写成 j + degree <= i，杜绝减法下溢
Q[j] = a_j P[j] + (1-a_j) P[j-1]    j = i - degree + 1 ..= i - s,  a_j = (u - U[j]) / (U[j+p] - U[j])
Q[j] = P[j-1]                      j = i - s + 1 ..= n + 1
```

- 分支判断用 **`j + degree <= span`**（加法，不会下溢而不是减法）；
- 所有取值 **`poles.get()` / `knots.get()`**，缺失即 `Err("knot insertion: control point k of n is missing")`；
- `j.checked_sub(1)`、`span.checked_add(j)`、`index.checked_add(degree)?.checked_add(1)?.checked_sub(r)?` 覆盖每一处减法；
- 内部节点扫描改成 **`take(count)`**（不是 `take(count + 1)`），并显式 **跳过与定义域首末值相等的节点**；
- 插入目标重数改为 **`degree + 1`**，最后 `poles.chunks(degree + 1)` 而不是 `windows(...)`；
- 每一类前置条件都给**点名原因**：度数 0 / 度数 > 3 / 控制点不足 / 节点数不符 / 权数不符 / 有理权 /
  非有限节点 / 节点未排序 / 定义域为空或反向 / 首端未夹持 / 末端未夹持 / 重数超限 / 插入位置不存在 / 分块不整除。

SVG 侧：分解失败时不再静默降级，注释里带上**具体原因**（`<!-- aether: spline_to_bezier: <reason> -->`），
路径仍带 `data-aether-exact="trace"`。

### (d) 顺带加固同一族的 `spline_point_at`（de Boor 求值）

原实现有 `poles[index]`、`knots[index]`、`knots[index + degree + 1 - r]`、`span + j - degree`、`n - 1`、
`hi - lo > 1` 六处裸索引/减法；现在全部改成 `get()` / `checked_*`，坏输入一律返回 `None`（该函数返回 `Option`，
调用方本来就会跳过画不出的点）。

---

## 2. 完成判据自检

| # | 判据（派单） | 实测 | 命令 / 日志 | 结论 |
|---|---|---|---|---|
| 1 | Boehm 按规范重写、索引全 checked、不满足即 `Err` 不 panic | 见 §1(c)；`insert_knot_once` 内**零裸索引、零未检查减法** | `raw/ws_default.log`（编译+用例） | **通过** |
| 2 | 回归用例钉住两种触发形态（内部节点重复/聚集；节点贴近首端） | `spline_bezier_decomposition_matches_the_exact_curve`：5 组向量含 **`[0,0,0,0,0.5,0.5,0.5,1,1,1,1]`（0.5 三重）** 与 **`[0,0,0,1e-6,1,1,1]`（内部节点离首端 1e-6）**，每组 129 个参数点与 `ExactCurve3D::evaluate_d1`（crate 内**另一套** de Boor）比对（1e-12） | `cargo test -p aether-kernel --test wp_21_1b_spline_knots`（4 passed） | **通过** |
| 2b | 断言"不 panic：要么正确样条，要么点名 `Err`" | `malformed_knot_vectors_are_reported_by_name_and_never_panic`：**11 组**坏向量（末端值提前重复、未排序、空定义域、节点数不符、首端未夹持、有理权、权数不符、NaN 节点、度 0、度 4、控制点不足）全部拿到 `spline_to_bezier:` 前缀的点名 `Err` | 同上 | **通过** |
| 3 | 复跑门禁用例 | `wp_k11_delivery_consistency`：**2 passed / 0 failed**（`snapshot_mesh_and_stl_are_the_same_geometry` **ok**） | `raw/after_fix_k11.log` | **通过** |
| 4a | `cargo test -j 1 --workspace` | **1065 passed / 0 failed** | `raw/ws_default.log` | **通过** |
| 4b | `cargo test -j 1 --workspace --no-default-features` | **812 passed / 1 failed** —— 唯一失败是 **基线既有**的 `aether-mcp::wp_s9_honesty::legit_polygon_extrusion_fillet_not_flagged`（见 §5 #1，已用 stash 复现于基线） | `raw/ws_analytic.log`、`raw/baseline_wp_s9_analytic.log` | **部分**（非本包引入） |
| 4c | `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt` | **621 passed / 0 failed** | `raw/occt_bundle.log` | **通过** |
| 5 | 自查还有没有别的 usize 减法/裸索引 | 见 §5.1 逐条清单：本族共 **9 处**风险点，全部改掉（6 处在 `spline_point_at`、3 处在插入/分解里）；剩下的 `d[j-1]/d[j]`、`pair[1]/pair[0]`、`[0]/[1]/[2]` 经论证**与输入无关**（长度由 `degree+1 ≤ 4` 决定，且提前返回保证不短） | — | **通过** |
| 6 | fmt / clippy | `cargo fmt --all -- --check` **exit 0**；`clippy -p aether-kernel --all-targets -D warnings` **exit 0**（修掉一处 `manual_is_multiple_of`） | `/tmp/f2b.log`、`/tmp/c2b.log`（临时） | **通过** |

**新增用例 4 条**（`crates/aether-kernel/tests/wp_21_1b_spline_knots.rs`）：
`a_quadratic_bezier_edge_does_not_panic_in_the_svg_writer`（门禁路径复现 + 断言 SVG 里是 `data-aether-exact="spline"`）、
`the_gate_spline_is_one_segment_with_its_own_poles`（门禁那条输入 → 1 段、3 个极点原样）、
`spline_bezier_decomposition_matches_the_exact_curve`（曲线 oracle，5 组向量 × 129 点）、
`malformed_knot_vectors_are_reported_by_name_and_never_panic`（11 组坏向量）。

---

## 3. proven-red（commit sha / 用例名 / 修复前输出）

基线：**`6556389`**（`task/wp-21-1b` 的起点）。机器可读：`proven_red.json`。

| 阶段 | 用例 | 退出码 | 输出摘要（逐字） |
|---|---|---|---|
| 0（门禁复现） | `aether-app::wp_k11_delivery_consistency::snapshot_mesh_and_stl_are_the_same_geometry` | 101 | `panicked at crates\aether-kernel\src\hlr_drafting.rs:437:40: index out of bounds: the len is 3 but the index is 3` |
| 1（行为红，公开 API 路径） | `a_quadratic_bezier_edge_does_not_panic_in_the_svg_writer` | 101 | 同上（`export_drawing_svg` 在带该边的体上直接 abort） |
| 2（几何 oracle，**修复前也是红**） | `spline_bezier_decomposition_matches_the_exact_curve` | 101 | 见下 |

> 阶段 2 的细节（**先写用例、后改实现才发现的**）。修完 panic 之后我先把曲线 oracle 用例写出来，
> 再用两个变异探针把"旧写法为什么会画错"钉成可复现的事实：
>
> | 探针 | 变异（把实现改回旧写法的一部分） | 实测（均 exit 101） |
> |---|---|---|
> | **P1** | 重数目标 `..=degree` → `..degree`（旧的"抬到 `degree`"） | `Err(spline_to_bezier: 7 control points do not split into blocks of 4)` —— 旧的极点分块**根本不是 `p+1` 的整数倍**，即旧写法取到的"段"不是贝塞尔段（`raw/proven_red_stage2_geometry.log`） |
> | **P2** | `poles.chunks(block)` → `poles.windows(block)`（旧的取段方式） | `assertion left == right failed: … one Bezier segment per knot span`（段数 5 ≠ 跨度 2；`raw/proven_red_stage2b_windows.log`） |
>
> 也就是说：**panic 被修掉之后，如果只盯着"不 panic"，那条标着"精确"的 SVG 路径仍会画出错误段链**。
> 现在这条用例是常驻护栏（129 个参数点 × 5 组向量，1e-12）。

---

## 4. 影响面与诚实三数

> **`fixed` = 4｜`resolved` = 6｜`not_covered` = 3**。

### 4.1 改动文件（2 个，均在写域内）

| 文件 | 性质 | 说明 |
|---|---|---|
| `crates/aether-kernel/src/hlr_drafting.rs` | 改 | `spline_bezier_paths` → `pub fn spline_bezier_segments(...) -> Result<...>`；新增 `insert_knot_once`；`spline_point_at` 加固；`svg_spline_path` 多返回一个"不能精确的原因"，`write_svg_spline_curve` 把它写进 SVG 注释 |
| `crates/aether-kernel/tests/wp_21_1b_spline_knots.rs` | 新增 | 4 条用例（门禁复现 / 门禁输入 1 段 / 曲线 oracle / 11 组坏向量） |
| `docs/evidence/waves/WP-21.1b/**` | 新增 | 本报告 + `proven_red.json` + `raw/*.log` |

**未触碰**：`aether-app`/`aether-mcp`（预存失败的所在地）、`aether-contracts`、`Cargo.*`、前端、`tools/gate_s/**`、
`docs/evidence/waves/WP-21.1/REVIEW.md`。

### 4.2 契约与兼容性

- `spline_bezier_paths` 是**私有**函数，改签名不影响任何外部调用方；新名字 `spline_bezier_segments` 是**新增**
  公开项（只增不改）。
- `HlrCurve2D` / `DrawingSpec` / `DrawingExport` 等公开类型**一行未动**；SVG 注释文本变了（多带一个原因），
  但 `data-aether-exact` 的取值集合不变（`spline` / `trace`）。
- 既有 216+ 条内核用例、app/mcp 用例：`--workspace` 默认构建 **1065 / 0**，occt 套件 **621 / 0**。

### 4.4 `resolved`（6 条）

§2 #1、#2、#2b、#3、#4a、#4c（+ #5、#6 的自查与 fmt/clippy）。

---

## 5. 未解决 / 风险 / 需要 Lead 决策的点（`not_covered` = 3）

| # | 项 | 性质 | 证据 | 路由 |
|---|---|---|---|---|
| 1 | **`cargo test --workspace --no-default-features` 有 1 条失败：`aether-mcp::wp_s9_honesty::legit_polygon_extrusion_fillet_not_flagged`**（`crates/aether-mcp/tests/wp_s9_honesty.rs:241`，`\|removed_fraction - 0.03046\| < 5e-3` 实测 `0.03624`，即超出上界约 `7.8e-4`） | **基线既有**，与本包无关 | 把本包的 `hlr_drafting.rs` 改动 `git stash` 掉、在基线源码上单跑该用例 → **同样 exit 101 / 同一行**（`raw/baseline_wp_s9_analytic.log`）。该用例算的是 `fillet` 体积去除比例，与样条/SVG/出图无关 | **Lead 路由**：`aether-mcp` 不在本包写域；这是 analytic 构建的圆角体积偏差（WP-18.x/OPEN-TESS 家族），需要一个能改 `aether-mcp`/`aether-kernel::brep` 的包 |
| 2 | **有理样条与度 > 3 仍无精确 SVG 形式** | 设计取舍（既有） | 分解返回点名 `Err`（"rational weights have no exact SVG quadratic/cubic form" / "no exact SVG ... (max 3)"），SVG 写 64 点轨迹并标注 `data-aether-exact="trace"` + 原因注释；DXF 侧仍是精确 `SPLINE` | 记录在案；若要 SVG 精确，得做有理圆锥曲线的 `A` 命令特化 |
| 3 | **DXF 的 `SPLINE` 写入器仍原样写出节点向量，不做校验** | 未覆盖（另一条通道） | 本包修的是 SVG 侧的贝塞尔分解；`write_dxf_curve` 的 `Spline` 分支把 `knots`/`weights` 直接写进实体，坏向量会变成"能读但几何无意义"的 DXF 实体，而不是 `Err` | 记录在案；建议单开小包（把 `spline_bezier_segments` 的前置校验提到 `export_*_dxf` 出口） |

**需要 Lead 决策：1 条** —— §5 #1 的 analytic 失败要路由给谁（`aether-mcp` 写域）。其余两条是已披露的取舍。

### 5.1 自查清单：本族剩余的裸索引 / usize 减法（派单第 5 条）

| # | 位置（修复前） | 风险 | 现在 |
|---|---|---|---|
| 1 | `if j <= k - degree { poles[j] }` | `k < degree` 下溢；`k - degree == poles.len()` 时越界（**门禁 panic**） | 条件改成 `j + degree <= span`；取值 `poles.get(j)` |
| 2 | `poles[(j - 1).min(poles.len() - 1)]` | `poles.len()-1` 空数组下溢；`j == 0` 时 `j-1` 下溢 | `poles.get(j.checked_sub(1)?)` |
| 3 | `knots[j + degree] - knots[j]` | `j + degree` 越界 | 两个 `knots.get(...)`，缺失即 Err |
| 4 | `knots.iter().rposition(...)?` | 找不到时**静默** `None`（坏输入被吞） | `ok_or_else(...)` 点名 |
| 5 | `knots.iter().position(...)?`（插入位置） | 同上 | 同上 |
| 6 | `spline_point_at`: `poles[index]`、`weights`（`unwrap_or(1.0)`）、`knots[index]`、`knots[index + degree + 1 - r]`、`span + j - degree`、`n - 1`、`hi - lo > 1` | 6 处裸索引/减法，坏向量（未排序、长度不符）可越界 | 全部 `get()` / `checked_*`；权数缺失即 `None` |
| 7 | `poles.windows(degree + 1)` | 段不是贝塞尔控制多边形（见 §1(b)3，静默几何错误） | `poles.chunks(degree + 1)` + 整除校验 |
| 8 | `d[j - 1]` / `d[j]` / `d[degree]`（`spline_point_at` 的 de Boor 缓存） | — | **保留**：`d` 只由 `0..=degree` 的 `push` 填充（任何取点失败都提前 `return None`），长度恒为 `degree + 1 ≤ 4`，下标由同一循环上界给出 ⇒ **与输入无关、不可能越界**；同理 `previous[0..2]` 是 `[f64; 3]` 定长索引 |
| 9 | `knots.windows(2)` 的 `pair[1] / pair[0]` | — | **保留**：`windows(2)` 保证每窗长度 2 |

`insert_knot_once` / `spline_bezier_segments` 现在**没有**任何裸索引与未检查减法（`grep -nE "\[[a-z_]+\]| - " ` 只剩注释与浮点运算）。

---

### 附：本报告引用的原始日志

`raw/{baseline_panic,proven_red_stage1,proven_red_stage2_geometry,proven_red_stage2b_windows,after_fix_k11,ws_default,ws_analytic,occt_bundle,baseline_wp_s9_analytic}.log`、`proven_red.json`。
