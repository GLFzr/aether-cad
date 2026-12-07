# WP-S8 独立审查（补审查）

> 审查代理：rev-bf2（无实现记忆；仅依据仓库、原始证据、复跑与独立产品探针）。2026-12-07。
> 纪律：只新增本文件；未修改任何产品代码、测试或其它证据；未执行 `git checkout/reset/stash/rebase`。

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
| 本审查复跑基线 | master `875d667`（`git diff f1c584b 875d667 -- crates/aether-kernel` 为空；`875d667` 仅给 `aether-kernel-occt/tests/*` 加 feature gate） |

范围判定：三条判据测试 + 支撑断言都在新测试文件内；但 `step_parser.rs`（A08 根因）、`tessellator.rs`（交付通道接线）、`lib.rs`（re-export）不在 §4.2 声明 scope（见 B4）。

## 逐条核对表

| # | 声明 | 证据位置 | 判定 |
|---|---|---|---|
| 1 | `volume_triangulates_consistently`：snapshot volume == STL 散度积分 == STEP 重解析，1e-6（配置 1e-5 mm 弦高） | `crates/aether-kernel/tests/wp_s8_delivery_consistency.rs:179-256`；`docs/evidence/waves/WP-S8/green_wp_s8_acceptance_tests.txt`；本次复跑 | **PASS（kernel 层）**：三通道两两断言（`:214-228`）；STL 通道从**文件文本**重新解析积分（`:84-109`），STEP 通道从写出字节重新解析（`:111-122`）。实测 reported=116544.000000 / STL=116544.023930 / STEP=116544.000000（report `volume_rel_err`=2.056e-7）。REPORT §5-4 如实说明默认 0.05 mm 下 1e-6 不可达（D-028 口径）。**注**：STL 通道用的是 `snap.main_solid_mesh` 序列化（`:201`），不是产品 `solid_mesh` 导出通道，因此产品通道回归不可见（B1）。 |
| 2 | `step_roundtrip_rel_error_below_1e6`：自家 writer→parser 往返 <1e-6 | 测试 `:258-301`；`proven_red_baseline_a08.txt`；复跑 | **PASS**：in_memory=373544.301851 → reimported=373544.301983，相对 **3.555e-10**；重解析 B-Rep `validate_closed_manifold().is_ok()`、面数保持 12。基线红 +2.829845e-3 + `Edge 175 start point mismatch` 见 `proven_red_baseline_a08.txt`。 |
| 3 | `facet_tolerance_is_reported`：可配置 + 默认 0.05 + 实测上报 + 非法值拒绝 | 测试 `:332-442`；`proven_red_baseline_probe.txt`；复跑 | **PASS**：default=0.05；R500 实测 0.049616 mm（≤0.05，三角 156→888）；收紧 1e-4 后实测 1.0e-4、三角 3076、体积相对误差 4.107e-3→1.110e-5；0/负/NaN/∞ 均 `Err`（`:418-430`）。基线固定 40 段、R500 sagitta 1.541333 mm 见红探针。 |
| 4 | 面 `surface_kind` 与几何一致 | 测试 `:448-556` | **PASS**：11 个 Plane 面（顶点共面 + 网格法向平行）+ 1 个 Cylinder 面（顶点到轴垂距=半径、`cylinder_radius_mm` 一致）。metadata 的 `surface_kind` 由 `kind_tag()` 同源导出（`brep.rs:2588-2604`），该子断言偏同源；几何断言独立成立。测试打印的容差 `5.000e-2` 与实际断言 `1e-6` 不符（B5，纯打印错误）。 |
| 5 | proven-red 真实（非"编译不过就算红"） | `docs/evidence/waves/WP-S8/proven_red.json`；`proven_red_baseline_{a08,probe,acceptance_compile}.txt` | **PASS**：A08 为运行期红（exit 101，+2.829845e-3）；A06/A07 为编译期红（11 errors，exit 101）+ 只依赖基线 API 的行为探针量化（圆柱 −4.107e-3、loft +1.038e-1、R500 40 段/sagitta 1.541333 mm）。 |
| 6 | REPORT 数字与 raw 日志一致 | REPORT §1/§2/§3 vs 上述日志 | **PASS（一处口径注记）**：三通道、A07、A08、84/110/80 passed 均与日志一致；"三条通道最大相对误差 2.056e-7" 的 2.056e-7 是 report 的 `volume_rel_error` 字段，按打印值两两最大误差为 2.053e-7（量级/结论不变）。 |
| 7 | `fixed=3 / resolved=3 / not_covered=0` 齐全且诚实 | REPORT 首段/§5 | **PASS（有注记）**：三数齐全；`not_covered=0` 的依据是 A06/A07/A08 能力均落地、缺口归为"契约/仪器集成"（§5-1/§5-2/§5-5），A07 契约出口延期有 D-028 裁决。§5-3/§5-4 披露了 B-spline 极紧容差与默认容差误差。**但**交付网格闭合性未披露（B2）、产品交付通道回归未披露（B1，事后由 WP-K11 引入）。 |
| 8 | 既有测试一个不少 / 未放宽 | `git diff --name-status e306129 749a494 -- 'crates/**/tests/**'` | **PASS**：只新增 1 个测试文件，无既有测试改动。 |
| 9 | 契约未碰 | `git diff --stat ... -- crates/aether-contracts` | **PASS**（0 行）。 |
| 10 | Gate-S 黑盒可表达 | `docs/evidence/waves/WP-S8/gate_s_case_draft.json`；`docs/evidence/gate_s/case_change_records/WP-S8.json`；`docs/evidence/gate_s/report_baseline_v3.json` | **部分**：冻结 `C-AUDIT-A06-loft-stl` 仍 LIE（默认 0.05 mm 下 1e-6 不可达，与 D-028 一致）；A07 容差参数与报告字段未进产品面；A08 所需 STEP 导入入口**当前 master 已由 WP-D5 提供**（REPORT §5-2 的阻塞陈述已过时），黑盒 A08 用例现在可落地（B6 建议）。 |
| 11 | "报告的体积与交付的 STL 描述同一个几何"（REPORT §1-2） | 独立产品探针（`target/tmp/rev_probe2_delivery_vs_snapshot.py/.out`）；`tessellator.rs:598-618`；`git blame` | **FAIL（当前 master；非本包代码）**：s07b loft 经 `/api/evaluate` 后 `snapshot.main_solid_mesh`=604 tri / 116,662.43 mm³，而 `/api/export/stl` 交付 20 tri / **128,640.0 mm³**（相对自报 116,544 **+10.38%**）。根因：WP-K11 `acb8790` 给 `delivery_tessellation` 加"已有同容差报告则复用 stored mesh"缓存（`tessellator.rs:603-609`），而 loft 的 stored mesh 是历史 20-tri 蒙皮（`exact_features.rs:929-936` 只挂 `exact_brep` 不改网格）；`export_snapshot` 又会把交付报告写回句柄（`:1240-1242`），后续 `solid_mesh` 命中缓存即返回历史网格。**WP-S8 合并点（`084826a`）无此缓存，当时两通道一致**（v3 基线 12:35 观测 604 tri 可佐证）；该回归属 WP-K11，但使 A06 的产品面声明当前不成立。 |
| 12 | 交付网格质量（B-spline 体） | 独立产品探针（`target/tmp/rev_probe4_mesh_closure.out`）；`docs/evidence/gate_s/report_baseline_v3.json` | **FAIL/未披露**：同一 604-tri 交付网格有 **304 条 boundary edge**（1058 unique edges，非水密）；box/cylinder/box-bore 对照均为 0。冻结 Gate-S `C-AUDIT-A06-loft-stl` 的观察值 `watertight:false` 与之一致（`report_baseline_v3.json`）。REPORT §5-3 只披露"实测弦偏差可能高于请求值"，未披露网格开裂。 |
| 13 | OCCT 后端 A07 未接线 | `crates/aether-kernel-occt/src/*` 无 `facet_tolerance`；REPORT §5-5 | **PASS（已披露）**。 |
| 14 | A07 报告未进 snapshot/契约 | `crates/aether-contracts/**` 无 facet 字段；REPORT §5-1；D-028 | **PASS（已披露，延期有裁决）**。 |
| 15 | 第三方读回 | 独立产品探针 `target/tmp/rev_probe3_step_import.out`；REPORT §5-6 | **部分**：loft 解析 writer 写出的 AP242 STEP 经 OCCT 独立读回 volume=116544.0（rel 5.7e-15）、watertight；但 A08 的自家 writer→parser 结果仍无第三方 CAD 复读（§5-6 已披露）。 |

## 实测复跑

环境（照任务口径）：

```bash
cd /g/newcad
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1
export CARGO_TARGET_DIR=G:/newcad/target
```

| 构建 | 命令 | 结果原文（尾部） |
|---|---|---|
| default | `cargo test -j 1 -p aether-kernel --test wp_s8_delivery_consistency` | `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.46s` |
| analytic | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-kernel --no-default-features --test wp_s8_delivery_consistency` | `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.61s` |

`-- --nocapture` 复跑的关键实测值（default）：

```
A06/A07/A08 delivery gate: reported=116544.000000 stl=116544.023930 step=116544.000000 facets=22780 chord_tol=1.0e-5 measured_sagitta=1.387e-2 volume_rel_err=2.056e-7
A08 STEP round trip: in_memory=373544.301851 reimported=373544.301983 relative=3.555e-10
A07 facet tolerance reported: default=0.05mm r500(measured sag=0.049616mm, tris=888) -> tightened=1e-4mm (measured sag=0.000100mm, tris=3076, volume_rel_err 4.107e-3->1.110e-5)
surface kinds verified: 11 planar (coplanar, normal parallel) + 1 cylindrical (constant radius, |r-R| <= 5.000e-2 mm)
```

（与 WP 证据 `green_wp_s8_acceptance_tests.txt` 一致；A08 相对误差由 3.728e-10 微漂到 3.555e-10、in_memory 由 …844 漂到 …851，均来自其后 WP 的网格化改动，量级不变。）

独立产品探针（不 import kernel/test 代码，只走 shipped HTTP API；脚本/输出在 `target/tmp/rev_probe*.py|out`，二进制 `target/debug/aether-app.exe` sha256 `c6880a487f75ebed76e03fbfe8fc50f0156b8ab55e95640752afbf003da513bf`）：

- s07b `/api/evaluate` → `/api/export/stl`：20 tri / 128,640.0 mm³（B1）。
- s07b `/api/evaluate` 的 `main_solid_mesh`：604 tri / 304 boundary edges（B2）。
- s07b `/api/evaluate` → `/api/export/stp` → `POST /api/import/stp`（OCCT 读回）：volume 116544.0，rel 5.7e-15，watertight，AP242。

门禁上下文：W6b（`docs/evidence/waves/W6b/gates.summary`）`TEST_ANALYTIC=101 / ALL_GATES=0`，根因是 `aether-kernel-occt/tests/fatal_defects.rs` 未 feature-gate（与本包无关）；Lead 已在 `875d667` 修复并启动 W6c（审查时仍在跑）。本包两条判据测试在上述复跑中均绿，且不在 W6b 失败清单内。

## 阻塞项

**B1【必修】**（跨 WP；owner：WP-K11 缓存修复或 S8 follow-up）当前 master 上 A06 产品交付通道回归：loft 的 snapshot 交付网格 604 tri/116,662.43 mm³ 与 `/api/export/stl` 20 tri/128,640 mm³ 不一致（+10.38% vs 自报 116,544）。根因 `tessellator.rs:603-609` 的 delivery 缓存假设"有报告即 stored mesh 是交付网格"，而 `export_snapshot`（`:1240-1242`）会为任意 exact 句柄写报告，loft 的 stored mesh 是历史 20-tri 蒙皮。修复建议：缓存时同时保存交付网格本身，或校验 `report.triangle_count == stored mesh 三角数`，或只在 `tessellate_exact_result_with_report` 产出的句柄上启用缓存。修好后"STL 与报告同一几何"才在产品面成立。

**B2【必修】**（本包交付语义）B-spline/loft 体的交付网格非水密且 REPORT 未披露：604 tri 有 304 条 boundary edge。根因方向：B-spline 面在 `triangulate_axis_aligned_rect_uv` 只用 4 角 + 规则网格（`exact_tessellator.rs:2117-2134`），相邻面仍按边界环采样（每边 36 点，`:184`），网格边界点不重合 → T 型接缝。修复建议：B-spline 面按实际边界环三角化（或让网格边界点与相邻面采样一致），并在验收测试加"交付网格闭合"断言；REPORT 记边界。

**B3【建议】** `FacetToleranceReport::applied_chord_tol_mm` 文档声称"cap 命中时会不同于 request"（`exact_tessellator.rs:1191-1193`），但两处构造恒等于 request（`:1522`、`:2064`）。实测字段（`measured_max_chord_deviation_mm`/`within_requested_tolerance`）是诚实的；建议让 applied 反映 cap 后实际值，或删除该字段以免误读。

**B4【建议】** scope 例外需 Lead 追认：`step_parser.rs`（A08 根因）、`tessellator.rs`（交付通道接线）、`lib.rs`（re-export）不在 §4.2 声明 scope，但都是达成三条判据所必需；REPORT §4 披露了文件清单但未按"scope 例外"申报。建议按 WP-S12 先例由 Lead 明确签字。

**B5【建议】** `face_surface_kinds_match_geometry` 打印把实际断言上限（1e-6）写成 `applied_chord_tol_mm`（0.05）：日志出现 `|r-R| <= 5.000e-2 mm`，会误导证据读者；建议改打印 `allowed`。

**B6【建议】** A07 报告仍未进 `ConstructiveStepSnapshot`/契约（D-028 已裁决延期，需单开契约小 WP）；冻结 Gate-S `C-AUDIT-A06-loft-stl` 仍 LIE，需 gate owner 按 `case_change_record` 落地；A08 的黑盒入口已由 WP-D5 提供（`POST /api/import/stp`），建议补 A08 黑盒用例。

**B7【建议】** A08 第三方 CAD 复读仍缺（REPORT §5-6 已披露）；本次 OCCT 读回只覆盖 writer 侧（loft STEP），未覆盖 parser 侧。

## 结论

**有条件可信** — WP-S8 的三条判据在 kernel 层真实达成，red→green 与数字可复现，关键边界（默认容差下 1e-6 不可达、A07 契约缺口、B-spline 弦高）如实披露；但当前 master 上产品交付通道被 WP-K11 缓存回归破坏（B1）、B-spline 交付网格非水密未披露（B2）、scope 例外待追认（B4），修复/披露后方可在产品面宣称 A06 关闭。
