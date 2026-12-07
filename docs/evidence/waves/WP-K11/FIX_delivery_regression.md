# WP-K11 follow-up：产品交付通道回归修复（WP-S8 审查 B1 / B2）

> 触发：`docs/evidence/waves/WP-S8/REVIEW.md` B1（必修，owner 指向 WP-K11）、B2（必修/可带证据 not_covered）。
> 工作树 `G:\newcad\.worktrees\WP-K11`，分支 `task/WP-K11`，基线 master `167f7b1`，再合并至 Lead 指定 master。
> 环境：`CARGO_TARGET_DIR=G:/newcad/target/WP-K11`（robocopy 播种 `target/debug`）、`RUST_TEST_THREADS=1`、
> `cargo -j 1`、同机 Windows/MSYS2 debug 构建。原始日志：本目录 `raw/`。
> 收尾：已两次 `git merge master`（`95bfa6c` 含 WP-K9 全局容差；最新 `1550024` 含 WP-I2 PMI/容差修复，
> 合并提交 `fd96bbd`），并在最新合并后**全量复跑**：交付回归测试 2 passed、性能判据 **0.565 s / 1.425 s /
> 505,148 B**（全部 ≤ 阈值）、`cargo test -j 1 -p aether-kernel -p aether-app` = **359 passed / 0 failed
> （59 test binaries）**、`cargo fmt --check` 与 `cargo clippy --workspace --all-targets -- -D warnings` 均 exit 0。

## 0. 结论

- **B1 已修**：`delivery_tessellation` 现在验证“句柄 stored mesh 就是 facet report 描述的那张交付网格”才允许复用
  （三角数相等 + 散度积分体积 1e-9 相对相等）。四种形状的 snapshot 与 `/api/export/stl` 两通道三角数相等、
  体积相对误差 ≤ 2.4e-9（修复前 loft +10.38%、cylinder +0.19%）。
- **B2 未修（not_covered，已带证据+显式披露）**：B-spline/loft 交付网格仍有 304 条 boundary edge。曾实现
  “边界环一致 + 容差驱动内部 Steiner”的修法（loft 变水密：1196 tri / 0 boundary edge），但该改动让
  `chassis_boundary_eval` 冻结基线失败（车体干涉窄相从 0 变 6 条 WARN），影响面超出本 WP 且属 WP-S8 自己的
  交付语义；按要求回退，改为**显式披露**：`snapshot.representation_honesty.degraded=true`，reason 带真实
  boundary edge 数，绝不假装水密。`snapshot.is_watertight` 保持 solid 级语义（exact B-Rep 确实闭合），
  因此冻结 Gate-S `A-S7b-default/occt` 的 `watertight:true` 断言不被翻转；非水密事实由 degraded 字段显式承载。
- **K11 性能收益未回退**：48 孔 0.510 s（修复前 0.521 s）、29 步链 1.354 s（修复前 1.350 s）、默认响应
  495,221 B（修复前 495,255 B），均在阈值内。
- 新增产品通道级回归测试：`crates/aether-app/tests/wp_k11_delivery_consistency.rs`（2 tests），默认构建与
  `--no-default-features` analytic 构建都通过。

## 1. B1 根因与修法

**现象（修复前，master `167f7b1` 产品二进制）**

| 形状 | snapshot mesh | `/api/export/stl` | 体积相对误差 |
|---|---|---|---|
| s07b loft | 604 tri / 116,662.426 mm³ | **20 tri / 128,640.000 mm³** | **+1.027e-1（+10.38%）** |
| cylinder ⌀60×60 | 216 tri / 169,277.246 mm³ | **156 tri / 168,949.224 mm³** | 1.938e-3 |
| box 100×80×50 | 12 tri / 400,000.000 mm³ | 12 tri / 400,000.000 mm³ | 0（正常） |
| box − ⌀20 通孔 | 176 tri / 384,356.551 mm³ | 176 tri / 384,356.551 mm³ | 8.8e-10（正常） |

**根因**：WP-K11 在 `delivery_tessellation`（`crates/aether-kernel/src/tessellator.rs`）加了
“该句柄已有同容差 facet report 就复用句柄 stored mesh”的缓存。但 report 由**两个**生产者写入：
`tessellate_exact_result_with_report`（布尔结果——stored mesh 就是交付网格，复用正确）与
`export_snapshot`/`solid_mesh`（只是**测量**一次交付三角化，句柄 stored mesh 可能仍是历史内部网格）。
loft 的 feature（`exact_features.rs`）只挂 `exact_brep`、保留 20-tri 历史蒙皮；`/api/evaluate` 的 snapshot
先写了 604-tri 的交付 report，随后 `/api/export/stl`（走 `solid_mesh`）命中缓存返回 20-tri stored mesh →
两通道不一致。cylinder 同理（stored 156 tri vs 交付 216 tri）。

**修法（commit `fix(kernel): verify stored mesh really is the delivery tessellation before cache reuse`）**：
复用分支新增 `stored_mesh_matches_delivery_report(solid, report)`：
- stored mesh 三角数 == `report.triangle_count`；
- stored mesh 的散度积分体积 == `report.tessellated_volume_mm3`（相对 1e-9）。
不匹配就**从 exact B-Rep 重新三角化**（report 仍保留为“最近一次交付测量结果”，但不再被当作 stored mesh 的
凭据）。布尔结果句柄仍满足两条件 → 单次三角化加速保留（48 孔/29 步用时未变）。

**修复后（同一产品二进制重建，`raw/delivery_probe_after_fix.log`）**

| 形状 | snapshot tri | STL tri | 体积相对误差 | 备注 |
|---|---|---|---|---|
| s07b loft | 604 | 604 | **2.364e-9** | 304 boundary edges（B2，见 §2） |
| box | 12 | 12 | 0 | 0 boundary edges |
| cylinder | 216 | 216 | 2.277e-9 | 0 boundary edges |
| box_with_hole | 176 | 176 | 8.788e-10 | 0 boundary edges |

耗时（单次 HTTP，debug 构建）：loft evaluate 0.061 s / STL 0.019 s（修复前 0.074 / 0.007——修复前 STL 因为
交付的是错误的小网格更快，修复后多了一次正确的交付三角化）；box 0.002/0.002；cylinder 0.003/0.005；
box_with_hole 0.029/0.004。绝对量均为毫秒级，不影响性能判据（§3）。

## 2. B2 处置：not_covered（带证据 + 显式披露）

**现象**：loft 交付网格 604 tri 里有 **304 条 welded boundary edge**（顶点按 1e-6 mm 焊接后统计）；
box/cylinder/box-hole 均为 0。即同一交付网格不闭合。根因方向（审查给的方向经实测确认）：B-spline 面
`triangulate_axis_aligned_rect_uv` 只用 bbox 四角 + 规则网格，而相邻面按 36 点边界环采样 → 共享边顶点不重合，
T 型接缝。

**尝试过的修法（未合入，证据保留）**：把 B-spline 分支拆分——只有 4 顶点环才走 bbox 网格，>4 顶点环改走
边界环一致的 ear-clip + 容差驱动的内部 Steiner（`compute_interior_steiner_dims` 接受 `chord_tol`）。
实测（`raw/b2_attempt_watertight_mesh.log`）：loft 变 **1196 tri / 0 boundary edge / watertight**，B1 两通道
依然一致（1196/1196，rel 8.3e-9）。**但** `cargo test -p aether-app --test chassis_boundary_eval` 失败
（`raw/b2_attempt_chassis_regression.log`）：水密后的 Porsche 车体/loft B-spline 网格让干涉窄相检测出 6 条
真实车体干涉（WARN，92.27 mm 级），而冻结基线期望 0 clash。该基线属底盘包（WP-K11 写域外）且 B2 本身是
WP-S8 的交付语义项，故**回退修法**，按 Lead 指令记为 not_covered，并做显式披露。

**已实现的披露（合入）**：`export_snapshot` 对交付网格做 welded boundary-edge 审计；当 solid 声称闭合而交付
网格有 boundary edge 时：
- `representation_honesty.degraded = true`，`degraded_reason` 含真实 boundary edge 数：
  “the exact B-Rep is closed, but the delivered tessellation is not: **304** boundary edge(s) (B-spline/loft faces
  sample their boundary with a grid that does not reproduce the adjacent face's loop)...”；
- `snapshot.is_watertight` 保持 solid 级语义不翻转（exact B-Rep 闭合），故冻结 Gate-S `A-S7b-*` 的
  `watertight:true` 断言不变；非水密事实由 degraded 字段显式承载（不静默）。
- 新 e2e 测试 `open_delivery_mesh_is_disclosed_not_silent` 断言：loft boundary>0 时必须 `degraded==true` 且
  reason 含 "boundary"；box/cylinder/box-hole 必须 boundary==0、`degraded==false`。

## 3. 回归测试（产品通道级，不是 kernel API）

新增 `crates/aether-app/tests/wp_k11_delivery_consistency.rs`：

| test | 断言 | 结果（default / analytic） |
|---|---|---|
| `snapshot_mesh_and_stl_are_the_same_geometry` | 四种形状（s07b loft / box / cylinder / box-with-hole）：`POST /api/evaluate` 的 `snapshot.main_solid_mesh` 与 `POST /api/export/stl` 的三角数相等 + 散度积分体积 rel ≤ 1e-6；且三角数与冻结参考一致（loft 604 / box 12 / cylinder 216 / box-hole 176，防再次静默换网格） | **PASS / PASS** |
| `open_delivery_mesh_is_disclosed_not_silent` | loft：304 boundary edges 必须 `degraded=true` + reason 含 boundary；三种 exact-B-Rep 形状必须 0 boundary + `degraded=false` | **PASS / PASS** |

日志：`raw/delivery_e2e_test.log`、`raw/delivery_e2e_test_analytic_build.log`
（`cargo test -p aether-app --test wp_k11_delivery_consistency -- --nocapture`，
`--no-default-features` 变体同样 2 passed；测试文件不 import 任何 occt-gated 类型，两构建都可编译运行）。

## 4. 性能判据未回退

`cargo test -j 1 -p aether-app --test wp_k11_nary_boolean -- --nocapture --test-threads=1`
（`raw/wp_k11_perf_after_fix.log`）：

| 判据 | 上一次（WP-K11 结项） | 本次（B1 修复后） | 阈值 |
|---|---|---|---|
| `forty_eight_holes_under_2s` | 0.521 s | **0.510 s** | ≤2 s |
| `twenty_nine_step_chain_under_2s` | 1.350 s | **1.354 s** | ≤2 s |
| `evaluate_response_under_5mb` | 495,264 B | **495,221 B** | ≤5 MB |
| `nary_boolean_volume_matches_sequential_subtract` | rel 0.0，ghost parity | rel 0.0，60 面 == 60 面，ghost parity 1404==1404 | rel ≤1e-6 |

## 5. 既有套件 / WP-S8 判据

- `cargo test -j 1 -p aether-kernel -p aether-app` → **334 passed / 0 failed / 0 ignored（57 test binaries）**，
  `SUITE_RC=0`（`raw/kernel_app_suite_after_fix.log`）。无删除/跳过/放宽。
- WP-S8 交付一致性测试：`cargo test -j 1 -p aether-kernel --test wp_s8_delivery_consistency -- --nocapture`
  → **4 passed**（`raw/wp_s8_delivery_consistency_after_fix.log`），A06/A07/A08 数字与 WP-S8 报告量级一致。
- B2 修法尝试导致的底盘基线失败证据单独保留在 `raw/b2_attempt_chassis_regression.log`（回退后不再复现，
  见 §5 全套件 0 failed）。

## 6. 变更文件

| 文件 | 变更 |
|---|---|
| `crates/aether-kernel/src/tessellator.rs` | B1：`delivery_tessellation` 复用前校验 stored mesh == report 网格（三角数+体积）；B2：交付网格 boundary-edge 审计 + `representation_honesty.degraded` 披露 |
| `crates/aether-app/tests/wp_k11_delivery_consistency.rs` | 新增产品通道级回归测试（2 tests，四形状） |
| `docs/evidence/waves/WP-K11/FIX_delivery_regression.md`、`raw/**` | 本证据 |
| `docs/evidence/waves/WP-K11/REPORT.md` | 追加本 follow-up 的结论/证据索引 |

## 7. 未解决 / 需要 Lead 决策

1. **B2 本体仍是 not_covered**：B-spline/loft 交付网格非水密（304 boundary edges），已显式 degraded 披露；
   彻底修需要“边界一致 + 容差驱动”的 B-spline 三角化（试过，见 §2），并需接受/重基线底盘干涉冻结用例。
   建议由 WP-S8 follow-up 或新写域 WP 处理（本 WP 写域只到 kernel/app，且底盘基线属其他包）。
2. **Gate-S**：`A-S7b-*` 的 `watertight:true` 断言未被翻转（solid 级语义保持）；若 Lead 希望 Gate-S 直接断言
   交付网格闭合，需要 `response_bytes_lt` 之外再加 instrument 断言类型（如 `delivery_mesh_watertight`），
   属 gate_s 写域外，建议 gate WP 处理。
3. `C-AUDIT-A06-loft-stl` 仍是 WP-S8 已知 LIE（默认 0.05 mm 下 A06 的 1e-6 不可达，D-028 口径），本 WP 未改变
   其判定口径，只是把“两通道是否同一几何”在 B1 层面修正并加入回归测试。
