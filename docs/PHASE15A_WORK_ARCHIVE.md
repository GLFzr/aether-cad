# Phase 15A 工作档案（全量汇总）

> **用途**：回答两个问题 —— ① 相对计划，**计划内**做了什么、哪些有偏差；② **计划之外**还做了什么（发现的错误、修掉的缺陷、加的护栏、踩的坑）。
> **读者**：接手 Phase 15B/15C 的人、需要复核本阶段的人、想知道"这些结论是怎么来的"的人。
> **权威性**：本档案是**索引与汇总**，不是新的契约。数字均可在 git / `docs/evidence/` 里复核；与契约冲突时以契约（`docs/evidence/T15.0b_contract.md`）为准，与实测冲突时以 `docs/evidence/` 里的原始输出为准。
> **相关文件**：交付结论看 `docs/PHASE15A_REPORT.md`；执行协议与提示词看 `docs/PHASE15_HANDOVER.md`；门禁原始输出看 `docs/evidence/T11*.log`。

---

## 1. 元信息

| 项 | 值 |
|---|---|
| 阶段 | Phase 15A（OCCT 内核接入 · 世界 1：DSL / MCP / HTTP） |
| 起点 | 代码 `8cb8fc7`（文档头 `e4c6c2e`，工作树干净） |
| 终点 | `59d44fa`（`master`，工作树干净，无残留 worktree） |
| 计划基线 | 契约 `T15.0b_contract.md`（D1–D16）+ 计划 `2026-12-03-phase15a-occt-kernel.md`（v2，14 个任务）+ `PHASE15_HANDOVER.md`（执行协议与提示词） |
| 实际任务数 | **15**（计划的 14 个 + 执行中新增的 **T3b**） |
| 提交数 | **62**（其中 3 个是我接手前就有的交接文档提交；**我做了 59 个**） |
| 独立审查 | **15 份**（14 个任务各 1 份 + 1 份收尾复审 `FOLLOWUP_REVIEW.md`；T11 由 Lead 亲做故无审查） |
| 证据文件 | 新增 **35 个**（19 份任务日志 + 1 份断言归属表 + 15 份审查记录） |
| 代码量 | **+24,508 / −327 行，77 个文件** |
| 机器 | Windows · Rust 1.99.0 · 28 核 31.8 GB · OCCT 8.0.1 预编译（472 MB，`G:\newcad\target\occt-prebuilt`） |
| 执行方式 | Lead（我）+ 逐任务 `subagent` 实现 + 每个任务一个**全新** `subagent` 审查；Lead 复核 `git show --stat`、独立跑门禁、合并 |

---

## 2. 计划基线是什么（不接受"凭印象"）

| 文件 | 作用 |
|---|---|
| `docs/evidence/T15.0b_contract.md` | 契约 v2，D1–D16：句柄表形态、路由矩阵的 20 行、桥单向、命名空间、容差、断言纪律。**执行者不得改** |
| `docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md` | 计划 v2：14 个任务的 brief、写域、波次、估时 |
| `docs/PHASE15_HANDOVER.md` | 交接文档：开机指令、§7 的可复制提示词、§8 验收 6 条、§9 停损、§10 完成宣言 |
| `docs/evidence/plan_review/*` | 3 轮评审 + `CADRUM_API_SURVEY.md`（852 行 API 手册）+ 12 份实测日志 |

**开工前实测的基线**：`cargo test --workspace` = **178 passed / 0 failed**（`docs/evidence/T0b_baseline.log`），OCCT 预置目录 472 MB 就位。

---

## 3. 计划内 15 个任务：计划要求 vs 实际交付

### 3.1 总表

| 任务 | 计划要求（brief） | 实际交付 | 偏差 / 说明 |
|---|---|---|---|
| **T1** | 建 `aether-kernel-occt` crate；`OcctKernel`（`Mutex<HashMap<u64,Solid>>`）；真正实现 box/cylinder/solid_metrics/mirror/translate；trait 加 6 个带默认 `Err` 的方法 + `SolidMetricsContract`；解析内核实现 6 个方法（含空实体防线）；`topology` 的 `u64→u32` 映射；5 个测试 | 8 个模块 + 297 行 `lib.rs` + 149 行 primitives + 151 行 topology；契约 +88 行；解析内核 +71 行；**5 个测试全绿**；`--workspace` 183 passed（178 既有 + 5 新） | 无偏差。额外：`Cargo.lock` 一并提交（加 workspace member 必需，实现者主动说明）；退化输入（零/负尺寸）显式 `Err` 而非让 C++ 异常穿 FFI 中止进程 |
| **T2** | 布尔走 `build_vec()` 三分支结构化错误；STEP 读写（拒绝空 `Vec` 与多实体）；水密边界测试；6 个具名测试 | **14 个测试**（9 `boolean_step` + 2 `watertight` + 3 内联单元）；桥无 `NotOne` 语义错误；STEP 往返 **2.939e-16** | 计划写 6 个具名测试 → 实交 14（把 `read_step` 空/双实体、重复实体、三种运算都单独立了）；契约 D3 的 `NotOne(n)` 在 `build_vec()` 下实际是 `Ok(vec![n])`，实现按实测写 |
| **T3** | 真圆弧 fillet / 真 chamfer / 向内 shell（no-op + 塌陷判据 + 拒空选择）；7 个测试（含惯量平移对照） | **10 个**（7 集成 + 3 内联单元）；圆角切除 `618.053289415349`、倒角 `640`、抽壳 `49792`、平移后 `Iyy=4.416666666667e11` | 3 处裁决见 §4.1（`longest_top_edge_id` 与验收值不相容、D15.5 vs D4.4 冲突、`query_selector` 断言推迟到 T4.5） |
| **T4** | 11 个谓词；`FromFeature`/`Vertices`/曲面 `NormalParallel`/圆弧 `EdgeParallel` 显式 `Err`；`resolve_edges`；id 稳定性 | **23 个测试**；`EdgeConvexity` 从"恒 `Err`"改为**双探针推导**（追加 commit `3bb2e41`） | 计划允许二选一，但选 (a) 会让**产品路径复活折面圆角**（见 §4.1 勘误 3、§4.2 缺陷 C），故改为 (b) |
| **T4.5** | 删掉 T3 的临时取边逻辑，换真选择器；1 个测试；`grep TEMP-SELECTOR` 无输出 | `grep` 为空；`V_A=305.958794442`（4 边）/ `V_B=68.672587713`（1 边）比值 4.455 | 无偏差。额外补了 T3 审查点名的 `POSITION_TOL_MM` 死代码删除与 `query_selector().len()==1` 断言 |
| **T2m** | `Mesh`→契约映射（D9.1）；面/边元数据（D9.2）；`occt_default_tessellation()`；`export_snapshot`；5 个测试 | **6 个测试**；映射表逐字段落地；4 个占位字段显式标注 | 两处裁决：`dihedral` 盒棱 = **270°**（外二面角，与解析后端一致；任务书的 90° 是错的）；`edge_polylines` 改 **stride-7**（追加 `ee85718`，见 §4.1 勘误 1） |
| **T10a** | `cadrum` optional + `default=["occt"]` + 双形态空壳；`--no-default-features` 可编、`cargo tree` 无 cadrum | 空壳 rlib **120 KiB** vs 默认 **3.99 MiB**；`cargo tree` 计数 0/1；双形态 clippy 零告警 | 无偏差。额外：空壳把 3 个 trait 默认 `Ok(base_handle)` 的静默 no-op 方法**逐个覆写为 `Err`** |
| **T5** | `AutoKernel`：D10 命名空间 + D16 20 行路由 + D9 单向桥 + D2 fallback 记录；9 个测试 | **838 行 + 15 个测试**；桥误差 **8.678e-16**；自愈实测 `48.013683593750`；`read_step` 实测回落 OCCT；默认树 `cadrum=0` | 计划 9–10 个测试 → 实交 15（补 export_snapshot/transform/解析专属失败纪律/Send+Sync） |
| **T10b1** | feature 四级传播；默认构建不拉 OCCT | `app→{kernel,mcp,lang}` 转发；默认 `-p aether-app` cadrum=0、`--features occt`=1 | **偏离 plan 字面**：没写 `default-features = false`（plan 那条字面不可实现），已论证并记录（§4.1 附） |
| **T5.5** | `McpWorkspaceState.kernel` 换 `AutoKernel`；8 个 `active_solid` 消费点改走 trait；导出改 `write_step`；smoke 测试 | **`tools.rs` +653/−322**；8 点全部改走 `SolidView`；smoke 走 `/api/evaluate→/api/snapshot/1/binary→/api/export/stp`，STEP 29945 B 含 `MANIFOLD_SOLID_BREP` | 无偏差。额外：5 项解析专属能力显式 `tool_unsupported`、IGES/HLR 改 **501+JSON 原因**（不静默空） |
| **T6** | 导出往返门：6 组合 < **1e-9**；负向对照；FACETED 白名单 | 6 组合最大相对差 **8.308e-11**；父体对照相对差 **7.033419** 被抓；白名单 `{"entries": []}` | 无偏差 |
| **T6.5** | 断言归属表；`occt_capability_eval` 7 行表 + 负向对照 | 归属表 164 行覆盖 7 个 app 测试 + mcp 模块 + 3 个 `occt_*`；**7 个测试** | 无偏差，但把 `capability_boundary_eval` **文件级门停**——后被证明**根因可修**并撤销（§4.3） |
| **T10b2** | 本机纯解析构建验证；CI 加 OCCT 缓存/超时/pin/occt job | `ci.yml` **+135/−0**；5 条本机验收复现；**实测下载并核对 Linux asset**（21,748,928 B、sha256 一致、tar 布局 OK） | 无偏差。额外：默认 job 也预置 OCCT（否则 `cargo test --workspace` 会现下载），已论证 |
| **T11** | 全量门禁两套 + 82 件 + 报告（Lead 亲做） | fmt/clippy/默认 **241**/occt **188**/mcp **25**；82 件 exit 0、FACETED **7/82**；`T11.log`+`T11_final_gates.log`+`PHASE15A_REPORT.md` | 见 §4.3：T11 后又做了 5 项收尾 |

### 3.2 计划里没写、但为了"算完成"必须做的事

- **每个任务一个全新审查者**（§5.2 要求）→ 实际派出 **15 个**，全部留档。
- **Lead 独立复核**（§5.3：`git show --stat` + 自己跑门禁）→ 全部执行；其中 4 次复核纠正了子代理的结论（§4.3）。
- **证据落盘**（每任务 `docs/evidence/T<N>.log`，含失败测试原始输出）→ 19 份。

---

## 4. 计划之外的额外工作（**这是本次执行真正多出来的部分**）

### 4.1 权威文件里的 **7 条错误**（契约 / 计划 / 交接文档 / API 手册）

计划自己没错，但它的**依据文件有错**。逐条记录"出处 → 错在哪 → 怎么发现的 → 实际怎么做"：

| # | 出处 | 错误内容 | 发现方式 | 实际做法 |
|---|---|---|---|---|
| 1 | 契约 **D9.1** | `edge_polylines` 要求"保留 NaN 分隔" | T2m 审查者对照三方（解析后端 `brep.rs:2188`、契约**自己的 mock** `aether-contracts/src/lib.rs:499`、GUI `Viewport3D.tsx:213`）发现全是 **stride-7**（起终点 xyz + edge_id，无 NaN） | 按 **stride-7** 实现（追加 `ee85718`），契约那一行记为勘误 |
| 2 | 交接 **§7.3** / 计划 T3 brief | "用 `longest_top_edge_id` 临时取边" | Lead 动手前读 T1 实现，发现它取**全局最长边**（100×80×50 盒上是 100 mm → 切除 772.5666），而验收值是 **L=80**（618.0533），数学不相容 | T3 改用确定性几何规则（顶面 `x=min_x` 的 80 mm 边），实测 618.053289415349 |
| 3 | 交接 **§7.3** | selector 示例 `And(EdgeParallel{[0,1,0]}, WithinSphere{[50,40,50], r=60})` "只罩住一条边" | Lead 算边中点到球心距离：两条顶面 Y 向边都是 50 ≤ 60 → **选中 2 条** | 改用 `center=[0,40,50], r=10`（T4 实测选 1 条） |
| 4 | survey **§3.3** | `EdgeConvexity` 用 `n=n1+n2` 方向探针，"凸→体外、凹→体内" | T4 实现时发现该方向对凸边与凹边**都指向空腔**（`contains` 双双 false，符号不可分）；Lead 独立验算确认 | 改用 `d=normalize(n1−n2)` 双探针（双双未命中=凸、双双命中=凹、不一致=Err）；审查者用 **1439 个角度扫描**独立验证判据 |
| 5 | 计划 **T2m brief** 测试 4 | "`dihedral_angle_deg` 对盒是 90°" | T2m 实现者对照解析后端 `brep.rs:856` 发现用的是**外二面角** `180±bend`，凸 90° 棱 = **270°** | 按 270° 实现（否则同一 DSL 在两后端得到相反的凸凹语义） |
| 6 | 契约 **D15.5** vs **D4.4** | D15.5 要求 `apply_shell` 空选择器必须 `Err`；D4.4 要求"封闭盒 `-2` 是 `Ok` 64384" | T3 开工时发现两者互斥：逐字执行 D15.5 会让封闭抽壳路径不可达 | 公开 API 严格按 D15.5；封闭抽壳的几何事实用内部 `shell_core` 单元测试固定 |
| 7 | 契约 **D7.5(b)** | "对非恰好两面相邻的边返 `Err`" | **T4.5 之后才暴露**：DSL 默认圆角选择器就是 `EdgeConvexity(Convex)`（`evaluator.rs:296`），而 STEP 桥会给带孔件引入缝边 → 整查询 `Err` → 回退解析 → **折面圆角复活**（正是 D16 要防的） | 按解析后端既有语义把 1 邻面边分类为 `SmoothTangent`（非流形仍 `Err`）；修后 `capability_boundary_eval` 的 live 管线在 `--features occt` 下通过，该文件的 `cfg` 门停被撤销 |

> **附带**：计划 T10b1 第 3 条要求"每级依赖写 `default-features = false` + `features = ["occt"]`"，这条**字面不可实现**（Cargo 无法条件化 default-features；写了会永久拉 OCCT，直接违反 D14）。审查者用两轮反事实实验确认后按"只做 feature 转发"实现。

### 4.2 计划外的**深层缺陷**（7 条，全部实测复现）

有些缺陷是"OCCT 返回 Ok 但结果是错的"，契约与计划都没覆盖。逐条：发现者 → 证据 → 处置。

| 编号 | 名称 | 实测证据 | 处置 |
|---|---|---|---|
| **P1** | `AutoKernel` 不暴露解析句柄只读访问器（D10 要求句柄表私有） | OCCT 模式下即使用解析句柄也拿不到 `BRepSolid`；5 项解析专属能力（精确剖面/G0–G2/曲率/SDF/IGES+HLR）只能拒绝；3 条 mcp 测试因此红 | **未修**（要加只读诊断接口 + 改契约）。改为显式 `tool_unsupported`（无静默空）+ 3 个逐函数 `cfg` 门停 |
| **P2** | `edge_metadata` 遇一条 **0 长度采样边**就毒死整通道，经 `export_snapshot` 拖垮整个 `/api/evaluate` | `100×80×6` 盒 `fillet(全凸边, r=2)`：OCCT 成功、体健康（vol 47372、watertight），但 `edge_metadata` 报 `"the sampling of edge … has zero length"` | ✅ **T3b 修**：per-edge 容错（长度 0 / 切线 0 / SmoothTangent / 中点取起点），不再毒死整通道 |
| **P3** | `fillet/chamfer` **没有结果量值不变量**：OCCT 会返回 `Ok` 但几何非法 | `100×80×6` 盒 `fillet(全凸边, r=3.5/4/5)` → `Ok` 但体积 **62k/78k/76.5k > 输入 48k**、bbox 三轴伸出 17–24 mm、`watertight=false` | ✅ **T3b 修**：加"体积不得增大 + bbox 不得超出 + 水密不得退化"三条不变量，违反即 `Err` |
| **A** | `"changed nothing"` 不变量在 **STEP 桥接体**上不触发 | `t=-40` 产品路径返回 `Ok` **349629.63**（垃圾体积）；直接 OCCT 建的同尺寸盒才是 `Err` | ✅ **已修**：`apply_shell` 加**分轴**几何前条件（开放轴 `|t|<extent`、闭合轴 `2|t|<extent`，比较前扣松 bbox 公差），在 no-op 守卫之后判定；`AutoKernel` 对该前缀不回退解析 |
| **C** | STEP 桥引入**缝边**（1 邻面），`EdgeConvexity` 整查询 `Err` | 带孔阀体 `extrude→drill→fillet` 在 OCCT 模式失败：`EdgeConvexity: edge … shared by 1 face(s)` | ✅ **已修**（=勘误 7）：1 邻面边 → `SmoothTangent`；非流形仍 `Err` |
| **D** | OCCT 倒角对桥接阀体 4 条底边 `d=1/0.5` 都拒绝 | `Chamfer failed: distance=… does not fit the local geometry on 4 edge(s)` | **不修**（OCCT 几何限制；D15.4 明确禁止回退静默夹紧 → `Err` 是正确行为） |
| **E** | 抽壳前条件的 `open_axis` 用"开面法向主轴"近似，不检查开面是否横跨该轴 | 收尾复审提出：小开面/斜开面理论上可能把闭合轴误判为开放 | **登记为已知限制**（已用盲孔探针尝试，未能构造出被接受的自交体） |

### 4.3 我自己（或子代理）**引入又修掉**的缺陷（6 条，诚实记录）

这些不是计划要的，而是执行过程中犯的错。列出来是为了让后续的人知道哪些地方踩过。

| # | 引入者 | 缺陷 | 谁抓到的 | 修法 |
|---|---|---|---|---|
| 1 | T4 初版 | `EdgeConvexity` 恒 `Err` → **DSL 默认圆角会在带孔件上回退解析，折面圆角复活** | Lead 在 T4 交付后核对 `evaluator.rs:296` 发现 | 改为双探针推导（契约 D7.5(b) 允许） |
| 2 | T6.5 | 把 `capability_boundary_eval` **整个文件** `cfg` 门停，掩盖了"产品管线在 OCCT 模式下真的坏了" | 收尾阶段修好 C 后验证该文件可过 | 撤销门停，恢复 OCCT 模式覆盖 |
| 3 | T3b | 体积不变量**无条件**套用 → 误杀合法**凹圆角**（DSL 支持 `target=edges(concave)`）：父提交 `Ok gain=42.92`（闭式 `50(4−π)` 差 8e-13）变成 `Err` | T3b 独立审查做 A/B 受控实验抓出 | 加 `selection_is_all_convex()`，仅在所选边全凸时启用体积不变量；补回归护栏 |
| 4 | Lead（收尾 A 时） | 抽壳前条件用了**单轴** `2|t| < 最小尺寸` → 误杀合法**开顶抽壳**（`t=30/35/39` 的腔体是 40×20×20 / 30×10×15 / 22×2×11，都是真的） | 收尾复审用私有 target 实测推翻 | 改为**分轴**（开放轴 `|t|`、闭合轴 `2|t|`）+ 公差补偿；补 `open_top_shell_feasibility_is_per_axis` |
| 5 | Lead（收尾 A 时） | 缝边分支最初把「0 邻面 / 非流形」也放宽成 `SmoothTangent` | 收尾复审 | 收窄为 `len()==1` 才分类，`!=2` 仍 `Err` |
| 6 | T6.5 | `aether-mcp/src/server.rs` 用**整模块**门停（7 条里只有 4 条红，顺带藏了 3 条能过的） | T6.5 独立审查指出"门停过宽" | 改为逐函数门停（只门 3 个解析专属断言），helper/import 一并 `cfg` 掉满足 `-D warnings`；mcp occt 21 → **25** |

### 4.4 工程环境问题与对策（4 条，计划只提到其中 1 条）

| # | 问题 | 表现 | 对策 |
|---|---|---|---|
| 1 | **Windows 文件权限**（计划完全没提） | 开工第一步 `mkdir target/occt-prebuilt` 被拒；探针写文件也 `Permission denied`，而 `target` 是工作区内真实目录 | 用 ACL 诊断脚本定位到 `G:\newcad\target` 缺 `WRITE_OWNER`，补当前用户完全控制并验证；恢复记录在 `G:\dsh-acl-recovery` |
| 2 | **共享 `CARGO_TARGET_DIR` 会串产物**（计划说"共享 target 由 cargo 加锁"，实际不够） | 3 个任务独立复现：自己的测试链到**别的 worktree** 编译的 rlib（出现本 worktree 不存在的源码行号/测试名；`read_step` 返回别的分支的 stub） | 并行实现/审查一律**私有 `CARGO_TARGET_DIR`**；合并后的权威门禁由 Lead 在**无并发**时跑 |
| 3 | **`tee \| tail` 截断 cargo 输出（SIGPIPE）** | 首版 `T11_final_gates.log` 把 occt 套件误记成 14 套件/65 passed（实际 32/186） | 每条 cargo 先重定向到文件再汇总；`T11_final_gates.log` 里写明了这个坑 |
| 4 | 本机只有 `python`（3.12）没有 `python3`（计划未提） | 一次 `python3 - <<EOF` 直接 command not found | 改用 `python`；YAML 自检改用 PyYAML 解析 + 逐 run 块 `bash -n`（Git Bash 绝对路径） |

### 4.5 计划外新增的**测试与护栏**

计划对每个任务给的测试数是"下限式"描述，实际交付比计划多：

| 位置 | 计划 | 实际 | 多出来的部分 |
|---|---|---|---|
| `crates/aether-kernel-occt` 总计 | 计划各 brief 的**具名**测试至少 **25** 条（T1 5、T2 8、T3 7、T2m 5；T4 只写"12 变体逐个覆盖"未给条数） | **63** 条（57 集成 + 6 内联单元） | 布尔/STEP 的 4 种错误分支、`read_step` 空与双实体、`watertight` 3 例、`selector` 23 条（12 变体 × 正反例 + 缝边 + id 稳定 + `resolve_edges`）、`mesh_metadata` 6 条、退化边、非法圆角、凹圆角、分轴抽壳 |
| `crates/aether-kernel/tests/auto_kernel.rs` | 9（交接）/ 10（计划） | **15** | export_snapshot 的 before/delta、transform 跟随、解析专属方法失败纪律、`Send + Sync`、draft 不丢 |
| `crates/aether-app` 的 OCCT 测试 | 1 个 smoke | **12**（smoke 2 + capability 7 + roundtrip 3） | 能力评估 7 行 + 负向对照、导出往返门 6 组合 + 2 负向对照 |
| **测试总数** | — | 默认 **241**、occt **188**、mcp occt **25** | 既有 **178** 按**测试名**核对 `missing = 0` |

**计划外新增的"不变量"型护栏**（不是普通用例）：
- `selection_is_all_convex` 的凹圆角护栏（`concave_fillet_adds_material_and_is_not_rejected`）
- `open_top_shell_feasibility_is_per_axis`（`t=2/30/35/39` 合法 + `t=40` 拒绝）
- 退化边容错护栏（`edge_metadata` 必须成功且含 0 长度边）
- `the_gate_would_have_caught_the_un_shelled_export`（把真实事故做成负向对照）
- `seam_edges_are_smooth_not_an_error`（缝边分类 + 三分穷尽）

### 4.6 计划外的 **CI / 工具**增强

| 项 | 计划 | 实际 |
|---|---|---|
| Linux OCCT 资产 | 计划只说"URL 存在但**未实跑验证**" | **实际下载并核对**：21,748,928 B、sha256 `93ab1605…e406` 与 GitHub Releases API 一致、tar 布局 OK（1 顶层目录、7135 头文件、20 个静态库、`OCCT-8_0_1/`） |
| tarball 完整性 | 计划未提 | 两个下载步骤加 `sha256sum -c`（`OCCT_ASSET_SHA256`；镜像换字节时置空并 `::warning::`） |
| clippy 覆盖面 | 计划只要求 `-p <受影响 crate>` | 追加 `cargo clippy --workspace --all-targets`（默认）与 `--features occt` 两套，全 0 warning |
| YAML 自检 | 未提 | PyYAML 解析 + 20 个 `run` 块逐个 `bash -n` + 0 tab 检查 |
| 82 件 FACETED 计数 | 计划写"FACETED 仍 7/82" | 未直接用文件计数（会数成 85 个文件），改为**扣除 3 个装配体 STEP** 后再算，得 7/82；并交叉核对 `catia_volume_regression::catia_volume_baseline_gate`（断言 75/7/82）通过 |

### 4.7 计划外新增的 **API / 结构**

| 新增 | 用途 | 为什么计划外 |
|---|---|---|
| `selector::probe_edge_convexity()` + `EdgeConvexityProbe` | 把 ε/法向/两次 `contains` 布尔值暴露给测试与日志 | 双探针方案需要可诊断性（计划只想到"选 (a) 或 (b)"） |
| `selection_is_all_convex()` | 体积不变量的适用前提判定 | 凹圆角缺陷暴露后追加 |
| `AutoKernel::backend_of(handle)` | smoke 测试断言"句柄真的属于 OCCT" | 计划只要求"产品路径走 AutoKernel"，没给断言接口 |
| `SolidView` / `active_view` / `require_active_view` / `analytic_capability_unsupported` | 取代 `active_solid` 的 8 个消费点；统一"解析专属能力不可用"的 JSON 形状 | 计划只写"用窄接口取代"，具体形状由 T5.5 定 |
| `aether-app/src/server.rs` 的 **501 + JSON 原因** 分支 | IGES/HLR 在 OCCT 模式下显式不可用 | 计划只要求"不得静默返回空" |
| `occt_default_tessellation()` | 产品路径角向公差收紧到 0.2 rad | 计划要求"提供"，但默认值由实现定 |
| CI 的 `occt-check` job + OCCT 预编译缓存/回源 | 让 `--features occt` 进 CI | 计划要求，但具体 job 形状是实现定 |
| `tests/fixtures/faceted_whitelist.json`（15 B） | FACETED 白名单，本阶段必须为空 | 计划要求 |

### 4.8 计划外的**文档与制度**产出

| 产出 | 说明 |
|---|---|
| `docs/PHASE15A_REPORT.md`（182 行） | 交付报告：门禁、交付物、三个致命缺陷闭合、勘误、诚实限制、下一步 |
| `docs/PHASE15_HANDOVER.md` **§12** 进度表 | 15 个任务逐行状态 + commit + 审查结果 + 备注（计划要求"每完成一个更新"，实际是持续维护到收尾） |
| 同文件 **§12b 契约勘误表（7 条）** / **§12c 深层缺陷登记（P1–E）** | 让后续的人不用重踩；也是 T11 报告"诚实性"条款的证据 |
| 同文件 **§13 一页速查** | 开工时写的环境/流程/数字速查（计划外的效率工具） |
| `docs/evidence/T6.5_assertion_ownership.md`（164 行） | 每文件"跑哪个后端/为什么/换后端怎么改"，含**实际门停了哪几个函数**与原因 |
| `AETHER_CAD_PHASE9_14_REPORT.md` 顶部交叉引用 | 避免旧报告与新阶段结论混淆（计划要求"更新状态"的具体落地） |
| 15 份 `plan_review/*_REVIEW.md` | 每份含"复现结果 / 问题清单 / 我无法判断的"，其中 6 份做了**破坏性验证**（临时改回错误实现确认测试变红） |

---

## 5. 数字账本（可逐项复核）

| 指标 | 值 | 复核方式 |
|---|---|---|
| 提交 | 62（我 59） | `git log --oneline 8cb8fc7..HEAD` |
| 改动 | +24,508 / −327 行，77 文件 | `git diff --stat 8cb8fc7..HEAD` |
| 新 crate | `src` **3,824** 行 + `tests` **3,537** 行 | `wc -l` |
| `AutoKernel` | `auto_kernel.rs` **838** + 测试 **780** 行 | `wc -l` |
| 默认门禁 | **241 passed / 0 failed**（46 套件） | `T11_final_gates.log` |
| `--features occt`（app+kernel+kernel-occt） | **188 passed / 0 failed**（32 套件） | 同上 |
| `--features occt`（mcp） | **25 passed / 0 failed** | 同上 |
| 既有 178 | 按**测试名** `missing = 0`，新增 63 | `T11.log` §3 |
| 82 件 | 三总装 exit 0；FACETED **7/82**（chassis 2 + turbofan 3 + porsche 2） | `T11_82parts_raw.log` + `T11.log` §4 |
| 默认不拉 OCCT | `cargo tree -p aether-app` 里 `cadrum` = **0** | `T10b1.log` |
| 桥误差 | **8.678e-16** | `T5.log` |
| 导出往返 | 6 组合最大 **8.308e-11**（门限 1e-9） | `T6.log` |
| 圆角切除 | **618.053289415349**（闭式 `80(36−9π)`） | `T3.log` |
| 自愈回退值 | **48.013683593750**（契约推算 48.02，差 0.013%） | `T5.log` |
| 惯量 | 盒 `[1.1866666667e9, 1.6666666667e9, 2.1866666667e9]`；平移后 `Iyy=4.416666666667e11` | `T3.log` |
| 证据/审查 | 新增 35 个文件（19 日志 + 1 归属表 + 15 审查） | `git diff --name-status 8cb8fc7..HEAD -- docs/evidence/` |

---

## 6. 提交清单（按任务归并）

> 62 个提交里 3 个是接手前已有的交接文档（`370209b`/`1b0f9ea`/`e4c6c2e`）。下表按任务归并我做的 59 个。

| 任务 | 实现提交 | 合并提交 | 审查/文档提交 |
|---|---|---|---|
| bootstrap | — | — | `0909777` |
| T1 | `ff9feaf` | `f5c415f` | `7695173` |
| T2 | `d218e4c` | `2350272` | `d22f90f` |
| T3 | `f10e3cd` | `3685201` | `a667667` |
| T4 | `324ecb1` + `3bb2e41` | `113aa9c` | `0777c0c` |
| T10a | `783f3ac` | `58f9087` | `4b88996` |
| T4.5 | `9161cf1` | `d19b893` | `92ac06b` |
| T2m | `27bfbab` + `ee85718` | `0dfebb3` + `ae478f3` | `0d77971` |
| T5 | `033c3ac` | `516d793` | `9d51450` |
| T10b1 | `91c36a2` | `5f572b5` | `81d1f8a` |
| T6 | `a38900e` | `a638a84` | `42d3b3b` |
| T5.5 | `a0e1209` | `25da9b5` | `63c5d37` |
| T6.5 | `9939812` | `0b9dc83` | `556876e` |
| T10b2 | `37b4f52` | `8c8e47a` | `2a674e6` |
| T3b | `f5b1a26` | `f8499cd` | `dfb55a1` |
| T11 | — | — | `2639d35`, `ee5c918`, `e9aab1c` |
| 收尾修复 | `ee5b7de`, `7a183f8`, `66b2a3a` | — | `34253e7`, `59d44fa` |
| 过程文档 | — | — | `f9d77ee`, `84a2eeb`, `8272f37`, `4ac79f4`, `d93eef8` |

---

## 7. 证据与审查索引

**任务日志（19）**：`T0b_baseline` `T1` `T2` `T3` `T3b` `T4` `T4.5` `T5` `T5.5` `T6` `T6.5` `T10a` `T10b1` `T10b2` `T11`（+ `T11_gates_raw` `T11_final_gates` `T11_82parts_raw`）+ `T6.5_assertion_ownership.md`

**独立审查（15）**：`T1` `T2` `T3` `T3b` `T4` `T4.5` `T5` `T5.5` `T6` `T6.5` `T10a` `T10b1` `T10b2` `T2m` + `FOLLOWUP_REVIEW`（收尾复审）

**接手前已有的实测参考**：`plan_review/R*_*.log`（冷构建/布尔/id/桥/178 基线）、`R6_workspace_test.log`（178 个测试名，本次用来做"按名核对"的基线）

---

## 8. 未完成 / 后续建议（不在 Phase 15A 范围）

| # | 项 | 为什么没做 | 建议 |
|---|---|---|---|
| 1 | **P1**：给 `AutoKernel` 加只读诊断接口 | 属 D10 句柄表私有原则的反向变更，需改契约 | 加 `AutoKernel::analytic_solid_metrics/curve` 之类只读通道，解开 5 项解析专属能力（同时可撤销 3 个 mcp `cfg` 门） |
| 2 | **CI 未在 ubuntu 实跑** | 本机无 runner、仓库无 remote | push 后看 `rust-check` / `occt-check` 两个 job；`occt-check` 已按当前树全绿设计 |
| 3 | **D**：OCCT 倒角对桥接阀体拒绝 | OCCT 几何限制 | 若要解，需要在桥接前先 `clean()` 或在 OCCT 侧重拓扑 |
| 4 | **E**：抽壳前条件的 `open_axis` 近似 | 属保守估计，已登记 | 若要严格：按开面的实际包围范围判定轴覆盖 |
| 5 | 桥接中间 OCCT 句柄不回收 | `aether-kernel-occt` 本阶段无 delete API | 加 `OcctKernel::remove(handle)` + AutoKernel 在桥接后回收 |
| 6 | Phase 15B/15C | 不在本阶段 | 干涉窄相 TB1 / 图纸 TB2 / 82 件迁移 15C（计划 §7 已写机制） |

---

## 9. 复盘：6 个关键分水岭判断

如果重来一次，这 6 个判断仍然是决定性的：

1. **路由方向不能写成"先试解析"**（契约 D16）。这不是纸面要求：T4 的 `EdgeConvexity` 恒 `Err` 一落地，产品路径就会静默回退解析——**折面圆角复活**。发现它的方式是"顺着 DSL 默认选择器查一遍"（`evaluator.rs:296`），不是跑测试。
2. **"OCCT 返回 Ok" 必须用量值复核**。P3（`r=3.5/4/5` 返回 `Ok` 但体积 78k > 48k）和 A（桥接体 `t=-40` 返回 349k）都是这么抓到的；契约 §2.2 第 7 条不是形式主义。
3. **审查者必须是全新的、而且要做破坏性验证**。6 份审查做了"把实现改回错误状态确认测试变红"，其中 T5 的复核直接量化出解析折面与真圆弧差 **225.479 mm³**；T3b 的 A/B 实验抓出了"门禁全绿但能力退化"。
4. **子代理的自报必须复核**。本次我按 `git show --stat` 复核了每一个要合并的提交（写域越界 0 次），但**结论层面**拦下 4 处：① T4 把 `EdgeConvexity` 做成恒 `Err`（自报"11 谓词完成"但产品路径会退化）；② T3b 的体积不变量误杀凹圆角（自报全绿）；③ 我自己的首版抽壳前条件误杀开顶抽壳（被复审用私有 target 实测推翻）；④ 首版 `T11_final_gates.log` 因 `tee | tail` 截断把 32 套件/186 记成 14/65。另有 **2 次子代理空转退出**（只回一句、零产出），靠"合并前先查工作树/`git log`"发现并重启。
5. **并行要有物理隔离**。共享 `CARGO_TARGET_DIR` 会串产物（3 个任务独立复现）；共享 same-tree 的并发 cargo 会让"绿"失去意义。私有 target + 合并后 Lead 单跑，是这次能保住门禁可信度的关键。
6. **契约不是不可错的**。7 条勘误里有 3 条（edge_polylines、D7.5 缝边、D15.5/D4.4）会**直接导致交付物错误或能力缺失**，如果当时"照字面执行"就会得到一个自洽但错的结果。正确做法是：记下来 → 按意图实现 → 在 §12b 留证据。

---

*本档案生成于 2026-12-05，对应 `master @ 59d44fa`。所有数字可在 `docs/evidence/` 与 git 历史中复核；若与本档案不符，以原始证据为准。*
