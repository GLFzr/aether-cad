# WP-K6 报告

> 状态：**完成（已按 rev-bf1 补审查「有条件可信」完成证据补正；待 Lead 门禁 / 复审）** — 方案 A（Contract v3.2 只增不改）已由 Lead 在 `LEAD_DECISIONS.md` **D-017** 追认，本报告 §4 逐条列出授权的写范围与实际改动面。
> 起点：`master@8fffb25`；分支 `task/WP-K6`（worktree `.worktrees/WP-K6`），私有 `CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K6`。
> **补正（2026-12-07，按 `REVIEW.md` rev-bf1 补审查；只改证据层，未改产品代码/测试）**：① V3 §1 强制三段报数补齐 —— `fixed = 0`、`resolved = 3`、`not_covered = 8`（完整口径见 **§6**，必修 K6-B1）；② 原始日志入 `raw/`（K6-B2，清单见 `raw/README.md`）；③ Gate-S 用例草案 + 登记入 `gate_s_cases/` 与 `docs/evidence/gate_s/case_change_records/WP-K6.json`（K6-B3）；④ 「9 个改动」勘误为 **8 个改动文件**（K6-B5）；⑤ proven-red 的层级限制显式化（K6-B6，§3）。

## 1. 做了什么（逐条对应 §4.3 WP-K6 动作）

### 动作 1 — DSL `translate/rotate/scale`（parser + evaluator + AST）
- **parser/AST/lexer 无需改**：`parse_pipeline_call` 把 `|> op(args)` 的算子当任意标识符（`crates/aether-lang/src/parser.rs:479-495`），`PipelineCall.op_name` 是 `String`；三算子只在 `crates/aether-lang/src/evaluator.rs` 的 `execute_call_on_kernel` 增加 3 个 match 分支。
- 语法（写进 Contract v3.2 附录 §4，两种写法都支持）：
  - `translate(dx = 10.0mm, dy = 20.0mm, dz = 30.0mm)` 或位置参数 `translate(10mm, 20mm, 30mm)`；
  - `rotate(axis = "z", angle = 90deg)`（轴名大小写不敏感；**度**）；
  - `scale(factor = 2.0)`（无量纲）。
- 新增步类型 `ConstructiveOpKind::Transform`（method: 三算子都归类 Transform，`feature_name` 保留算子名）。
- 位置参数回退读取（`get_scalar_at`/`get_text_at`）：命名参数优先，缺省时读 parser 生成的 `argN`，不会静默读默认值。

### 动作 2 — trait 2 方法 + 两后端实现
- **契约（只增不改，D-017 授权）**：`crates/aether-contracts/src/lib.rs` 的 `GeometryKernelTrait` 增加 2 个**带默认 `Err` 实现**的方法（D11 #21/#22）：
  - `rotate_solid(base_handle, axis: [f64;3], angle_deg: f64, feature_tag) -> Result<u64, String>`
  - `scale_solid(base_handle, factor: f64, feature_tag) -> Result<u64, String>`
  - 默认实现是显式 `Err("…unsupported by this kernel…")`，不是 `Ok(base_handle)` —— 静默 no-op 即 LIE（D17 #5）。
- **解析后端**（`crates/aether-kernel/src/exact_features.rs` + `tessellator.rs`）：
  - `rotate_brep_solid`：`UnitQuaternion` + `Isometry3`，复用既有 `transform_brep_solid`，**保留 analytical `exact_brep`**（旋转是等距变换）；
  - `scale_brep_solid`：绕**世界原点**按因子缩放，顶点与面参数按类别缩放（Plane origin、Cylinder/Cone/Sphere/Torus 半径；锥半角/法向/轴不变）；`exact_brep = None` —— 缩放不是等距变换，不做"把未缩放的解析体当缩放结果"的假降级（D17 表示诚实）；
  - `HybridGeometryKernel::{rotate_solid, scale_solid}` 生产新 handle（base 保持有效），trait impl 委托；顺带给既有 `translate_solid` 补非有限 delta 的显式 `Err`（动作 4 要求）。
- **OCCT 后端**（`crates/aether-kernel-occt/src/{primitives,lib}.rs`）：`Solid::rotate(origin, axis, rad)` / `Solid::scale(origin, factor)`（vendored cadrum 0.9.2，`BRepBuilderAPI_Transform` 等价路径），深拷贝后变换、返回新 handle；`--no-default-features` 的 shell kernel 也显式返回 `BUILT_WITHOUT_OCCT`。
- **AutoKernel 路由**（`crates/aether-kernel/src/auto_kernel.rs`）：#21/#22 跟随 handle 归属（D16 R1），解析 handle→解析、OCCT handle→OCCT；transform 不交换几何、不造桥、不写 `FallbackRecord`。

### 动作 3 — 体积/bbox 正确性（单位与角度制写清）
- 旋转：等距变换 ⇒ 体积严格不变；90° 的 bbox 可手算（`[-80,0,0]..[0,100,50]`），另测 37°（任意角）与 180°。
- 缩放：绕原点 ⇒ `bbox' = factor·bbox`、`volume' = factor³·volume`、`area' = factor²·area`、`mass' = factor³·mass`（density 不变）；`factor=2` 与 `factor=0.5` 双向验证。
- 单位/角度制写进 Contract v3.2 附录：长度 mm、角度**度**（`90deg` 与裸 `90.0` 同义）、`factor` 无量纲；`scale` 中心 = **世界原点**（D-017 Q1）。

### 动作 4 — 非法输入
- DSL 层（`evaluator.rs`）：`scale` 的 `factor <= 0`/非有限 → `Err`；`rotate` 的轴不是 `x|y|z`（大小写不敏感）→ `Err`（不默认为某轴）；非有限 `angle`、非有限 `translate` delta → `Err`；三算子无 base solid → 诊断 `Err`。
- kernel 层（解析 + OCCT）：NaN/∞ 的 delta/axis/angle/factor、零向量轴 → `Err`；失败调用不改变 base handle。
- 每个负向测试都配"合法近邻仍通过"（`scale(1.0)`、`rotate(angle = 0)`），防止"靠全拒绝通过"。

### 动作 5 — 契约与交付物
- `docs/evidence/T15.0b_contract.md` 文末追加 **Contract v3.2 附录**（D11 #21/#22 + `ConstructiveOpKind::Transform` 语义 + 单位/容差/诚实条款），既有 D1–D17 与 v3 正文一字未改。
- 新增契约可执行形式 `crates/aether-contracts/tests/contract_v3_2.rs`（默认 Err 两条 + Transform 变体 serde 往返）。

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

命令统一前缀：`cd .worktrees/WP-K6 && export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K6 && cargo test -j 1 …`

| # | 判据 | 实测值（`--nocapture`） | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `translate_then_measure_is_exact` | volume=`400000.000000000`（不变）；bbox_min=`[10,20,30]`、bbox_max=`[110,100,80]`、centroid=`[60,60,55]`（精确平移）；水密=true | `cargo test -j 1 -p aether-lang --test wp_k6_transforms -- --nocapture` | **通过** |
| 2 | `rotate_preserves_volume` | 90° volume=`400000.000000000`，bbox=`[-80,0,0]..[0,100,50]`（残差 1.4e-14 mm）；37° volume=`400000.000000000`；180° volume=`400000.000000000`；质心到 z 轴距离不变量 rel 1e-12 | 同上 | **通过**（rel 断言阈值 1e-12；解析路径） |
| 3 | `scale_sets_bbox` | factor=2：volume=`3200000.000000000`（**×8.000000**）、area=`136000.000000000`（×4）、bbox_max=`[200,160,100]`、bbox_min 保持原点、mass=`25.120000 kg`（×8）；factor=0.5：volume=50000 | 同上 | **通过** |
| 4 | 三条都有 proven-red | 最终测试文件 sha256 `05ac3cca…` 在 fork-point 产品代码上：`0 passed; 7 failed`，exit=101，失败原因是 evaluator 对三算子返回 `Unsupported AetherScript pipeline operation '<op>'` | 见 §3 | **通过** |
| 5 | `cargo test -j 1 -p aether-lang -p aether-kernel` 全绿 | 21 个测试二进制，**87 passed / 0 failed**（原始日志 `raw/tests_lang_kernel_default_87p0f.log`） | `cargo test -j 1 -p aether-lang -p aether-kernel` | **通过** |
| 6 | `cargo test -j 1 -p aether-kernel-occt --features occt` 全绿 | 13 个测试二进制，**84 passed / 0 failed**（原始日志 `raw/tests_kernel_occt_84p0f.log`） | `cargo test -j 1 -p aether-kernel-occt --features occt` | **通过** |
| 7 | 两后端都实现（OCCT/AutoKernel 测试） | OCCT：3 passed（rel 1e-6）——90° volume=`400000.000000000`、bbox≈`[-80.0000001,0,0]..[0,100.0000001,50.0000001]`；×2 volume=`3199999.999999999`、bbox_max=`[200.0000002,160.0000002,100.0000002]`、mass=`25.120000 kg`。AutoKernel：1 passed——解析卷 `3200000.000000001`、OCCT 旋转+缩放卷 `3195055.573684677`（= expected），解析/OCCT 归属各自跟随、`fallbacks()` 空（原始日志 `raw/criteria_occt_3p0f.log`、`raw/criteria_auto_kernel_1p0f.log`） | `cargo test -j 1 -p aether-kernel-occt --test wp_k6_transforms`；`cargo test -j 1 -p aether-kernel --features occt --test wp_k6_transforms_auto` | **通过** |
| 8 | 既有测试一个不少、不放宽断言/不改容差 | `git diff` 未删除任何测试、未改任何既有断言/容差；`docs/evidence/baseline_changes/ledger.jsonl` 无 WP-K6 条目 | `git diff --stat`；`git diff docs/evidence/baseline_changes/ledger.jsonl`（空） | **通过** |

> 判据 1/2/3 的实测值与 `--nocapture` 输出见 `raw/criteria_lang_7p0f.log`（`translate:` / `rotate:` / `scale:` 行）；判据 4 的 red 见 `raw/proven_red_lang_0p7f.log`。**原始日志清单、命令、tree/commit 与「为什么不能在本分支重跑出同样数字」见 `raw/README.md`（REVIEW K6-B2）。**

## 3. proven-red

- **方法**：测试先行。三判据测试（含非法输入）先写，随后 `git stash` 把 WP 实现（7 个产品文件）临时移除，使构建回到 fork-point 产品代码（master `8fffb25`，worktree HEAD `ad41e0a` 只有 docs），运行最终版测试文件；同一文件在实现后复绿。
- **测试文件**：`crates/aether-lang/tests/wp_k6_transforms.rs`，sha256 `05ac3ccab4ef755730a52d8e1073a70c64f7d6207c3f75a580bf032a0d47b3c6`。
- **命令**：`cargo test -j 1 -p aether-lang --test wp_k6_transforms`
- **红**：exit=101，`test result: FAILED. 0 passed; 7 failed; 0 ignored; 0 measured; 0 filtered out`。
  - `translate_then_measure_is_exact` → `the source must evaluate: "Unsupported AetherScript pipeline operation 'translate'"`
  - `rotate_preserves_volume` → `… 'rotate'`
  - `scale_sets_bbox` → `… 'scale'`
  - `translate_positional_arguments_match_named_arguments` → `… 'translate'`
  - `non_positive_or_non_finite_scale_is_error` → `the error must name the offending argument for 0.0, got: Unsupported AetherScript pipeline operation 'scale'`
  - `unknown_rotation_axis_is_error` → `… Unsupported AetherScript pipeline operation 'rotate'`
  - `transform_without_a_solid_is_error` → `the diagnostic must say translate needs an existing solid, got: … 'translate'`
- 这是**产品路径上的红**（parser 已把三算子当通用算子接受，evaluator 才拒绝），不是编译错误。
- 绿：同一命令实现后 exit=0，`test result: ok. 7 passed; 0 failed …`。机读记录见 `docs/evidence/waves/WP-K6/proven_red.json`。
- **proven-red 的层级限制（REVIEW K6-B6，已接受）**：fork-point（`8fffb25`）上 `rotate_solid`/`scale_solid` **尚不存在**（Contract v3.2 之前），因此 **kernel/OCCT 级测试不可能在 pre-fix commit 上编译**，也就不存在对应的 kernel 级 proven-red；本 WP 的 red 只声称 **DSL 级**（parser 接受算子 → evaluator 拒绝，可在 fork-point 复现）。OCCT/AutoKernel 级绿测是契约变更后新增的覆盖，只能证明"修复后可用"，不能证明"修复前红"。
- 原始日志：红 `raw/proven_red_lang_0p7f.log`（exit 101，7 failed），绿 `raw/criteria_lang_7p0f.log`（7 passed）；采集口径见 `raw/README.md`。

## 4. 影响面

### 4.1 改动文件（**8 个改动文件** = 7 个产品代码 + 1 个契约文档；另 5 个新增测试 + 证据）
| 文件 | 行数 | 说明 | 是否在授权范围 |
|---|---|---|---|
| `crates/aether-contracts/src/lib.rs` | +32 | `ConstructiveOpKind::Transform`；trait +2 默认 `Err` 方法（#21/#22） | ✅ D-017 授权 |
| `docs/evidence/T15.0b_contract.md` | +40 | Contract v3.2 附录（只增不改） | ✅ D-017 授权 |
| `crates/aether-lang/src/evaluator.rs` | +106 | 3 个算子分支 + 参数读取/校验/轴解析 | ✅ |
| `crates/aether-kernel/src/exact_features.rs` | +106 | `rotate_brep_solid` / `scale_brep_solid` | ✅ D-017 授权 |
| `crates/aether-kernel/src/tessellator.rs` | +56 | 解析后端 impl + trait 委托 + translate NaN 守卫 | ✅ |
| `crates/aether-kernel/src/auto_kernel.rs` | +38 | AutoKernel 路由（跟随 handle） | ⚠️ **授权列表未逐字列出**（见 §4.3） |
| `crates/aether-kernel-occt/src/primitives.rs` | +45 | OCCT `rotate_solid`/`scale_solid`（cadrum `Solid::rotate/scale`） | ✅ D-017 授权 |
| `crates/aether-kernel-occt/src/lib.rs` | +28 | OCCT trait impl + no-occt shell 显式 `Err` | ✅ |
| `crates/aether-lang/tests/wp_k6_transforms.rs` | 390 行（新） | 3 判据 + 位置参数 + 非法输入（7 tests） | ✅ 本 WP 新增测试 |
| `crates/aether-lang/tests/wp_k6_transforms_contract.rs` | 85 行（新） | Transform 归类 + kernel NaN 守卫（2 tests） | ✅ |
| `crates/aether-contracts/tests/contract_v3_2.rs` | 61 行（新） | 默认 Err 两方法 + Transform serde（3 tests） | ✅ D-017 授权 |
| `crates/aether-kernel-occt/tests/wp_k6_transforms.rs` | 185 行（新） | OCCT 后端 rotate/scale/非法输入（3 tests） | ✅ |
| `crates/aether-kernel/tests/wp_k6_transforms_auto.rs` | 117 行（新，`#![cfg(feature="occt")]`） | AutoKernel 归属跟随（1 test） | ✅ |
| `docs/evidence/waves/WP-K6/{REPORT.md,proven_red.json,raw/**,gate_s_cases/**}` + `docs/evidence/gate_s/case_change_records/WP-K6.json` | — | 四件套 2/3/4 + 补审查证据（raw 原始日志 / Gate-S 草案与登记） | ✅ |

### 4.2 契约 / 既有行为
- **契约变更**：仅"只增不改"——D11 方法集 20→22，新增 `ConstructiveOpKind::Transform` 一个变体；D1–D17 与 v3 正文未改一字。`translate_solid` 的既有语义未变（仅新增非有限 delta 拒绝）。
- **既有测试/断言/容差**：0 改动、0 删除、0 放宽；`baseline_changes/ledger.jsonl` 无条目。默认套件 87 passed / OCCT 套件 84 passed，均为"既有 + 新增"，无 failed。
- **enum 变体的 match 影响面**：新增 `Transform` 后全 workspace `cargo clippy --workspace --all-targets -D warnings` 通过（见 §4.4）；仓库里对 `ConstructiveOpKind` 的两处 `match` 均带兜底分支（`crates/aether-kernel-occt/src/boolean.rs:42-52`、`crates/aether-kernel/src/brep.rs:2001`），**无需新增 arm**；`aether-app`/`aether-mcp`/`aether-assembly`/`aether-render` 无穷尽 match 破坏（workspace 编译通过）。
- **容差口径**（D-017 Q4）：解析路径 rel 1e-12；OCCT 路径 rel 1e-6（测试注释写明后端差异）；解析容差未被放宽。

### 4.3 超出 V3 §4.3 scope 列的部分（需 Lead/审查确认）
V3 §4.3 该行 scope 只列 `crates/aether-lang/**`、`aether-kernel/src/tessellator.rs`、`aether-kernel-occt/src/lib.rs`。D-017 明确授权了 contracts、T15.0b、`exact_features.rs`、`primitives.rs`、parser/AST/lexer；**`crates/aether-kernel/src/auto_kernel.rs`（+38 行）未在 D-017 的逐字列表里**——但它是"两后端都实现"的产品路径必要条件：`AutoKernel` 是 OCCT feature 下 evaluator 实际持有的 `&dyn GeometryKernelTrait`，不路由则 OCCT 句柄上的 rotate/scale 会落到默认 `Err`，形成能力缺口。改动为最小路由（与既有 `translate_solid`/`mirror_solid` 同形），不跨后端、不写 FallbackRecord。**请审查确认是否追认；若不追认可回退该 38 行并改由后续 WP 接线（届时 OCCT 句柄的 transform 会显式失败）。**

### 4.4 格式/静态检查
- `cargo fmt --all -- --check`：通过（0 diff）。原始日志：`raw/fmt_all_check_fix_branch.log`（**补采**，2026-12-07 于修复分支 master `8609d58`；WP-K6 定版时该检查只记录了 exit=0、未留输出，当前树另由 W6c/W6d 门禁 `FMT=0` 交叉覆盖，口径见 `raw/README.md`）。
- `cargo clippy -j 2 --workspace --all-targets -- -D warnings`：**exit=0 通过**（全 workspace 全 target；原始日志 `raw/clippy_workspace_all_targets_0w.log`，`Finished` 且无 `error`/`warning`）。因此 `ConstructiveOpKind::Transform` 的新变体在 `aether-app`/`aether-mcp`/`aether-assembly`/`aether-render`/`aether-decompiler` 等所有 crate 的所有 target 上都没有造成穷尽 match 破坏，**0 处需要补 arm**。Lead 门禁会复跑。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **`scale` 的解析表示降级（诚实但有限）**：缩放结果的 `exact_brep = None`，STEP 导出会写 `FACETED_BREP`（不冒充解析体）。解析侧"缩放后的 analytic B-Rep（半径/pcurve/NURBS 参数化）"不在本 WP 范围，若需要真解析缩放，建议另开 WP（与 D17 的 representation 字段接线一起做，属 WP-S2/S12 范围）。
2. **`ConstructiveOpKind::Transform` 的消费端**：UI/MCP 若要给该步类型加显示名，需在各自层补一次映射（非正确性必需，也不影响编译）。本 WP 不改这些 crate。
3. **AutoKernel 路由的 38 行需追认**（§4.3）；不追认的后果与回退方式已写明。
4. **Gate-S 用例（REVIEW K6-B3 已补正）**：本补正轮补交 **5 条用例草案** `docs/evidence/waves/WP-K6/gate_s_cases/wp_k6_cases_draft.json`（analytic 3 条：translate bbox 精确 / rotate 保体积 / scale bbox·体积；occt 1 条按 rel 1e-6+D12 loose box；analytic 1 条非法 `scale(factor=0)` 显式拒绝并点名 `factor`）与登记 `docs/evidence/gate_s/case_change_records/WP-K6.json`（`kind=draft_only`）。**本 WP 不改 `tools/gate_s/**`**（红线 3 / REVIEW 已确认）：正式并入 `tools/gate_s/cases/` 与 fast 对照由 Gate-S owner / **WP-X1** 统一收口；草案 schema 已用 `tools/gate_s/model.py` 的 `assertion_types_in` 校验（5 条全部命中已注册断言类型，0 未知键）。**更正 REVIEW 指出的引用错误**：D-009 只覆盖 W0/W1 的六个 WP，K6 不在其中，故本报告不再用 D-009 作豁免依据。
5. **proven-red 的层级说明**：契约方法在 fork-point 不存在，kernel 级测试无法在修复前编译；DSL 级红是唯一可在 fork-point 复现的层级（§3 已显式化，REVIEW K6-B6 已接受）。
6. **翻译/旋转/缩放未接入 rewriter/decompiler 输出**（WP-K6 只做 DSL+evaluator；round-trip 反编译仍不会生成三算子）。若 Gate-S 的 M11 用例要求反编译覆盖，属后续扩展。
7. **transform 缺省参数静默取默认（REVIEW K6-B5②，未修，属产品行为变更）**：`rotate()` 缺 `axis`/`angle`、`scale()` 缺 `factor`、`translate()` 缺 delta 时会取默认值（axis=`"z"`、angle=0、factor=1.0、delta=0），且**拼错参数名会被忽略** → `scale()`/`rotate()` 可静默成为 no-op，与 D17「不得静默 no-op」精神冲突。补严需改 Contract v3.2 的默认值语义 + evaluator 行为；本补正轮明确**禁止改产品代码/测试**，故只登记为 §6 `not_covered` N4，建议 Lead 决定是否开契约 v3.2 修订或后续 WP 处理。

## 6. 报数：fixed / resolved / not_covered（V3 §1 报数规则）

> **口径**（Lead 2026-12-07 补正指令，REVIEW K6-B1）：`fixed` = 本 WP **真正修掉**的 register 条目数（对应 `docs/evidence/plan_audit/register.json`，给 id）；`resolved` = **判据绿且被产品通道验证**的条数；`not_covered` = 未覆盖项清单。
> V3 §1 原义中 `resolved` 只允许 S/A/R/D 类「修好或显式拒绝」（M 类不适用）；本表按 Lead 指定口径计 `resolved`，并在表下注明对 **M11** 的宣称边界——**本 WP 不宣称 M11 修好**。

| 数 | 值 | 明细 / 口径 |
|---|---|---|
| **fixed** | **0** | **register 条目口径**：本 WP **未关闭任何 register 条目**。范围内唯一相关条目 **M11**（class M，sev high，"DSL 表达力窄"）仍为 `open`：本 WP 只交付其「单轮可实现子集」= `translate/rotate/scale`（M11 note 原文："单轮最多做 translate/rotate/scale + 跨 let"）；`if/for/fn/比较` 等控制流、草图点字面量、sweep/loft 固定参数、阵列只能打孔仍未做 ⇒ 不能记 fixed。若按 `fixed_ratio` 口径：**0 / 1 个在范围内 register 条目**。 |
| **resolved** | **3** | **判据口径**（Lead 指定）：三条完成判据全部绿且都在**产品通道**上验证（`parser → evaluator → GeometryKernelTrait → 解析/OCCT 两后端 / AutoKernel`），不是只测内部函数：① `translate_then_measure_is_exact`；② `rotate_preserves_volume`；③ `scale_sets_bbox`（对应 §2 判据 1/2/3；原始日志 `raw/criteria_lang_7p0f.log`、`raw/criteria_occt_3p0f.log`、`raw/criteria_auto_kernel_1p0f.log`）。三条均对应 M11 的变换子集，**不构成 M11 整体 resolved**。另：非法输入 4 条动作已实现并由负向测试覆盖，但不计入「判据数」。若按 V3 §1 的 register 条目口径：M 类不能靠拒绝 resolved，故条目级 `resolved = 0 / 1`——本报告不宣称条目级 resolved。 |
| **not_covered** | **8** | N1–N8（见下表）。**不属于本 WP 声称范围**的项不列入（见本节末注）。 |

### 6.1 not_covered 清单（N1–N8）

| # | 未覆盖项 | 说明 / 归属 |
|---|---|---|
| N1 | **M11 剩余表达力** | `if/for/fn/比较` 等控制流、完整表达式能力、草图点只吃字面量、sweep/loft 固定参数、阵列只能打孔 —— register **M11** 保持 `open`；register 原文 `single_round_possible = no`，需多轮。 |
| N2 | **非均匀 / 各向异性缩放精度** | 本 WP 只做 **uniform** `scale(factor)`（绕世界原点）；无 per-axis factor，也没有各向异性缩放的精度口径。 |
| N3 | **解析缩放后的 analytic B-Rep 保真** | `scale_brep_solid` 显式置 `exact_brep = None`（诚实降级）→ STEP 导出 `FACETED_BREP`，不是解析体；真解析缩放（半径/pcurve/NURBS 参数化）未做，D17 `representation/degraded` 字段接线属 WP-S2/S12。 |
| N4 | **transform 缺省参数静默取默认**（REVIEW K6-B5②） | `rotate()` → axis=`"z"`/angle=0、`scale()` → factor=1.0、`translate()` → delta=0；**拼错参数名被忽略**，可静默成为 no-op。属 Contract v3.2 默认值语义 + 产品行为变更，本补正轮未改（见 §5-7）。 |
| N5 | **Gate-S 正式用例未并入基线** | 本分支只交草案 `gate_s_cases/wp_k6_cases_draft.json`（5 条）+ 登记 `docs/evidence/gate_s/case_change_records/WP-K6.json`（`kind=draft_only`）；正式并入 `tools/gate_s/cases/` 由 Gate-S owner / **WP-X1** 统一收口（红线 3：不改 `tools/gate_s/**`）。 |
| N6 | **rewriter/decompiler 不产出 transform 算子** | round-trip 反编译仍不会生成 `translate/rotate/scale`（本 WP 只做 DSL+evaluator，见 §5-6）。 |
| N7 | **`ConstructiveOpKind::Transform` 的消费端映射** | UI/MCP/渲染层若要给该步类型加显示名/图标，需各自补映射；本 WP 不改这些 crate（非正确性，也不影响编译，见 §5-2）。 |
| N8 | **kernel/OCCT 级 proven-red 不可复现** | fork-point 上 trait 方法不存在 → kernel/OCCT 级测试不可编译；只有 DSL 级红可复现（REVIEW K6-B6 已接受，见 §3）。OCCT/AutoKernel 绿测是契约变更后新增覆盖，不能当 pre-fix 证据。 |

> **不属于本 WP 声称范围、故不列入 not_covered 的项（避免虚增覆盖）**：曲面法向/曲率通道（WP-K5 六通道）、NURBS 曲面/容差体系（WP-K8/K9）、装配/图纸/钣金/齿轮等（WP-D*/I*）——WP-K6 未对这些能力作任何声明。
> **在范围内 register 条目分母 = 1（M11）**。三个数（`fixed = 0` / `resolved = 3` / `not_covered = 8`）在本节与报告首行同时出现，符合 V3 §1「三个数必须同时出现」；本报告不把任何 resolved 条目说成「修好了」。
