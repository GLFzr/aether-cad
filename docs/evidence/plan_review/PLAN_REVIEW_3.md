# PLAN_REVIEW_3 —— Phase 15A 契约 v2 / 计划 v2 独立验收

- **被审对象**：
  1. `docs/evidence/T15.0b_contract.md`（255 行，契约 v2，D1–D16）
  2. `docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md`（584 行，计划 v2，12 任务）
  3. `docs/PHASE15_PLAN_STATE.md`（77 行，一页纸）
  4. `docs/superpowers/specs/2026-12-03-phase15-industrial-kernel-design.md`（253 行，§2/§3/§5/§7/§8）
- **复核基准**：HEAD `694bfa9`（2026-12-04 00:40）。评审期间两支文档被更新过（`694bfa9` 把 `SolidMetricsContract.inertia_*` 改成 `Option`、把 T1 的 3 个 primitives 测试写死名字），本报告按更新后的版本复核；此前判为问题的"零矩阵冒充惯量""T1 期望数不可核对"已在该 commit 修掉，不再列入。
- **方式**：纯静态。读文档 + 逐条对照 `docs/evidence/plan_review/` 下的评审与实测日志 + `grep`/`read` 复核产品代码与 cadrum 0.9.2 源码 + 独立算术复核 + `du`/GitHub release API 复核构建资产。**未运行 cargo、未构建、未修改产品树**；唯一写入文件为本文件。
- **证据口径**：凡是日志里没有、只能从磁盘残留或外部 API 得到的事实，本报告都单独标注（见 §2、§3、§6）。

---

## 0. 结论

**不能按现稿开工（NO as written），但离可开工只差一轮文档修订**：契约 D1–D16 的实测底子总体扎实——D3 的 9 行布尔表与 `R2_boolean.log` 逐行一致、D9 的桥数字与 6 类静默空实体与 `R4_bridge.log` 一致、D13 的 1m54s/24min 能复算——真正阻断执行的只剩三类：D16 路由矩阵覆盖不了 v2 的 20 个 trait 方法（且回退没有按句柄归属设前提）、S8 的临时取边逻辑没有替换任务、以及 spec 正文还留着与 D16/D9/D13 相反的旧文。

**最需要先改的一条：把 D16 重写成"20 个 trait 方法 × 句柄归属 × 回退前置条件"的完整路由矩阵**——补 `solid_metrics`/`solid_mesh`/`face_metadata`/`edge_metadata` 四行、删掉 `inertia`/`is_watertight` 两个字段行、给 `read_step` 定无 handle 时的判据、加一条总则"含 OCCT 操作数时该操作只能走 OCCT（D9 禁止回桥）"、并给 `apply_fillet/chamfer/shell` 的解析回退加上"仅当 base 是解析句柄"的前提；不做这一条，T5 的核心状态机无法写，T5.5 的 `active_view`（逐调用这 4 个新方法）也无据可依。

---

## 1. 必须改（阻断）

### 1.1 D16 路由矩阵不可执行（T5 的唯一输入）

**位置**：contract `D16` 表（`T15.0b_contract.md:221-241`）、plan T5 Step 2（`plan:448`）、plan T5 Interfaces（`plan:399-413`）、plan T5.5 `active_view`（`plan:467-472`）。

**问题（六条，均可静态证伪）**：

1. **覆盖不到 v2 的方法集**。v2 的 trait 是 14 个既有方法 + 6 个新方法 = **20** 个；D16 表只有 16 行，且其中 `inertia`、`is_watertight` 在 v2 里**已不是方法**（是 `SolidMetricsContract` 的两个字段），而真正新增的 `solid_metrics`/`solid_mesh`/`face_metadata`/`edge_metadata` 四个方法**一行都没有**。T5.5 的 `active_view`（`plan:467-471`）逐字段调用 `metrics/mesh/faces/edges/step`，T5 自己的 `clean_box_goes_through_the_analytic_path_without_fallback` 与 `handles_never_collide_across_backends`（`plan:416-439`）也调 `solid_metrics`——现在没有任何文字规定它们按 handle 归属路由。
2. **`read_step(bytes)` 无 handle 可"跟随"**。D16 写 `write_step` / `read_step`"跟随 handle"，但 `read_step` 只有字节。T6 的负向对照（`plan:495-497` "把抽壳件的 STEP 换成抽壳前父体的 STEP"）与 T5.5 的导入都要这个判据。必须二选一定死：① 按 STEP 文本判定（含 `MANIFOLD_SOLID_BREP`/`BREP_WITH_VOIDS` → OCCT；`FACETED_BREP` → 解析），记录 fallback；② 先解析、`Err` 再 OCCT，两边都失败才 `Err`。
3. **跨后端句柄上的"解析-first"方法没有规则**。D16 说 `boolean_op`/`mirror_solid`/`translate_solid`/`extrude_polygon`/`revolve·sweep·loft` 主后端是解析；但 `create_box`（解析）→ `apply_fillet`（OCCT，成功）之后，句柄是 OCCT 所有，上述方法无法在解析侧重放，D9 又禁止 OCCT→解析桥。必须加总则：**实现后端第一判据是操作数 handle 的归属；D16 的"主后端"只在全部操作数为解析句柄时成立；含 OCCT 操作数时改走 OCCT 并记 `FallbackRecord`**。并补一条 T5 测试：`box(解析) → fillet(OCCT) → boolean(OCCT)` 能跑通且体积正确。
4. **回退前置条件缺失**。`apply_fillet`/`apply_chamfer`/`apply_shell` 的"→ 解析"只在 **base 是解析句柄**时可行（D9 单向）；OCCT 句柄上的失败只能 `Err`。D15.2 的"自愈 warning 透传"同样只在这一前提下成立。现在 D15/D16 都写成无条件回退。
5. **回退目标在 OCCT 侧根本没有实现**。D16 里"解析 `Err` → OCCT"共 5 行，其中 primitives（T1）与 `boolean_op`（T2）有实现；其余 3 行覆盖的 **6 个方法**（`extrude_polygon`、`revolve_profile`、`sweep_profile`、`loft_sections`、`mirror_solid`、`translate_solid`）在计划里**没有任何任务**在 `OcctKernel` 上实现——T1 明确写"全部方法先 `Err`，除图元与 `solid_metrics`"（`plan:199`）。于是这 3 行是空头承诺：解析侧一旦失败，OCCT 回退必 `Err`。
6. **用户对 `apply_chamfer` 的疑问——判断**：
   - **前提纠正**：解析后端的 `apply_chamfer` **不是** trait 默认的静默 `Ok(base_handle)`。`HybridGeometryKernel` 覆盖了它（`crates/aether-kernel/src/tessellator.rs:114-131` → `healing.rs:59-73`），会做真倒角几何。所以"回退成功但没倒角"这个版本**不成立**。
   - **但确实有漏洞，且是同一族**：`healing.rs:71` `let safe_d = distance_mm.min(max_safe * 0.95);` —— 超限时**静默夹紧**到更小的倒角；`apply_chamfer` 的返回类型是 `Result<u64,String>`，**没有 warning 通道**，D15 只规定了 fillet 的双后端对照。于是"OCCT 超限 `Err` → 回退解析 → `Ok`（倒角尺寸已被改小）→ 用户无感"是真实的静默降级。
   - **同类更严重**：`apply_fillet_with_self_healing` 与 `apply_chamfer_geometry` 在 selector 求值为空集时返回 `Ok(solid.clone())`（`healing.rs:20-22`、`:66-68`），凹边被过滤后也返回原体（`healing.rs:110-123`，P0-3 的"凹边静默 no-op"）；于是"回退成功但什么都没做"也成立。
   - **改法（二选一，写进 D15/D16）**：① 最简单——`apply_chamfer` **不设解析回退**，OCCT `Err` 原样返回（只留 `FallbackRecord` 或干脆不记）；② 或给 `apply_chamfer` 增加 warning 通道（超范围，不建议 15A 做）。无论选哪条，都要补契约条款 + 测试："selector 求值为空 / 只命中不可倒角边 → `Err`，不得 `Ok(base)`"；`apply_fillet`/`apply_shell` 同样适用。

**改法**：重写 D16 为完整矩阵（20 行），列 = `方法 | 主后端 | 回退方向 | 前置条件 | 回退记录 reason`；加三条总则（handle 归属优先 / 回退仅解析句柄 / 跨后端必须过桥）；把 T5 的"逐方法实现"改成按矩阵实现 + 一条 mixed-handle 测试；把 T5.5 的 `active_view` 用到的 4 个方法明确成"跟随 handle"。

---

### 1.2 S8 未闭合：临时取边逻辑没有任何任务负责替换

**位置**：`plan:328`（T3 用 `topology::longest_top_edge_id` 临时逻辑）、`plan:352`（T4"供 T3 把临时逻辑替换掉"）、`plan:566`（Self-Review "Lead 在 T4 审查时检查这条"）、写域表 `plan:102`（T3 只有 `features.rs` + `tests/fatal_defects.rs`）。

**问题**：
- T3/T4 同在波次 2 并行（`plan:129`），T3 先用假 selector 让测试全绿；T4 合并后**没有任何任务再打开 `features.rs`**（T5/T6/T5.5 的写域都不含它）。"Lead 在 T4 审查时检查这条"只能检查 T3.log 里有没有标注，不能完成替换。
- 假逻辑是"取最长顶边"：OCCT-first 的 `apply_fillet` 在生产路径上会**忽略用户传入的 `SemanticSelectorContract`**，对所有 selector 都倒同一条边——这比"折面圆角"更糟，直接违反 spec §4 反目标"让上层继续假装支持未实现的特征"。
- `topology::longest_top_edge_id` 本身也无主：`topology.rs` 是 T1 的写域，T1 brief（`plan:203-205`）只要求 id 映射，没有这个函数。T3 若自己加就改了 T1 的文件（越界）。
- 连带：所有"恰好一条边"的测试都没有写死 selector 表达式。T3（r49/r60）与 T5 的 `fillet_goes_to_occt_first`（`plan:426-428`，期望体积 `400000-618.0533`）需要精确选中一条 **80 mm** 的边；T2m 的 62 顶点网格（`plan:365`）对应 R4 的那条 **100 mm** 边（体积 399227.433388）。语义谓词里只有 `And(EdgeParallel{...}, WithinSphere{...})` 这类组合能拼出单边，plan 一个字都没写。

**改法**：写进计划（二选一）：
- **A（推荐）**：新增 **T4.5**（依赖 T3、T4；写域 `crates/aether-kernel-occt/src/features.rs`；出口判据 = `grep -n "临时\|FIXME\|longest_top_edge_id" features.rs` 为空 + 同一 base 用两个不同 selector 得到不同边数 + T5 的 `fillet_goes_to_occt_first` 断言 `fallbacks().is_empty()` 且体积对）；若保留 `longest_top_edge_id`，把它写进 T1 的 `topology.rs` 交付物。
- **B**：把 T4 前置到 T3 之前（T3 依赖 T4），删掉临时逻辑那一段。
- 同时给 T3/T5/T2m 的每个"单边"测试写死 selector 表达式与期望边数。

---

### 1.3 `solid_metrics` 有三个 owner，且波次 2 的两个测试在各自合并时不可能通过

**位置**：`plan:199`（T1：OcctKernel "全部方法先 Err，除图元与 solid_metrics"）、`plan:223`（T1 的 `box_volume_is_exact` 断言 `inertia == Some(...)`）、`plan:330`（T3 Step 3 "`solid_metrics`（本任务负责其中的惯量部分）"）、`plan:104`（T2m "`SolidMetricsContract` 填充"）、`plan:285-287`（T2 测试依赖 `solid_metrics().is_watertight`）、`plan:345`（T4 测试依赖 `face_metadata()`）。

**问题**：
1. **三个 owner、两个文件**：T1 说它实现 `solid_metrics`（且它的测试已经断言惯量），T3 说它负责惯量部分（写在 `features.rs`，但 `solid_metrics` 在 `metrics.rs`/`lib.rs`，T3 改不到），T2m 说它"填充" `SolidMetricsContract`。三个子代理会各写各的，且 `metrics.rs` 同时落在 T1 目录与 T2m 写域里。
2. **波次 2 的两个门禁必然红**：T2（波次 2）的渐切实例断言 `m.is_watertight`，需要 T1/T3 把 OCCT `solid_metrics` 的 `is_watertight` 填好；T4（波次 2）的 id 一致性测试要调 `face_metadata()`，而它是 T2m（波次 2b）的交付物。按现波次，T2/T4 在自己的门禁时拿到的是 `Err("... not implemented")`。
3. T3 的 `inertia_is_about_world_origin_at_unit_density` 与 T1 的 `box_volume_is_exact` 断言的是同一个东西（OCCT 盒的惯量），测试重复。

**改法**：**T1 独占 `solid_metrics`**——在 T1 建 crate 时就于 `metrics.rs` 一次实现 volume/area/centroid/bbox（`volume()/area()/center()/bounding_box()`）+ `is_watertight`（`sew(iter_face(),1e-6).is_ok()`）+ inertia（`Solid::inertia()`），都是 cadrum 一行调用；T2/T3/T2m 的相关条目改成"测试 + 文档"（T3 保留平移盒对照测试，T2 保留 sew 边界测试）。T4 的 `face_metadata` 交叉断言移到 T2m 的 `mesh_metadata.rs`，并把 T2m 依赖改成 `T1,T4`（或把该断言放到 T6.5）。这样 T2/T4 在波次 2 可以自洽通过。

---

### 1.4 feature 传播比使用它的任务晚一个波次；写域表有 6 个缺口

**位置**：`plan:107`（T5.5 写域）、`plan:110`（T10b）、`plan:129-133`（波次）、`plan:466`（T5.5 用 `#[cfg(feature = "occt")]`）、`plan:527-534`（T10b 才建 feature 链）、`plan:476-478`（T5.5 新建 `crates/aether-app/tests/occt_mcp_smoke.rs`）、`plan:109`（T6.5 写域）、`plan:520`（T6.5 要写 `docs/evidence/T6.5_assertion_ownership.md`）、`plan:549`（T11 要改 spec）、`plan:547`（T11 命令）。

**问题**：
1. **顺序死锁**：T5.5（波次 4）要在 `aether-mcp` 里用 `feature = "occt"`，但 `aether-mcp/Cargo.toml` 的 `[features]` 与 `aether-kernel` 的 optional 依赖由 **T10b（波次 5）** 才加。T6（波次 4）、T6.5（波次 5）的 `--features occt` 同样依赖 T10b。T5（波次 3）加入 `aether-kernel → aether-kernel-occt` 依赖时没有 optional/feature，从波次 3 到 5 之间默认构建会拉 OCCT，与 D14.1"默认关闭"不一致。
2. **写域缺口（逐条）**：T5.5 要新建 `crates/aether-app/tests/occt_mcp_smoke.rs`，写域没有 `crates/aether-app/tests/`；T5.5 要在 `aether-mcp` 用 feature，写域没有 `crates/aether-mcp/Cargo.toml`；T6.5 要写 `T6.5_assertion_ownership.md`，写域只有 `T6.5.log`；T11 要"在 spec 里把 M15.7 标为 Phase 15C"，写域没有 spec（且该标记已在 `spec:167` 存在，属冗余）；**每个任务**按执行协议要落 `docs/evidence/<task-id>.log`（`plan:75`），但写域表里只有 T11/T6.5 有 `docs/evidence/`。
3. **AutoKernel 的 cfg 归属缺主**：T5 无条件创建 `auto_kernel.rs` 并加 `aether-kernel-occt` 依赖；T10b 的写域只有 Cargo/CI，**不含 `crates/aether-kernel/src/{lib,auto_kernel}.rs`**，所以"OCCT 关闭时 AutoKernel 不编译"这个改动没有 owner。

**改法**：把 T10b 拆成 **T10b1**（feature 声明与四级传播 + 依赖 optional + `AutoKernel` 的 `#[cfg]` 门；依赖 T5，排在波次 3.5；写域加 `aether-kernel/src/{lib,auto_kernel}.rs`、`crates/{aether-app,aether-lang,aether-mcp,aether-kernel}/Cargo.toml`）与 **T10b2**（CI + `--no-default-features` + 纯解析验证；依赖 T5.5，波次 5）；T5.5/T6 排在 T10b1 之后；补写域：T5.5 + `crates/aether-app/tests/` + `crates/aether-mcp/Cargo.toml`，T6.5 + `T6.5_assertion_ownership.md`，T11 + spec（或删掉这条）；写域表逐任务加 `docs/evidence/<task-id>.log`。

**附：写域/归属矩阵（按现表，逐任务）**

| 任务 | 写域 | 与他人的重叠/缺口 |
|---|---|---|
| T1 | `crates/aether-kernel-occt/`（整目录）、contracts/lib.rs、kernel/{tessellator,lib}.rs、根 Cargo.toml | 裸目录包含 T2/T3/T4/T2m/T10a 的文件（跨波次可，但"互斥"只在时间维度成立，需写明"T1 合并后文件由对应 owner 接手"）；缺 `docs/evidence/T1.log` |
| T2 | occt/src/{boolean,io}.rs、tests/{boolean_step,watertight}.rs | 无 |
| T3 | occt/src/features.rs、tests/fatal_defects.rs | 需要 `topology::longest_top_edge_id`（T1 文件，未交付）；`solid_metrics` 惯量落在 T2m 文件 |
| T4 | occt/src/selector.rs、tests/selector.rs | 交叉断言依赖 T2m 的 `face_metadata` |
| T2m | occt/src/{mesh,metrics}.rs、tests/mesh_metadata.rs | `metrics.rs` 与 T1 目录/`solid_metrics` 归属冲突 |
| T10a | occt/Cargo.toml、occt/src/lib.rs（"仅 `#[cfg]` 行"） | 文件属 T1 目录；"仅 cfg 行"与"关闭 feature 时 OcctKernel 不能含 `cadrum::Solid` 字段"不符（要双 struct/空壳） |
| T5 | kernel/src/{auto_kernel,lib}.rs、kernel/Cargo.toml、tests/auto_kernel.rs | kernel/lib.rs 与 T1 同名文件（跨波次）；kernel/Cargo.toml 与 T10b 重叠（跨波次） |
| T5.5 | mcp/tools.rs、app/src/{server,main,lib}.rs | **缺 app/tests 新文件 + mcp/Cargo.toml** |
| T6 | app/tests/export_roundtrip_gate.rs | 无（在 T6.5 目录范围内，跨波次） |
| T6.5 | app/tests/（新增/注释）、docs/evidence/T6.5.log | **缺 `T6.5_assertion_ownership.md`** |
| T10b | 根 Cargo.toml、4 个 crate Cargo.toml、ci.yml | **缺 aether-kernel 源码的 cfg 门**；与 T5/T10a 的 Cargo.toml 跨波次重叠 |
| T11 | docs/evidence/、根报告 | **缺 spec**；`docs/evidence/` 与所有任务的日志重叠（需例外条款） |

---

### 1.5 spec 正文还留着被 D16/D9/D13 推翻的旧文（执行者会当权威）

**位置与改法（逐条）**：

1. `spec:102` "**调度策略**：`AutoKernel` 先试解析 fast path…失败或遇到不支持的特征时 fallback 到 OCCT" —— 这是 F10 明确证明写反的那句。改成本文 D16 的按能力路由，或至少加"已被 D16 取代"。
2. `spec:108-111` "**OCCT 是唯一权威存储**（`Solid`），解析后端只在 fast path 内临时构造、计算完即弃…需要解析 fast path 的结果回灌时，走 STEP 字符串往返" —— 与 D10/D9/plan 的实际设计（AutoKernel 按 handle 记录归属、解析体长期留在解析句柄表、桥单向）相反；"回灌走 STEP"更是 D9 判定为"静默失败"的方向。按 D9/D10 重写。
3. `spec:100` "需要新增 `inertia`、`fillet_variable`、`shell_with_faces`、`draft`、`sew`、`read_step`" —— v2 只加 6 个方法；`fillet_variable`/`draft`/`sew` 明确不做（D7.5/D8/D6）。删掉或标注"v2 已裁决"。
4. `spec:81,191` "commit 余量 ~1.8 GB / 首次构建 18 分钟 / commit 1.8 GB 导致 OOM" 与 `plan:48` "本机 free commit 约 9 GB"**直接矛盾**，且 18 分钟是未预置 `OCCT_ROOT` 的旧路径（D13 预置后 1m54s）。统一成一个实测值并注明测量时间。
5. `spec:82` "首次构建下载预编译 OCCT（约 100–200 MB）" 与 D13 "下载 **473 MB**" 都错：**473 MB 是解压后目录**（我 `du -sm` 实测 473 MB），GitHub release 资产 `occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD.tar.xz` 是 **38,954,620 B = 37.1 MiB**（[release API](https://api.github.com/repos/lzpel/cadrum/releases/tags/occt-8_0_1_rev4)）。两处统一成"下载约 37 MB，解压 473 MB"。
6. `spec:167,169` "合计约 15–24 周"、`spec §5` 的 M15.1–M15.4 = 1–2 + 2–3 + 3–4 + 1–2 **周 = 7–11 周**，与 `spec §5.1:181` "**13–18 天**" / `plan:113` "13–18 天" / `PHASE15_PLAN_STATE:36` 差 **3–4 倍**。把 §5 各里程碑估时改成 13–18 天口径，或明写"§5 表仅保留里程碑/出口判据，估时已被 §5.1 取代"。
7. `spec:162` M15.2 出口 "同一模型两后端结果一致（体积 1e-9）" 与 D9 单向桥矛盾——OCCT→解析不可行，能测的只有"解析体过桥到 OCCT 后体积 ≤1e-9"。改写成单向表述。
8. `spec:163` M15.3 出口 "审计列出的 6 个复现步骤全部转为通过" 未枚举（见 1.6），且可能把 M15.5 的干涉混进来（15A 不做）。

---

### 1.6 "6 个复现步骤"不可执行

**位置**：`spec:163,178`、`PHASE15_PLAN_STATE:18`、`plan:520`（T6.5 第 3 条）。

**问题**：三处都说"审计的 6 个复现步骤写在 `crates/aether-app/tests/capability_boundary_eval.rs` 里"，但该文件只有 **1 个 `#[test]`**（`grep -c "#\[test\]" = 1`），内部是 **16 个标签**（T1.1–T1.6、T2.1–T2.3、T3.1–T3.2、T4.1、T5.1、T6.1–T6.2，`grep -nE "T[0-9]\.[0-9]"` 可数）；"6 个"既对不上 1，也对不上 16，更没有任何文档给出这 6 条的清单。结果是 T6.5 的"逐条断言已修复"无法执行，T11 也无法判定 M15.3 是否闭合。

**改法**：在 T6.5 brief 里列显式表：`(id, 建什么模型, OCCT 断言, 负向对照, 对应审计条目)`，建议取审计 P0-1（抽壳导出）/P0-3（圆角折面）/P1-5（型腔穿孔往返）/P2-13（倒角夹紧）+ D4 的 no-op + D3 的 `NotOne(n)` 共 6 条（或明确改成 4 条并把 M15.3 出口改成引用该表）；把 spec:163 的"6 个"改成"T6.5 表列的 N 条"；把 M15.5 的干涉从 M15.3 出口剔除。

---

### 1.7 门禁命令与期望计数错误（会让 T11/T1/T2m 假失败或不自洽）

| # | 位置 | 问题 | 改法 |
|---|---|---|---|
| 1 | `plan:547` | `cargo test -j 1 --workspace --features occt`：根 `Cargo.toml` 是**虚拟 workspace**（无 `[package]`），`--features` 在虚拟 workspace 上必须落到具名 package（本会话禁止跑 cargo，无法实测当前 cargo 行为，但这是 cargo 的已知约束）；"期望 **178** + 新增全绿"也没算新 crate：`aether-kernel-occt` 是 workspace 成员，默认 `cargo test --workspace` 就会跑它的测试（default feature `occt` 打开） | 改成 `-p aether-app --features occt` + 各 crate 单跑，或 `--features aether-app/occt`；期望数改成"既有 178 全绿（单独计数）+ 新 crate 的 N passed" |
| 2 | `plan:113` | "T1 要建 crate 与 **17** 个 trait 方法的骨架"：v2 是 14 + 6 = **20** | 改 20 |
| 3 | `plan:100,205` | "**7 个模块** stub"，随后列表是 **8** 个（primitives/topology/boolean/io/features/selector/mesh/metrics） | 改 8 |
| 4 | `plan:365` vs `plan:382` | T2m 断言 "fillet r6 体：Mesh **62 verts / 144 indices / 48 face_ids**（R4）"，但同 brief 要求 `deflection_angular ≤ 0.2 rad`；R4 的 62/144/48 是 `Tessellation::default()`（0.5 rad，`target/review/probe4/src/bin/r4_bridge.rs:145` `Default::default()`）的结果，收紧到 0.2 rad 后顶点/索引数必变 | 拆两条：默认 tessellation 断言 R4 的 62/144/48；0.2 rad 只断言"顶点数增加、无 NaN、`triangle_face_ids.len()==indices/3`" |
| 5 | `plan:59`（Review Focus #1）与 `contract:219`（D15.3） | "解析 r=60 → `Ok` + `Some(warning)` 且 **`fallback_value_mm < 6`**"：只对 **100×80×6 薄板**成立（相邻面最小边 6 → max_safe≈5.88 → fallback≈5.76）；同句里的 **100×100×50 板** max_safe≈49 → fallback≈48，断言 `<6` 必失败 | 解析侧对照明确写成 100×80×6 薄板（`plan:431-433` 的 T5 测试已是这么写的），或把阈值改成 `≈48`；contract D15.3 也要写死几何 |
| 6 | `plan:494` vs `contract:94`（D6.2） | T6 用 **1e-6** 相对容差，D6.2 写 **1e-9**；D6.2 是"真门禁" | 统一 1e-9（R4/probe 实测 STEP 往返 0~7.8e-15，可达） |
| 7 | `plan:494-501` | "FACETED_BREP 允许清单"未定义文件、格式、维护者 | 定义 `crates/aether-app/tests/fixtures/faceted_whitelist.json`，或明确"本阶段为空清单，出现即失败" |

---

### 1.8 小处不一致会导致两个执行者写出不同语义

1. **`BackendKind` 未定义**：contract D2（`:40-41`）与 `plan:412` 都用 `BackendKind`，全仓 `grep BackendKind` = **0**。在 T5 Interfaces 补 `pub enum BackendKind { Analytic, Occt }`（或改 `&'static str`）。
2. **D9 防线归属矛盾**：`contract:125-127` 说"这条属于 **T5 的写域**"，但 T5 写域没有 `crates/aether-kernel/src/step_parser.rs`；`plan:190` 把它放进 T1 的 `tessellator.rs`（在 T1 写域内，可做）。统一成"在解析 `read_step` 包装层做（T1 写域）"并改 contract 措辞；另外 `plan:190` 引用的"契约 **D9.2**"是错的——D9.2 是面/边元数据占位表，防线是 **D9 决策第 3 条**。
3. **D3.3 归属与语义**：contract `:67` 说 `union(a,a)` 这类重复实体"必须在调用前**去掉**（**AutoKernel 侧**做 bbox+volume 预检并记录）"，plan T2（`:271-272`）却在 OcctKernel 里做并返回 `Err("duplicate solids …")`。"去掉"（成功返回 base）与"Err"（拒绝）是两种语义；且 OcctKernel 没有 `FallbackRecord` 可记。统一成：AutoKernel 先去重（正常返回 base），OcctKernel 只做兜底 `Err`。

---

## 2. 建议改（不阻断）

1. **T1 缺"创建 crate 骨架"步骤**：Step 1（`plan:146-156`）直接 `cargo build -p aether-kernel-occt`，但 brief 没有"创建 Cargo.toml/lib.rs 并加入 workspace members"的步骤（只有 Files 列表）；照抄会给 `package ID specification did not match`。加 Step 0。
2. **精确相等断言**：`plan:223` `surface_area_mm2 == 34000.0`、`centroid == [50,40,25]`、`plan:378` `volume_after_mm3==400000` 都是 f64 裸相等，与 D12 的容差纪律不一致；改成 1e-12 相对容差。
3. **T5 "不得有占位符"与测试体**：`plan:417` 标题写"测试（不得有占位符）"，但 6 个测试里 5 个的 body 是注释（`plan:426-443`）；把断言写实，或把"不得有占位符"改成"6 个测试必须全部实现"。
4. **T4 的 `EdgeConvexity` (a) 与 D7"实现 11 个"矛盾**：D7.5（`contract:106`）允许 (a) 显式 `Err`，若选 (a) 则实际实现只有 **10** 个，而 D7 标题、T4（`plan:340-341`）、spec §7-12 都写 11。统一成条件式："12 变体；`FromFeature` 必 Err；`EdgeConvexity` 由 T4 开工第一天决定 → 实现 10 或 11（写进 T4.log）"。另注明 T2m 的 `dihedral_angle_deg`/`convexity` 元数据仍需反查邻面自算（survey §2.9 可算），不因谓词选 (a) 而缺失。
5. **plan §7 的 15C 规模计数口径混用**：`plan:574` 的 `make_cylinder_brep 41`/`revolve_profile_brep 32`/`sweep 5`/`helix 3`/`hex 4`/`solid_from_exact_brep 4` 是**字符串出现次数**（含注释/import），而 `extrude_polygon_exact 3`/`k_bool 60` 是**调用数**；同口径要么是 calls `38/29/3/2/2/3`（`grep -oE "fn\("`），要么是 occurrences `12/41/32/5/3/4/4`。`BRepSolid 48` 是**行数**（出现 56 次）。统一成"调用数"并注明。
6. **估时自洽**：任务表各估时之和是 **19.5–27.5 天**（不是 18–26），关键路径按波次算是 **13–19 天**（不是 13–18）。改数字或改各任务估时。
7. **D13 证据口径**：① "下载 473 MB"应改"下载 ~37 MB，解压 473 MB"（见 1.5-5）；② `R1b_download.log` 本身**没有 194 MB 这一行**（`elapsed_s=600/EXIT=124` 有，194 MB 是 `target/r1-cold3/occt-...` 残留目录的 `du` 实测，我复核为 194 MB）；把 `du -sm` 写进 `r1b_download.sh`/日志；③ "这也是原 18m24s 的来源"与本次外推 24.4 min 不是同一速率（18.4 < 24.4），改成"量级一致（18–24 min），本次按 194MB/600s 外推 24.4 min"。
8. **`target/occt-prebuilt` 位置**：D13 建议把 473 MB OCCT 放在 `G:\newcad\target\` 下，任何 `cargo clean` 都会清掉；建议放到 `target/` 之外（如 `G:\newcad\.occt\` 并 gitignore）。
9. **D14 "一字不改" vs T6.5 加注释**：`contract:206` 说"既有 178 测试…一字不改"，T6.5（`plan:516`）要在既有测试文件头加注释。改成"既有 178 个测试的**断言与逻辑**一字不改；允许加注释"。
10. **T5.5 的 8 个行号已腐烂**：`plan:463` 写 `:561/:686/:760/:869/:1113/:1211/:1258/:1483`，实测（HEAD 694bfa9）是 `531/679/753/862/1106/1196/1251/1476`（8 处数量对）。删掉具体行号或更新。
11. **`docs/evidence/` 的例外**：协议（`plan:75`）要求每个任务落 `docs/evidence/<task-id>.log`，写域表只有 T11/T6.5 有 `docs/evidence/`；把"`docs/evidence/<task-id>.log` 由对应任务独占"写进协议例外。
12. **`tests/support/mod.rs` 的共享 helper**：T6/T5.5/T6.5 的新测试若复用 `ScratchDir` 等 helper 无需改文件；若需新增 helper，`crates/aether-app/tests/support/` 无 owner。明确归 T6.5（或 T6 预置）。
13. **contract 头注 `LEAD_STRUCTURAL_FINDINGS.md（F1–F7）`** 应为 **F1–F10**（该文件已含 F8–F10，且自称已全部落成 v2）。
14. **`PHASE15_PLAN_STATE:18` 与 `plan:27` 的 "porsche911.rs 各 1 次"**：实测 `apply_fillet` 1 + `apply_chamfer` 1 + `apply_shell` 0（`plan:576` 的 §7 已写对）；统一成"1 fillet + 1 chamfer，0 shell"。
15. **T11 第 3 条"在 spec 里把 M15.7 标为 Phase 15C"**：`spec:167` 已经标了，且 spec 不在 T11 写域（`plan:111`）；删掉或把 spec 加进写域。
16. **D3 的 `len==0` 错误文本**：`contract:66` 统一写 `"the tool consumed the base"`，但对 `intersect` 空结果（R2 §1 `intersect disjoint → Ok len=0`）不成立；改成 `"boolean produced no solid (op=…, clause=…)"`，把"consumed the base"只留给 subtract。
17. **committed evidence 缺 `probe2_watertight.log`**：T2 的真外切 `400000`、T3 的 shell `-0.5`/sealed 边界都引它，但 `docs/evidence/plan_review/` 没有这个文件（只在 `target/review/probe2_watertight.log`）。复制进 evidence 目录，否则 T2 的相切断言在评审里无法溯源。

---

## 3. 数值复核表

口径：`plan`（或 contract）写的 / 我独立算的 / 结论。几何值用精确公式，不抄文档；构造入口计数用 `grep` 直接数。

| # | 项目（位置） | 文档写 | 我算 | 一致？ |
|---|---|---|---|---|
| 1 | 圆角切除 `L(r²−πr²/4)`，L=80,r=6（`plan:301`、contract `D4` 相关） | `618.0532894154` | `80×(36−9π)=618.0532894153489` | ✅（末位舍入差 5e-11，无影响） |
| 2 | 开顶抽壳 100×80×50、t=2（`plan:314`、contract `D4.2`） | `49792.0` | `400000−96×76×48=49792` | ✅ |
| 3 | 开顶抽壳 t=3（`PLAN_REVIEW_2.md:221` 引 `capability_boundary_eval.rs:333`） | `73_068.0` | `400000−94×74×47=73068` | ✅ |
| 4 | 盒 100×80×50（多处） | `400000.0` | `100×80×50=400000` | ✅ |
| 5 | 圆柱 r=12,h=50（`plan:222`） | `22619.4671058465` | `7200π=22619.46710584651` | ✅ |
| 6 | 惯量 `Ixx` 原点盒（`plan:320`） | `1.1866666667e9` | `400000×(80²+50²)/3=1.18666666667e9` | ✅ |
| 7 | 惯量 `Iyy`（`plan:320`） | `1.6666666667e9` | `400000×(100²+50²)/3=1.66666666667e9` | ✅ |
| 8 | 惯量 `Izz`（`plan:320`） | `2.1866666667e9` | `400000×(100²+80²)/3=2.18666666667e9` | ✅ |
| 9 | 平移 +1000x 的 `Iyy`（`plan:320`） | `4.4166666667e11` | `Iyy₀+2·1000·(m·50)+m·1000²=4.41666666667e11` | ✅（`probe_behaviour.log:55` 实测 441666666666.666565，rel 2.8e-16） |
| 10 | 两 10mm 立方体偏移 7 的 subtract/intersect/union（`plan:247-249`） | `700/300/1700` | `a=1000,b=1000,重叠=300 → 700/300/1700` | ✅（`probe_behaviour.log:61-65`） |
| 11 | 封闭 10mm 立方体 `-0.5` | `271`（contract `D4`） | `1000−9³=271` | ✅（来源是 cadrum 自家测试，survey §0 坑一；非本项目实测） |
| 12 | 封闭 100×80×50 `-2` | `64384`（contract `D4`） | `400000−96×76×46=64384` | ✅（`R4_bridge.log:69-70`、`probe2_watertight.log:41,44`） |
| 13 | 真外切（x=110,r=10）体积（`plan:291`） | `400000`（1e-9 相对） | `probe2_watertight.log:4` 实测 `400000.000000000`，7 面，sew Ok | ✅（但 probe2 未入 evidence 目录，见 §2-17） |
| 14 | 解析→OCCT 带孔盒体积误差（contract `D9`） | `6.04e-12` | `R4_bridge.log:17` `6.042e-12`，面积 `2.737e-5` | ✅ |
| 15 | T1 期望通过数（`plan:231`） | `5 passed（send_sync 2 + primitives 3）` | HEAD 694bfa9 已把 primitives 写成 3 个具名测试（`plan:221-223`）+ send_sync 2 = 5 | ✅（本次评审期间修复） |
| 16 | T1 模块数（`plan:100,205`） | `7 个模块` | 文件列表 8 个：primitives/topology/boolean/io/features/selector/mesh/metrics | ❌ |
| 17 | T1 trait 方法数（`plan:113`） | `17 个 trait 方法` | 14 既有 + 6 新增 = **20** | ❌ |
| 18 | 任务总表/brief 数 | `12 个任务`（`PHASE15_PLAN_STATE:36`） | 总表 12 行（T1,T2,T3,T4,T2m,T10a,T5,T5.5,T6,T6.5,T10b,T11）+ `^## T…brief` 12 节 | ✅ |
| 19 | T3 测试数（`plan:297`） | `6 个测试` | 列出 6 个 `#[test]` | ✅ |
| 20 | T4 谓词覆盖（`plan:340-341`） | `12 个变体逐个覆盖`、`可实现 11 个` | 枚举 12 变体（`contracts/lib.rs:87-118` 逐数）；11 = 12−FromFeature，仅当 EdgeConvexity 选 (b) | ⚠️ 12 ✅；"11" 是条件数 |
| 21 | T5 测试数（`plan:417-443`） | `6 条测试` | 列 6 个 `#[test]` | ✅ |
| 22 | T2m 测试数（`plan:363-379`） | 4 个 `#[test]` | 列 4 个 | ✅ |
| 23 | T6 组合/测试（`plan:490-501`） | `6 特征组合` + 3 个测试 | 组合 6 个（box/bore/shell/fillet/chamfer/shell+fillet）；`#[test]` 3 个 | ✅ |
| 24 | T2m 网格计数（`plan:365`） | `62 verts / 144 indices / 48 face_ids`（R4） | R4 实测（`R4_bridge.log:42`）是 **默认 Tessellation 0.5 rad** 的结果；T2m 要求 ≤0.2 rad 后必变 | ❌ 预期值与自身 tessellation 设定矛盾 |
| 25 | 15C 构造入口计数（`plan:574`） | `make_box 9 / cylinder 41 / k_bool 60 / extrude 3 / revolve 32 / sweep 5 / helix 3 / hex 4 / solid_from 4` | 调用数：9 / **38** / 60 / 3 / **29** / **3** / **2** / **2** / **3**；出现次数（含注释/import）：12 / 41 / 61 / 7 / 32 / 5 / 3 / 4 / 4 | ❌ 口径混用（见 §2-5） |
| 26 | 15C `BRepSolid` 引用（`plan:574`） | `48 处` | 48 行（`grep -c`），56 次出现 | ⚠️ 行数口径，可接受但要注明 |
| 27 | 估时合计（`plan:113`） | 串行 `18–26 天`；关键路径 `13–18 天` | 各任务估时之和 `19.5–27.5`；按波次关键路径 `13–19` | ❌ 低/高各差 1.5 天与 1 天 |
| 28 | spec §5 里程碑估时（`spec:161-167`） vs §5.1（`spec:181`） | M15.1–M15.4 = 1–2+2–3+3–4+1–2 周 = **7–11 周**；§5.1 写 **13–18 天** | 同一范围两个数差 3–4 倍 | ❌ |
| 29 | OCCT 下载体积（contract `D13`、`spec:82`） | `473 MB`；spec `100–200 MB` | 解压后目录 473 MB（`du` 实测）；GitHub 资产 `...windows_msvc_MD.tar.xz` = 38,954,620 B ≈ **37.1 MiB** | ❌ 口径错（下载 ≠ 解压） |
| 30 | 473 MB 外推时间（contract `D13`） | `≈0.32 MB/s → 约 24 min` | `194/600=0.3233 MB/s`；`473/0.3233=1463 s=24.4 min` | ✅ 与"24 min"符（但 194 MB 不在 R1b 日志里，见 §2-7） |
| 31 | `active_solid` 调用行号（`plan:463`） | `561/686/760/869/1113/1211/1258/1483` | 实测 8 处：`531/679/753/862/1106/1196/1251/1476` | ❌ 全部偏移（数量 8 ✅） |
| 32 | 82 件 = 33+26+23（`plan:547`、`PHASE15_PLAN_STATE`） | `33+26+23` | `catia_volume_regression.rs:68`、`main.rs:6-8` 一致 | ✅ |
| 33 | FACETED 7/82（`plan:549`） | `仍 7/82` | `catia_volume_regression.rs:64-66` `EXPECTED_EXACT_PARTS=75`、`EXPECTED_FACETED_PARTS=7` | ✅ |

---

## 4. 契约 D1–D16 证据核对表

| 编号 | 证据是否支持 | 问题 / 备注 |
|---|---|---|
| **D1** Mutex 句柄表 | ✅ **支持** | `cadrum-0.9.2/src/ffi.rs:230-236` 原文"`Sync` is intentionally NOT implemented"；`compile_fail_send_sync.log` 三条 E0277；`probe_pass.log` 2 个 Send/Sync 测试 PASS；`Solid` 操作消费/借用 self 的写法与 `remove→执行→insert` 一致。`Face` 无 `Clone`、`Edge::clone` 深拷贝→foreign edge 由 survey §5 建议 3 支持。**无问题**（D1 验证段引 `solid_volume` 是 v1 方法名，仅历史记录） |
| **D2** fallbacks 返回 Vec | ✅ **支持** | 由 `RefCell: !Sync` 逻辑推出，无需 OCCT 实测；B1 已实测 E0277。**问题**：`BackendKind` 全仓无定义（`grep BackendKind` = 0），contract 与 plan T5 都引用它；"记录不等于正确"没有测试约束 |
| **D3** 布尔走 `build_vec()`，9 行表 | ✅ **支持（9/9 逐行一致）** | 见 §4.1 子表。clauses 编码 `[1,-2,0]/[1,2,0]/[1,0,2,0]` 由 `probe_behaviour.log:61-65` 独立验证（700/300/1700）。**问题**：① D3.3 的"AutoKernel 侧去掉重复实体"与 plan T2"OcctKernel 返回 duplicate Err"不一致（语义也不同：去掉=成功，Err=拒绝）；② 表漏了 intersect 两行（虽然 D3.1 编码仍被 R2 支持）；③ `len==0` 的错误文本 "the tool consumed the base" 对 intersect 不成立 |
| **D4** shell 向内、拒塌陷/无变化 | ✅ **支持** | `probe_behaviour.log:19-34`（+2→53776、-2→49792、开顶 -40→Ok 400000）；`probe2_watertight.log:22-33`（封闭 -30→Err、-2→64384、-41/-45→Ok 原体）；`R4_bridge.log:55-72`（inward 49792、sealed 64384、BREP_WITH_VOIDS）。`-0.5→271` 来自 cadrum 自家测试（survey §0 坑一），非本项目实测但可接受。**无问题**（T3 测试名/注释已按 D4.4 写） |
| **D5** inertia 世界原点/单位密度 | ✅ **支持** | `probe_behaviour.log:50-59`：原点盒 Ixx=1.186666666666667e9（rel 2.0e-16）、平移 +1000 后 Iyy=441666666666.666565（rel 2.8e-16，即 4.4166666667e11）、质心公式对不上（rel 3.0 / 1.06e3）。**问题**：HEAD `694bfa9` 已修成 `Option`（解析后端 `None`），消除了"全零矩阵冒充"；但 T1/T3 测试里仍用 `== Some([...])` 精确比较（见 §2-2） |
| **D6** watertight=sew 代理 + 导出往返门 | ✅ **支持** | survey §2.1（无 BRepCheck/IsClosed/壳数；sew 多壳 `Err`）、§2.4（`iter_face` 是全部壳、壳数拿不到）；`probe2_watertight.log:41-42`（12 面 2 壳 → `Err "more than one shell"`）；`R4_bridge.log:69-72`（sealed → BREP_WITH_VOIDS 时解析器显式 Err）。**问题**：D6.2 的 1e-9 与 plan T6 的 1e-6 冲突（见 §1.7-6）；D6.3 的 `all_watertight` 重定义本阶段不需要（世界 2 不动），但 contract 仍写"必须写进 main.rs 输出"，属过时预留 |
| **D7** 12 变体/实现 11/Face 无法向 | ⚠️ **部分支持** | 12 变体逐数 = 12（`contracts/lib.rs:87-118`）；11 = 12−FromFeature **只在 EdgeConvexity 选 (b)** 时成立（D7.5 允许 (a) Err → 10）；`Face` 确实没有 normal API（`traits.rs:456-504` 只有 `id/area/surface/center/project/iter_edge`），`Surface::axis_z` 不是外法向（`common/surface.rs:5-8`）→ D7.4 正确；R3 的 id 事实全部对上（`R3_ids.log`：同构造两次不等、clone 0/6、clean 图元 6/6、clean fillet 0/7、history 6 对、fillet 后 2/6 保留）。**问题**：① "11" 是条件数，T4/D7/spec 三处写法不一致（见 §2-4）；② u32 映射"共用"只在 T4 文字里，跨方法（`query_selector` vs `face_metadata` vs `export_snapshot`）没有测试；③ T4 的 `face_metadata` 交叉断言依赖 T2m（波次矛盾） |
| **D8** draft≠0 显式 Err | ✅ **支持** | survey §2.2（全 crate 无 `draft`）；`crates/aether-lang/src/evaluator.rs:553` 从参数读 draft；`docs/challenge_exam/models/probe_draft.aether:1-2` 传 1.5。**无问题** |
| **D9** 桥单向 + 数字 | ✅ **支持（数字逐项一致）** | 见 §4.2 子表：解析→OCCT 2.910e-16 / 6.042e-12（面积 2.737e-5）；OCCT→解析 6 类全部 volume=0/faces=0；sealed 显式 Err。**问题**：① D9 决策 3 写"属 T5 写域"，T5 无 `step_parser.rs`（plan 放 T1 可做，但引用错成 D9.2）；② D16 的 `boolean_op` 回退条件依赖"降级（FACETED）解析体 → STEP → cadrum read"未实测（见 §6） |
| **D10** AutoKernel 唯一句柄分配者 | ✅ **支持** | `tessellator.rs:37-42` `next_handle` 从 1 开始；S3 的静默取错实体路径成立；负向测试已写进 T5（`plan:436-439`）。**无问题** |
| **D11** write_step/read_step 进 trait | ✅ **支持** | `contracts/lib.rs:237-330` 无任何 I/O 方法；`cadrum` `read_step` 返回 `Vec<Solid>`、读不到实体返回 `Ok(vec![])`（survey §2.10）；T2 的"拒绝空/>1"已写。**问题**：`read_step` 在 AutoKernel 上的路由无判据（D16，见 §1.1-2） |
| **D12** Error 断言纪律/容差 | ✅ **支持** | `common/error.rs` 仅 `derive(Debug)`（无 `PartialEq`/`Clone`）；`Tesselation` 单 s（`error.rs:11,61`）；`Display` 前缀稳定、尾句来自 OCCT；`R4_bridge.log:63` bbox `[-2.000001,…]` 证明松盒；`contains` 只判 `TopAbs_IN`（survey 附录 B2）。**问题**：plan 里仍有多处 f64 裸 `==`（T1 area/centroid、T2m volume） |
| **D13** 构建环境/下载 | ⚠️ **部分支持** | `R1_attempt3_clean.log:77-79` 1m54s EXIT=0；`CC/CXX/INCLUDE/LIB=<unset>`（同 log 第 4 行）；`build.rs:7` `V8_0_1`；473 MB 是解压后目录（`du -sm` 实测）；194 MB 是残留目录实测；`473/0.3233=24.4 min` 与"24 min"符。**问题**：① "下载 473 MB"错（实际资产 37.1 MiB）；② 194 MB 不在 R1b 日志里；③ "原 18m24s 的来源"与 24.4 min 不同速；④ `target/occt-prebuilt` 会被 `cargo clean` 清掉 |
| **D14** opt-in feature/默认关闭 | ⚠️ **部分支持** | `R6_workspace_test.log` 各 `test result` 行求和 = **178**、`elapsed_s=102`、`EXIT=0`（我逐行相加，不是抄 plan）；R6_commit_peak.txt = 44.823 GB。**问题**：① "既有 178 一字不改" vs T6.5 加注释；② `--features occt` 下既有测试集合未定义（T11 的 "178 + 新增"不成立）；③ feature 顺序死锁（T10b 波次 5 晚于 T5.5/T6 波次 4） |
| **D15** 自愈 warning 归属 | ⚠️ **部分支持** | `probe_behaviour.log:9-17`（r=49 Ok、r=50/60 Err Fillet）支持 OCCT 硬失败；`healing.rs:27-53` 的 12 步二分自愈 + `SelfHealingWarningContract` 支持解析侧 warning。**问题**：① D15.3 的 `<6` 只对 100×80×6 薄板成立（100×100×50 是 ≈48）；② "回退解析"只在 base 是解析句柄时可行（D9 单向），D15.2 无条件写；③ 空选择/夹紧/凹边三条静默路径未覆盖（`healing.rs:20-22/66-68/71/110-123`） |
| **D16** 按能力路由 | ❌ **方向对，矩阵不可执行** | 方向由 F10/capability_boundary T2.1 证明（解析 `apply_fillet` 会成功，折面近似），D16 的反转正确。**问题（六条，见 §1.1）**：缺 4 个真实新方法、2 行是字段名、`read_step` 无 handle 可跟随、跨后端句柄的下游方法无规则、回退无"仅解析句柄"前提、6 个"→OCCT"回退方法（extrude/revolve/sweep/loft/mirror/translate）在 plan 里无任何任务实现。**用户问题判断**：解析 `apply_chamfer` **不是** trait 默认 `Ok(base)`（`HybridGeometryKernel` 覆盖），所以"回退成功但没倒角"不成立；真实漏洞是 `healing.rs:71` 静默夹紧（回退成功但倒角尺寸被改小且无 warning 通道）+ `healing.rs:20-22/66-68` 空选择返回 `Ok(base)`（回退成功但什么都没做）——见 §1.1-6 |

### 4.1 D3 九行 vs `R2_boolean.log` 逐行

| # | contract D3 行 | R2 日志 | 一致？ |
|---|---|---|---|
| 1 | 不相交 union（2 体）`Err NotOne(2)` / `Ok len=2 [1000,1000]` | `R2:19-20` | ✅ |
| 2 | 不相交 union（3 体）`Err NotOne(3)` / `Ok len=3` | `R2:47-48` | ✅ |
| 3 | 面接触 union `Ok 2000`（单实体 10 面）/ `Ok len=1` | `R2:27-28` | ✅ |
| 4 | 重叠 union `Ok 1700` / `Ok len=1` | `R2:31-32` | ✅ |
| 5 | `union(a,a)` `Err Boolean("BOPAlgo_CellsBuilder reported errors")` / `Err` | `R2:35-36` | ✅（错误文本一字不差） |
| 6 | 三体链式 union `Ok 1800` / `Ok len=1` | `R2:39-40` | ✅ |
| 7 | 不相交 subtract（真 no-op）`Ok 1000`（成功、体积不变）/ `Ok len=1` | `R2:23-24` | ✅ |
| 8 | subtract 被完全吃掉 `Err NotOne(0)` / `Ok len=0` | `R2:55-56` | ✅ |
| 9 | 顺序 `((a+b)+c)` 块不相交：第 1 步 `Err NotOne(2)` / — | `R2:58-59` | ✅ |

**结论**：9/9 一致。contract 的 9 行是 R2 的忠实子集（省略了 `intersect` 的两行，但 `intersect` 的 `[1,2,0]` 编码仍被 `probe_behaviour.log:61-65` 的 300 独立验证）。

### 4.2 D9 两个方向 vs `R4_bridge.log`

| 方向 | contract 写 | R4 实测 | 一致？ |
|---|---|---|---|
| 解析→OCCT 盒 | `rel_err 2.91e-16` | `R4:10` `2.910e-16` | ✅ |
| 解析→OCCT 带孔盒 | `6.04e-12`（面积 `2.74e-5`） | `R4:17-18` `6.042e-12` / `2.737e-5` | ✅ |
| OCCT→解析 盒 | `Ok` 但 volume=0/faces=0/watertight=false | `R4:23-25` | ✅ |
| OCCT→解析 孔 | 同上 | `R4:30-32` | ✅ |
| OCCT→解析 圆角 | 同上 | `R4:37-39` | ✅ |
| OCCT→解析 倒角 | 同上 | `R4:51-53` | ✅ |
| OCCT→解析 内抽壳 | 同上 | `R4:58-60` | ✅ |
| OCCT→解析 外抽壳 | 同上 | `R4:65-67` | ✅ |
| OCCT→解析 锥台 | 同上 | `R4:77-79` | ✅ |
| 封闭双壳（BREP_WITH_VOIDS） | 显式 `Err` | `R4:72` `Err No MANIFOLD_SOLID_BREP or FACETED_BREP found in STEP` | ✅ |

**结论**：contract 的"6 种体"= 盒/孔/圆角/倒角/抽壳/锥台 6 类，R4 跑了 7 次（抽壳分 inward/outward 两次），**全部成立**。`Mesh` 字段计数（62/62/144/48/60）也与 R4:42 一致——但这组数是默认 tessellation 的，见 §3-24。

---

## 5. S1–S11 与 B1–B12 闭合表

### 5.1 `PLAN_REVIEW_2.md` S1–S11

| 编号 | v2 处置 | 闭合？ | 备注 |
|---|---|---|---|
| S1 接管点 | 新增 T5.5（写域 mcp/tools.rs + app/src） | ⚠️ **基本闭合，留 2 个缺口** | ① feature 顺序：T5.5 在波次 4 用 `feature="occt"`，feature 由 T10b（波次 5）才建（§1.4）；② 写域缺 `crates/aether-app/tests/`（要新建 `occt_mcp_smoke.rs`）与 `crates/aether-mcp/Cargo.toml` |
| S2 trait 覆盖 | T1 加 6 个新方法 + T2m 补 `export_snapshot` | ⚠️ **部分** | 6 个新方法 ✅；`export_snapshot` ✅（T2m）；但 6 个"解析-first"方法在 OCCT 侧无任何任务实现（D16 的"→OCCT"是空头承诺）；`solid_metrics` 三 owner（§1.3）；`mirror/translate/chamfer` 的 trait 默认 `Ok(base)` 仍可能被 `AutoKernel` 继承（T5 没写"必须显式实现/转发"的测试） |
| S3 句柄命名空间 | D10 + T5 `HashMap<u64,BackendRef>` + 负向测试 | ✅ | 结构、测试、写域都对 |
| S4 导出接口 | D11 + T1 `write_step/read_step` + T2 实现 | ✅ | 负向对照 `N13` 也因 `write_step` 可用而可构造（`plan:495-497`） |
| S5 u64/u32 | D7.3 + T1 `topology.rs` + T4 稳定性测试 | ⚠️ **部分** | 规则已定 ✅；但跨方法映射断言依赖 T2m 的 `face_metadata`（波次 2 vs 2b）；`iter_face()` 同一实例遍历序稳定性未实测（§6） |
| S6 T10 命令 | 拆 T10a/T10b，写域扩齐，`grep -c` 假失败写法已改 | ⚠️ **部分** | 拆分与写域 ✅；但顺序死锁转移到 T5.5/T10b（§1.4）；T11 的 `--workspace --features occt` 仍未解决（§1.7-1）；T5 的 optional 依赖没在 T5 落地 |
| S7 写域 | 总表补了 tests 文件 | ⚠️ **部分** | 仍缺 T5.5 的 app/tests + mcp/Cargo.toml、T6.5 的 `T6.5_assertion_ownership.md`、T11 的 spec、每任务 `docs/evidence/<task>.log` 例外（§1.4 表） |
| S8 临时取边 | 只在 T3/T4/Self-Review 写"T4 后必须替换" | ❌ **未闭合** | 无任务、无依赖边、无门禁；`longest_top_edge_id` 本身无主；生产路径的 OCCT-first fillet 会忽略 selector（§1.2） |
| S9 世界 2 | 整体移出 15A（§7 / 15C） | ✅ | 机制/估时/价值都按 F1/F2/F8/F10 重述；`plan:573-584` 的 15C 计数有口径问题（§2-5） |
| S10 断言归属 | T6.5 + D14 opt-in | ⚠️ **部分** | 归属表与保留解析内核的结论 ✅；但 `--features occt` 下既有 app/mcp 测试集合未定义（T11 的"178 全绿"不成立）；D14"一字不改"与加注释冲突；"6 个复现步骤"未枚举（§1.6） |
| S11 谓词数/Face 法向 | D7 改成 12/11 + Face 无法向 + 曲面返 Err | ⚠️ **部分** | 12 与 Face 法向 ✅；但 EdgeConvexity (a) 使"11"变 10；`face_geometry` 这个名字在 v2 已无对应方法（D7.4 仍引用） |

### 5.2 `PLAN_REVIEW.md` B1–B12（v2 不得改坏）

| 编号 | v2 状态 | 结论 |
|---|---|---|
| B1 `Mutex` 句柄表 | contract D1 + T1 全文 | ✅ 仍闭合 |
| B2 惰性 boolean + DNF 编码 | contract D3 + T2（`build_vec` + 三种编码） | ✅ |
| B3 trait 签名 + selector 任务 | T3 用真 selector 签名；T4 独立任务 | ✅ |
| B4 40mm fillet 不 Err → r=60 | T3 `fillet_r49_succeeds_and_r60_errors` | ✅（`probe_behaviour.log:9-17` 支持） |
| B5 30mm shell 可行 → 封闭盒 -30 + no-op 不变量 | T3 两个 shell 负向测试 + 不变量 | ✅ |
| B6 "相切"嵌入 10mm → x=110 | T2 `center=[110,40,-5]` + 注释 | ✅ |
| B7 watertight 无 API → sew 代理 + 导出门 | contract D6 + T2 + T6 | ✅（1e-9 vs 1e-6 的新冲突见 §1.7-6；D6.3 的 `all_watertight` 重定义本阶段不需要） |
| B8 桥缺失/测试占位/Files 漏 Cargo | D9 单向桥 + T5 桥测试 + T5 Files 含 Cargo.toml + 解析内核实现新方法 | ✅（T5 测试体仍有注释，见 §2-3） |
| B9 feature gate/CI | 拆 T10a/T10b | ⚠️ **部分**：拆分修好，但 T5.5/T6 的 feature 时序（§1.4）、T11 命令与期望数（§1.7-1）、T5 的 optional 依赖未落 |
| B10 chassis 迁移规模 | 世界 2 整体移出 | ✅（`plan:574` 计数口径另见 §2-5） |
| B11 inertia 参考点/单位 | D5 + T3 平移盒测试 + HEAD 改 `Option` | ✅（比 v2 更严） |
| B12 shell 正负号 | D4 + T3 传 `-thickness.abs()` + bbox/体积双断言 | ✅ |

### 5.3 计划 v2 内部一致性（任务表 / brief / 依赖图 / 波次 / 写域）

| 核对项 | 结果 |
|---|---|
| 任务总表 12 行 vs brief 小节 12 个 | ✅ 一致（`plan:100-111` 对 `^## T…brief` 12 节；T0 已完成、无行无 brief） |
| 依赖图 vs 任务表 | ❌ 两处不一致：图里 **T10a → T5**（`plan:122` 并入 T5 线），任务表 T5 依赖是 `T2,T3,T4,T2m`（无 T10a）；图里 **T6 → T11**（`plan:123`），任务表 **T6.5 依赖 T5.5,T6**（图缺 T6→T6.5 边） |
| 波次表 vs 任务表"波次"列 | ✅ 一致（T2/T3/T4=2、T2m/T10a=2b、T5=3、T5.5/T6=4、T6.5/T10b=5、T11=6） |
| 波次表 vs `plan:135` 注 | ❌ 表把 T2m 固定排 2b，注却说"T2m 可与 T2/T3/T4 并行…若 T1 漏挂才排 2b"——两个版本 |
| T2m 依赖是否完整 | ❌ 写域/表只依赖 T1，但内容依赖 T3（inertia）/T4（selector/face_metadata）；按波次 2b 时间上可行，按依赖图不可调度 |
| 波次 2 并行安全（T2/T3/T4/T2m） | ⚠️ 文件互斥前提成立（T1 挂 8 个 mod）；但 T3 需要 `topology::longest_top_edge_id`（T1 没交付）、T4 需要 T2m 的 `face_metadata`（后一波次）→ 两处实际不安全 |
| `crates/aether-kernel-occt/src/lib.rs` 归谁 | T1 创建并挂 mod；T10a 改 `#[cfg]` 行。跨波次先后由波次表隐含，但写域字面重叠，且 T10a"仅 cfg 行"与实际需要（双 struct/空壳）不符 |
| `Cargo.toml` 归谁 | 根：T1（加 member）/T10b（feature）；kernel：T5/T10b；occt：T1 创建/T10a 改 default；跨波次重叠，需逐文件写"谁在第几波次接手" |
| `docs/evidence/` 归谁 | 协议要求每任务写 `<task-id>.log`，写域表只有 T11/T6.5 → 需例外条款 |
| T10a 的"仅 `#[cfg]` 行" | ❌ 关闭 feature 时 `OcctKernel` 不能含 `cadrum::Solid` 字段，必须两个 cfg-gated 结构/构造 + 方法体空壳；不是"若干 cfg 行" |
| T5.5/T6/T6.5/T11 的 brief vs 写域 | ❌ 四处 brief 要写的文件不在写域（app/tests 新文件、mcp/Cargo.toml、T6.5_assertion_ownership.md、spec） |

### 5.4 规格一致性核对（spec §5 / §7 / §8 vs 计划）

| 核对项 | 结果 |
|---|---|
| **spec §5 里程碑范围** vs plan Goal/Self-Review | ✅ 范围一致：M15.1–M15.4 属 15A（`spec:181`、`plan:554-556`），M15.5/M15.6 属 15B，M15.7 已标 Phase 15C（`spec:167`）。**但**：§5 表内估时与 §5.1/plan 冲突（7–11 周 vs 13–18 天，§1.5-6）；M15.2 出口"同一模型两后端一致"与 D9 冲突（§1.5-7）；M15.3 出口"6 个复现步骤"未枚举（§1.6） |
| **spec §7 的 16 条** vs **contract D1–D16** | ❌ **不是一一对应**。映射：1→D1、2→D1、3→D10、4→D11、5→D2、6→D3、7→D4、8→D5、9→D6、10→D8、11→D9、12→D7、13→D7、14→D16、15→D14、16→D13。16 条只覆盖 **14 个决策**：**D12（Error 断言纪律/bbox 容差）与 D15（自愈 warning 归属）整条缺失**；D1、D7 各被拆成 2 条。改法：补两条（放在"几何语义"或"后端形态"下），或在 §7 开头写"本节 16 条是 D1–D16 的摘要，D12/D15 见契约原文" |
| **spec §8 "路由已由 D16 固定"** vs **plan §0.2 第 1 行** | ⚠️ 基本一致但措辞超前：`spec:240` 写"圆角/倒角/抽壳/惯量/水密**/导出** OCCT-first"，plan §0.2（`:35`）只写"圆角/倒角/抽壳/惯量/水密 OCCT-first"（少"导出"）。D16 的 `write_step/read_step` 是"**跟随 handle**、OCCT 体由 OCCT 导出"，不是"导出 OCCT-first"；把 §8 改成"五件事 OCCT-first；导出跟随 handle（OCCT 体走 OCCT 导出权威）"，与 D16/plan §0.2 三处对齐 |

---

## 6. 我无法静态判断的

1. **`cargo test --workspace --features occt` 在虚拟 workspace 上是否被当前 cargo 接受**：本会话明确不运行 cargo。稳妥写法是 `-p aether-app --features occt` 或 `--features aether-app/occt`（见 §1.7-1）。
2. **`--features occt` 下既有测试哪些会红**：T5.5 把产品内核换成 `AutoKernel` 后，`golden_cad_benchmarks.rs`、`phase6_app_wiring_eval.rs`、`aether-mcp` 的 28 个测试（含 `tools.rs` 内的 `#[cfg(test)]`）是否仍全绿，只能实跑；T11 的"178 + 新增全绿"没有依据。
3. **`AutoKernel` 的 `Send + Sync`**：静态推导成立（`HybridGeometryKernel` 用 `RwLock`、`OcctKernel` 用 `Mutex`、`fallbacks` 用 `Mutex`），但 plan 没写 `Box<dyn GeometryKernelTrait + Send + Sync>` 这一行，执行者可能写错。
4. **`Solid::mesh` 同一 handle 连续两次是否逐元素相同**：T2m 的 `mesh_is_deterministic_on_the_same_solid` 依赖它；survey 附录 C9 列为"需实测"，本次没跑。
5. **同一 `Solid` 实例的 `iter_face()/iter_edge()` 遍历序是否稳定**：D7.3 的 u32 映射"同一 handle 同一版本内稳定"依赖它；R3 只测了跨实例（不等），没有测同实例重复调用。
6. **`fillet_edges` 空边集的行为**（Err 还是 Ok 原体）：决定"空选择必须 Err"写在 OCCT 侧还是 AutoKernel 侧；未实测。
7. **OCCT 对 100×80×6 薄板 r=15 是否 Err**（T5 的 `fillet_falls_back_to_analytic_self_healing_when_occt_errors` 的前置）：probe 只测了 100×100×50 板（r=49 Ok / r=50 Err）；薄板 r=15 大概率 Err，但未实测。
8. **解析 writer 写出的 `FACETED_BREP`（降级解析体）能否被 `cadrum::read_step` 读回非空**：D16 的 `boolean_op` 回退条件（"解析结果 `exact_brep.is_none()` → OCCT"）依赖这条桥；R4 只测了 exact 解析体，没测 faceted 解析体。
9. **CI（ubuntu）**：37 MB 下载 + OCCT 预编译链接 + `timeout-minutes: 90` 是否够；未跑 Actions。`CADRUM_PREBUILT_URL` 只验证了 `build.rs:206` 存在，未验证镜像可达。
10. **R1b 的真实下载字节数**：600 s 内 194 MB 是"下载+解压"的混合态（tar.xz 压缩比未知），24.4 min 是按解压速率外推，不是直测下载速率；外部 API 给了资产大小 37.1 MiB，但本次网络那 600 s 实际拉了多少字节没有日志。
11. **`AutoKernel` 里 `export_snapshot` 的 `volume_before_mm3`/`ghost_tool_mesh` 对 OCCT 体应填什么**：`ConstructiveStepSnapshot` 是必填结构（`contracts/lib.rs:200-219`），T2m 的测试只断言 `volume_after`/`faces`；OCCT 无"父体 volume"和 ghost，plan 没写这两项的取值，我不能判它应该填 0 还是当前体积。
12. **T5.5 的 `active_solid` 8 个消费点里，哪些能真的走 `SolidView`**：`aether-mcp/src/{section,surfaces}.rs` 的精确剖面/SSI 在 OCCT 体上要么 `Err` 要么用 half_space 近似（brief 已说逐点决策），但 8 个消费点之外还有 `state.kernel.query_selector`（`tools.rs:552`）与两次 `evaluate(&ast,&state.kernel)`（`:439/:1692`）——它们走 dyn trait 没问题，但 `active_solid` 的替换是否覆盖全部是执行时才能确认的。

---

## 8. 修订复核（v2 → v2.1）

> **复核基准**：HEAD `a7b6609`（2026-12-04 01:04；含三笔提交 `9b15e0a` 计划、`1e2d4fd` spec、`a7b6609` 六步清理）。复核时文档：contract 274 行 / plan 681 行 / spec 251 行 / `PHASE15_PLAN_STATE.md` 77 行。**只读复核，未运行 cargo**；数字均用 `grep`/`awk` 从源码与当前文档重新数，不采信自述。

**一句话结论**：**1.6 已闭合；1.1–1.5、1.7、1.8 均为"部分闭合"，每项都只剩 1–3 句可精确定位的修订。其中只有一条是硬缺口（1.1 的 6 个"回退→OCCT"方法没有任务承接，且 `mirror`/`translate` 是产品路径会用到的），其余是一两句话的补丁。最终判定见 §8.5。**

### 8.1 逐条核对

| 编号 | 判定 | 已闭合（已核对） | 还差哪一句 / 哪一处（精确到文件:行） |
|---|---|---|---|
| **1.1** D16 | **部分闭合** | 20 行矩阵齐全（§8.2 逐方法核对 = 20/20）；R1/R2/R3 三条总则写入；`read_step` 判据写死；`apply_chamfer` 改为不设解析回退；#11/#13 回退前提"仅解析句柄"；D15.4/D15.5 补了静默夹紧与空选择；T5 加了 mixed-handle 测试 | ① **6 个回退方法仍无任务承接**：`contract:265` 推论 4 写"由 T1/T2m 补齐——见 plan 的 T1/T2m 交付物"，但 plan T1 brief（`plan:204`）仍是"除图元 + solid_metrics 外全部 `Err`"，T2m brief（`plan:398-431`）只做 mesh/metadata/export_snapshot；`grep` plan 全文：`revolve_profile`/`mirror_solid`/`translate_solid` **没有任何实现条目**（唯一 `revolve_profile_brep` 命中在 §7 的世界 2 自由函数清单，与本 trait 方法无关）。另：推论 4 自己是"6 个方法"却列了 7 个行号（#3/#5/#6/#7/#8/#9/#10），其中 #5 `boolean_op` 已有 T2 实现——应改成 #3/#6/#7/#8/#9/#10。② `contract:243` 行 4"若 base 是 OCCT 句柄"不成立——`extrude_polygon` 的 trait 签名没有 base handle（`contracts/lib.rs:247-255` 只有点/平面/法向/距离/draft）。③ `contract:259` 行 20"`read_step` 不产生 `FallbackRecord`"与 R3（`contract:234`）"任何一次跨后端都产生一条 `FallbackRecord`"直接矛盾，二选一 |
| **1.2** S8 | **部分闭合** | T4.5 已建（依赖 T3,T4；波次 2c）；T5 依赖 T4.5；T1 交付 `longest_top_edge_id`（`plan:211`）；T3 用 `// TEMP-SELECTOR:`（`plan:340`）；出口判据有 grep | ① `plan:373` 的 T4.5 brief 要改 `topology.rs` 删 `longest_top_edge_id`，但任务表写域（`plan:106`）没有 `topology.rs`；而 `plan:391` 的出口判据 grep 全 `src/`——按现写域 T4.5 过不了自己的门禁。② `plan:388` 调 `selector::resolve_edges(&solid, selector)`，但 T4 brief（`plan:351-369`）从未交付该函数（`grep resolve_edges` 仅此一处）。③ `plan:383` 断言"两次 `fallbacks()` 都为空"——`fallbacks()` 是 `AutoKernel` 的接口，T4.5 的测试在 `aether-kernel-occt/tests/fatal_defects.rs`，`OcctKernel` 上没有这个方法，编译不过。④ `plan:311` 的 selector 示例 `EdgeParallel{axis:[0,0,1]}` 选的是 z 向 50 mm 竖边，与"选一条 80 mm 边"矛盾（80 mm 边沿 y，应为 `[0,1,0]`；且 `radius:1000` 等于全选） |
| **1.3** solid_metrics | **部分闭合** | T1 独占实现"`solid_metrics` 由 T1 一次实现完"（`plan:208`，含 inertia/watertight）；T3 改为只写平移盒对照测试；T2 的 `is_watertight` 改为边界测试并说明本体在 T1；T2m 只放元数据辅助 | ① T4 brief 仍保留 `face_metadata()[i].face_id` 的交叉断言（`plan:360`）——它在批 1，拿到的是 T1 的默认 `Err`/T2m 未实现，T4 门禁必红；应删掉（T2m `plan:422` 已有同一条）。② T2m 依赖列仍只有 T1（`plan:104`），但它的 `face_and_edge_metadata_are_populated` 现在要调 `query_selector`（T4）；依赖应写 T1,T4（批 2 时间上已满足，表要写对） |
| **1.4** feature 传播 | **部分闭合** | T10b 拆成 T10b1（波次 3.5，写域含 aether-kernel src + 四个 Cargo.toml）/T10b2（波次 5，CI）；T5.5 依赖 T5,T10b1；T5.5 写域补了 `aether-mcp/Cargo.toml` 与 `crates/aether-app/tests/occt_mcp_smoke.rs`；T6.5 写域补了 `T6.5_assertion_ownership.md`；T11 写域补了 spec；**每个任务**都加了 `docs/evidence/T*.log` | ① T10b1 要把 `AutoKernel` 用 `#[cfg(feature="occt")]` 门住（`plan:609`），但 T5 的 `crates/aether-kernel/tests/auto_kernel.rs` 不含门 → T10b1 之后默认 `cargo test -p aether-kernel` 编译失败；T10b1 写域（`plan:108`）不含该测试文件。② `plan:542`（T5.5 的 `occt_mcp_smoke.rs`）与 `plan:551`（T6 的 `export_roundtrip_gate.rs`）都缺文件级 `#![cfg(feature="occt")]`，默认构建会编译它们并失败；只有 T6.5 写了（`plan:581`）。③ T6 依赖列（`plan:110`）只写 T5，应加 T10b1（feature 是它加的） |
| **1.5** spec 旧文 | **部分闭合** | §2.3 环境数字改成 1m54s / 37 MiB / 473 MB / 不需要 cl 配置；§3.1 方法清单改成 14+6=20 并删 `fillet_variable/draft/sew`；§3.1 调度策略改成"已被 D16 取代"；§3.2 改成"句柄各自权威 + 桥单向 + `Solid::mesh`"；§5 M15.2 出口改单向、M15.3 出口改引用 T6.5 表；§5.1 总估时改 15–20 天、14 任务 | 我 1.5 点名的 8 条里仍有 4 条未改：① `spec:157-167` 里程碑估时列仍是 1–2/2–3/3–4/1–2 周，合计"15–24 周"——与 `spec:179` 的"15–20 天"差 3–4 倍（我 1.5-6 的核心）。② `spec:188` "首次构建下载 473 MB"、`spec:189` "commit 余量 1.8 GB 导致 OOM"（§2.3 已改成 1.8–8.9 GB 区间）、`spec:190` "同一模型两后端体积差 < 1e-9"（M15.2 已改单向，风险表没跟）、`spec:227` "473 MB/拉 473 MB"。③ `contract:192` D13 标题"首次下载 ~473 MB"与 `contract:201` D13.2"不许…拉 473 MB"（正文已改 37 MiB）。④ `plan:40/45/160` 仍写"下载 473 MB / 24 min"（D13 已改口径） |
| **1.6** 六步 | **已闭合** | T6.5 brief 改成显式 7 行表（`plan:590-598`），每行"建什么/OCCT 断言/负向对照"；三处文本改成"没有编号清单，以 T6.5 表为准"（`plan:588`、`spec:176`、`PHASE15_PLAN_STATE:18`）；`T6.5.log` 记录实际 N；spec M15.3 出口已引用该表 | 无（行 3 的口径可再收紧，见 §8.3-3，不阻断） |
| **1.7** 门禁/计数 | **部分闭合** | T11 命令改成按 package（`plan:641`）+ 按既有测试名核对（`plan:635-638`）；17→20（`plan:115`）；7→8（`plan:100/212`）；T2m 的 62/144/48 限定 `Tessellation::default()`（`plan:407`）+ 0.2 rad 只断言顶点增加（`plan:412-415`）；Review Focus #1 改 `≈48`（`plan:59`）；T6 容差 1e-9（`plan:556-564`）；FACETED 白名单文件定义且本阶段空清单（`plan:551/567-571`） | ① **T5 brief 的测试没改**：`plan:480-482` 仍写"100x80x6 薄板、r=15 … `fallback_value_mm < 6`"，与 D15.3（100×100×50/r=60/≈48）冲突；而 Self-Review #4（`plan:656`）还声称"两处都用 100×100×50"——这句话是事实错误。② `plan:59`/`contract` D15.3 的机理括号写 `min(max_safe*0.95)` 是 **chamfer** 的公式（`healing.rs:71`）；fillet 是二分到 `max_safe≈49` 后再 `×0.98` → 48.02。数值对、机理引用错。③ "解析 r=60 在 100×100×50 板上必 `Ok` + warning ≈48"是**新的未验证断言**（旧证据只有 OCCT 侧 r=49/50 与薄板解析自愈），需在 `T5.log` 留一次实跑 |
| **1.8** 小处 | **部分闭合** | `BackendKind` 已在 contract D2（`contract:39`）定义为枚举，plan T5 Interfaces 同步（`plan:458`）；D9 防线归属改成"解析内核 `read_step` 包装层、写域 T1"（`contract:130`），plan 引用改成"D9 决策 3"（`plan:194`）；D3.3 拆成两层并同步按 T2（`contract:70`、`plan:279`） | AutoKernel 侧的"去重后返回 base"在 **T5 里没有实现条目也没有测试**（T5 的 9 条测试无 `union(a,a)`；`plan:279` 把责任推给 AutoKernel 就结束了）。T5 Step 2 要加一句"`boolean_op` 前做 bbox+volume 相等去重 → 返回 base handle（不分配新 handle）"并补一条测试 |

### 8.2 特别复查（a）：D16 的 20 行是否真的覆盖 14+6 个方法

**方法总数（从 `crates/aether-contracts/src/lib.rs:237-330` 重新数）**：14 个既有（`create_box`/`create_cylinder`/`extrude_polygon`/`boolean_op`/`apply_fillet`/`apply_chamfer`/`revolve_profile`/`sweep_profile`/`loft_sections`/`mirror_solid`/`translate_solid`/`apply_shell`/`query_selector`/`export_snapshot`）+ 6 个新增（`solid_metrics`/`solid_mesh`/`face_metadata`/`edge_metadata`/`write_step`/`read_step`）= **20**。

**矩阵覆盖（`contract:236-259`，`awk` 数得 20 个数据行）**：

| 矩阵行 | 覆盖方法 | 备注 |
|---|---|---|
| 1–2 | `create_box`、`create_cylinder` | ✅ |
| 3–4 | `extrude_polygon`（draft==0 / draft!=0） | **同一方法拆成 2 行**（故 15 行覆盖 14 个既有方法）；行 4 的"base 是 OCCT 句柄"不成立（见 §8.1-1.1②） |
| 5 | `boolean_op` | ✅ |
| 6–8 | `revolve_profile`/`sweep_profile`/`loft_sections` | ✅ 有行，但 OCCT 实现无任务（见 §8.1-1.1①） |
| 9–10 | `mirror_solid`/`translate_solid` | ✅ 有行，但 OCCT 实现无任务；**产品路径**见 §8.5 |
| 11–13 | `apply_fillet`/`apply_chamfer`/`apply_shell` | ✅ 含回退前提与空选择规则 |
| 14–15 | `query_selector`/`export_snapshot` | ✅ |
| 16–17 | `solid_metrics`/`solid_mesh` | ✅ 跟随 handle |
| 18 | `face_metadata` + `edge_metadata` | **两个方法合 1 行** |
| 19–20 | `write_step`/`read_step` | ✅；行 20 与 R3 矛盾（见 §8.1-1.1③） |

**结论**：**覆盖 20/20 ✅**（"20 行"不等于"一方法一行"：`extrude` 拆 2 行、`face_metadata`+`edge_metadata` 合 1 行，恰好抵消）；`inertia`/`is_watertight` 已正确地从方法表里移除（回到 `SolidMetricsContract` 字段）。**但"有行"不等于"能实现"**：行 6–10 的 OCCT 落地没有任务，行 4/20 各有一处硬伤。

### 8.3 特别复查（b）：14 任务 / 波次 / 依赖图

- **任务数**：总表 14 行（T1,T2,T3,T4,T2m,T10a,T4.5,T5,T10b1,T5.5,T6,T6.5,T10b2,T11），`^## T…brief` = 14 节 ✅。
- **波次表**：14 个任务全部出现；批 1（T2∥T3∥T4）、批 2（T2m∥T10a）、2c（T4.5）、3（T5）、3.5（T10b1）、4（T5.5∥T6）、5（T6.5∥T10b2）、6（T11）——与总表"波次"列一致 ✅。
- **关键依赖**：**T5 依赖 T4.5 ✅**（`plan:107`）；**T5.5 依赖 T5,T10b1 ✅**（`plan:109`）；**T11 依赖"全部" ✅**（`plan:113`），且波次 6 在 T10b2/T6.5（波次 5）之后 ✅。
- **依赖图 vs 任务表——4 处不一致**（`plan:119-125`）：
  1. 图里 `T3 ─► T4.5`，但**没有 T4→T4.5 边**（T4.5 依赖 T3,T4）。
  2. 图里 T10a 画进了 T5 的汇合线，但 T5 依赖列没有 T10a（`plan:107`）。
  3. 图里 T6 只连到 T11，**缺 T6→T6.5 边**（表说 T6.5 依赖 T5.5,T6）。
  4. 图里 T10b2 挂在 T5.5 之后，**缺 T10b1→T10b2 的直边**（表说 T10b2 依赖 T10b1,T5.5；经 T5.5 传递成立，但直边缺失）。
- **任务表自身漏写的依赖**：T2m 少 T4（`plan:104`，交叉断言用 `query_selector`）；T6 少 T10b1（`plan:110`，feature 由 T10b1 声明）。
- **写域仍缺 2 处**：T4.5 少 `topology.rs`（`plan:106` vs `plan:373`）；T10b1 少 `crates/aether-kernel/tests/auto_kernel.rs`（`plan:108`，见 §8.1-1.4①）。
- **cfg 门缺 3 个文件**：`crates/aether-kernel/tests/auto_kernel.rs`、`crates/aether-app/tests/occt_mcp_smoke.rs`、`crates/aether-app/tests/export_roundtrip_gate.rs`——都要文件级 `#![cfg(feature="occt")]`，计划只在 T6.5 写了（`plan:581`）。

### 8.4 v2.1 新引入 / 残留（不在我 1.1–1.8 编号内，但会影响执行）

1. **T5 的桥直接调 `cadrum::read_step`**（`plan:515`）：`AutoKernel` 在 `aether-kernel`，直接调 cadrum 会让 `aether-kernel` 依赖 cadrum，破坏"所有 OCCT 调用集中在 `aether-kernel-occt`"（spec §6 ADR）与 T10b1 的 feature 隔离。改成 `self.occt.read_step(&bytes)`（T2 的 trait 方法）并记一条 `FallbackRecord`。
2. **T4.5 的测试引用了不存在的 `fallbacks()`**（`plan:383`）——见 §8.1-1.2③。
3. **T6.5 表行 3（凹圆角）允许"OCCT 报 `Err` 也接受"**（`plan:594`）：与"逐条断言已修复"/M15.3 出口口径冲突；建议写死"必须 `Ok` 且体积减少 > 0.1 mm³，若 `Err` 只能作为 T6.5.log 的缺口记录，不得算 '已修复'"。
4. **`PHASE15_PLAN_STATE.md` 没跟上 14 任务**：§4 波次表仍是旧的 12 任务版本（`state:40-46`：无 T4.5/T10b1/T10b2，波次 5 还写 `T6.5 ∥ T10b`）；§6.4 仍写"Lead 在 T4 审查"（`state:69`）；§3 第 5 条仍"拉 473 MB"（`state:32`）。一页纸是给用户/新执行者看的，建议同批同步。
5. **`spec §7` 仍是 16 条**，D12/D15 缺项（本报告 §5.4 已指出；不阻断 15A，但 spec 自称"契约摘要"会漏掉 Error 断言纪律与自愈 warning 归属）。
6. **D16 推论 1 的"三个特征"与 Goal 的"六件事"措辞不一致**：导出/指标/水密是"跟随 handle"不是 OCCT-first；建议统一。

### 8.5 最终判定

**还不能开工（T1 暂不能按现 brief 派发）；只差一条硬缺口：1.1 的 6 个 OCCT 回退方法（#3/#6/#7/#8/#9/#10）没有任务承接，且其中 `mirror_solid`/`translate_solid` 是产品路径会用到的。**

- **为什么必须现在补**：`OcctKernel` 现在"除图元 + `solid_metrics` 外全部 `Err`"（`plan:204`）；而 R1 规定"任一操作数是 OCCT 句柄 → 该操作必须走 OCCT"。DSL 的 `mirror`（`crates/aether-lang/src/evaluator.rs:747`）可以跟在任意 fillet/chamfer/shell（都是 OCCT-first）之后，于是"fillet → mirror"这条正常流水会直接 `Err("not implemented")`。这不是"回退目标可能用不到"，是产品路径。
- **最小改法（约 5–15 行 + 2 条测试，不改任何架构）**：T1 brief 增加"`OcctKernel` 实现 `mirror_solid`（`Solid::mirror` + `merge_union` 语义）与 `translate_solid`（`Solid::translate`）；`extrude_polygon(draft==0)`/`revolve/sweep/loft` 若本阶段不做，就把 D16 对应行的回退列改成'无（仅解析）'并在 T5 里返回解析结果/`Err`"；T1 写域已含 `primitives.rs`，不需要新任务。同时 T5 加一条 `fillet→mirror` 测试（现有 mixed-handle 只测 `fillet→boolean`）。
- **其余 6 处是一两句话，不构成返工**（按优先级）：① T4.5 写域加 `topology.rs`、删 `fallbacks()` 断言、T4 交付 `resolve_edges`；② T5 薄板测试改 100×100×50/r=60/≈48（或回退 D15.3），并改 Self-Review #4 的"两处都用"；③ 3 个测试文件加 `#![cfg(feature="occt")]`；④ T4 删 `face_metadata` 交叉断言、T2m 依赖加 T4、T6 依赖加 T10b1；⑤ spec §5 估时/§6 三行/§7-16 + contract D13 标题/D13.2 + plan 两处 473 MB 改口径；⑥ T5 加 AutoKernel 去重（`union(a,a)` → 返回 base）与测试。
- **一句话给 Lead**：把"6 个回退方法的 OCCT 实现（至少 `mirror`/`translate`）落给 T1 + 一条 T5 测试"补上，凑齐 §8.5 的 6 处一句话，v2.1 就可以开工；第一项不补，T5 的矩阵 #9/#10 与"fillet→mirror"会卡住。

> **复核方式声明**：本节所有"还差哪一句"的定位均来自 `grep`/`read` 当前 HEAD 文档（未运行 cargo）；D16 行数与 lib.rs 方法数、计划任务数与 brief 数均为本次重新计数，不采信自述。

---

## 9. v2.2 抽查（HEAD 925d4b1，只核 8 条改动）

抽查方式：`grep`/`read` 当前文档，未运行 cargo。contract 277 行 / plan 700 行 / spec 与 state 已复查。

| # | 声明 | 复核结果 |
|---|---|---|
| 1 | D16 回退目标 | ✅ 行 3/4/6–8 全改"仅解析/无回退"；行 9/10 改"跟随 handle + OCCT 必须实现"；行 20 与 R3（操作级例外 `read_step`）已自洽；推论 4 分三类且 #9/#10 落 T1；plan 的 `OcctKernel` 注释已写"本任务实现 mirror_solid / translate_solid" |
| 2 | T4.5 | ✅ 写域含 `{features,topology}.rs`；`fallbacks()` 断言已删（明确"测的是 OcctKernel"）；T4 Step 4 交付 `resolve_edges(&Solid,&Sel)->Result<Vec<u64>,String>`（空集 Err） |
| 3 | T5 薄板测试 / D15.3 | ✅ 改 100×100×50/r=60/≈48，注明"×0.98、未实测、差 >5% 回改"；Self-Review #4 已改。⚠️ 残留：`plan:59`（Review Focus #1）仍写 `min(max_safe*0.95)`，应为圆角的 ×0.98（contract D15.3 已改，plan 这行没跟） |
| 4 | cfg 门 | ⚠️ `occt_mcp_smoke.rs`、`export_roundtrip_gate.rs` 首行已加 `#![cfg(feature="occt")]`；**但 T5 的 `crates/aether-kernel/tests/auto_kernel.rs` 仍无该行，且 T10b1 写域（`plan:108`）不含它** → T10b1 之后默认 `cargo test -p aether-kernel` 仍会编译失败 |
| 5 | 依赖/写域/图 | ✅ T2m←T1,T4；T6←T5,T10b1；T4 删 `face_metadata` 交叉断言（移到 T2m）；图补 T4→T4.5、T6→T6.5、T10b1→T10b2，去掉 T10a→T5（T10a 的 ASCII 行仍易误读，但下方读法段已写明"T10a 不被任何任务依赖"） |
| 6 | 尺寸口径 | ✅ contract D13 标题/决策、`plan:40/45`、`spec:82/188/227`、`state:32` 全改"37 MiB 压缩包 / 473 MB 解压"；全文无旧的"下载 473 MB"写法 |
| 7 | spec §5 估时 | ✅ 四个里程碑改天（3–5/3–5/5–8/1–3），合计改"约 8–13 周；Phase 15A 15–20 天"，并注明旧"周"口径已被取代 |
| 8 | 去重/桥/state | ✅ T5 新增 `duplicate_union_returns_the_base_and_records_nothing`；桥改 `self.occt.read_step(bytes)`；state 文档 §4 已 14 任务（含 T4.5/T10b1/T10b2）、§6.4 改成"由 T4.5 替换" |

**最终判定：现在可以开工。** 只剩 2 处非阻断残项——`plan:59` 的 `×0.95` 笔误、T5 的 `tests/auto_kernel.rs` 缺 `#![cfg(feature="occt")]`（T10b1 写域补一句即可）；D16 的硬缺口（mirror/translate）已真正落到 T1 交付物与契约，不再是空头承诺。
