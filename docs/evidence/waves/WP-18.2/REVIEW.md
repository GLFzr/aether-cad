# WP-18.2 独立审查（review-18-2）

> 审查人：`review-18-2`（未参与实现，只认代码 / `git diff` / 现场命令实测输出）
> 审查对象：`task/wp-18-2`，基线 `e00604f` → **HEAD `f250b4d`**
> （`48ca502` 主体 + `f250b4d` 绊线/口径/陈旧注释追加提交）
> 环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-2`、`OCCT_ROOT=…\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、
> `RUST_TEST_THREADS=1`、`cargo -j 1`（clippy `-j 2`）、输出先落文件再读（本机无 `tee`）。
>
> **结论：可信。** 判据 #1–#12、#14 由审查方独立复现；#13（倒角/抽壳/齿轮/导入 STEP 四类实体）实现方自评
> 「部分」并已列入 `not_covered`，与审查方观察一致（本轮不追加四类 fixture，不是缺陷）。
> 无阻塞项；5 条非阻塞订正建议见 §8。
> 审查期间实现方在同一工作树上追加 `f250b4d`，本报告最终数字全部在 **干净 HEAD `f250b4d`** 上复跑得到。

---

## 1. 结论摘要（先看这张表）

| 审查项 | 实测结论 |
|---|---|
| 写域越界 | **无**：`git diff --name-only e00604f..HEAD` = 34 个文件，全部落在授权集合内 |
| 禁改区零改动 | **是**：`Cargo.toml/Cargo.lock`、`vendor/cadrum`、`tools/gate_s`、`apps/workbench-ui`、`crates/aether-kernel-occt`、`crates/aether-kernel/src/exact_tessellator.rs` 的 diff 为空 |
| 三处授权断言 | **更强 3/3**（逐条原文见 §3） |
| `docs/CLI.md` | **只做「文档追二进制」**：4 处；二进制 `measure` usage 仍是**完整一行**，没有被缩成残句 |
| 契约 | 新增 **6** 个方法（5 + `with_drafting_solid`），**全部带默认 `Err`**；`244 insertions(+) / 0 deletions`；既有签名 **0** 变更 |
| 四通道 | **全部 exit 0**（`drawing_svg` / `hlr_svg` / `igs` / `measure --faces 1,24`） |
| IGES 真实性 | **126/128/144 = 26/26/26**；换模型（4 边 R3，10 面）→ **10/10/10**；仓库自己的 reader 回读一致 |
| SVG 真弧 | 131 条 `A`（100×`0.500,0.500` + 31×`0.500,0.289`）；R3 模型 26×`3.000`——**半径随模型半径走** |
| 弧半径断言 | **有**：`semi_major == semi_minor`（1e-9）且存在 `2.0`（1e-9）；但「端点在曲线上」那段是**重算同一参数式**，属自洽校验，见 §8-P3 |
| measure | `1,24` → **50.0 / exact / error 0**；`10,11` → **80.0**（不是常量 50）；非法面 `99999` → **exit 3、无 `distance_mm`** |
| 空工作区 | **exit 3**，reason = `no evaluated solid is available to measure`（不再说「内核未暴露该路由」） |
| `OPEN-TESS-01` | 三点全部独立复现（0 / 1.2005 % / 8.7408 %）；**绊线测试存在且会因修复变红**；两体积**都对外可见**；护栏注释写明「临时失效护栏、非精度承诺、OPEN-TESS-01、修好收回 1e-6」 |
| 破坏性验证 | **4 组**，红→绿全部复现（D1/D2a/D2b/D3） |
| 现场复跑 | `fmt=0`、`clippy=0/0`、`kernel=216/0`、`mcp=78/0`、`app=218/0`、`--features occt --lib wp_18_2=14/0` |
| 阻塞项 | **0 条** |

---

## 2. 审查方法与现场

1. 先读 `git log --oneline e00604f..HEAD`、`git diff --name-only/--stat/--numstat`，再逐文件读 diff（不读实现方结论，只拿它做对照）。
2. 在自己的私有 target 目录上重跑全部门禁（§6），并**另跑**实现方未在派单里列出的 `--features occt --lib wp_18_2`（OCCT 侧 14 条用例默认特性下不编译，漏跑就等于没审）。
3. 真几何不引用实现方日志：自己写 fixture、自己跑 CLI、自己数 IGES 记录、自己数 SVG `A` 段、自己比半径。
4. 破坏性验证：改内核实现 → 看用例变红 → **立即**还原（探针行带 `REVIEW-PROBE` 前缀）→ 再跑一次确认变绿；每组结束 `git status --porcelain` 为空、`grep -rc REVIEW-PROBE crates/` 为 0。
5. 唯一新增文件是 `crates/aether-kernel/tests/zz_review_probe_tmp.rs`（单边 R2 控制组的临时探针），跑完立即删除，未提交。

---

## 3. 写域 / 授权改动 / 契约（派单 §2）

### 3.1 写域与禁改区

```console
$ git diff --name-only e00604f..HEAD | wc -l
34
$ git diff --name-only e00604f..HEAD -- Cargo.toml Cargo.lock vendor tools/gate_s \
      apps/workbench-ui crates/aether-kernel-occt crates/aether-kernel/src/exact_tessellator.rs
（空）
```

34 个文件 = **8** 个写域内源文件 + **3** 个被授权测试 + `docs/CLI.md` + `docs/cli_parity.json` +
**21** 个 `docs/evidence/waves/WP-18.2/**` 证据文件。
**结论：无越界；禁改区零改动。**（注：`docs/cli_parity.json` 在派单 §2.1 的授权集合内，实现方 REPORT 曾把它写成「写域外」，以派单为准。）

### 3.2 三处既有断言：逐条判定

#### 改动 1 — `crates/aether-app/tests/wp_k5_default_occt.rs::occt_owned_handle_channel_refusal_is_explicit`

旧：

```rust
assert_eq!(status, 501, "IGES on an OCCT-owned handle must refuse explicitly, got {status}: {body}");
assert!(reason.contains("analytic") || reason.contains("OCCT"), …);
assert_eq!(section["supported"], false, …);
assert!(section_reason.contains("analytic") && section_reason.contains("OCCT"), …);
```

新：

```rust
assert_eq!(status, 200, …);                      // + content_type == "text/plain"
assert!(!iges.is_empty(), …);                    // 空 200 = S01 静默失败
for required in [126usize, 128, 144] { assert!(types.contains(&required), …); }
let imported = aether_kernel::iges_import::import_iges_curves(&iges).expect(…);
assert!(imported.nurbs_curve_count > 0, …);
assert_eq!(section["supported"], true, …);
assert!((area - 8000.0).abs() < 1e-6, …);        // 100×80 中截面
assert!((perimeter - 360.0).abs() < 1e-6, …);
assert!(section["contour_count"].as_u64().unwrap_or(0) >= 1, …);
```

**判定：更强。** 旧断言对**任何** 501 都成立（连「通道彻底坏掉」也成立）；新断言要求 200 + 非空 +
D 记录里真的出现 126/128/144 + 仓库自己的 reader 能回读 + 剖面面积/周长 **1e-6 精确**。不是
`!=501` / `is_ok()` / `>0` 这类空转判据（`area`/`perimeter` 是**精确值**断言；`types.contains` 与
`nurbs_curve_count > 0` 是**实体级**判据，配合 `import_iges_curves` 回读构成证据链）。

#### 改动 2 — `crates/aether-app/tests/occt_mcp_smoke.rs::occt_mode_reports_analytic_only_export_channels_as_explicit_errors`

旧：三通道 `status == 501` + `content_type == "application/json"` + reason 含 `analytic`。
新：三通道 `status == 200` + 非空 + 按通道各自的实体级判据——
`hlr_svg`：`image/svg+xml` + `<svg` + `<circle`/`<ellipse`/`" A"` 计数 > 0；
`hlr_dxf`：`text/plain` + `SECTION` + `CIRCLE`/`ELLIPSE`/`ARC` 行计数 > 0；
`igs`：D 记录里 **126/128/144 三者齐全**。

**判定：更强。** `curved > 0` 单看偏弱（只数个数），但它被「200 + 正确 content-type + 该通道特有实体」
夹住，且 `igs` 是实体类型三重判据；旧断言只查「是不是 501」。**记录一条口径提示**：`hlr_svg`/`hlr_dxf`
的「真弧」证据靠的是**计数**，真正把半径钉死的是内核侧 `the_fillet_rims_project_as_exact_arcs_of_the_model_radius`
（见 §4.3）。实现方已在 REPORT 里补了这句话（`f250b4d`），与本次审查一致。

#### 改动 3 — `crates/aether-app/tests/wp_w10_cli_selection.rs::face_pair_measurement_is_refused_instead_of_approximated`

旧：`measure --faces 2,7` → `code == 3` + reason 含 `face pair` + detail 含 `内核未暴露该路由/工具`。
新（同一函数三条行为）：

```rust
// (1) 空工作区：仍然拒绝，且理由诚实
assert_eq!(run.code, 3, …);
assert!(reason.contains("no evaluated solid"), …);
assert!(!reason.contains("内核未暴露") && !reason.contains("no route"), …);
// (2) 有几何 + 合法面对：内核自己的数，精确
assert_eq!(run.code, 0, …);
assert!((distance - 10.0).abs() < 1e-12, …);
assert_eq!(measured["data"]["exact"], Value::Bool(true), …);
assert_eq!(measured["data"]["error_bound_mm"].as_f64(), Some(0.0), …);
// (3) 有几何 + 非法面 id：仍然显式拒绝，且不泄漏距离
assert_ne!(run.code, 0, …);
assert!(reason.contains("99999") && reason.contains("does not exist"), …);
assert!(refused["data"].get("distance_mm").is_none(), …);
```

**判定：更强。** 旧断言只证明「这条命令会拒绝」；新断言同时钉住「合法输入必须给**精确**数（10.0，1e-12）」
「非法输入必须拒绝并点名」「拒绝信封里**不得**带 `distance_mm`」，还加了**反向断言**
（`!reason.contains("内核未暴露")`）防止退回旧话术。这是三处里最强的一处。

### 3.3 `docs/CLI.md`

`git diff e00604f..HEAD -- docs/CLI.md` = **4 处**（`measure` 行、退出码 `3` 行、注 1、`covered 14` 行），
与实现方声明一致。逐字比对二进制 usage：

```text
crates/aether-app/src/cli/selection.rs:
  "aether-app measure --from <x,y,z> --to <x,y,z>   |   aether-app measure --faces <a,b>   [--pretty|--compact]"
docs/CLI.md（`\|` 转义后）:
  "aether-app measure --from <x,y,z> --to <x,y,z>   |   aether-app measure --faces <a,b>   [--pretty|--compact]"
```

`usage_strings_match_the_binary_verbatim_once_each` 要求每个 `usage` 在文档中**恰好出现一次**，文档不可能
靠「把二进制 usage 缩成残句」通过——因为 usage 本身必须**完整可用**。实测：`measure --from/--to`、`--faces`
两条路径都能跑（§4.4），且互斥/单 id 两种误用都是 exit 2：

```console
$ aether-app measure --faces 2,7 --from 0,0,0      → exit 2  "--faces and --from/--to are mutually exclusive…"
$ aether-app measure --faces 1                     → exit 2  "--faces takes exactly two face ids… (got 1)"
```

**判定：只做「文档追二进制」，二进制帮助文本仍完整可用。**

### 3.4 契约

```console
$ git diff --numstat e00604f..HEAD -- crates/aether-contracts
30      0      crates/aether-contracts/src/contract_v3.rs
214     0      crates/aether-contracts/src/lib.rs
$ git diff e00604f..HEAD -- crates/aether-contracts | grep -E '^-' | grep -vc '^---'
0
$ grep -n "fn section_cut\|fn surface_analysis\|fn min_distance_subshapes\|fn export_iges_bytes\|fn extract_drafting_brep\|fn with_drafting_solid" crates/aether-contracts/src/*.rs
lib.rs:1260  fn section_cut(&self, _h: u64, _origin: [f64;3], _normal: [f64;3]) -> Result<SectionCutContract, String> { Err(...) }
lib.rs:1269  fn surface_analysis(&self, _h: u64, _face_id: u32, _u: f64, _v: f64) -> Result<SurfaceAnalysisContract, String> { Err(...) }
lib.rs:1279  fn min_distance_subshapes(&self, _a: u64, _b: u64, _faces_a: &[u32], _faces_b: &[u32]) -> Result<SubshapeDistanceContract, String> { Err(...) }
lib.rs:1293  fn export_iges_bytes(&self, _h: u64, _part_name: &str) -> Result<Vec<u8>, String> { Err(...) }
lib.rs:1304  fn extract_drafting_brep(&self, _h: u64) -> Result<DraftingBrepContract, String> { Err(...) }
contract_v3.rs:213  fn with_drafting_solid<R>(&self, _handle: u64, _f: impl FnOnce(&Self::AnalyticSolid) -> R) -> Result<R, String> { Err(...) }
```

**6 个方法全部带默认 `Err`**；`0` 删除行 ⇒ 既有 20 个 trait 方法与 `fallsbacks`/`backend_of`/`with_analytic_solid`
的签名一字未动。新增 5 个公开契约类型（`SectionCutContract` / `SurfaceAnalysisContract` /
`SubshapeDistanceContract` / `DraftingBrepContract` / `SurfaceContinuityTag`）。**判定：只增不改，成立。**

---

## 4. 真几何核验（派单 §3，全部由审查方自己复跑）

fixture 由审查方自己写（不用实现方文件）：

```aether
# P.aether —— 100×80×50，12 条凸边全 R1，OCCT 持有句柄
@param(group = "Body", min = 50mm, max = 200mm) param dx = 100.0mm;
… param dy = 80.0mm; … param dz = 50.0mm; … param r = 1.0mm;
let body = box(dx = dx, dy = dy, dz = dz) |> fillet(target = edges(convex), radius = r);
```

### 4.1 四条命令全部 exit 0

| 命令 | exit | 实测 |
|---|---|---|
| `export drawing_svg --file P.aether --out P_drawing.svg` | **0** | 130 453 bytes，`image/svg+xml` |
| `export hlr_svg --file P.aether --out A_hlr.svg` | **0** | 120 793 bytes，**sha256 `94865623…` 与实现方证据逐字节相同** |
| `export igs --file P.aether --out A_part.igs` | **0** | 52 974 bytes，**sha256 `9e6c9d15…` 与实现方证据逐字节相同** |
| `script`（eval + `measure --faces 1,24`） | **0** | `distance_mm = 50.0`、`exact = true`、`error_bound_mm = 0.0` |

> 附注（非缺陷）：`drawing_svg` 对**没有 `@param`/草图尺寸**的源会 409 拒绝
> （`the loaded program declares no @param length … a drawing would have to invent its dimensions`）。
> 这是既有设计（`drawing_seeds_from_source` 在 `active_drawing_solid` **之后**执行，基线同样如此），
> 不是本 WP 的回归；实现方的 `fixture_r1_box.aether` 带 `@param`，所以它的四条命令能全绿。
> Wave 2 门禁脚本补 fixture 时要注意这一点。

### 4.2 IGES 真实性：不是常量

```console
$ awk 'substr($0,73,1)=="D"{n++; if(n%2==1) c[substr($0,1,8)+0]++} END{…}' A_part.igs
type 126 = 26 ; type 128 = 26 ; type 144 = 26
$ awk 'substr($0,73,1)=="T"' A_part.igs
S0000001G0000003D0000156P0000493                       T0000001      # 156 = 26×3×2 一致
```

换模型（`60×40×20`，只有 4 条**顶边** R3，10 个面）：

```console
$ aether-app export igs --file B.aether --out B_part.igs   → exit 0，19 926 bytes
type 126 = 10 ; type 128 = 10 ; type 144 = 10
```

**26/26/26 → 10/10/10 跟着面数变**，证明计数来自实体表而不是常量。126 记录的参数指针（6/26/45/64/83/105/…/484）
各不相同，P 段 493 行是真实的极点/节点/权数据。仓库自己的 reader 回读一致由
`wp_k5_default_occt::occt_owned_handle_channel_refusal_is_explicit`（`import_iges_curves` + `nurbs_curve_count > 0`）
与 `iges_io::wp_18_2_exact_iges_tests::the_written_iges_is_read_back_by_the_crate_reader` 双重覆盖（均绿）。

### 4.3 SVG 弧：半径随模型半径走

```console
$ awk -F'[ ;]' '{for(i=1;i<=NF;i++) if ($i ~ /^A[0-9]/) print $i}' P_drawing.svg | sort | uniq -c
    100 A0.500,0.500          # 正视图：R1 × 1:2 = 0.500（圆）
     31 A0.500,0.289          # 等轴测：0.500 / √3 = 0.2887（椭圆，等轴缩短比）
$ … B_hlr.svg（60×40×20，R3）
     26 A3.000,3.000          # 正视图：R3 × 1:1
      2 A4.243,2.449
$ grep -c "^ELLIPSE$" P_hlr.dxf
131
```

- 等轴测那 31 条的长短轴比 `0.289/0.500 = 0.578 ≈ 1/√3 = 0.5774`，正是等轴测对圆的正交投影缩短比 ⇒ 不是折线伪装。
- **实现方 REPORT §2 #12 的计数与此不符**：它写「137 处 `A`」「88 条 `A0.500,0.500` + 49 条 `A0.500,0.289`」。
  审查方复核同一份 `raw/post_fix_drawing_svg.svg`：真正的弧命令是 **131 条**（`A0.500,0.500` **100** 条 +
  `A0.500,0.289` **31** 条），另 6 处 `" A"` 是文本节点（`A-A`、`AETHER-DRAWING-001`、`ANGLE`、`ASSUMED`、
  `AetherPart`）。⇒ 见 §8-P5（结论「真弧」不受影响，是台账数字错了）。
- 内核断言 `the_fillet_rims_project_as_exact_arcs_of_the_model_radius`（`auto_kernel.rs:2534`）实测通过：
  对**每一条** `Arc` 断言 `|semi_major - semi_minor| < 1e-9`，并断言存在 `|semi_major - 2.0| < 1e-9`
  （fixture = `100×80×50` + 4 条顶边 R2，所以模型半径就是 2.0）。弧来自 `projected_conic`（对精确 3D 圆锥
  投影的共轭半直径做 SVD），**不是对采样点做拟合**，所以 1e-9 的半径断言是真几何判据。
- **但**同一测试里「端点在曲线上」那段是用 `center/semi_major/semi_minor/rotation/start_angle` **反算**同一个
  参数式再验 `|p-c| == semi_major`——它与 `arc_point_at` 是同一公式，属**自洽校验**，不能独立证明弧端点落在
  投影后的模型曲线上。真正的独立性来自半径/轴比（见上）。⇒ 见 §8-P3。
- 「仅统计 `A` 个数」**不足以**证明真弧：`occt_mcp_smoke` 的 `curved > 0` 只能证明「有曲线」，半径/端点证据在
  内核侧那条测试里。实现方已在 REPORT 里明确写出这一口径（`f250b4d`），与本审查一致。

### 4.4 measure：精确、非常量、失败路径诚实

| 场景 | 实测 |
|---|---|
| `--faces 1,24`（底面 / 顶面） | `distance_mm = 50.0`、`exact = true`、`error_bound_mm = 0.0`、`point_a_mm = [99,1,-2.2e-16]`、`point_b_mm = [99,1,50.0]` |
| `--faces 10,11`（y=80 面 / y=0 面） | **`80.0`**、`exact = true`、`error_bound_mm = 0.0` ⇒ **不是常量 50** |
| `--faces 1,99999` | **exit 3**、`status 422`、`kind: refused`、reason = `min_distance_subshapes: face 99999 does not exist on this handle (valid ids are 1..=26)`、**`data = null`（无 `distance_mm`）** |
| 空工作区 `--faces 2,7` | **exit 3**、reason = `no evaluated solid is available to measure`（**不再**出现「内核未暴露该路由/工具」） |
| `--faces` 与 `--from/--to` 混用 | exit 2 |
| `--faces` 只给一个 id | exit 2 |

### 4.5 通道失败时仍诚实（破坏性验证的副产物）

把 `drafting_solid` 打断后，`/api/export/igs` 与 `/api/export/hlr_svg` 返回 **501** 且
`error` 里带真实原因（`the drafting B-Rep is unavailable: …`），**不是** 200 + 空字节。这条行为在 D2a 中被
直接观测到（§5）。

---

## 5. `OPEN-TESS-01`（派单 §4：只核「是否被诚实披露」）

### 5.1 三个数字全部独立复现

`cargo test -j 1 -p aether-kernel --features occt --lib wp_18_2 -- --nocapture`：

```text
OPEN-TESS-01: 100x80x50/R1 deficit 1.2005 % (395004.335090881 vs 399803.90554460906),
              20x20x10/R2  deficit 8.7408 % (3503.471297890151 vs 3839.0324049839396)
```

单边控制组（审查方临时探针，`--features occt --test zz_review_probe_tmp`，跑完即删）：

```text
PROBE single-edge-R2: faces=7 edges=15 rebuilt=399931.327412288 backend=399931.327412287 relative=2.765339e-15
```

⇒ **0 / 1.2005 % / 8.7408 % 三点全部复现**，且「只有出现球面角片（12 边全倒）才偏、单边为 0」的归因成立。

### 5.2 没有被 20 % 护栏掩盖成「正常」

- `auto_kernel.rs:449–467` 的护栏注释（`:468` 是 `if relative > 0.20`）：明确写 **gross-failure guard,
  not a fidelity claim**、列出两组实测数字、指向 `OPEN-TESS-01`、写明「修好收回 1e-6」。
- `auto_kernel.rs:330–336`（`drafting_solid` 公开 doc）与 `:372–379`（第 3 条不变量）在 `f250b4d` 已统一为
  **20 % 临时失效护栏**，四要素（临时/非精度承诺/`OPEN-TESS-01`/修好收回 `1e-6`）写在同一段。
- 两个体积**都对外可见**：`DraftingBrepContract::rebuilt_volume_mm3` / `backend_volume_mm3`
  （`aether-contracts/src/lib.rs:886–891`），并由绊线用例断言二者有限、正、且 `backend > rebuilt`。

### 5.3 绊线测试：有，且修好必红

`auto_kernel.rs:2439`（`known_fillet_tessellation_defect_is_still_bounded_and_tracked`，OCCT 侧）：
断言 R1 相对误差 `> 1e-3`、R2 `> 1e-2`，注释写明「修好那天本测试必须红，据此把护栏收回 1e-6 并关闭
`OPEN-TESS-01`；不要靠调低断言来修红」。**判定：绊线成立，不是「记录在案」式的空话。**

---

## 6. 破坏性验证（派单 §5，4 组，亲手做，贴退出码）

所有探针行带 `REVIEW-PROBE` 前缀，改完立即还原；每组结束 `git status --porcelain` 为空、
`grep -rc REVIEW-PROBE crates/` 全为 0。

| # | 破坏点 | 期望 | 实测 | 还原后 |
|---|---|---|---|---|
| **D1** | `AutoKernel::min_distance_subshapes` → `Err` | `wp_w10_cli_selection::face_pair_measurement_is_refused_instead_of_approximated` 红 | **exit 101**，`wp_w10_cli_selection.rs:708` `a legal face pair must be measured`（left 3 / right 0） | **exit 0 绿** |
| **D2a** | `AutoKernel::drafting_solid` → `Err`（drawing/HLR/IGES/section 的真实依赖） | `wp_k5_default_occt` + `occt_mcp_smoke` 两条都红 | **exit 101 / 101**：`wp_k5_default_occt.rs:282` "…must now deliver the exact file, got **501**"；`occt_mcp_smoke.rs:198` "POST /api/export/hlr_svg … got **501**" | **exit 0 / 0 绿** |
| **D2b** | **只**把 `extract_drafting_brep` → `Err`（派单 §5.2 指定的那个） | 派单期望 drawing/hlr 红 | **app 两条仍绿（exit 0 / 0）**：drawing/HLR 通道不消费 `extract_drafting_brep`，它走 `drafting_solid`；红的是内核侧 3 条：`an_occt_handle_exposes_an_exact_verified_drafting_brep`、`known_fillet_tessellation_defect_is_still_bounded_and_tracked`、`the_five_channel_entries_answer_for_an_occt_owned_handle`（**11 passed / 3 failed**） | `--features occt --lib wp_18_2` **14 passed / 0 failed** |
| **D3** | 把改动 1 的 IGES 断言改回旧的 `501` | 该用例红 | **exit 101**，`wp_k5_default_occt.rs:282` `left: 200 / right: 501` | **exit 0 绿** |

**D2b 的结论要写清楚**：派单假设「`extract_drafting_brep` 是 drawing/hlr 的上游」，实测**不是**——它们是
`drafting_solid` 的消费者，`extract_drafting_brep` 是**报告通道**（`DraftingBrepContract`），由内核侧 3 条用例
守护。因此**正确**的破坏点选 D2a；D2a 已证明「实现一坏，两条 app 断言立刻变红」。D2b 不是缺陷，是通道分层
的实证（实现方已在 REPORT §2b 收录这条分层说明）。

---

## 7. 现场复跑（干净 HEAD `f250b4d`）

```console
$ git rev-parse HEAD
f250b4dbaf8f923db9c18f424e31640e39ea112e

$ cargo fmt --all -- --check                                             → 0
$ cargo clippy -j 2 --workspace --all-targets -- -D warnings            → 0（仅 2 行 aether-kernel-occt 的 cargo:warning 构建横幅）
$ cargo clippy -j 2 --workspace --no-default-features --all-targets -- -D warnings → 0
$ cargo test -j 1 -p aether-kernel                                       → 216 passed / 0 failed
$ cargo test -j 1 -p aether-mcp                                          →  78 passed / 0 failed
$ cargo test -j 1 -p aether-app                                          → 218 passed / 0 failed
$ cargo test -j 1 -p aether-kernel --features occt --lib wp_18_2          →  14 passed / 0 failed
```

**计数与实现方声明一致**（kernel 216 / mcp 78 / app 218），0 failed、0 ignored（日志里 `Doc-tests aether_kernel`
的 1 条 `ignore` 是文档代码块，不是测试用例，与本 WP 无关）。
`--features occt --lib wp_18_2` 是**默认特性下不编译**的 OCCT 侧用例（含五通道、真弧半径、`OPEN-TESS-01` 绊线），
实现方门禁里另跑过；审查方在最终 HEAD 上重跑仍 14/14。

---

## 8. 问题清单

| # | 位置 | 问题 | 阻塞? | 建议 |
|---|---|---|---|---|
| P1 | `crates/aether-contracts/src/lib.rs:889` | 公开契约文档写 `… differ by … (up to **1.2 %** on a fully filleted box)`，但实测 `20×20×10 R2` 全倒是 **8.7408 %**。契约文档**低报**了已知缺陷一个数量级，且没提 `OPEN-TESS-01` | **否**（两个体积字段本身正确、绊线在） | 改成 `up to 8.74 % (OPEN-TESS-01)` 或直接引用报告 §5 #1；与 `auto_kernel.rs:330` 的口径统一 |
| P2 | `crates/aether-kernel/src/auto_kernel.rs::min_distance_between_faces`（`:573`–`:604`） | 文档说「planar 面的三角形**就是**平面，所以 planar-planar 必精确」，但面内三角形沿**曲线裁剪边**是按 `EXACT_TESSELLATION_CHORD_TOL_MM = 0.05` 弦逼近的，面是**内缩**的；两个**非平行**平面上的最近点若落在裁剪边附近，真实距离可能比报出的更小，而代码此时仍给 `exact = true, error_bound_mm = 0.0` | **否**（本次核验的两对都是平行平面，10.0/50.0/80.0 精确无误；无用例覆盖斜交平面） | 二选一：把 `exact` 收窄为「两面平行或最近点在内点」，否则给 `error_bound_mm = chord_tol`；并补一对**斜交平面**用例 |
| P3 | `crates/aether-kernel/src/auto_kernel.rs:2582–2589`（真弧测试的端点检查） | 「端点在曲线上」用 `center + R(rot)·(a·cosφ, b·sinφ)` **反算**同一个参数式再验 `|p−c| == a`，与 `arc_point_at` 同源 ⇒ 自洽校验，不是独立证据 | **否**（半径 1e-9 + 轴比 √3 已是独立真几何判据，测试整体成立） | 端点检查改成「用 `HlrCurve2D::Arc::arc_span()` 的端点 vs 视图里同一条边的采样点」或删掉这句以免读者误以为它在验几何 |
| P4 | `docs/evidence/waves/WP-18.2/REPORT.md:97` | 仍写 `--features occt --lib wp_18_2` = **4 passed**（绊线加入后是 **5 passed / 14 总数**） | **否** | 更新为 5（或写 14） |
| P5 | `docs/evidence/waves/WP-18.2/REPORT.md` §2 #12（判据 12 行） | 写「**137 处 `A`**」「**88** 条 `A0.500,0.500` + **49** 条 `A0.500,0.289`」。复核同一份 SVG：**131** 条弧（**100** + **31**），另 6 处 ` A` 是文本。结论（真弧、0.289 = 0.5/√3、0.500 = R1×1:2）成立，但**数字与源文件不符** | **否**（结论不受影响） | 改为 131 = 100 + 31（用 `grep -oE 'A[0-9]+\.[0-9]+,[0-9]+\.[0-9]+'` 计数，不要数 ` A`） |
| O1 | `B_hlr.svg` 等轴测视图 | 等轴测视图的**缩放因子没有写进 SVG**：`R3` 模型的等轴测弧是 `4.243 = 3×√2`，而正视图是 `3.000`；长短轴比仍是 `1/√3`，说明是**真投影 + 未知视图缩放**，不是假弧。审查方按「真弧」记，但下游若按 `A` 的 rx 反推模型半径会**错 √2** | **否**（观察项） | 在 SVG 里写出每个视图的 scale（或把等轴测也用 1:1） |
| O2 | `docs/cli_parity.json:552/564` | 新增文案提到 `UI 侧的选中面接线仍是 pending（路由 WP-20.4 / WP-23.3）`——审查方无法在本仓验证该路由号 | **否** | 若路由号来自计划文本，建议在文案里注明出处 |

> 另记一条**非缺陷**：`with_analytic_solid` 对 OCCT 句柄仍答 `None`（contract D10 v3 invariant 3 未破），
> 由 `with_drafting_solid_answers_for_occt_and_keeps_with_analytic_solid_refusing` 钉住（实测通过）。

---

## 9. 审查方跑出的计数（供 Lead 对角）

| 项 | 数值 |
|---|---|
| 变更文件（`e00604f..f250b4d`） | 34（8 源 + 3 测试 + `docs/CLI.md` + `docs/cli_parity.json` + 21 证据） |
| 契约 | `+244 / −0`；6 个默认 `Err` 方法；既有签名变更 0 |
| 既有断言改动 | 3 处，**3/3 更强** |
| 新增 `#[test]` | 14（内核 OCCT 侧 5 + `hlr_drafting` 6 + `iges_io` 3）；删除 `#[test]` 0；新增 `#[ignore]` 0 |
| IGES（R1 盒 / R3 四边盒） | 126/128/144 = **26/26/26** / **10/10/10** |
| SVG `A` 段（R1 1:2 / R3 1:1） | 131（100 圆 + 31 椭圆√3）/ 26（+2 条等轴测） |
| 破坏性验证 | 4 组：D1 101→0、D2a 101/101→0、D2b 0/0 + 内核 3 红→14 绿、D3 101→0 |
| 探针残留 | 0（`grep -rc REVIEW-PROBE crates/` 全 0） |
| 复跑 | fmt 0 / clippy 0、0 / kernel 216 / mcp 78 / app 218 / occt-lib 14 |

**签发：可信。** 无阻塞项；P1–P4 建议在下一个 WP 或 `OPEN-TESS-01` 修复时一并收口。

---

## 核销（closure）— 2026-12-13，对象 `57a6dd5`

原结论**不变**（可信，0 阻塞）。本节记录对 P1–P5 的复核结果，全部在 `task/wp-18-2 @ 57a6dd5` 上实测
（工作树干净；`git log --oneline e00604f..HEAD` = `57a6dd5` / `bc8254b` / `f250b4d` / `48ca502`）。

### C1. P1 契约文档：**已关闭**

`crates/aether-contracts/src/lib.rs`（`DraftingBrepContract::rebuilt_volume_mm3`）现在同时具备六项：
①点名 `OPEN-TESS-01`；②两点实测 `1.20 %` / `8.74 %`（表格给出双方体积原值）；③声明
`backend_volume_mm3` 是权威值、重建体积只用于让差值**可测**；④`20 %` 明确写成「temporary gross-failure
guard, **not a precision promise**」；⑤修好后收紧到 `1e-6`；⑥drawing / HLR / IGES / section **不读**该体积。
不再出现 `up to 1.2 %`（`grep -n "up to 1.2" → 空`）。契约累计 diff 变为 **+266 / −0**（`30 + 236`；多出的 22 行
是文档变长，签名与字段仍一字未动）。**判：诚实。**

### C2. P4 `exact` 语义收紧：**已关闭**（不是只改文档）

代码：`exact = planar_a && planar_b && linear_trim_a && linear_trim_b`，`linear_trims` 逐 coedge 检查
`ExactCurve3D::Line`（`selected_face_triangles` 第三返回值）。审查方用**自己的探针**（跑完即删）构造反例：

| 反例 | backend | 距离 | `exact` | `error_bound_mm` |
|---|---|---|---|---|
| 40×40×10 板 + r5 通孔（analytic 布尔） | `Analytic` | 10.000000000 | **false** | **0.05** |
| 40×40×10 板（竖边先 R2 倒角→OCCT）再布尔减 r5 通孔 | **`Occt`** | 10.000000000 | **false** | **0.05** |

OCCT 反例的顶层平面在重建 B-Rep 里确实是「外环 4 直线 + 4 圆弧、内环 1 圆」——
`bounds[0].coedges = [line, circle, line, circle, line, circle, line, circle]`、`bounds[1] = [circle]`，
`exact` 因此降级。**圆弧裁剪的平面不再自称精确。** 同时，线裁剪平面仍 `exact=true, bound=0`（斜交用例
与盒体用例），语义双向自洽。**判：兑现。**

### C3. 斜交用例 oracle 独立性：**是**（审查方独立复算）

独立推导（与实现无关）：A = `[0,20]³`，其顶面 `z=20`；B = 同尺寸盒绕 +X 旋转 37° 后 `+30 mm`，
B 底面点 `(x, y, 0)` 映射为 `(x, y·cos37, 30 + y·sin37)`，`y∈[0,20]` ⇒ 最低边 `(x, 0, 30)`；
该边垂足 `(x, 0, 20)` 落在 A 顶面闭包内 ⇒ **解析值 10.0 mm**（边-面距离，不是包围盒差）。
审查方另写探针实测：`distance = 10.000000000000`、`exact = true`、`bound = 0`、
`point_a = [0,0,20]`、`point_b = [0,0,30]`，与解析值一致（rel = 0）。用例里还有 37°±1e-6 的法向夹角控制断言。
**判：解析值独立，不是拿实现反推。**

### C4. P2 / P3 / P5：主口径已改，残留 3 处旧数字（**非阻塞**）

- **P2 已改**：`REPORT.md` §2 #12 与「真圆角弧的判据」两处均改为 **131 = 100×`A0.500,0.500` + 31×`A0.500,0.289`**，
  与审查方实测一致。
  残留：`REPORT.md:126` 的用例表仍写「**"137 处 `A` 是真圆角弧"**的可证伪判据」；`:150` 仍写「所以 `137`
  这个数字只作为旁证」。
- **P3 已改**：「三层证据」第 3 条已如实标注端点检查是**自洽校验**、半径才是独立证据。
  残留：`:148` 的「判据口径」仍把「端点落在该曲线上」列为判准之一，与上条标注不一致。
- **P5 已改**：§2 #6b 现为 **15 passed**（`--features occt --lib wp_18_2`），审查方实测亦 15。
  残留：`:163` 的 D2b 行仍写「还原后 … = **14 passed**」。

### C5. 核销复跑（`57a6dd5`，干净树）

`fmt=0`、`clippy(default)=0`、`clippy(--no-default-features)=0`、`kernel=216/0`、`mcp=78/0`、`app=218/0`、
`--features occt --lib wp_18_2=15/0`。探针残留 0（`zz_review_probe_tmp.rs` 已删除，`git status` 干净）。

**核销结论：已关闭。** P1、P4 关闭；P2/P3/P5 主口径到位，余 3 处旧数字建议随下一次文档提交顺手清掉。

---

## 核销（gate fix）— 对象 `b7a7735`

背景：Wave 2 权威门禁 `TEST_ANALYTIC=101` —— `crates/aether-app/tests/wp_w10_cli_selection.rs:708` 在
`--no-default-features` 下失败，因为第 (2) 段「有几何 + 合法面对 → exit 0 / `distance_mm = 10.0`」假设了
OCCT 精确 B-Rep 能力。实现方改为按构建各自断言自己的真实行为。

### G1 `reason` 来源：**真实内核错误 + 产品语境**，不是写死匹配串

- **内核侧**：`min_distance_subshapes` 只有 `AutoKernel` 覆盖（`auto_kernel.rs:1902`），而该实现只在 `occt`
  feature 下编译；analytic 构建落到 `GeometryKernelTrait` 的**默认实现**
  `Err("min_distance_subshapes not implemented")`。
- **产品侧**（`crates/aether-mcp/src/tools.rs`，`?` 之前）：`.map_err` 只在**内核原句含 `not implemented`**
  时前置语境「needs a backend that carries the exact B-Rep (contract v4.0 `min_distance_subshapes`)」，
  并把内核原句**原样**接在 `this build's kernel answered: {reason}` 之后；真实错误（未知面 id）不加工。
- **实测**（analytic 二进制，`cargo build -p aether-app --no-default-features`，脚本 eval + `measure --faces 1,2`）：
  exit **3**、`status 422`、`kind: refused`，reason 原文
  `the face-pair minimum distance needs a backend that carries the exact B-Rep (contract v4.0 `min_distance_subshapes`); this build's kernel answered: min_distance_subshapes not implemented`
  ⇒ 两个子串分别来自**产品语境**与**内核默认 `Err`**，内核措辞变了这条断言就会红（不会假绿）。
- 韧性提示（**非阻塞**）：触发条件是 `contains("not implemented")` 的字符串启发式；建议日后换成类型化的
  capability 错误，而不是匹配文本。

### G2 两构建实测

| 构建 | `--test wp_w10_cli_selection` | 完整 `aether-app` |
|---|---|---|
| occt（默认） | **20 passed / 0 failed** | **218 / 0** |
| analytic（`--no-default-features`） | **20 passed / 0 failed** | **171 / 0** |

- analytic 的拒绝信封**没有 `distance_mm` 字段**：对整条 JSON `grep -c distance_mm` = **0**（不是 `null`，
  也不是 `0.0`）；同一次脚本里 `eval` 仍 `ok:true`（工作区确有实体）、`measure` `ok:false`。
- `aether-mcp` 78 / 0（`tools.rs` 的改动未改变计数）；本 diff 删除 `#[test]` = 0。

### G3 第 (1)/(3) 段**未被 gate**

- **(1) 空工作区**：整段无任何 `cfg`，两个构建都执行。
- **(3) 非法面 id**：`ok:false`、不含 `no evaluated solid`、信封无 `distance_mm` 三条**均无 `cfg`**；
  只有「点名 `99999` 且 `does not exist`」一条追加了 `#[cfg(feature = "occt")]`——因为在 analytic 构建里
  `?` 在面 id 校验**之前**就返回能力缺口，该构建**不可能**点名 id。这是「不编造」，不是「跳过」：
  该构建仍然证明了拒绝、不泄漏数值、不冒充空工作区。
- **证据**：两构建日志都出现 `test face_pair_measurement_is_refused_instead_of_approximated ... ok`，
  用例总数未变（20）。

**核销结论：已关闭（gate fix）。** 回归根因消除；两个构建各自断言自己的真实行为，analytic 分支点名的是
真实内核错误而非写死的匹配串。


