# WP-I1 报告（TNP：PersistentId 层 / 参数变化重匹配 / 选择器重绑）

> 工作包：`docs/NEXT_ROUND_PLAN_V3.md` §4.5 **WP-I1**（register **M08/R55**，档 2）。
> 分支 `task/WP-I1`（基线 `f88b3f3`，收尾合并 `master` 后提交）；**未提交 master**。
> 本报告按 V3 §1 的报数规则同时给 `fixed / resolved / not_covered`：**fixed = 1 / 1（M08 的 TNP 能力层）**，
> **resolved = 1 / 1**（不能重绑时显式 `Err`，S10 诚实路径），`not_covered` 见 §5（4 条，均显式披露）。
>
> **契约未动**（`crates/aether-contracts/**`、`docs/evidence/T15.0b_contract.md` 0 改动；`u64` 句柄语义与
> `u32` 面/边序号语义均未改），因此没有申请 D-0xx；产品侧持久化通道的缺口见 §5-1。

## 1. 做了什么（逐条对应 §4.5 WP-I1 动作）

1. **PersistentId 层**（新模块 `crates/aether-kernel/src/persistent_id.rs`，~1200 行含 4 个单元测试）：
   在既有 `u64` 句柄与 `u32` 序号**之外**提供面/边的持久标识 `PersistentId(u64)`。id 由**参数不变签名**派生：
   实体种类（平面/圆柱/圆锥/球/环面/直线/整圆…）、规范化的外法向/轴向（带符号类别）、邻接拓扑多重集
   （相邻面/边种类 + 方向类 + 凸凹）、内腔标记、边凸凹；**面积、绝对位置、半径、平面偏置 d 等随参数变化的量
   不进入哈希**，只在同一签名的并列组内作为**稳定并列序**（provenance → bbox 归一化相对位置字典序 → 尺寸）的
   次级键，用来区分对称实体。`Host` 侧另外提供只读审计行（`evidence_rows()`），便于证据与调试。
2. **重匹配**：`rematch(old, rebuilt) -> RematchReport`，按 **id 相等**匹配（不是最近邻猜测）：给出面/边
   存活数、存活率、丢失 id、新建 id，以及**披露式相对位置连续性审计**（归一化相对位置位移 > 0.2 的配对单独
   列出）。`solid` 上的 `HybridGeometryKernel::persistent_ids/rematch_persistent_ids` 为句柄级入口
   （**inherent 方法，不扩 trait**）。
3. **选择器重绑**：`BoundSelection::bind(solid, selector)` 把 `faces(...)`/`edges(...)` 的求值结果冻结到
   PersistentId；`rebind(rebuilt_solid)` 在参数重建后解析回新 build 的 `u32` 序号。任一所选实体未存活 →
   **显式 `Err` 并列出缺失 id**（绝不半绑），诊断用 `rebind_report` 给出 resolved/missing。空选择可绑定/重绑为空；
   选择器本身求值失败 → `Err`（不会变成空绑定）；`Vertices` 域显式 `Err`（本层只覆盖面/边）。句柄级入口
   `bind_selector/rebind_selection`。
4. **82 件回归**：任务书允许「deep_test/models/ 或 82 件装配」。仓内 82 件装配只有 STEP 产物（不提供 `.aether`
   参数化模型），因此使用**独立第三方** `docs/evidence/deep_test/models/` 的 **74 个 `.aether`** 模型做参数扰动
   回归，报告逐模型 + 汇总匹配率（§2 表 4/5）。模型选择、跳过与不可构建清单全部打印，不静默缩减分母。
5. **Gate-S 用例草案 + case_change_record**：`docs/evidence/waves/WP-I1/gate_s_cases/wp_i1_cases_draft.json`
   （3 条草案）+ `docs/evidence/gate_s/case_change_records/WP-I1.json`；**未改 `tools/gate_s/**`**。草案暴露了
   既有 `C-AUDIT-M08-tnp` 的两个问题（无参数变化 → 空转；`face_id_stable` 只比 id 列表 → 对 M08 是盲的），
   并给出可替换的映射级断言 `face_semantics_stable` 的基线 LIE 证据。

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

| # | 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `persistent_ids_survive_param_change` 绿（改参数后 ≥90% 面/边 PersistentId 仍匹配、错配率 = 0） | **PASS**。板+⌀24 通孔 H∈{50,60,72} 三次重建：面 7/7、边 15/15，任意两两组合 **100% 存活，丢失 0，错配 0**（独立 oracle 逐对核验）；孔半径 12→15：100%；沉孔件 H 50→74：9 面/18 边 100%。**错配率 = 0/60 对** | `cargo test -j 1 -p aether-kernel --test wp_i1_persistent_id -- --nocapture` | 通过 |
| 2 | `selector_rebinds_after_rebuild` 绿（重绑到正确新实体） | **PASS**。旧 build（H=50, r=12）绑定 `faces(axis_max(+Z))`（1 面）与 `edges(convex && parallel(+Z))`（4 棱）；重建为 H=64、r=16 后重绑：顶面 = 新 z=64、法向 +Z、面积 6400−π·16²；4 条竖棱长 64；与在新 build 上**直接**求选择器的结果一致；无法完整重绑时 `Err("...did not survive...PersistentIds...")`；空选择、失败选择器、Vertices 域各自行为已钉 | 同上 | 通过 |
| 3 | 两条都有 proven-red（基线 master 上红：id 是序号，一改全变） | **4 条**（`docs/evidence/waves/WP-I1/proven_red.json`）：(a)(b) 基线编译红（无 `persistent_id` 模块/无 `bind_selector`，E0432/E0599）；(c) 基线可运行探针：平面凹槽件 H 50→70 后 **9 个序号 id 中 2 个指向不同面**（Face.3: +Z 顶面→+X 侧面，Face.4 反向）；(d) **产品级**：master 构建上真实改参（T25→30，体积 545,147→682,283 mm³），序号列表 [1..21] 不变但 **21 个 id 中 8 个换了面** → 拟议映射级断言 = LIE | 见 §3 | 通过 |
| 4 | `cargo test -j 1 -p aether-kernel` 全绿；既有测试一个不少 | **PASS**：默认 kernel 套件 **100 passed / 0 failed / 0 ignored**（25 个测试二进制；其中新增 8：`persistent_id` 5 单元 + `wp_i1_persistent_id` 3 集成）；`aether-lang` 套件 **36 passed / 0 failed / 0 ignored**（新增 1 回归，耗时 14.7 s）；既有测试文件 0 改动、0 删除、0 ignore/skip、0 断言放宽（`git diff master -- '*tests*'` 只有新增文件） | `cargo test -j 1 -p aether-kernel`；`cargo test -j 1 -p aether-lang` | 通过 |
| 5 | 82 件回归匹配率 | **拓扑保持子集：35/49 模型，面 492/492 + 边 2600/2600 = 100%，≥90% 的模型 35/35**；**全测量语料（含拓扑变化）：85.58%**（面 88.69%、边 85.31%），14 个扰动改变拓扑的模型逐条披露（§2 表 5）。覆盖：74 件中 49 件可测量、13 件解析内核不支持（逐条打印原因）、12 件 `s16_*` 性能样本按名跳过（打印） | `cargo test -j 1 -p aether-lang --test wp_i1_regression -- --nocapture`（14.45 s） | 通过（报告匹配率，非门限判据） |

**判据 1 的逐件匹配率（行 = 一次重建对；错配 = 独立 oracle 判定的错误配对）**

| fixture | 重建 | 面 | 边 | 存活率 | 丢失 | 错配 |
|---|---|---|---|---|---|---|
| 板 100×80×H + ⌀24 通孔 | H 50→60 | 7 | 15 | 100% | 0 | 0 |
| 同上 | H 50→72 | 7 | 15 | 100% | 0 | 0 |
| 同上 | H 60→72 | 7 | 15 | 100% | 0 | 0 |
| 同上 | 孔径 12→15 | 7 | 15 | 100% | 0 | 0 |
| 沉孔板（通孔+沉孔两特征） | H 50→74 | 9 | 18 | 100% | 0 | 0 |
| 平面凹槽件（对照，验证序号不稳定） | H 50→70 | 9 | 24 | 100% | 0 | 0（序号侧：9 个共享序号中 2 个换面） |

**判据 5 的 74 件语料回归（`raw/green_regression.log`）**

| 子集 | 模型数 | 面 | 边 | 存活率 |
|---|---|---|---|---|
| 拓扑保持（门限子集） | 35/49 | 492/492 | 2600/2600 | **100.00%** |
| 全测量语料（含 14 个拓扑变化） | 49 | 870/981 | 9680/11347 | 85.58% |
| 不可构建（解析内核显式拒绝/未实现） | 13 | — | — | 逐条打印原因 |
| 按名跳过（`s16_*` 性能样本，单件即超回测预算） | 12 | — | — | 名单打印 |

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

| # | commit | 用例 | 修复前结果 |
|---|---|---|---|
| a | `cd3e41b`（master，WP-I1 改动 `git stash -u`） | `persistent_ids_survive_param_change`（aether-kernel） | **FAILED(compile)** `error[E0432]: unresolved import aether_kernel::persistent_id`（+ E0599 无 `bind_selector`）→ 基线无任何持久标识能力。`raw/red_compile.log` |
| b | `cd3e41b` | `selector_rebinds_after_rebuild`（aether-kernel） | **FAILED(compile)** `error[E0599]: no method named bind_selector / rebind_selection` → 基线没有冻结选择/重绑通道。`raw/red_compile.log` |
| c | `cd3e41b` | 基线探针 `legacy_ordinal_face_ids_move_when_a_parameter_changes`（源码 `raw/red_baseline_ordinal_probe.rs`） | **探针通过（即证明缺陷）**：平面凹槽件 H 50→70，面数 9→9、序号 [1..9]→[1..9]，但 **2/9 个序号指向不同面**（Face.3 +Z→+X，Face.4 +X→+Z）。`raw/red_baseline_ordinal_ids.log` |
| d | `cd3e41b`（产品级、Gate-S v2 仪器只读实跑；二进制 sha256 `0aaf5a07…8b016b`） | 拟议 Gate-S 断言 `face_semantics_stable`（草案 case `wp-i1-face-semantics-across-a-real-parameter-change`） | **LIE**：bracket 模型 T 25→30（体积 545,147→682,283 mm³ 证明参数真变），shipped `face_id_stable` 断言 **PASS**（两边都是 [1..21]），但 **8/21 个 id 指向不同面**（如 Face.10 −Y 侧面→+Z 顶面）。`raw/red_gate_s_face_semantics.json` |

## 4. 影响面

**改动文件（全部在 WP-I1 write scope 内；未提交 master）**

| 文件 | 变更 |
|---|---|
| `crates/aether-kernel/src/persistent_id.rs` | 新增（签名/ID、重匹配报告、BoundSelection 绑定与重绑、4 单元测试） |
| `crates/aether-kernel/src/lib.rs` | +1 行 `pub mod persistent_id;` |
| `crates/aether-kernel/src/tessellator.rs` | +53 行 **inherent** 方法 `persistent_ids / bind_selector / rebind_selection / rematch_persistent_ids`（**未扩 `GeometryKernelTrait`**） |
| `crates/aether-kernel/tests/wp_i1_persistent_id.rs` | 新增 3 个集成测试（两条完成判据 + 序号不稳定性对照） |
| `crates/aether-lang/tests/wp_i1_regression.rs` | 新增 1 个 74 件语料参数扰动回归（仅测试，未改产品代码） |
| `docs/evidence/waves/WP-I1/**`、`docs/evidence/gate_s/case_change_records/WP-I1.json` | 证据：REPORT、proven_red.json、raw/ 日志与探针源码、Gate-S 草案 |

**未触碰**：`crates/aether-contracts/**`、`docs/evidence/T15.0b_contract.md`、`tools/gate_s/**`、其它 WP 的
scope；`u64` 句柄语义、`u32` 面/边序号语义、既有容差/断言 0 改动。`cargo fmt --all -- --check` = 0；
`cargo clippy -p aether-kernel -p aether-lang --all-targets -- -D warnings` 见 `raw/green_clippy.log`。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **产品通道缺口（需要 Lead 决策 D-0xx）**：快照/契约只带 `u32` 序号（`FaceMetadataContract.face_id`），
   产品 API 无法看到 PersistentId，所以**产品级 TNP 不可观测**。本 WP 交付的是内核能力 + 判据测试；
   把 `persistent_id` 加进 `ConstructiveStepSnapshot.faces/edges` 属契约变更，按红线 2 停手上报。
   在此之前，既有 Gate-S `C-AUDIT-M08-tnp` **不能**通过改一个参数修好（其 `face_id_stable` 只比 id 列表，见 §3-d）。
2. **OCCT 后端未覆盖**：`AutoKernel` 的 occt 路径不暴露 `BRepSolid`，本层只在解析内核上可用。若 WP-K5 让 occt
   成为默认，TNP 需要在桥接层补一份（B-Rep 转出/或在 occt 侧实现同一签名）。属未覆盖，已披露。
3. **拓扑编辑类变化不覆盖**：几何签名层无法处理「扰动删除/新增面边」；74 件回归中 14 个模型属于此类
   （全语料 85.58% vs 拓扑保持子集 100%）。工业级历史型 TNP（跨特征重排/重命名）不在本 WP 范围。
4. **非均匀/整体缩放路径**：`scale_brep_solid` 会经多边形重建（曲面边集变化），因此整体缩放**不是** TNP 不变
   变换；已在回归说明中披露并**不作为判据**。若未来把 scale 暴露给用户持久选择，需要改为解析变换或在重绑处显式
   报错（当前语义：id 丢失即显式 Err，不会错绑）。
5. **其它披露**：顶点域不持久化（显式 Err）；74 件语料中 12 件 `s16_*` 性能样本按名跳过（单件即超回测预算）、
   13 件解析内核不构建（逐条错误打印）；回归的「相对位置连续性」是披露式启发（错配权威判定用逐 fixture 的独立
   oracle，判据 1 的错配率 = 0 即由它给出）。
