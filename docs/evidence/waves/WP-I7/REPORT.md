# WP-I7 报告（钣金 / M13，档 3）

- 分支：`task/WP-I7`；worktree：`G:/newcad/.worktrees/WP-I7`
- 基线（proven-red）：master `5841352`
- 修复提交：`40cf507`（代码+测试）；证据提交见 tip
- **fixed = 3**（M13 三个子缺陷：无真折弯几何 / 展开长度错 / 展开图 DXF 无尺寸无折弯线）
- **resolved = 1**（register `M13`：钣金能力已真实存在，闭式解 1e-6 举证）
- **not_covered = 3**（DSL/产品通道接线、Gate-S 可执行用例、多折弯精确 B-Rep）

## 1. 做了什么（逐条对应 §4 动作编号）

1. **钣金特征（真折弯几何）**
   - 新内核模块 `crates/aether-kernel/src/sheetmetal.rs`：
     `SheetMetalBendSpec { thickness, leg_a, leg_b, width, bend_radius, bend_angle, k_factor }`
     与 `build_l_bend_exact_brep` / `build_l_bend_solid` / `build_flat_plate_solid` /
     `SheetMetalFlatBlank`。L 形件由 **带圆弧的 2D 截面沿直线拉伸**构造成双域精确 B-Rep：
     16 顶点 / 24 边 / 10 面（2 封盖 + 6 平面侧壁 + **2 个真圆柱面**，半径 `r` 与 `r + t`），
     面积/体积/质心用精确几何的**闭式解**（体积另由精确镶嵌器的 Gauss 散度积分独立交叉验证，
     相对误差 < 1e-9）。
   - `SheetMetal3DPart::build_exact_single_bend()` 接入 `build_folded_3d_base()`：单折弯、无孔件走
     精确路径（可导出 `MANIFOLD_SOLID_BREP` + `CYLINDRICAL_SURFACE`）；多折弯/带孔件保留原
     loft 构造（见 §5）。
   - 产品级 API `crates/aether-assembly/src/sheetmetal.rs`：
     `sheetmetal_flange(thickness, length, bend_radius, bend_angle, k_factor)`（对称 L 形件，
     两腿均 `length`、带宽 `length`）与 `sheetmetal_plate(thickness, length, width)`。
2. **展开（K 因子）**
   - `BA = θ·(r + K·t)`（DIN 6935 / ISO 10135），展开长度 `L = 直边段 + BA`。
   - 修 `SheetMetal3DPart::unfold_to_flat_pattern()` 的展开公式：旧式 `leg - r - t + BA`
     **整整少 `r + t`**（本例少 4.5 mm），改为 `leg + BA`；折弯线落在折弯带中心线（距基板边 `BA/2`）。
   - `unfold_dxf(part)` 返回展开件、展开长度、逐折弯 BA、尺寸表与 DXF。
3. **展开图 DXF（可下厂）**
   - `SheetMetalFlatPattern::export_to_laser_dxf()` 重写为 AC1015(R2000) 图纸：
     图层 `CUT_OUTER` / `CUT_INNER` / `BEND_UP` / `BEND_DOWN`(虚线) / `DIMENSIONS` / `TITLE_BLOCK`；
     圆孔 `CIRCLE`；**原生 `DIMENSION` 实体**（每个带匿名 `*D<n>` 图形块，含尺寸线/界线/箭头/文字）；
     每折弯一条标注 `BEND LINE UP|DOWN <角度> DEG R<半径> [i/n]` 的折弯线（含两端垂直短划）；
     标题栏含零件名、`t/R/K`、展开长/宽、`BA = θ(R+Kt)`、单位。旧图层名与既有断言全部保留。
4. **非法参数 → Err**：`t ≤ 0`、`leg/width ≤ 0`、`r < 0`、`θ ∉ (0,180]`、`K ∉ [0,1]`、
   非有限值均返回错误并点名数值（kernel `validate()` + assembly `sheetmetal_flange`/`unfold_dxf`）。
5. **Gate-S 用例草案 + case_change_record**：`docs/evidence/waves/WP-I7/cases/wp_i7_sheetmetal.json`
   与 `docs/evidence/gate_s/case_change_records/WP-I7.json`（**未改 `tools/gate_s/**`**，红线遵守）。

## 2. 完成判据自检

命令统一为：
```
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"; export TMP='G:\newcad\target\tmp'; export TEMP="$TMP";
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-I7; export RUST_TEST_THREADS=1
cargo test -j 1 -p aether-assembly --test wp_i7_sheetmetal -- --nocapture
```

| # | 判据 | 实测值 | 结论 |
|---|---|---|---|
| 1 | `sheetmetal_unfold_matches_closed_form` | `BA=(π/2)(2.5+0.42·2)=5.246459731494954 mm`；**闭式 130.246459731494951 mm，实测 130.246459731494951 mm**（1e-6 判据下相对误差 0）；第二组 135°/K=0.33：闭式 132.445574589007805，实测同值 | 通过 |
| 2 | `sheetmetal_bend_geometry_is_manifold` | 折弯圆柱面半径 `[2.5, 4.5]`；体积闭式 **20879.645943005144**、实测 20879.645943005 mm³；面积闭式 **21721.637091580273**、实测 21721.637091580 mm²；STEP：`MANIFOLD_SOLID_BREP=1, FACETED_BREP=0, CYLINDRICAL_SURFACE=2, ADVANCED_FACE=10`（31632 B） | 通过 |
| 3 | `unfold_dxf_has_dimension_and_bend_lines` | DXF 5935 B；`DIMENSION` 实体 **3**（≥2）；`BEND LINE` 标注 **1** = 折弯数；折弯层 LINE = 3（1 折弯线 + 2 端划）；标题栏/切料层/单位齐全 | 通过 |
| 4 | 参数校验（动作 4） | 7 组非法参数全部 Err 且错误文本点名数值（`invalid_parameters_are_refused`，另 kernel 单测） | 通过 |
| 5 | 默认套件（合并 tip `551ea14`） | `cargo test -j 1 -p aether-assembly -p aether-kernel`：**39 套件 / 233 passed / 0 failed**；`-p aether-lang`：11 套件 / 48 passed / **1 failed**（**master 既有回归，非本 WP**，见 §5） | 部分（1 条红为 master 既有） |
| 6 | 新增测试 | assembly 新增 2 个集成测试文件（5 + 4 条），kernel 新增 3 条单测；既有测试文件未删未跳过 | 通过 |

## 3. proven-red（基线 master `5841352`）

在 `.worktrees/WP-I7-red`（detached `5841352`，**只拷入测试文件、不改产品代码**）运行，
三条判据均为"能编译、断言失败"的真红（非编译错误），原始日志
`docs/evidence/waves/WP-I7/proven_red_baseline_wp_i7_sheetmetal.txt`，结构化记录 `proven_red.json`。

| 用例 | 基线红（exit 101） | 修复后绿 |
|---|---|---|
| `sheetmetal_unfold_matches_closed_form` | 实测 125.74645973149495 mm vs 闭式 130.24645973149495 mm（相对误差 3.45e-2，短 4.5 mm = r+t） | 130.246459731494951 vs 130.246459731494951 |
| `sheetmetal_bend_geometry_is_manifold` | panic：`the bend must carry the inner cylindrical surface R = 2.5 mm, got []`（无任何圆柱面；无精确 B-Rep） | 圆柱面 `[2.5,4.5]`、体积/面积闭式 1e-6、STEP MANIFOLD+CYLINDRICAL |
| `unfold_dxf_has_dimension_and_bend_lines` | DXF 825 B、`DIMENSION`=0、`BEND LINE`=0 | DXF 5935 B、`DIMENSION`=3、`BEND LINE`=1 |

## 4. 影响面

- 新增：`crates/aether-kernel/src/sheetmetal.rs`、`crates/aether-assembly/src/sheetmetal.rs`、
  `crates/aether-assembly/tests/wp_i7_sheetmetal.rs`、`crates/aether-assembly/tests/wp_i7_sheetmetal_feature.rs`。
- 修改：`crates/aether-kernel/src/lib.rs`（注册模块）、`crates/aether-assembly/src/lib.rs`（注册模块）、
  `crates/aether-assembly/src/sheetmetal_3d.rs`（单折弯精确路径 + 展开公式修正 + `length_mm` 语义注释）、
  `crates/aether-assembly/src/sheetmetal_dxf.rs`（DXF 升级为重写式，保留旧 API/图层/断言）。
- **契约**：未触碰 `aether-contracts` / `T15.0b_contract.md`，未新增 trait 方法。
- **既有测试**：未删除、未跳过、未放宽；`sheetmetal_dxf.rs` 内联测试的既有断言（BA/BD 数值、
  `CUT_OUTER/CUT_INNER/BEND_UP/BEND_DOWN`、`CIRCLE`）全部保留，仅**追加** 3 条 WP-I7 断言；
  `sheetmetal_3d.rs` 既有测试未改，仍绿。
- **语义变更（需审查）**：`EdgeFlangeSpec.length_mm` 由"含折弯的外形长"明确为"折弯切点到翼缘端的
  直线段长"（只改注释语义 + 3D/展开两处读取；旧测试只断言 bend_line 数/DXF 关键字，不依赖该数值）。
- 未改 `crates/aether-app/**`、未改 `tools/gate_s/**`、未提交 master。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **【master 既有回归，非本 WP】`aether-lang --test wp_s4_invariants::chamfer_volume_change_sign_is_correct`
   在 master `5841352` 与我的合并 tip 均红**；在 `aaf2bcf`（WP-K11 合入前）绿。
   证据：`master_regression_5841352_wp_s4_failed.txt` / `preWP-K11_aaf2bcf_wp_s4_green.txt`。
   现象：chamfer 实测去料 19.086 mm³，期望区间 [100,600] mm³（闭式 200），报"outside bounds"，
   但测试要求错误文本说明方向违规。判断为 **WP-K11 的布尔/镶嵌改动影响了 chamfer 体积测量**。
   需要 WP-K11 负责人或 Lead 决策修复归属；WP-I7 未碰该路径。
2. **DSL/产品通道未接线（not_covered）**：`sheetmetal_flange` / `unfold_dxf` 在 DSL 中仍是
   WP-S2 的显式 `Err`（"未实现 + 建议"），因为把新能力接进求值器需要给
   `GeometryKernelTrait` 加方法（契约变更，红线要求先申请）；HTTP/MCP 通道在
   `crates/aether-app/**`，亦在写范围外。结果：能力在 `aether-assembly` 公共 API 可用且可测，
   但产品/DLS/Gate-S 还到不了（Gate-S 用例以草案 + case_change_record 交付）。
3. **多折弯精确几何（not_covered）**：精确 B-Rep 目前只覆盖单折弯无孔件；多折弯/带孔件仍走
   loft 构造（封闭、可交付，但折弯曲面是 B 样条/多段近似而非解析圆柱）。展开公式（K 因子）对
   多折弯同样成立并经 `unfold_dxf` 校验，但多折弯的 3D 精确 B-Rep 未做。
4. **Gate-S 不可执行（not_covered）**：三条草案用例依赖尚不存在的产品通道与 4 个新断言类型
   （`dxf_dimension_count` 等）；当前等价证据为 assembly 集成测试，需 Lead/WP0.2 决定是否扩仪器。

---

**给 Lead 的一句话**：M13 的钣金能力已真实落地并以闭式解 1e-6 举证（展开 130.246459731494951 mm、
折弯圆柱 R2.5/R4.5、STEP MANIFOLD、DXF 3×DIMENSION+1×BEND LINE）；唯一红灯是 master 上由
WP-K11 合入引入的 `wp_s4_invariants` 既有回归，与本 WP 无关，已附对比证据。
