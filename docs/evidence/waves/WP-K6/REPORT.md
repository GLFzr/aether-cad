# WP-K6 报告

> 状态：**阻塞（停手上报）** — 动作 2「给 `GeometryKernelTrait` 加 2 个 transform 方法」与红线 2 / V3 §5.2.3「不碰契约」冲突。产品代码 0 改动，未伪造任何完成证据。
> 起点：`master@8fffb25`（worktree `.worktrees/WP-K6`，分支 `task/WP-K6`，`git status` 干净）。

## 1. 做了什么（逐条对应 §4 动作）

动作 1（DSL）、2（trait + 两后端）、3（体积/bbox）、4（非法输入）**均未开工**：动作 2 的落点在契约 crate，按红线 2 必须先停手上报。本轮只做**勘界 + 可行性审计**（纯静态阅读，0 行产品代码改动），把放行后的实现量、风险与需要 Lead 拍板的口径一次性查清：

1. **trait 位置（阻塞的根因）**：`GeometryKernelTrait` 定义在 **`crates/aether-contracts/src/lib.rs:281`**（契约 crate），不在 `crates/aether-kernel/**`。
   - kernel 侧只有实现：`crates/aether-kernel/src/tessellator.rs:154`（`impl GeometryKernelTrait for HybridGeometryKernel`），`translate_solid` 的实现位于同文件 `:140/:354`；occt 侧实现位于 `crates/aether-kernel-occt/src/lib.rs:354`，数学在 `crates/aether-kernel-occt/src/primitives.rs:141`。
   - 契约文档 `docs/evidence/T15.0b_contract.md:237` 把 trait 方法集写成 **D11「20 个 trait 方法的完整路由矩阵（14 个既有 + 6 个新增）」**，`:249/:250` 明确 `mirror_solid`/`translate_solid` 属方法 #9/#10。增删 trait 方法 = 改 D11 = 契约变更。
   - 上游计划本身也承认这是契约动作：`docs/NEXT_ROUND_PLAN_V2.md:169`（V14 行）写作「契约 `translate_solid` 两后端已实现，只差 parser/evaluator；rotate/scale 需加 2 个 trait 方法」。
2. **依赖方向决定了「绕开契约」无合法解**：`crates/aether-kernel/Cargo.toml:17,25`（`occt = ["dep:aether-kernel-occt"]`，optional）；`crates/aether-kernel-occt/Cargo.toml:24-25` 只依赖 `aether-contracts` + `cadrum`。依赖是单向 `kernel → occt`，因此**不可能**在 kernel crate 里定义扩展 trait 再由 occt 侧 impl；共享 trait 只能放 `aether-contracts`（或新增共享 crate / 放进 `aether-math`，两者都在本 WP write scope 之外）。
3. **§4 动作 2 还隐含第 3 处契约改动**：evaluator 每步都要产出 `ConstructiveStepSnapshot.op_kind`（`ConstructiveOpKind`，`crates/aether-contracts/src/lib.rs:213-231`，当前 16 个变体里没有任何变换类）。若不加变体，translate/rotate/scale 只能贴一个错误标签（如 `Extrude`），那是 LIE，违反「诚实是硬约束」。所以**连只用现成 `translate_solid` 的 translate 也绕不开契约**（方法现成 ≠ 步类型现成）。
4. **不受阻部分的可行性（放行后直接可做，已逐点核实）**：
   - **parser/AST/lexer 不需要改**：`parse_pipeline_call` 把 `|> op(args)` 的 op 当任意标识符（`crates/aether-lang/src/parser.rs:479-495`），`PipelineCall.op_name: String`；`grep "\"translate\"\|\"rotate\"\|\"scale\"" crates/aether-lang/src/` = **0** 命中。DSL 新算子只在 `crates/aether-lang/src/evaluator.rs:654+` 的 `execute_call_on_kernel` 加 3 个 match 分支即可（与 `"mirror"` 分支 `:864` 同形）。
   - **解析后端**：旋转可复用现成刚体变换 `transform_brep_solid`（`crates/aether-kernel/src/exact_features.rs:1807`，含 `ExactManifoldSolidBRep` 的 isometry 保形）；translate 已有 `translate_brep_solid`（`:1753`）与 `translate_solid`（`tessellator.rs:140`）。缩放需新增 `scale_brep_solid`（`BRepSolid` 结构见 `crates/aether-kernel/src/brep.rs:83`；顶点/面/边乘因子，`Plane.origin`/`Cylinder.radius`/`Sphere.radius`/`Torus` 半径按类别缩放；`build_brep_solid_from_polys` 会重算 volume/area/centroid/bbox）。**注意**：缩放不是 isometry，不能复用 `transformed_isometry`；对带 `exact_brep` 的回转体需按类别缩半径。
   - **OCCT 后端**：vendored `cadrum 0.9.2` 已有 `Solid::rotate(axis_origin, axis_direction, angle_rad)`（`vendor/cadrum/src/lib.rs:267`）与 `Solid::scale(center, factor)`（`:279`），实现量=校验 + 2 个委托（角度 deg→rad 在 DSL 边界转换）。
   - **单位/角度制**：DSL 数字默认 mm；`deg` 单位字面量在 evaluator 里按原值透传（`evaluator.rs:258-263`），所以 `rotate(axis="z", angle=90deg)` 可直接用；`scale(factor)` 无量纲。非法输入沿 WP-S6 风格（`positive_dimension`/`is_finite`，`evaluator.rs:387`）在 evaluator 层拒绝：0/负 scale、未知轴、NaN → `Err`。

## 2. 完成判据自检

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `translate_then_measure_is_exact` 绿 | 测试不存在；DSL 无 translate 分支 | `grep -rn "\"translate\"" crates/aether-lang/src/` → 0 | **不通过（阻塞，未开工）** |
| 2 | `rotate_preserves_volume` 绿 | 测试不存在；trait 无 `rotate_solid`，DSL 无 rotate 分支 | `grep -n "pub trait GeometryKernelTrait" crates/aether-contracts/src/lib.rs` → 281 | **不通过（阻塞，未开工）** |
| 3 | `scale_sets_bbox` 绿 | 测试不存在；trait 无 `scale_solid`，`SolidMetricsContract` 无 mass 字段（见 §5 待决 #5） | 同上 | **不通过（阻塞，未开工）** |
| 4 | 三条都有 proven-red（基线 `0f8e5cc` 红） | 无测试 = 无 red | — | **不通过（阻塞，见 §3）** |
| 5 | `cargo test -j 1 -p aether-lang -p aether-kernel` 及 `-p aether-kernel-occt --features occt` 全绿；既有测试不少 | 未运行（0 改动，基线不受影响） | — | **未执行** |

自检结论：**0/5**。原因是动作 2 的落点属契约 crate，按红线 2 必须停手上报，不是实现失败。

## 3. proven-red

**未采集，且不适用任何豁免。**

- 本 WP 没有"修复前 commit 上跑红"的素材：若在基线 `0f8e5cc`/`8fffb25` 上写断言 `translate/rotate/scale` 的测试，rotate/scale 只能在**契约扩展之后**才可能编译成绿（测试引用的 trait 方法此时不存在）；而"未开工"本身不是 proven-red，不伪造 exit code 或输出摘要。
- D-008 的 proven-red 豁免只适用于**纯文档/契约规格包**（并以"变异→红→还原→绿"替代），本 WP 是产品代码包，**不适用**。
- 现有可核验的"能力缺失"静态证据（供 Lead 交叉核对）：
  - `grep -rn "\"translate\"\|\"rotate\"\|\"scale\"" crates/aether-lang/src/` → 0 行（DSL 无三算子）；
  - `grep -rn "rotate_solid\|scale_solid" crates/ docs/` → 0 行（契约无两方法）；
  - `grep -n "pub trait GeometryKernelTrait" crates/aether-contracts/src/lib.rs` → `281`。
- 放行后的正确 red 采集方式：先写好 3 条 DSL 级测试（`tests/wp_k6_transforms.rs`，只走 parser+evaluator，不直接引用新 trait 方法），在基线 commit 上 `cargo test --test wp_k6_transforms` 会因 evaluator 对三算子返回 `Unsupported operation: translate`（或等价错误）而红；记录 commit sha + 退出码 + 输出摘要进 `proven_red.json`，再做实现与契约扩展。

## 4. 影响面

- **本轮产品代码改动：0 个文件**。仅新增本报告 + `blocker.json`（`docs/evidence/waves/WP-K6/**`，本 WP 允许的写范围）。
- 是否触碰契约：**未触碰**（这正是阻塞点）。
- 既有测试/断言/容差：**0 改动**；下列放行方案全部是"只增不改"（新增方法默认 `Err`、新增 enum 变体），不改既有 20 方法语义、不改任何期望值。
- 放行后预计改动面（需 Lead 在 D-007/D-016 先例下追认超出 V3 §4.3 scope 列的部分）：
  | 文件 | 改动 | 是否在原 scope |
  |---|---|---|
  | `crates/aether-contracts/src/lib.rs` | +2 个默认 `Err` 的 trait 方法；+1 `ConstructiveOpKind` 变体 | ❌ 需追认（契约） |
  | `docs/evidence/T15.0b_contract.md` | 追加 **Contract v3.2 附录**（D11 #21/#22，只增不改） | ❌ 需追认（契约文档） |
  | `crates/aether-lang/src/evaluator.rs` | 3 个算子分支 + 非法输入校验（含 `ConstructiveOpKind::Transform` 归类） | ✅ `crates/aether-lang/**` |
  | `crates/aether-kernel/src/tessellator.rs` | `rotate_solid`/`scale_solid` 的实现与 trait impl 委托 | ✅ |
  | `crates/aether-kernel/src/exact_features.rs` | 新增 `scale_brep_solid`（rotate 复用 `transform_brep_solid`） | ⚠️ 需追认（V3 只列 tessellator.rs；D-001/D-003 有同类先例） |
  | `crates/aether-kernel-occt/src/{lib.rs,primitives.rs}` | trait impl 委托 + `rotate_solid`/`scale_solid` 实现（cadrum 已有 API） | ⚠️ primitives.rs 需追认（lib.rs 在 scope） |
  | `crates/aether-kernel/tests/wp_k6_transforms.rs`（+ occt 可选） | 3 条判据测试 + 非法输入测试 | ✅ 本 WP 新增测试 |
  | `docs/evidence/waves/WP-K6/{REPORT.md,proven_red.json}` | 交付物 | ✅ |
  | 若 enum 变体触发穷尽 match | 已抽查 `crates/aether-kernel-occt/src/boolean.rs:42-52`、`crates/aether-kernel/src/brep.rs:2001` 均有 `other =>` 兜底；需编译实测确认，若有个别穷尽 match 需补一条分支（预计 ≤2 处） | ⚠️ 视编译结果 |
- 预计工作量：代码 + 测试约 250–350 行；`cargo -j 1` 全绿约 1.5–2.5 h（OCCT 全量测试占大头）。风险点集中在 scale 对 `exact_brep` 解析面的缩放（必须按面类别缩半径，不能当 isometry 处理）。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

### 5.1 阻塞（需要 Lead 裁决）

**B1 — 红线 2 vs 动作 2/§4.3 的 WP-K6 行冲突**：WP 行要求「rotate/scale 加 2 个 trait 方法（两后端实现）」，但 `GeometryKernelTrait` 定义在 **`crates/aether-contracts/src/lib.rs:281`**。红线 2 原文：「若必须扩 trait，确认 trait 定义在 kernel crate（不是契约 crate），否则**停手上报**」；V3 §5.2.3：「不碰契约（`aether-contracts`、`T15.0b_contract.md`）除非 WP 就是 WP0.1」。两者不可同时满足 → 停手。

「绕开契约」的四条候选路径已逐条排除（证据见 §1.2/§1.3，全部不可行或属于假完成）：
1. kernel crate 定义扩展 trait → occt crate 无法 impl（依赖单向）；
2. 改 evaluator 公共入口签名 / 新增入口绕开 `&dyn GeometryKernelTrait` → 调用方在 `aether-app`/`aether-mcp`（scope 外），且产品路径仍不支持变换 = 假完成；
3. 用现有 20 个方法组合出 rotate/scale → 不可能（无旋转/缩放原语，`mirror`+`translate` 张不出旋转）；
4. 在 snapshot/mesh 层做变换 → `final_handle` 与后续布尔仍用未变换几何，是 LIE。

**请求 Lead 按 `docs/evidence/waves/LEAD_DECISIONS.md` 的 D-007/D-016 先例裁决**（三选一）：
- **方案 A（推荐）**：追认 WP-K6 做**只增不改**的契约扩展包：
  - `Cr. aether-contracts/src/lib.rs`：trait 尾部加 2 个默认 `Err` 方法（与 D11 Phase 15A 六方法同形，既有 impl 零改动）：
    ```rust
    /// Rotates `h` about the axis through the origin by `angle_deg` (degrees, right-hand rule).
    /// Default Err: a kernel that cannot rotate must refuse, never return the untransformed handle.
    fn rotate_solid(&self, _base_handle: u64, _axis: [f64; 3], _angle_deg: f64, _feature_tag: &str) -> Result<u64, String> {
        Err("rotate_solid not implemented for this kernel".into())
    }
    /// Uniformly scales `h` about `center` by `factor` (> 0, dimensionless).
    fn scale_solid(&self, _base_handle: u64, _center: [f64; 3], _factor: f64, _feature_tag: &str) -> Result<u64, String> {
        Err("scale_solid not implemented for this kernel".into())
    }
    ```
  - `ConstructiveOpKind` 加 **1 个** `Transform` 变体（snapshot 归类用；feature_name 仍区分 translate/rotate/scale）。
  - `T15.0b_contract.md` 追加 **Contract v3.2 附录**：D11 路由矩阵 #21 `rotate_solid` / #22 `scale_solid`，均为「跟随 handle」（与 #10 `translate_solid` 同规则）；OCCT 侧用 `Solid::rotate`/`Solid::scale`（cadrum 0.9.2 已具备）。
  - 写 scope 扩为：`crates/aether-contracts/src/lib.rs`、`docs/evidence/T15.0b_contract.md`、`crates/aether-kernel/src/exact_features.rs`、`crates/aether-kernel-occt/src/primitives.rs`（其余在原 scope 内）。
- **方案 B**：先由契约 owner 出一个独立 v3.2 契约包（WP0.1 风格：正文 + `contract_v3_2.rs` + 测试），合入后我再做 WP-K6 → 多一轮往返，但契约边界最干净。
- **方案 C**：只做 `translate`（trait 方法已存在），rotate/scale 显式 `Err("not supported")` → 违反 V3 §5.2.4「M 类必须真做出能力」，且 3 条判据只可能过 1 条；**不推荐**。

### 5.2 判据口径，需要 Lead 一并拍板（影响实现与测试）

1. **scale 的缩放中心**：`scale(factor)` 是绕**原点**还是绕**质心**（或带 `center=` 参数）？`scale_sets_bbox` 的「bbox 2×」按 extent 还是 min/max 逐值？建议：默认绕原点、extent ×factor（`create_box` 的盒子本就在 `[0,d]`，min 不动、max ×2），并同时断言体积 ×factor³。
2. **rotate 的 axis 形式**：WP 原文「未知轴 → Err」指向字符串形式。建议 DSL 为 `rotate(axis = "x"|"y"|"z", angle = 90deg)`；是否同时接受 3-向量轴（`axis_dir = [...]`，为后续任意轴留口）？未知字符串/零向量轴 → `Err`。
3. **角度制**：`angle` 按**度**（与现有 `revolve(angle=…)` 一致），`90deg` 与裸 `90.0` 是否都接受？建议都按度解释（`deg` 单位字面量现已在 evaluator 透传）。
4. **`rotate_preserves_volume` 的 OCCT 侧容差**：解析后端旋转走 `Isometry3`（精确）；OCCT 体积由 GProp 计算，90° 应精确、任意角有数值误差。判据要求 rel<1e-9 是否对 OCCT 侧同样适用？建议：两后端都断言 rel<1e-9（先实测；若 OCCT 任意角达不到，需 Lead 决定是判据口径问题还是实现问题，绝不擅自放宽）。
5. **`scale_sets_bbox` 的 mass 8×**：当前契约 `SolidMetricsContract` **无 mass 字段**（mass 属 WP-D1 契约扩展）。建议测试内用 `volume × density` 自算（如 7850 kg/m³）并断言 8×，不把 WP-D1 拉成 WP-K6 的前置；若 Lead 要求走产品 mass 字段，则 WP-K6 前置需补 WP-D1。

### 5.3 其它风险

- 契约扩展后若 `ConstructiveOpKind` 的新变体触发 `aether-app`/`aether-mcp`/`aether-render` 等 crate 的穷尽 match，需要跨 crate 补分支（超出 V3 §4.3 的 WP-K6 scope）；已抽查两处热路径有兜底，实际以编译为准。
- 若 Lead 选方案 A，我可在收到裁决后立即在同一 `task/WP-K6` 分支续做（worktree 已建好、私有 `CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K6` 已播种），无需重新勘界。
