# WP-I1 报告（TNP：PersistentId 层 / 参数变化重匹配 / 选择器重绑）

> 工作包：`docs/NEXT_ROUND_PLAN_V3.md` §4.5 **WP-I1**（register **M08/R55**，档 2）。
> 交付分支 `task/WP-I1`：**master 基线 `92d26d4`**（`git merge master` → merge commit `bbda167`），
> **未提交 master**。proven-red 采集树是 `cd3e41b7e0bbdc298fe8e144b7e75e0e44a6b0ff`（当时 WP-I1 改动已
> `git stash`；见 `raw/meta.txt` 与 `proven_red.json.commit_provenance`）。
>
> 本报告按 V3 §1 的报数规则给三个数：**fixed = 1 / 1**（M08 的 TNP 能力层）、**resolved = 1 / 1**
> （丢失/身份不符 → 显式 `Err`，不半绑不错绑）、`not_covered` 见 §5（5 条，均显式披露）。
>
> **审查修复（rev-i1 结论「有条件可信」）**：B1 静默错绑已按 Lead 指定方式修复（**种群基数进入 id +
> rebind 身份校验**，新增回归 `hole_count_change_reports_lost_not_misbound` 且有 pre-fix red）；B2 证据不实
> 已全部订正（真实全 sha、唯一基线叙述、删除错误的「shipped case 空转」前提）；P2/P3 数字与披露已改。
>
> **第三轮 follow-up（Lead 复审结论「可信，0 阻塞，剩 3 条 P2」）**：已合并 master `7da123e`
> （full sha `7da123ebfef8287efd4519427da6dabdaaf041a7`，其已含 WP-I1 首版 + 修复内容），并在其上完成
> ①**身份校验拒绝路径测试**（秩交换 fixture + 破坏性 D4 守卫红）；②**过度拒绝披露与措辞修正**
> （`REBIND_POSITION_TOL`/`REBIND_SIZE_RATIO_MAX` 注释 + REPORT §5-3 + 固化测试）；③**残余旧 sha 清理**
> （raw 三个文件中的 `20354e0` 已改为真实 red 采集树，`grep` 为空）。另按 P3 修了 id 版本 bump、
> anchors 长度防御与 `matched ≠ identity-verified` 文档。
>
> **契约未动**（`crates/aether-contracts/**`、`docs/evidence/T15.0b_contract.md` 0 改动；`u64` 句柄与
> `u32` 面/边序号语义均未改），因此没有申请 D-0xx；产品侧持久化通道缺口见 §5-1。

## 1. 做了什么（逐条对应 §4.5 WP-I1 动作）

1. **PersistentId 层**（新模块 `crates/aether-kernel/src/persistent_id.rs`，含 **5 个单元测试**；
   `PERSISTENT_ID_VERSION = 2`——id 定义加入种群基数后按模块文档 bump）：在既有
   `u64` 句柄与 `u32` 序号**之外**提供面/边持久标识。id 由**参数不变签名**派生：实体种类（平面/圆柱/圆锥/
   球/环面/直线/整圆…）、规范化方向类、邻接拓扑多重集（相邻面/边种类 + 方向类 + 凸凹）、内腔标记、边凸凹；
   **面积、绝对位置、半径、平面偏置 d 不进入哈希**，只在同签名并列组内作为稳定并列序（provenance → bbox
   归一化相对位置 → 尺寸）的次级键。id = `structural_hash ^ 种群基数 ^ tie_index`：**并列秩只在同规模种群内
   可比**（审查 B1 的根因修复）。
2. **重匹配**：`rematch(old, rebuilt) -> RematchReport`，按 **id 相等**匹配（不是最近邻猜测，O(1) 查表）：
   面/边存活率、丢失 id、新建 id，以及**披露式**相对位置连续性审计（归一化位移 > 0.2 的配对单独列出）。
   句柄级入口 `HybridGeometryKernel::persistent_ids / rematch_persistent_ids`（**inherent，不扩 trait**）。
3. **选择器重绑**：`BoundSelection::bind` 把 `faces(...)`/`edges(...)` 结果冻结为「PersistentId +
   **几何锚点**（归一化位置/无量纲尺寸/结构 hash/种群大小）」；`rebind(rebuilt)` 解析回新 build 的序号**并
   做身份校验**：结构 hash、种群大小、归一化位置 ≤ `REBIND_POSITION_TOL`(=0.2)、无量纲尺寸比 ≤
   `REBIND_SIZE_RATIO_MAX`(=4)、且在同签名类内是**唯一最近**候选。任一失败 → 该实体记为
   missing/unverified，`rebind` 返回 `Err`（列出缺失与不可验证 id）——**宁可丢失/拒绝，不错绑**；诊断用
   `rebind_report`（`resolved / missing_ids / unverified`）。**该策略是保守的：合法但幅度大的非比例参数变化
   也可能被拒（需重新选择）**，见 §5-3 与测试 `nonproportional_resize_is_rejected_not_misbound`。
   空选择可绑/重绑；选择器求值失败 → `Err`（不会变空绑定）；`Vertices` 域显式 `Err`。
   句柄级入口 `bind_selector/rebind_selection`。
4. **回归**：任务书允许「deep_test/models 或 82 件装配」；仓内 82 件装配只有 STEP 产物（无参数化 `.aether`
   模型，`crates/aether-app/src/main.rs` 写死），因此用独立第三方 `docs/evidence/deep_test/models/` 的
   **74 个 `.aether`** 做参数扰动回归（逐模型 + 汇总匹配率，§2 表 4/5；替换口径已写入 §5-5 请 Lead 确认）。
5. **Gate-S 用例草案 + case_change_record**：3 条草案（`gate_s_cases/wp_i1_cases_draft.json`）+
   `docs/evidence/gate_s/case_change_records/WP-I1.json`；**未改 `tools/gate_s/**`**。订正后的结论：
   shipped `C-AUDIT-M08-tnp` **不是空转**（参数确实 L 200→220），而是**断言 `face_id_stable` 只比 id 列表、
   对 M08 盲**——实测两快照 id 都是 [1..21] 但 **6/21 个 id 换面**（`raw/red_gate_s_shipped_case_perturbation.json`）。

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

| # | 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `persistent_ids_survive_param_change` 绿（≥90% 存活、错配 0） | **PASS**。板+⌀24 孔 H∈{50,60,72} 三次重建：面 7/7、边 15/15，任意两两组合 **100% 存活、丢失 0、错配 0**（独立 oracle 逐对核验；日志 `mismatch rate = 0 / 3 pairs`，即 0/3 个重建对、66 个实体配对全部一致）；孔径 12→15：100%；沉孔件 H 50→74：9 面/18 边 100% | `cargo test -j 1 -p aether-kernel --test wp_i1_persistent_id -- --nocapture` | 通过 |
| 2 | `selector_rebinds_after_rebuild` 绿（重绑到正确新实体） | **PASS**。旧 build（H=50,r=12）绑定 `faces(axis_max(+Z))`（1 面）与 `edges(convex ∧ parallel(+Z))`（4 棱）；重建 H=64、r=16 后重绑：顶面 z=64、法向 +Z、面积 6400−π·16²；4 条竖棱长 64；与在新 build 直接求选择器一致；plain box 上重绑 → `Err`；空选择/失败选择器/Vertices 各自行为已钉 | 同上 | 通过 |
| 2b | **正向序号证据（Lead P2-1）**：序号确实变化的 fixture 上重绑仍正确 | **PASS**。平面凹槽件 H 50→70：顶面序号 **3→4**（显式断言 `assert_ne`），旧序号在新 build 指向非顶面（显式断言）；持久化选择重绑到新顶面（z=70、面积 6400），6 条竖棱重绑后长度为 70/42/28 mm（与重建几何一致）；边序号同样移动且重绑结果 = 新 build 直接求值 | 同上 | 通过 |
| 3 | 两条都有 proven-red（基线红） | **7 项**（`proven_red.json`）：(a)(b) 基线编译红（无 `persistent_id`/`bind_selector`，E0432/E0599）；(c) 基线探针：凹槽件 H 50→70，9 序号中 2 个换面；(d) **产品级 shipped case 自身扰动**（L 200→220，体积 545,147→590,147）：id 列表相同但 **6/21 换面**，shipped 断言 PASS；(d2) 独立扰动 T 25→30：**8/21 换面**，LIE；(e) **审查 B1 alias**：pre-fix commit `7e3c38f` 上 1 孔→2 孔 `rebind` 返回 `Ok([1])` 绑到 x=30 的另一孔（delta=0.19999999 无告警），2→3 孔两个都错绑 | 见 §3 | 通过 |
| 4 | `cargo test -j 1 -p aether-kernel` 全绿；既有测试一个不少 | **PASS**：kernel 默认套件 **107 passed / 0 failed / 0 ignored**（其中 WP-I1 新增 12 = 5 单元 + 7 集成；master `7da123e` 侧 95）；`aether-lang` **45 passed / 0 failed**（新增 1 回归）；既有测试文件 0 改动、0 删除、0 ignore/skip、0 断言放宽（`git diff master -- '*tests*'` 只有新增文件） | `cargo test -j 1 -p aether-kernel`；`cargo test -j 1 -p aether-lang` | 通过 |
| 5 | 回归匹配率 | **拓扑保持子集：35/49 模型、面 492/492 + 边 2600/2600 = 100%**（35/35 模型 ≥90%）；**全测量语料 55.21%**（面 88.28%、边 52.35%）。全语料下降是**基数规则的预期效果**：14 个扰动改变拓扑的模型里，此前被静默 alias 的边现在如实计为丢失（逐条披露，见下）。门限只用拓扑保持子集 | `cargo test -j 1 -p aether-lang --test wp_i1_regression -- --nocapture` | 通过（报告匹配率，非门限判据） |
| 6 | **审查 P1-1 身份校验回归** | **PASS**：`hole_count_change_reports_lost_not_misbound` —— 1→2、2→3 孔种群变化：旧孔壁全部 missing/unverified、`rebind` 显式 `Err`；`rematch` 从「100% 存活 + 错绑」变为 **faces 4/7、missing 3**（诚实丢失）；同基数 resize（H 50→64）仍正确重绑到 x=50、r=8 的孔（不过度拒绝） | 同上 | 通过 |
| 7 | fmt / clippy | `cargo fmt --all -- --check` = 0；`cargo clippy -j 1 -p aether-kernel -p aether-lang --all-targets -- -D warnings` = 0（`raw/green_clippy.log`） | — | 通过 |
| 8 | **身份校验拒绝路径有测试兜底（Lead follow-up P2-1）** | **PASS**：`rank_swap_is_unverified_not_misbound` —— old `[x=10 tag hole_a, x=80 tag hole_b]` → new `[x=10 tag hole_b, x=28 tag hole_a]`：两个旧 id 都能 resolve（种群/签名不变），但 `rebind_report` **resolved=[]、unverified=2**（一个 `ambiguous: … not the unique nearest candidate`，一个 `normalized position moved by 0.700000 > REBIND_POSITION_TOL`），`rebind` 显式 `Err`。**破坏性 D4**：把 `verify_anchor` 改成 id 存在即 `Ok` 后该测试红（`resolved=[1,2]`，`raw/red_identity_verification_disabled.log`）→ 拒绝路径被钉住 | 同上 | 通过 |
| 9 | **过度拒绝语义固化（Lead follow-up P2-2）** | **PASS**：`nonproportional_resize_is_rejected_not_misbound` —— 板 L 100→200、孔固定绝对 `x=90`：PersistentId **不变**（rematch matched，old entity 1 → new entity 1），但归一化位置 0.90→0.45（Δ=0.45>0.2）→ `rebind` 显式 `Err`（`normalized position moved by 0.450000`），调用方需重新选择。该测试固化「保守拒绝」而非「静默接受」 | 同上 | 通过 |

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
| 全测量语料 | 49 | 866/981 | 5940/11347 | 55.21% |
| 不可构建（解析内核显式拒绝/未实现） | 13 | — | — | 逐条打印原因 |
| 按名跳过（`s16_*` 性能样本） | 12 | — | — | 名单打印 |

**回归的两个如实披露（Lead P2-2）**
1. **“100% 存活”≠“0 错配”**：拓扑保持子集里门限只算 id 存活率；**正确性**由判据 1 的独立 oracle 单独验证
   （0 错配），回归不做 oracle 判定。
2. 拓扑保持子集输出 **`position-inconsistent pairs 44`**（合法 resize 中特征绝对位置移动使归一化相对位置
   位移 > 0.2 的配对，属披露式启发，不是错配）：回归日志原样打印，本报告如实列在此处，避免把存活率当正确率。

## 3. proven-red（真实 commit / 用例 / 修复前输出摘要）

| # | commit（真实全 sha） | 用例 | 修复前结果 |
|---|---|---|---|
| a | `cd3e41b7e0bbdc298fe8e144b7e75e0e44a6b0ff`（red 采集树，WP-I1 已 stash，status 空） | `persistent_ids_survive_param_change` | **FAILED(compile)** `E0432: unresolved import aether_kernel::persistent_id`（+ E0599 无 `bind_selector`）。`raw/red_compile.log` |
| b | 同上 | `selector_rebinds_after_rebuild` | **FAILED(compile)** `E0599: no method named bind_selector / rebind_selection`。`raw/red_compile.log` |
| c | 同上 | 基线探针 `legacy_ordinal_face_ids_move_when_a_parameter_changes`（源码 `raw/red_baseline_ordinal_probe.rs`） | 探针通过（=证明缺陷）：凹槽件 H 50→70，9 个序号中 **2 个换面**（Face.3 +Z→+X，Face.4 +X→+Z）。`raw/red_baseline_ordinal_ids.log` |
| d | 同上（产品级，二进制 sha256 `0aaf5a07…8b016b`） | **shipped `C-AUDIT-M08-tnp` 自身扰动**（模型 L=200 vs 内联 L=220） | **LIE**：id 列表两边都是 [1..21]（shipped `face_id_stable` PASS），但 **6/21 个 id 换面**（11,12,13,15,16,17）；体积 545,147.35→590,147.35。`raw/red_gate_s_shipped_case_perturbation.json`。**订正：该 case 并非“无参数变化”，其断言对 M08 盲** |
| d2 | 同上 | 独立扰动 T 25→30 | **LIE**：体积 545,147→682,283，id 列表相同但 **8/21 换面**。`raw/red_gate_s_face_semantics.json` |
| e | `7e3c38f7a39ccac057277f6160ede98ef416a95b`（WP-I1 首版，修复前） | `alias_population_change_must_not_rebind_silently`（源码 `raw/red_alias_probe.rs`） | **FAILED（复现静默错绑）**：1 孔(x=50)→2 孔(x=30,70)，`rebind` 返回 `Ok([1])` 且绑到 x=29.999999999999996；rematch `faces 5/7`，`delta=0.19999999999999973` 恰在阈值内 → 无告警；2→3 孔时 2/2 错绑。`raw/red_alias_probe.log`。修复：种群基数进入 id + rebind 身份校验（回归 `hole_count_change_reports_lost_not_misbound`） |
| f | follow-up tip（销毁性改码，已还原） | `rank_swap_is_unverified_not_misbound` 守卫 | **FAILED（身份校验被关时）**：把 `verify_anchor` 在 id 解析后直接 `return Ok` → `rank swap: resolved=[1, 2] missing=[] unverified=[]`，测试红；恢复后 7/7 绿。`raw/red_identity_verification_disabled.log` → 拒绝路径零测试的 P2-1 已闭合 |

## 4. 影响面

**改动文件（全部在 WP-I1 write scope 内；未提交 master）**

| 文件 | 变更 |
|---|---|
| `crates/aether-kernel/src/persistent_id.rs` | 新增：签名/id（含种群基数）、重匹配报告、BoundSelection 绑定 + **身份校验**、5 单元测试 |
| `crates/aether-kernel/src/lib.rs` | +1 行 `pub mod persistent_id;` |
| `crates/aether-kernel/src/tessellator.rs` | +53 行 **inherent** 方法 `persistent_ids / bind_selector / rebind_selection / rematch_persistent_ids`（**未扩 `GeometryKernelTrait`**） |
| `crates/aether-kernel/tests/wp_i1_persistent_id.rs` | 新增 7 个集成测试（两条完成判据 + 序号重编号正向证据 + 孔数变化 alias 回归 + 序号不稳定性对照 + **秩交换拒绝路径** + **非比例 resize 过度拒绝固化**） |
| `crates/aether-lang/tests/wp_i1_regression.rs` | 新增 1 个 74 件语料参数扰动回归（仅测试，未改产品代码） |
| `docs/evidence/waves/WP-I1/**`、`docs/evidence/gate_s/case_change_records/WP-I1.json` | 证据：REPORT、proven_red.json、REVIEW.md、raw/ 日志与探针源码、Gate-S 草案 |

**未触碰**：`crates/aether-contracts/**`、`docs/evidence/T15.0b_contract.md`、`tools/gate_s/**`、其它 WP scope；
`u64` 句柄语义、`u32` 面/边序号语义、既有容差/断言 0 改动。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **产品通道缺口（需要 Lead 决策 D-0xx）**：快照/契约只带 `u32` 序号（`FaceMetadataContract.face_id`），
   产品 API 看不到 PersistentId，产品级 TNP 不可观测。把 `persistent_id` 加进
   `ConstructiveStepSnapshot.faces/edges` 属契约变更，按红线 2 停手上报；在此之前 Gate-S 只能用映射级断言
   （见草案）而不能用真正的 persistent-id 断言。
2. **OCCT 后端未覆盖**：`AutoKernel` 的 occt 路径不暴露 `BRepSolid`，本层只在解析内核可用。若 WP-K5 让 occt
   成默认，TNP 需在桥接层补一份（未覆盖，已披露）。Gate-S 草案因此标 `build: both` 但只测了 default 通道。
3. **拓扑编辑类不覆盖 + 保守拒绝（审查 B1 后语义已明确）**：种群变化/特征重排/改名/面分裂 → 相关实体报
   **丢失**（missing 或 unverified）并令 rebind `Err`；**同种群**的“近邻替换”在落到旧锚点 0.2 内且是唯一最近
   候选时仍会按“特征移动”接受（几何签名无法区分“同一孔移动”与“删除+新增”，属**固有限制**）。
   即：**不存在“种群变化/秩交换/位移>0.2/尺寸>4× 仍错绑”的路径；但“同种群近邻替换”仍可能按移动接受**——
   不能写成“不存在任何错绑路径”。
   **过度拒绝（有意）**：合法的大幅非比例参数变化可能被拒，例如板 L 100→200、孔固定绝对 x=90 时 PersistentId
   不变但归一化位置 Δ=0.45>0.2 → `rebind` `Err`，需重新选择；尺寸变化 >4× 同理。该语义由
   `nonproportional_resize_is_rejected_not_misbound` 固化，取舍原则是**宁可丢失/拒绝，不错绑**。
4. **非均匀/整体缩放路径**：`scale_brep_solid` 经 CSG 多边形重建（曲面边集变化），整体缩放**不是** TNP 不变
   变换；未作判据，语义同样是“丢失/拒绝，不错绑”。
5. **“82 件回归”替代口径（请 Lead 确认）**：任务书写“82 件回归”，仓内 82 件装配是 `aether-app` 内写死的
   STEP 件（无参数化模型），无法做参数扰动；本 WP 改用独立 deep_test 语料 74 件（49 件可测、35 件进门限），
   替代理由已写在本节。若 Lead 需要 82 件口径，需要先提供可参数化的 82 件模型。
6. **其它披露**：顶点域不持久化（显式 Err）；74 件语料中 12 件 `s16_*` 性能样本按名跳过（单件即超回测预算）、
   13 件解析内核不构建（逐条错误打印）；`rematch` 已改为 O(1) id 查表，但 `SolidPersistentIds::build` 未对
   1e4+ 边模型压测（审查 P2-5，披露）；64-bit 哈希碰撞用 debug_assert + 唯一性测试兜底（审查 P3，披露）。
   另（follow-up P3）：`PERSISTENT_ID_VERSION` 已 bump 到 2（id 定义加入种群基数，旧 v1 id 只会 missing、
   不会 alias）；`BoundSelection` 的 `persistent_ids`/`anchors` 长度不一致时不再被 `zip` 静默截断（缺锚点的 id
   记 unverified）；`rematch` 文档明确 **matched ≠ identity-verified**（身份校验是 `rebind` 的职责）。
   残余旧 sha 串已清理：`grep -rn 20354e0 docs/evidence/waves/WP-I1/raw/` 为空。
