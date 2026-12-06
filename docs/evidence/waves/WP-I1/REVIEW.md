# WP-I1（TNP：PersistentId / 重匹配 / 选择器重绑；register M08/R55）独立审查报告

> 审查人：`rev-i1`（独立审查代理，无项目历史记忆；不认识作者）。
> 审查对象：`task/WP-I1` @ `7e3c38f`，merge-base = `master` @ `67224f2`，`git diff master...HEAD --stat` = 23 files / +4275 / −0。
> 审查方式：只读仓库 + 复跑判据 + 临时改码做破坏性验证；**未提交、未改产品代码/测试（所有临时改动已 `git checkout` 还原，临时探针文件已删除；最终 `git status --short` 为空）**。
> 复跑/探针日志在仓库外：`G:/newcad/target/wt/WP-I1/review_*.log`（materials，不属于交付）。
> 环境：`cargo -j 1`，`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-I1`，OCCT_ROOT=`occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`，MSYS2 bash。

---

## ① 判定：**有条件可信**

**代码能力本身可信，两条完成判据复跑为真；但析出的交付声明有两处 P1 级不实，合并前必须修正（B1/B2），另有 3 条 P2 数字/覆盖问题应一并修。**

### 1.1 根因判定（代码是否真命中 M08）

| 主张 | 结论 | 证据 |
|---|---|---|
| PersistentId 是几何/拓扑签名，不是序号换名 | **成立**。64-bit 哈希（FNV-1a+SplitMix）的输入为实体种类、规范方向类、内腔标记、边凸凹、邻接多重集；面积/绝对位置/半径/平面偏置 d 不进入哈希，只作并列组内次级键（provenance→bbox 归一化相对位置→尺寸） | `crates/aether-kernel/src/persistent_id.rs:141-164`（签名结构）、`:301-344`（分组建 id）、`:831-856`（并列键）、`:1059-1081`（哈希）。序号只在 `PersistentEntry.entity_id` 里作对照，不参与 id |
| 匹配是 id 相等，不是最近邻 | **成立**。`rematch` 只按 `resolve_face/edge(entry.id)` 匹配；未命中记 missing，新实体记 new | `persistent_id.rs:565-639` |
| 拓扑不变参数变化下 id 稳定 | **成立**（板+H 50/60/72、孔半径 12→15、沉孔件 H 50→74，我的复跑 100% 存活、0 错配） | `crates/aether-kernel/tests/wp_i1_persistent_id.rs:415-618`；`review_criterion.log` |
| 确定性 | **成立**。并列组用 `BTreeMap` + 全序 `sort_by`；我用同参数独立建两次实体的探针，face/edge id 集合与 ordinal→id 映射均逐项相同 | 探针输出 `determinism: same_face_id_set=true same_edge_id_set=true same_ordinal_mapping=true`（`review_probe.log`） |
| 找不到就显式 Err、不半绑 | **部分成立、但被过度声明**。missing→`Err` 确实存在且测试钉住；但 **`rebind` 只检查 id “存在”，不检查该 id 是否仍指向同一语义实体**。在“新增孔改变并列组秩”的拓扑编辑下，旧 id 仍存在而指向了**另一个孔**，`rebind` 返回 `Ok`（静默错绑），`position_inconsistent` 也没有拦住（见 ③-E） | `persistent_id.rs:737-762`（仅 `is_complete()`）、`:766-782`（resolve 只查存在）；模块文档 `:46-61`（尤其 49-54 行“survival below 100 % instead of silently binding the wrong face”被证伪）；`docs/evidence/waves/WP-I1/REPORT.md:102-104`（“id 丢失即显式 Err，不会错绑”只对缺失成立，对别名不成立） |

结论：**修复命中根因的“拓扑不变参数变化”类**；**拓扑编辑类**虽然 REPORT §5-3 已披露“不覆盖”，但其披露的失败形态写错了（说会掉存活/不会错绑，实测可 100% 存活且错绑），这是本 MR 最严重的问题（B1）。

### 1.2 红线与 scope

- **契约 0 改动**：`git diff master...HEAD -- crates/aether-contracts docs/evidence/T15.0b_contract.md tools/gate_s` 为空；`tessellator.rs` 只加 4 个 **inherent** 方法（不扩 `GeometryKernelTrait`）：`tessellator.rs:358,364,375,386`。**成立**。
- **既有测试 0 改动/0 删除/0 ignore/0 放宽**：`git diff master...HEAD --name-status -- '*tests*'` 只有 3 个 `A`（2 个新测试文件 + 1 个 raw 日志）；新测试无 `#[ignore]`。**成立**。
- **越界**：改动仅 `crates/aether-kernel/{lib.rs,persistent_id.rs,tessellator.rs}`、两个新测试、`docs/evidence/waves/WP-I1/**`、`docs/evidence/gate_s/case_change_records/WP-I1.json`。与任务允许的“kernel 新模块+2 处小改、lang 1 回归、新测试、waves/WP-I1”一致。**成立**。
- **reproducibility**：`cargo fmt --all -- --check` = 0（`review_fmt.log`）；clippy 仅复核了作者日志（3 行无 warning，未重跑）。

---

## ② 判据复跑表（本审查实测）

| # | 判据 / 检查 | 命令 | 实测 | 结论 |
|---|---|---|---|---|
| 0a | 默认 kernel 套件 | `cargo test -j 1 -p aether-kernel` | **100 passed / 0 failed / 0 ignored**（25 个测试二进制） | 与报告一致 |
| 0b | lang 套件 | `cargo test -j 1 -p aether-lang` | **36 passed / 0 failed / 0 ignored** | 与报告一致 |
| 1 | `persistent_ids_survive_param_change` | `cargo test -j 1 -p aether-kernel --test wp_i1_persistent_id -- --nocapture` | **PASS**（3/3 测试）。板+H：3 个重建对均 面 7/7、边 15/15（100%，missing 0、position_inconsistent 0）；孔半径 12→15：7/7、15/15；沉孔件 50→74：9/9、18/18。oracle mismatches=0；日志原文 `mismatch rate = 0 / 3 pairs` | 判据成立 |
| 2 | `selector_rebinds_after_rebuild` | 同上 | **PASS**。重绑结果 = 新 build 上直接求选择器；顶面 centroid z=64、法向 +Z、面积 6400−π·16²；4 条竖棱长 64；plain box 上重绑 → `Err`（含 “did not survive … PersistentIds”）；空选择可绑/重绑；失败选择器 → `Err`；Vertices → `Err` | 判据成立 |
| 3 | proven-red 复现 | 见下 | (a)(b) 静态成立（master 无模块/方法：`git show 67224f2:...lib.rs` 0 处、tessellator 0 处、master tests 0 个 wp_i1）；(c) 由常驻对照测试复现（平面凹槽 H 50→70，2/9 共享序号换面）；(d) **用仓库外仍存在的 master 二进制（sha256 `0aaf5a07…8b016b` 与报告一致）重跑作者脚本，逐字复现 LIE：8/21 面语义变化、shipped `face_id_stable` 仍 PASS、体积 545147.35→682282.53**（`review_gate_s_probe.json`） | (a)(b)(c)(d) 均成立；但 provenance 记录有 P1 缺陷（B2） |
| 4 | 74 件语料回归 | `cargo test -j 1 -p aether-lang --test wp_i1_regression -- --nocapture` | **PASS**，与报告一致：74 语料 / 12 skip-slow / 13 unbuildable / 49 measured；门限子集 35/49，**面 492/492 + 边 2600/2600 = 100%**；全语料 **10550/12328 = 85.58%**（面 88.69%、边 85.31%）；14 个拓扑变化模型逐条列出。**注意**：门限子集输出 `position-inconsistent pairs 44`（REPORT 未披露，见 P2-2） | 85.58% 如实；但“100% 存活”≠“0 错配” |
| 5 | 新增测试数 | — | 8 个（5 单元 + 3 集成） | 与 REPORT §2-4 一致（§1-1 的“4 个单元测试”是错的，P3） |
| 6 | Gate-S 草案 / case_change_record | 静态 + 重跑 | shipped case 的 `face_id_stable` 确实只比 id 列表（`tools/gate_s/model.py:1073-1083`）→“断言对 M08 是盲的”**成立**；草案无新断言 kind、`tools/gate_s/**` 0 改动，属正确的 draft 停手；但 case_change_record 的 `defect_1_vacuous` **不成立**（见 B2） | 部分成立，需改记录 |
| 7 | 性能 / 确定性 | grep + 探针 | 重建路径 0 调用点（`persistent_ids/bind/rebind` 仅在 `tessellator.rs` 定义，未进入 `boolean_op`/`create_*` 等热路径）→ **不改变重建耗时**；显式调用时成本 O((F+E)log F) 建 id、rematch 的 `normalized_delta` 为线性查找 O(n²)（`persistent_id.rs:641-651`），大模型有理论风险；确定性见 ① | 重建不变慢；大模型 rematch 未压测 |

---

## ③ 破坏性验证记录（全部已还原；还原后判据重新变绿）

所有改动均在 `crates/aether-kernel/src/persistent_id.rs`，用 `git checkout --` 还原；每次记录日志。

| ID | 破坏方式 | 预期 | 实测（`review_*.log`） | 结论 |
|---|---|---|---|---|
| D1 | `build` 里 `id = PersistentId(entity_id + 域偏移)`（id 退化成序号） | 判据红 | **3/3 测试 FAILED**：控制件 oracle mismatch=7；criterion1 `position_inconsistent=12` 断言红；criterion2 plain-box `expect_err` 得到 `[4]` | **测试能识别“序号冒充 persistent id”** ✅（对应任务①） |
| D2 | `rematch` 改为确定伪随机配对（不再 id 相等） | 错配出现、判据红 | **criterion1 + 控制件 FAILED**（mismatch 29、position_inconsistent 20）；`selector_rebinds` 仍绿（它不用 rematch，符合预期） | 错配检测有效 ✅（对应任务②） |
| D3 | 从分组键+哈希里同时去掉 direction/adjacency/inner_cavity/convexity 四个签名字段 | 存活下降/错配 | **3/3 FAILED**：孔半径变化时 oracle mismatch=3（“存活 100% 但绑错”），控制件 mismatch=2，criterion2 重绑结果 `[2]≠[4]` | 签名字段整体是承重的 ✅ |
| D3b | **只去掉 adjacency**（分组键+哈希） | — | criterion1 **仍全绿**（板 100%、孔半径 100%、沉孔 100%、position_inconsistent=0、mismatch=0），控制件也绿；只有 `selector_rebinds` 红（顶面与 plain box 顶面不再可区分，`expect_err` 得到 `[2]`） | **criterion1 的样本对该字段不敏感**：若某实现把 adjacency 丢了，criterion1 单独看不出来（只有否定路径能兜住）→ 样本偏弱，如实指出 |
| 恢复 | `git checkout` + 删除临时探针 | 绿 | `persistent_ids_survive_param_change` 3 passed；`git status --short` 空 | 恢复完成 |

### ③-E 独立拓扑变化场景（我自造，用于回答“会不会错配”）

临时探针（已删除；日志 `review_probe.log`）：板 100×80×50，减通孔（r=8，同一 `feature_tag="drill"`）：

- **场景 1：1 孔（x=50）→ 2 孔（x=30, 70）**。`rematch` 汇总 `faces 5/7 (71.4%) edges 15/15 (100.0%) total 90.9% missing f=2 e=0 new f=3 e=3 position_inconsistent=0`。旧孔壁（唯一圆柱面，x=50）的 PersistentId 在新 build 里**仍存在**，配对到 **x=30 的孔壁**（`delta=0.200`，`consistent=true`，恰好等于阈值）。绑定旧孔壁后 `rebind` 返回 **`Ok([1])`**，重绑面 centroid x=**30**——**没有 missing、没有 Err、没有 position-inconsistent 告警，静默绑到另一个孔**。
- **场景 2：2 孔（x=30,70）→ 3 孔（x=20,50,80）**。两个旧孔壁都报“存活”，但分别绑到 **x=20** 和 **x=50** 的新孔壁（`wrong_bindings=2/2`）；`missing f=2` 只来自顶/底面的邻接签名变化，孔壁本身 100% “存活”。
- 确定性探针：同参数两次独立建体，id 集合与 ordinal→id 映射完全相同（见 ②-7）。

**含义**：REPORT §5-3 说“拓扑编辑不覆盖”是对的；但模块文档 `persistent_id.rs:46-61` 和 REPORT §5-4/§1-3 承诺的失败形态（“掉存活/显式 Err，不会错绑”）**不成立**。这比“丢失”更糟：调用方会以为绑定成功，把后续特征打到错误的面/孔上。

---

## ④ 问题清单（按严重度；文件:行号）

### P1（阻塞合并）

**P1-1 静默错绑 / 安全承诺不实（B1）**
- 位置：`crates/aether-kernel/src/persistent_id.rs:46-61`（模块文档“Honest limitations”，尤其 49-54 行）；`:737-762`（`rebind` 只查 id 是否存在）；`:766-782`（`rebind_report` 只 resolve）；`:641-651`（position 仅作报告，未参与接受判定）；`REPORT.md:102-104`（“id 丢失即显式 Err，不会错绑”）、`REPORT.md:40`（“错配 0”）。
- 证据：③-E 两个场景（1 孔→2 孔、2 孔→3 孔）都可复现 `Ok` 但绑到另一个实体；`position_inconsistent` 阈值 `<=0.2`（`persistent_id.rs:100`）恰好放过了 delta=0.2 的错绑。
- 要求：① 修正文档/报告措辞（拓扑编辑下可能 100% 存活且错绑，rebind 仅保证“不半绑”，不保证“不错绑”）；② 加一个钉住该行为的回归测试（明确 `Err` 或明确披露的错绑），或让 `rebind` 在 `position_consistent==false` 时拒绝（需要 Lead 定语义，因为 position 阈值只是启发式）；③ Gate-S draft `wp-i1-selector-rebind-is-explicit` 应补“别名”分支，而不只是 missing 分支。

**P1-2 proven-red / case_change_record 证据不实（B2）**
- 伪造全 sha：`docs/evidence/waves/WP-I1/proven_red.json:5` 写 `cd3e41b6b0e4ba3ba3a1e5d5d5b0b4e0f6a0c5e1`；实际 `git rev-parse cd3e41b` = `cd3e41b7e0bbdc298fe8e144b7e75e0e44a6b0ff`（后缀是编造的）。
- 基线 commit 三种说法互相矛盾：`REPORT.md:4` 说基线 `f88b3f3`；`proven_red.json:5,7` 与 `case_change_record:5`、`meta.txt:1,3,11` 说 `cd3e41b`；`raw/red_gate_s_face_semantics.py:92` 与 `raw/red_gate_s_face_semantics.json:14` 说 `20354e0`；而实际分支 base = `67224f2`（`git merge-base`/`HEAD^`），`f88b3f3..67224f2` 之间有 14 个提交。red 采集树与最终基线不一致（能力缺失部分静态成立，但 provenance 记录不可信）。
- `case_change_record` 的“空转”前提错误：`docs/evidence/gate_s/case_change_records/WP-I1.json:13`（以及 `REPORT.md:33`）称既有 `C-AUDIT-M08-tnp` “re-evaluates the identical source text again — no parameter moves”；实际 shipped case 第二步源文是 **L=220**（`tools/gate_s/cases/c_honesty.json:1836`），而模型文件默认 **L=200**（`docs/evidence/deep_test/models/s02b_bracket_nochamfer.aether:5`）——**参数确实变了**。“`face_id_stable` 只比 id 列表、对 M08 是盲的”这条成立（`tools/gate_s/model.py:1073-1083`），但“无参数变化→空转”不成立，替换基线的理由一半是错的。
- 另：`case_change_record:5` “(master baseline at capture; WP-I1 branch base)” 与实际 branch base 不符；`produced_red` (d) 的二进制构建树无法从字符串自证（行为我已用同 sha 二进制复现）。

### P2（不阻塞，但应在合并前改掉/披露）

**P2-1 criterion-2 正向断言不可区分“序号存储 vs persistent id”**：`tests/wp_i1_persistent_id.rs:743-750` 计算并打印 `ordinal_moved`，但**没有断言**；实测打印 `ordinal moved = false`（旧序号 [4]/[5,7,9,15] 与新序号相同）。仅靠 752-762 的 plain-box 否定路径才区分。报告没有夸大这点，但建议把“序号未变”作为显式说明，或换成序号确实变化的 fixture（如平面凹槽件）以让正向断言也承重。

**P2-2 回归“100% 存活”≠“0 错配”，且 44 个 position-inconsistent 配对未披露**：`crates/aether-lang/tests/wp_i1_regression.rs:469-520` 门限只算存活率；我复跑输出 `topology-preserved subset: … position-inconsistent pairs 44`（`review_regression.log`），而 `REPORT.md:44,61-64` 只写 100% 存活，未提这 44 对。拓扑保持子集里也没有 oracle/mismatch 校验（只有 criterion1 有）。建议在 REPORT/门限说明里写清“存活率不是正确率”。

**P2-3 “82 件回归”与数字不实/不一致**：
- `REPORT.md:40` “错配率 = 0/60 对”无出处：测试日志只有 `0 / 3 pairs`（3 个 rebuild 对）；按 matched 实体对算是 66+22+27=115 对。应改为可复算的数。
- `proven_red.json:80` / `case_change_record:53` 写 **85.61%**，实际（我复跑与 `raw/green_regression.log:188`、`REPORT.md:44,62`）是 **85.58%**（10550/12328）。
- `REPORT.md:13` 写“4 个单元测试”，实际模块内 5 个（`persistent_id.rs:1088-1195`：unique / box survive / circle / polygonal / vertices）。
- 计划行写“82 件回归”；实际用 74 件 deep-test 语料、49 件 measured、35 件进门限（12 件按名跳过 s16_*、13 件解析内核不构建）。`REPORT.md:28-30,43-44` 有披露，但“任务书允许 deep_test 或 82 件”无法在仓库内验证；建议把“82 件回归 → 74 语料/49 实测”的替代理由写进 REPORT §5 由 Lead 确认，而不是只写在 §1-4。

**P2-4 Gate-S 草案跨 build 不一致**：既有 case `C-AUDIT-M08-tnp` 是 `build: occt`（`c_honesty.json:1826`），草案替换 case 是 `build: default`（`gate_s_cases/wp_i1_cases_draft.json:7`）；用 default 替换会丢 occt 通道覆盖（occt 本来无 persistent id 通道）。草案 `blocked_on` 已说明新断言缺，但没写“build 变化”这一影响。

**P2-5 rematch 的 O(n²) 查找**：`persistent_id.rs:641-651` 每个匹配对线性扫 `new_map.entries()`；大模型（>1e4 边）可能成为瓶颈。当前回归 49 件共 15.5 s，未见问题；无压测。属披露项。

### P3（文字/实现细化，可后补）
- `persistent_id.rs:100` 的 `POSITION_CONTINUITY_TOL=0.2` 与 `<=` 比较；③-E 的 delta 恰为 0.2 未告警。即使告警，`rebind` 也不消费该字段，故只是诊断。
- `persistent_id.rs:374-392`：`face_by_id/edge_by_id` 用 `HashMap::insert` 静默覆盖；若 64-bit 哈希碰撞（理论上）会静默丢实体，无碰撞检测。可加 debug_assert/文档。
- `persistent_id.rs:831-856` 并列键以 provenance 字符串开头；特征改名/重排会改变并列秩（REPORT 已把历史型 TNP 排除，但与 P1-1 的错绑风险叠加，建议在文档里把“重命名/重排 → 可能错绑”一并写明）。

---

## ⑤ 未验证 / 无法验证之处（不猜）

1. **(d) 产品级 LIE 的构建树**：我用仍存在的 `C:/Users/zsfzr/AppData/Local/Temp/aether-app-master.exe`（sha256 与报告一致，未变）重跑了作者脚本，**8/21 面的数值逐位复现**；但该二进制是否确实由 `master`（哪个 sha）构建，无法从文件自证（脚本硬编码的 `20354e0` 与 proven_red 的 `cd3e41b` 本身不一致）。因此“LIE 行为”已验证，“二进制来源 sha”未验证。
2. **(a)(b) 在 master 树上实际跑红**：未在 master worktree 跑（会扰动主树）；但静态核对 master 无 `persistent_id` 模块/`bind_selector`/wp_i1 测试（3 个 0），编译红在逻辑上成立。未重跑。
3. **(c) 基线探针的独立复跑**：未把 `raw/red_baseline_ordinal_probe.rs` 拷回测试目录重跑（red line）；但常驻控制测试（`wp_i1_persistent_id.rs:810-891`）在本次复跑中复现了同一事实（2/9 共享序号换面），视为等价验证。
4. **OCCT 后端 TNP**：未测（`aether-kernel-occt` 无 `persistent_id` 引用，`AutoKernel` 不暴露 `BRepSolid`；REPORT §5-2 的“未覆盖”成立，但也意味着 occt 默认化后 TNP 无能力——属 not_covered，需 Lead 决策）。
5. **非均匀/整体缩放的 TNP 行为**：未实测；`scale_brep_solid` 经 CSG 多边形重建（`exact_features.rs:1922-1929`），REPORT §5-4 说“id 可能丢失”与代码路径一致，但“不会错绑”同 P1-1 一样是未证承诺。
6. **clippy**：未重跑（作者日志 3 行、无 warning；`cargo fmt --check` 我已重跑=0）。
7. **82 件装配/world 2 语料**：未跑；该语料是 `aether-app` 内写死的 82 个 STEP 件（`crates/aether-app/src/main.rs:7,320-328`），无参数化 `.aether` 模型，无法做参数扰动回归。
8. **性能压测**：未对 1e4+ 边模型的 `SolidPersistentIds::build/rematch` 计时；仅从“重建路径无调用点”与回归总耗时判断无重建性能回归。
9. **拓扑变化探针的复现件**：按红线未在仓库留探针源码（只删了临时文件）；场景/数值已完整记录于 ③-E，日志 `review_probe.log` 在仓库外。若 Lead 要复跑，可要求作者把该场景补成正式测试（建议放 `crates/aether-kernel/tests/`，并让它断言“要么 Err 要么 position-inconsistent 拒绝”，作为 P1-1 的修复验证）。

---

## ⑥ 给 Lead 的合并条件（本报告结论）

**可合并的必要条件**：
1. **B1**：修 P1-1 —— 改模块文档/REPORT 的错误承诺，并补一个钉住“拓扑编辑下 100% 存活但错绑”的测试；或在 `rebind` 里消费 `position_consistent` 使其显式拒绝。二者择一由 Lead 定，但不能再保留“不会错绑”的声明。
2. **B2**：修 P1-2 —— `proven_red.json` 的真实全 sha（`cd3e41b7e0bb…`）与唯一基线 commit；`case_change_record` 删除/修正“无参数变化→空转”（改为“参数改了但断言只比列表，实测 8/21 换面”已经足够有力），`commit_at_change` 改成真实 branch base；统一 probe 的 `20354e0` 字样或删除该字段。
3. **P2-1..P2-3** 至少改数字与披露（0/60、85.61、4 个单元测试、44 个 position-inconsistent、82→74 的替代口径）。

**代码能力**（PersistentId 签名层、id 相等匹配、missing→Err、两条判据、既有测试全绿、契约 0 改动）**本身通过审查**。
