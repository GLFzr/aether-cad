# WP-S8 独立审查（补审查）

> 审查代理：rev-bf2（无实现记忆；仅依据仓库、原始证据、复跑与独立产品探针）。
> 初版提交 `c3f723b`（含 B1/B2 两条【必修】）。**复审 2026-12-07 20:15–20:30**：WP-K11 follow-up（修复 `d51987f` + 证据 `dc0b748`，merge `d17dfff`）处置 B1/B2 后，按 Lead 要求在 master（`G:\newcad\.worktrees\lead-master`，HEAD `1550024`）复核并更新本文件。
> 纪律：复审只改本文件；未修改任何产品代码、测试或其它证据；未执行 `git checkout/reset/stash/rebase`。

## 审查对象与基线

| 项 | 值 |
|---|---|
| WP | WP-S8「交付一致性门」（A06 / A07 / A08） |
| 实现 commit | `ef46b17`（feat(kernel): tolerance-driven facet delivery + STEP arc-parameter roundtrip fix；父 `92af7b5`）；收尾 `af64686`（clippy，无行为变化） |
| 合并 commit | `084826a`（merge；第二父 `749a494`，第一父 master `e306129`） |
| proven-red 基线 | master `fe48a35`（worktree `WP-S8-red`，产品代码未改，只拷入测试/探针） |
| 声明 scope（PLAN_V3 §4.2） | `crates/aether-kernel/src/{exact_tessellator,step_io}.rs` |
| 实际改动 | 产品：`exact_tessellator.rs`(+439/−72)、`tessellator.rs`(+81)、`step_parser.rs`(+66/−30)、`lib.rs`(+5)；**`step_io.rs` 未改**。测试：新增 `crates/aether-kernel/tests/wp_s8_delivery_consistency.rs`（4 tests）。证据：`docs/evidence/waves/WP-S8/**` + `docs/evidence/gate_s/case_change_records/WP-S8.json` |
| 契约 / `tools/gate_s/**` | 0 改动（`git diff --stat e306129 749a494 -- crates/aether-contracts tools/gate_s` 为空） |
| 初版复跑基线 | master `875d667`（aether-kernel 源码与 `f1c584b` 零差异） |
| B1/B2 处置（复审对象） | `d51987f`（fix(kernel+app): disclose open delivery meshes + product-channel regression tests）、证据 `dc0b748`，merge `d17dfff`（第二父 `bddfe16`；13 files +1370）；证据 `docs/evidence/waves/WP-K11/FIX_delivery_regression.md` + `raw/**` |
| 复审基线 | master `1550024`（lead-master worktree；`d17dfff` 为祖先）；私有 `CARGO_TARGET_DIR=G:/newcad/target/rev-bf2` |

范围判定：三条判据测试 + 支撑断言都在新测试文件内；但 `step_parser.rs`（A08 根因）、`tessellator.rs`（交付通道接线）、`lib.rs`（re-export）不在 §4.2 声明 scope（见 B4）。

## 逐条核对表

| # | 声明 | 证据位置 | 判定 |
|---|---|---|---|
| 1 | `volume_triangulates_consistently`：snapshot volume == STL 散度积分 == STEP 重解析，1e-6（配置 1e-5 mm 弦高） | `crates/aether-kernel/tests/wp_s8_delivery_consistency.rs:179-256`；`docs/evidence/waves/WP-S8/green_wp_s8_acceptance_tests.txt`；复跑 | **PASS（kernel 层）**：三通道两两断言（`:214-228`）；STL 通道从**文件文本**重新解析积分（`:84-109`），STEP 通道从写出字节重新解析（`:111-122`）。实测 reported=116544.000000 / STL=116544.023930 / STEP=116544.000000（report `volume_rel_err`=2.056e-7）。REPORT §5-4 如实说明默认 0.05 mm 下 1e-6 不可达（D-028 口径）。**注**：该测试的 STL 通道用 `snap.main_solid_mesh`（`:201`），不覆盖产品 `solid_mesh` 导出通道；产品通道的一致性现由 WP-K11 新增的 app 测试钉住（见 #11）。 |
| 2 | `step_roundtrip_rel_error_below_1e6`：自家 writer→parser 往返 <1e-6 | 测试 `:258-301`；`proven_red_baseline_a08.txt`；复跑 | **PASS**：in_memory=373544.301851 → reimported=373544.301983，相对 **3.555e-10**；重解析 B-Rep `validate_closed_manifold().is_ok()`、面数保持 12。基线红 +2.829845e-3 + `Edge 175 start point mismatch` 见 `proven_red_baseline_a08.txt`。 |
| 3 | `facet_tolerance_is_reported`：可配置 + 默认 0.05 + 实测上报 + 非法值拒绝 | 测试 `:332-442`；`proven_red_baseline_probe.txt`；复跑 | **PASS**：default=0.05；R500 实测 0.049616 mm（≤0.05，三角 156→888）；收紧 1e-4 后实测 1.0e-4、三角 3076、体积相对误差 4.107e-3→1.110e-5；0/负/NaN/∞ 均 `Err`（`:418-430`）。基线固定 40 段、R500 sagitta 1.541333 mm 见红探针。 |
| 4 | 面 `surface_kind` 与几何一致 | 测试 `:448-556` | **PASS**：11 个 Plane 面（顶点共面 + 网格法向平行）+ 1 个 Cylinder 面（顶点到轴垂距=半径、`cylinder_radius_mm` 一致）。metadata 的 `surface_kind` 由 `kind_tag()` 同源导出（`brep.rs:2588-2604`），该子断言偏同源；几何断言独立成立。测试打印的容差 `5.000e-2` 与实际断言 `1e-6` 不符（B5，纯打印错误）。 |
| 5 | proven-red 真实（非"编译不过就算红"） | `docs/evidence/waves/WP-S8/proven_red.json`；`proven_red_baseline_{a08,probe,acceptance_compile}.txt` | **PASS**：A08 为运行期红（exit 101，+2.829845e-3）；A06/A07 为编译期红（11 errors，exit 101）+ 只依赖基线 API 的行为探针量化（圆柱 −4.107e-3、loft +1.038e-1、R500 40 段/sagitta 1.541333 mm）。 |
| 6 | REPORT 数字与 raw 日志一致 | REPORT §1/§2/§3 vs 上述日志 | **PASS（一处口径注记）**：三通道、A07、A08、84/110/80 passed 均与日志一致；"三条通道最大相对误差 2.056e-7" 的 2.056e-7 是 report 的 `volume_rel_error` 字段，按打印值两两最大误差为 2.053e-7（量级/结论不变）。 |
| 7 | `fixed=3 / resolved=3 / not_covered=0` 齐全且诚实 | REPORT 首段/§5 | **PASS（注记）**：三数齐全；`not_covered=0` 的依据是 A06/A07/A08 能力均落地、缺口归为"契约/仪器集成"（§5-1/§5-2/§5-5），A07 契约出口延期有 D-028 裁决。§5-3/§5-4 披露了 B-spline 极紧容差与默认容差误差；交付网格非水密原未披露（初版 B2），现由 WP-K11 follow-up 显式披露（见 #12）。 |
| 8 | 既有测试一个不少 / 未放宽 | `git diff --name-status e306129 749a494 -- 'crates/**/tests/**'` | **PASS**：只新增 1 个测试文件，无既有测试改动。 |
| 9 | 契约未碰 | `git diff --stat ... -- crates/aether-contracts` | **PASS**（0 行）。 |
| 10 | Gate-S 黑盒可表达 | `docs/evidence/waves/WP-S8/gate_s_case_draft.json`；`docs/evidence/gate_s/case_change_records/WP-S8.json`；`docs/evidence/gate_s/report_baseline_v3.json` | **部分**：冻结 `C-AUDIT-A06-loft-stl` 仍 LIE（默认 0.05 mm 下 1e-6 不可达，与 D-028 一致）；A07 容差参数与报告字段未进产品面；A08 所需 STEP 导入入口**当前 master 已由 WP-D5 提供**（REPORT §5-2 的阻塞陈述已过时），黑盒 A08 用例现在可落地（B6 建议）。 |
| 11 | "报告的体积与交付的 STL 描述同一个几何"（REPORT §1-2；初版判 FAIL，B1） | **复审**：`tessellator.rs:419-446`（`stored_mesh_matches_delivery_report`）、`:680-686`（缓存守卫）、`:1409-1458`（B2 披露）；`crates/aether-app/tests/wp_k11_delivery_consistency.rs`；`docs/evidence/waves/WP-K11/FIX_delivery_regression.md` + `raw/delivery_probe_{before,after}_fix.log`；本次独立产品探针 | **已满足（已修复）**：缓存复用前校验 stored mesh 三角数 == `report.triangle_count` 且散度积分体积 == `report.tessellated_volume_mm3`（1e-9 相对），不匹配即从 exact B-Rep 重新三角化。复审复跑 `wp_k11_delivery_consistency` **2/2 PASS**；独立产品探针（lead-master 重建二进制 sha256 `be8ddc38…`）：loft snapshot 604 tri/116,662.4265 vs STL 604 tri/116,662.4267（rel **2.364e-9**；修复前为 20 tri/128,640、+10.38%）；cylinder 216/216（rel 2.277e-9；修复前 156 tri）、box 12/12（0）、box-hole 176/176（8.79e-10）。Cylinder 也由修复前的 156→216（历史内部网格 vs 交付网格）恢复一致。 |
| 12 | 交付网格质量（B-spline 体；初版判 FAIL/未披露，B2） | **复审**：`tessellator.rs:374-411`（`delivered_mesh_boundary_edge_count`）、`:1443-1458`（`representation_honesty.degraded` 披露）；`crates/aether-app/tests/wp_k11_delivery_consistency.rs::open_delivery_mesh_is_disclosed_not_silent`；`FIX_delivery_regression.md` §2；`raw/b2_attempt_watertight_mesh.log`、`raw/b2_attempt_chassis_regression.log`；本次独立产品探针 | **已满足（处置口径：not_covered + 显式披露）**：非水密本身**未修**（loft 仍 304 welded boundary edge），但已不再静默：`snapshot.representation_honesty.degraded=true`，reason 含真实 boundary 数（"…304 boundary edge(s)…"）；`is_watertight` 保持 solid 级语义（exact B-Rep 闭合）。独立探针复现 degraded=true + reason 含 "304 boundary edge(s)"；box/cylinder/box-hole 均 0 boundary 且 degraded=false。水密化尝试（1196 tri/0 boundary）把 loft 体积从 116,662 改到 118,360 且触发 `chassis_boundary_eval` 冻结基线 0→6 WARN（Porsche 车体干涉），因此回退并把回退证据入仓——属带证据的 not_covered，不是静默接受。 |
| 13 | OCCT 后端 A07 未接线 | `crates/aether-kernel-occt/src/*` 无 `facet_tolerance`；REPORT §5-5 | **PASS（已披露）**。 |
| 14 | A07 报告未进 snapshot/契约 | `crates/aether-contracts/**` 无 facet 字段；REPORT §5-1；D-028 | **PASS（已披露，延期有裁决）**。 |
| 15 | 第三方读回 | 独立产品探针 `target/tmp/rev_probe3_step_import.out`；REPORT §5-6 | **部分**：loft 解析 writer 写出的 AP242 STEP 经 OCCT 独立读回 volume=116544.0（rel 5.7e-15）、watertight；但 A08 的自家 writer→parser 结果仍无第三方 CAD 复读（§5-6 已披露）。 |

## 实测复跑

初版环境（照任务口径）：

```bash
cd /g/newcad
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1
export CARGO_TARGET_DIR=G:/newcad/target
```

初版复跑（master `875d667`；结论仍有效）：

| 构建 | 命令 | 结果原文（尾部） |
|---|---|---|
| default | `cargo test -j 1 -p aether-kernel --test wp_s8_delivery_consistency` | `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.46s` |
| analytic | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-kernel --no-default-features --test wp_s8_delivery_consistency` | `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.61s` |

`-- --nocapture` 关键实测值（与 WP 证据 `green_wp_s8_acceptance_tests.txt` 一致）：

```
A06/A07/A08 delivery gate: reported=116544.000000 stl=116544.023930 step=116544.000000 facets=22780 chord_tol=1.0e-5 measured_sagitta=1.387e-2 volume_rel_err=2.056e-7
A08 STEP round trip: in_memory=373544.301851 reimported=373544.301983 relative=3.555e-10
A07 facet tolerance reported: default=0.05mm r500(measured sag=0.049616mm, tris=888) -> tightened=1e-4mm (measured sag=0.000100mm, tris=3076, volume_rel_err 4.107e-3->1.110e-5)
surface kinds verified: 11 planar (coplanar, normal parallel) + 1 cylindrical (constant radius, |r-R| <= 5.000e-2 mm)
```

### 复审（2026-12-07，master `1550024`）

环境：`cd G:/newcad/.worktrees/lead-master`；其余同上，但 `CARGO_TARGET_DIR=G:/newcad/target/rev-bf2`（私有，避免与其他代理共享 target 互相重建）。

| 构建 | 命令 | 结果原文（尾部） |
|---|---|---|
| default | `cargo test -j 1 -p aether-kernel --test wp_s8_delivery_consistency -- --nocapture` | `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.49s`；A06/A07/A08、A07、A08、surface kinds 四行数字与初版**逐字相同**（2.056e-7 / 3.555e-10 / 0.049616 mm/888→3076 / 11+1） |
| default | `cargo test -j 1 -p aether-app --test wp_k11_delivery_consistency -- --nocapture` | `test result: ok. 2 passed; 0 failed; ... finished in 0.18s`；`WP-K11 delivery channels: loft_s07b: snapshot=604tri/116662.426471, stl=604tri/116662.426747, rel=2.36e-9; box: 12/400000.000000, 12/400000.000000, rel=0.00e0; cylinder: 216/169277.246127, 216/169277.246513, rel=2.28e-9; box_with_hole: 176/384356.551099, 176/384356.550761, rel=8.79e-10;`（`open_delivery_mesh_is_disclosed_not_silent` 亦 ok） |

独立产品探针（不 import kernel/test 代码，只走 shipped HTTP API；脚本/输出 `target/tmp/rev_bf2_product_probe.py|out`；二进制 `target/rev-bf2/debug/aether-app.exe`，sha256 `be8ddc380221219feac9c97bb8029c495cec46b046f7d9ec389fb686d8e01906`，mtime 20:24:46）：

| 形状 | snapshot | `/api/export/stl` | 体积 rel | welded boundary | degraded |
|---|---|---|---|---|---|
| s07b loft | 604 tri / 116,662.4265 | 604 tri / 116,662.4267 | **2.364e-9** | 304 | **true**（reason 含 "304 boundary edge(s)"） |
| box | 12 / 400,000.0000 | 12 / 400,000.0000 | 0 | 0 | false |
| cylinder ⌀60×60 | 216 / 169,277.2461 | 216 / 169,277.2465 | 2.277e-9 | 0 | false |
| box − ⌀20 通孔 | 176 / 384,356.5511 | 176 / 384,356.5508 | 8.79e-10 | 0 | false |

门禁上下文：初版审查时 W6b 因 `aether-kernel-occt/tests/fatal_defects.rs` 未 feature-gate 而 `TEST_ANALYTIC=101 / ALL_GATES=0`（与本包无关，`875d667` 已修，W6c 后全部测试套件为 0，仅 test-name 台账 63 条差异未清）。本次复审未重跑整门禁，只按 Lead 要求复跑上述两条测试与产品通道探针。

## 阻塞项

（原两条【必修】B1/B2 已在复审中关闭；以下保留处置结论与剩余建议。）

- **B1【已满足（复审关闭）】** 原【必修】产品交付通道回归（owner：WP-K11）：已由 `d51987f` 修复——`delivery_tessellation` 复用缓存前校验 stored mesh == facet report 描述的交付网格（三角数 + 散度体积 1e-9 相对），不匹配即重新三角化；新增产品通道级回归测试 `crates/aether-app/tests/wp_k11_delivery_consistency.rs`（4 形状、两通道三角数+体积）。复审复跑 2/2 PASS，独立产品探针 4 形状全部一致（loft 604/604 rel 2.4e-9，修复前 +10.38%）。K11 性能收益未回退（`raw/wp_k11_perf_after_fix.log`：48 孔 0.510 s / 29 步 1.354 s / 响应 495,221 B）。
- **B2【已满足（复审关闭；处置=not_covered + 显式披露）】** 原【必修】B-spline/loft 交付网格非水密：非水密本身未修（304 boundary edges），但已由 `d51987f` 在产品面显式披露（`representation_honesty.degraded=true` + 真实 boundary 数，`tessellator.rs:1443-1458`），并有 e2e 断言 `open_delivery_mesh_is_disclosed_not_silent`；水密化尝试因改变方盒体积/触发底盘冻结基线失败而回退，证据 `raw/b2_attempt_*.log`。**残余（B9）**：B-spline 交付网格水密化仍是 not_covered。
- **B3【建议】** `FacetToleranceReport::applied_chord_tol_mm` 文档声称"cap 命中时会不同于 request"（`exact_tessellator.rs:1191-1193`），但两处构造恒等于 request（`:1522`、`:2064`）；实测字段诚实，建议让 applied 反映 cap 后实际值或删除该字段。
- **B4【建议】** scope 例外需 Lead 追认：`step_parser.rs`（A08 根因）、`tessellator.rs`（交付通道接线）、`lib.rs`（re-export）不在 §4.2 声明 scope，但都是达成三条判据所必需；REPORT §4 披露了文件清单但未按"scope 例外"申报。
- **B5【建议】** `face_surface_kinds_match_geometry` 打印把实际断言上限（1e-6）写成 `applied_chord_tol_mm`（0.05）：日志出现 `|r-R| <= 5.000e-2 mm`，会误导证据读者；建议改打印 `allowed`。
- **B6【建议】** A07 报告仍未进 `ConstructiveStepSnapshot`/契约（D-028 已裁决延期，需单开契约小 WP）；冻结 Gate-S `C-AUDIT-A06-loft-stl` 仍 LIE，需 gate owner 按 `case_change_record` 落地；A08 的黑盒入口已由 WP-D5 提供（`POST /api/import/stp`），建议补 A08 黑盒用例。
- **B7【建议】** A08 第三方 CAD 复读仍缺（REPORT §5-6 已披露）；本次 OCCT 读回只覆盖 writer 侧（loft STEP），未覆盖 parser 侧。
- **B8【建议】** open-mesh 披露只出现在 `/api/evaluate` 的 snapshot（`representation_honesty`）；MCP `aether_export_manufacturing_bundle` 的 `bundle_info` 未携带该披露（`crates/aether-mcp/src/tools.rs` 无 representation honesty 字段）。若要求"任一交付通道自证"，需另开小 WP 把 D17 honesty 接进 bundle。
- **B9【建议】** B-spline/loft 交付网格水密化的真实修法（边界一致三角化）需接受/重基线底盘干涉冻结用例（K11 §7-1）；建议由 WP-S8 follow-up 或新写域 WP 处理，并可在 Gate-S 增加 `delivery_mesh_watertight` 断言（K11 §7-2）。

## 结论

**可信（附剩余建议）** — 原两条【必修】已在 master `1550024` 上独立复核关闭：B1 产品交付通道回归由 `d51987f` 修复（4 形状两通道三角数/体积一致，loft 604/604 rel 2.4e-9，修复前 +10.38%），B2 以 not_covered + `representation_honesty.degraded` 显式披露（304 boundary edges，水密化尝试的回退有证据）；WP-S8 三条判据复跑全绿且数字与初版一致，剩余 B3–B9 均为建议，不阻塞。
