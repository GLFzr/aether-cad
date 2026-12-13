# V3 演进度板（Lead 总控 · Phase 18–25 · 27 WP / 8 波）

> **基线**：`master @ 36b5091`（含 V3 计划与交接文档入库）。
> **状态取值**：`pending` / `dispatched` / `in_review` / `merged` / `blocked`。
> **纪律**：每 WP 必须「实现代理（Proven-Red + REPORT.md）→ 独立无记忆审查代理（破坏性验证 + REVIEW.md=可信）」双闭环后才能合并 `master`。Lead 不写业务代码、不代签审查。

---

## 1. 波次总表

| 波次 | WP | 并发 | 状态 | 波尾门禁证据 |
|---|---|---|---|---|
| **Wave 1** | WP-18.1 / WP-18.4 / WP-20.1 | 3 | ✅ `closed` | `W1/WAVE_SUMMARY.md`：gates ALL=1（977/763/586，台账丢失 0）+ fsec PASS（audit exit 0）|
| Wave 2 | WP-18.2 / WP-20.2 | 2 | ✅ `closed` | `W2/WAVE_SUMMARY.md`：gates ALL=1（1014/794/601，台账丢失 0）+ fsec PASS（audit exit 0）；Gate-S lie 60→26、S 30→4 |
| Wave 3 | WP-18.3 / WP-20.3 / WP-21.1 | 3 | ✅ `closed` | `W3/WAVE_SUMMARY.md`：gates ALL=1（1067/843/621）+ fsec PASS；门禁红过 3 次，抓到 4 个真问题 |
| Wave 4 | WP-19.1 / WP-21.2 / WP-22.1 / WP-24.1 | 4 | ⚠️ `partial` (3/4 merged, 19.1 rescued-uncommitted, reviews incomplete, gate NOT run) | 见 `PHASE18_25_PROGRESS_HANDOVER_20261214.md` |
| Wave 5 | WP-19.2 / WP-23.1 / WP-24.2+24.3 | 3 | `pending` | — |
| Wave 6 | WP-19.3 / WP-20.4 / WP-21.3 / WP-22.2 / WP-23.2 / WP-24.5 | 6 | `pending` | — |
| Wave 7 | WP-22.3 / WP-23.3 / WP-24.4 / WP-18.5 | 4 | `pending` | — |
| Wave 8 | WP-25.1 | 1 | `pending` | — |

---

## 2. WP 明细台账

| WP | 标题 | 分支 | 工作树 | 构建目录 | 实现 | 审查 | 状态 |
|---|---|---|---|---|---|---|---|
| WP-18.1 | OCCT 跨平台 FFI 编译基建 + `BinTools` 检查桥 | 已删 | 已回收 | 已回收 | `merged 1279310`（114 passed / 20 二进制 + gear 5） | `可信 1ff136d` + `增量复核 b81aec6`（阻塞已核销） | ✅ **closed** |
| WP-18.4 | `disc32` 性能、抽壳根治、`R02/R03`/`S09` 接线 | 已删 | 已回收 | 已回收 | `merged e00604f`（kernel 207 + app 218 + spec_eval 9；disc32 0.22 s） | `可信 f21bc3b` + `增量复核 0915f72` | ✅ **closed** |
| WP-18.3 | TNP 进 Trait + OCCT 空腔 + AAG 真几何 | 已删 | 已回收 | 已回收 | `merged fa4f775`（kernel **218/218/273**（含 `--features occt`）+ decompiler 9 + contracts 26，全 0 failed） | `可信 c15c39f`（阻塞 1 → 0）+ `核销 aa61492` | ✅ **closed**（残留 4 条非阻塞随 `OPEN-CAVITY-01` 路由 WP-18.5） |
| WP-21.1 | HLR 原生曲线 + 阶梯剖/局部放大 | 已删 | 已回收 | 已回收 | `merged 78d0e17`（kernel **226/226 双构建**；DXF 按规范可读） | `有条件可信 483928f` → `可信 e8ea354`（B1–B5 全关） | ✅ **closed** |
| WP-20.3 | 双向 AST 重写器 v2 + DSL v2 | 已删 | 已回收 | 已回收 | `merged c8a7d31`（lang **118/118 双构建**；10 条 proven-red；`RewriteOutcome` 只增不改） | `可信 e8be6e0` + `核销 39fab65` + `核销2 8eb8c9e` | ✅ **closed**（1 处已声明的收紧：`upsert_sketch_block` 对开放轮廓由 Ok 变 Err） |
| WP-18.2 | M17 七通道打通（Path A） | 已删 | 已回收 | 已回收 | `merged 3678fdf`（kernel 216 / app 218 / mcp 78；四通道 exit 0；契约 +266/−0） | `可信 bc8254a` + `核销 a1bca3f` + `门禁修复 81809b1` | ✅ **closed** |
| WP-20.2 | `.aether` 草图语言 + AST Span + `solve_sketch_json` | 已删 | 已回收 | 已回收 | `merged 89586a9`（lang **92 passed**；环域 rel 1.7e-15；棱台 rel 1.2e-16） | `可信 15810c0` + `核销 834feaa` | ✅ **closed** |
| WP-20.1 | `PlanarSketchSolver` 工业化扩充 | `task/wp-20-1`（已删） | 已回收 | 已回收 | `merged bf3bc38` | `可信 f02f7fe` + `复审判可信 ae152cb` | ✅ **closed**（34 passed / panic 0） |

---

## 3. 环境基线（本机实测，已写进每份任务书）

- 工具链：`cargo 1.99.0` / `rustc 1.99.0` @ `C:\Users\zsfzr\.cargo\bin`（必须先入 `PATH`）。
- OCCT：`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`（`inc/` + `win64/vc14/lib`，实测 **20 个 .lib**，无 `TKHLR`/`TKDEIGES`）。
- 磁盘：`G:` 可用 674 GB；每个 worktree 构建约 8–12 GB，波尾必须 `rm -rf target/wt/<wp>`。
- 并发：`cargo -j 1`、`RUST_TEST_THREADS=1`（OCCT C++ FFI 并发会 0xc0000005）。
- 沙箱：`.git` 的 Windows 文件权限已由 Lead 修复（`WRITE_OWNER` 已补），恢复命令在 `.acl-recovery/acl-backup-*.json.ps1`。

---

## 4. 阻塞与裁决日志

| 时间 | 事项 | 处置 |
|---|---|---|
| 2026-12-13 | V3 计划与交接文档为未跟踪文件，worktree 从 master 建出后将读不到蓝图 | Lead 先提交 `abaa4e6`，再建工作树（基线 `36b5091`） |
| 2026-12-13 | `git` 无法创建 `.git/index.lock`（沙箱令牌在 `.git` 上只有 `(S,X)`） | 按 `diagnose-windows-sandbox-acl` 单命令诊断+修复，`WRITE_OWNER` 已验证；原操作复跑通过 |
| 2026-12-13 | `wp-18-1` 工作树出现 `Cargo.lock` 改动（红线） | **裁决：放行**。实测 diff 恰 1 行（`aether-kernel-occt` 依赖列表 + `"cc",`），`cc 1.13.0` 本已在锁内（`:341`，checksum 未变），零版本漂移、零新包。限定：必须保持恰 1 行、禁 `cargo update`/`add`/`generate-lockfile`、REPORT §4 贴 diff 原文并声明；审查代理专核此条 |
| 2026-12-13 | `wp-18-1` 四条待决 | **① Linux 未实跑**：如实标「部分」+ 记 `not_covered`，路由 WP-25.1 CI，**不许**声称 Linux 绿。**② 曲率符号**：裁决为**实体视角**（应用面 `TopAbs_Orientation`，法向背离材料，凸面为正），要求 `r=5` 凸圆柱 → `kmax=0.2/kmin=0.0/H=0.1/K=0.0`，并加 `REVERSED` 翻转用例；不得为内腔写特例。**③ 边连续性**：保持 `MaxContinuity`，文档写明"该边最大连续性≠面内连续性"，结构变更路由 WP-21.1。**④ Gate-S 用例**：不授权，路由 WP-18.5（K8/K9/D6/K10 用例属其写域） |

---

## 5. 审查遗留项台账（Review carry-overs）

> 原则：审查签「可信」≠ 无缺陷。凡**影响下游 WP 判据**或**用户输入可达 panic** 的遗留项，一律在合并前后补掉，不允许带着走。

| 来源 | 级别 | 问题 | 处置 | 状态 |
|---|---|---|---|---|
| WP-20.1 审查 | P3 | `add_spline` `degree+1` 溢出 panic（`:579`，用户可达） | FIX-1：边界校验返 `Err`，panic 计数归零 | ✅ `closed 1da9469`（红→绿 4 组复现） |
| WP-20.1 审查 | P2 | 不收敛被判成冲突：`solve(1)` 在一致草图报 `OverConstrained`（max_res=0.0043） | FIX-2：拆 `Converged`/`NotConverged`/`OverConstrained` 三态 — **WP-20.2 硬拒绝的前置** | ✅ `closed 1da9469`（红→绿 4 组复现） |
| WP-20.1 审查 | P2 | 零雅可比行被当秩亏 → 已满足的基准线约束被报 `OverConstrained` | FIX-3：区分"冗余但已满足"与"冲突" — **WP-20.2 判据前置** | ✅ `closed 1da9469`（红→绿 4 组复现） |
| WP-20.1 审查 | P3 | `unpack_vars` 半径钳制晚于残差计算 | FIX-4：先钳制再算残差 | ✅ `closed 1da9469`（红→绿 4 组复现） |
| WP-20.1 审查 | P3 | `proven_red.json` 数字/路径陈旧（24 vs 25、`math_full.log` vs `math_full4.log`） | FIX-5：按实测改正，不许为旧数字删测试 | ✅ `closed 1da9469`（红→绿 4 组复现） |
| Wave 2 门禁 | **回归** | `TEST_ANALYTIC=101`：`wp_w10_cli_selection.rs:708`「有几何+合法面对→exit 0」在 `--no-default-features` 下失败（该测试假设了 OCCT 精确 B-Rep 能力） | 退回 `wp-18-2`：按构建能力拆两分支——occt 分支量出真值、analytic 分支**显式点名拒绝且不得给 `distance_mm`**；两段都要有断言；两条命令日志都要进 REPORT | `fixing` |
| Wave 2 门禁 | 基线对照 | Gate-S fast：cases 141→**255**、pass 67→**192**、lie 60→**26**、S 类 30→**4**、unknown 12→16（`GATE_S_EXIT=1`，因 lie>0） | **判定：非回归，是仪器全面改善**。`ALL_GATES=0` 由"Gate-S 非零退出"与上述回归共同造成；Gate-S 归零本就是 **WP-18.5** 的判据（Wave 7），W2 只做读数与对照 | `recorded` |
| Wave 2 门禁 | 路由 | Gate-S 26 条 lie 中 `WP-K5-M17-occt-owned-iges-refusal`、`WP-K5-M17-occt-owned-section-refusal` 两条的**期望值已因 WP-18.2 解禁而过时**（它们断言 M17 必拒） | 不得在 W2 改（`tools/gate_s/**` 是 WP-18.5 写域）：**路由 WP-18.5** 更新这两条用例 | `open (WP-18.5)` |
| WP-21.1 审查 | **B1/B2 阻塞（真产品缺陷）** | ①SPLINE 组码整体错位一位（`70/71/72/73` 应为 flags/degree/knots/ctrlpts），规范解析读出 **0 个控制点**；判据 `group(72)==5` 用**写端错误约定自证**。②局部放大 DXF 边界圆在 `(120,120)` 而弧在 `(121,124)`，端点距圆心 `5.85/9.55 > 半径 4.0`（内存对、导出错位） | 退回重修：B1 按规范重排组码 + 判据改用规范语义；B2 统一坐标系与原点 + 判据改为**读导出文件**；B3 报告 5→2；B4 阶梯剖断言两段分别逐点等于 `Z=15`/`Z=5`（当前变异"两段都 Z=5"竟为绿）；B5 "1e-9" 措辞区分内存/文件精度 | `fixing` |
| WP-22.1 施工 | 授权 | `build.rs` 的 `CPP_SOURCES` 是硬编码数组、无目录扫描，新增 `surfacing_ffi.cpp` 不注册就不会被编译 | **授权恰 3 行**（数组追加一项 + `rustc-check-cfg` + 成功分支 `rustc-cfg`）；前三项内容与顺序不动、`has_surfacing_ffi` 仅在编译成功时置位、Rust 侧全部 `cfg` 守卫并在未置位时返显式 `Err`；REPORT §4 贴 diff 原文 | `granted` |
| WP-18.3 交付 | 授权 | 契约新字段 `persistent_id` 迫使**写域外 6 文件 24 处 literal** 补 `None`（`brep.rs`/`codegen.rs`/`dfm.rs`/`fea_lite.rs`/`headless_vlm.rs`/`golden_cad_benchmarks.rs`） | **追认授权**（同 `WP-D1 e51515c1` 先例）：抽检为纯 `+ persistent_id: None,`；条件＝新增行只此一句、删除行 0、无顺手逻辑改动；审查逐处核 | `granted` |
| WP-18.3 交付 | **OPEN-AAG-01** | AAG 曲面面积是弦近似 **+4.954 %**（平面面精确） | 立跟踪项：断言注释与日志已披露；要求 REPORT §5 写明"下游若吃面积须先开包做 uv 三角化" | `open (未排期)` |
| WP-18.3 交付 | **OPEN-CAVITY-01（前提被审查推翻）** | 原称「解析后端孔壁 `false`、OCCT `true`」。审查在同一公开路径实测 `face 7 kind Cylinder r=10 area 3138.363829 → cavity **true**`，两侧一致；其依据句「全仓唯一写 `true` 的是 `flip()`」亦被 `brep.rs:2702`（BooleanSubtract 置 true）与 `healing.rs:780` 推翻。报告在「实测」列填了代码阅读结论 | **撤回**：要求实现方重跑两侧实测；要么给出真正分歧的情形作新依据，要么**关闭该项**。不得保留基于错误前提的跟踪项 | `fixing` |
| WP-21.1 交付 | 裁决 | 五种新画法（阶梯剖/局部放大/半剖/装配交替剖面线/中心线+螺纹线）仅内核 API + 独立 DXF 导出，未接 `DrawingSpec`/CLI（`app`/`mcp` 持完整字面量，加字段会打断） | **不授权扩权，路由 WP-21.3**（它本就负责 `routes/drawing`/`cli/delivery`/`ui drawing`）；要求本包只补交接说明：五个 API 签名、当前调用路径、`DrawingSpec` 需增字段、接入后的机器判据。状态如实标"库级可用 / 产品未接线" | `routed (WP-21.3)` |
| WP-20.3 审查 | **F1 必修** | `rewrite_param_value("2.0in", max=100mm, 100.0)` 写出 `3.937008in` = 100.0000032 mm，**超出已声明上界**，产出"可解析但不可求值"的模块 | 写回值必须保证落在 `[min,max]` 内（向安全侧取整）+ 返回前自求值，不可求值返 `Err`；补用例 | `fixing` |
| WP-20.3 审查 | **F3 必修** | `import` 实际**静默丢弃** `features`/`sketches` 且无 error，但 REPORT §5 写成"显式拒绝" | 二选一：对无法携带的声明类型显式 `Err` 并点名类别（推荐），或真的带过来；REPORT 按实际行为重写 | `fixing` |
| WP-20.3 审查 | **F2/F4 必修** | §2 引文 `431→356/75` 与 `measurements.log` 的 `427→342/85`、夹具 `594B` 三处不符；`acceptance.log` 陈旧且生产者 `tests/wp203_measure.rs` 未提交 | 以最新复跑为准统一；提交测量用例并刷新日志 | `fixing` |
| WP-20.3 交付 | 裁决 | `if/for` 只接受编译期常量，读 `@param` 显式拒绝（真参数化控制流需逐语句执行 + 改 `app`/`mcp` 的 features 读取面） | **维持拒绝**，判为诚实拒绝（解析期定分支会固化第一个参数值）。立 **`OPEN-DSL-01`**；要求 REPORT §5.1 写清拒绝原文、点名是哪个 `@param`、以及真做需要的改造 | `open (未排期)` |
| WP-20.3 交付 | **发现** | 既有重写器三条**真实算术谎言**：`2.0in→25.4mm` 实得 `129032`（应 `5080`，差 25.4×）；`in` 参数编辑实得 `19999.96`；裸 `param` 的 `500mm` 被静默夹成 `170mm` | 已随 WP 修复；审查将回 `8cbc5bb` 复现基线以验证 | `in_review` |
| WP-18.2 审查 | **P1 必修** | `aether-contracts/src/lib.rs:889` 公开契约文档仍写 "up to 1.2 %"，实测 8.74%，且未提 `OPEN-TESS-01` | 改成实测范围（12×R1 1.20 % / 12×R2 8.74 %）+ 缺陷性质 + "20 % 是临时失效护栏非精度承诺" | `follow-up running` |
| WP-18.2 审查 | **P4 必修** | `min_distance` 对**斜交平面**仍报 `exact + 0 误差` 且无用例覆盖（静默错误形态） | 补斜交平面用例 + 独立解析对照；不精确就把 `exact` 标记改掉，算不了就显式拒绝 | `follow-up running` |
| WP-18.2 发现 | **OPEN-TESS-01** | `exact_tessellator` 对被裁剪球面（三圆角交汇 corner blend）三角化失真：12×R1 **1.2005 %**、12×R2 **8.7408 %**（单边 R2 为 0） | 已立独立跟踪项：绊线用例断言缺陷存在（`>1e-3` / `>1e-2`）+ 两体积均公开 + 20 % 标临时护栏；**待单开工作包修 tessellator 后收回 `1e-6`** | `open`（待新 WP） |
| WP-18.2 审查 | 采纳 | 我派单 §5.2 的 D2b 分层写错：改坏 `extract_drafting_brep` 不会让 drawing/hlr 红（它们消费 `drafting_solid`）；D2a 才会 | 采纳审查更正，已记 | `closed` |
| WP-20.2 审查 | 豁免 | `crates/aether-lang/src/lib.rs:6` 的 `pub mod sketch;` 落在 PLAN_V3 写域清单之外 | **追认豁免**：新建 `sketch.rs` 必须在模块树注册否则不可达，属机械必需，代理已主动披露；仅此一行，无其它越界 | `closed` |
| WP-20.2 审查 | 收口 | ①`fixed=7` 第 7 条无回归用例；②drafted 多边形锥台只断言 `volume>0`+`watertight`（形状错也满足）；③§6/§1/§4.1 三处索引与措辞不自洽 | ①补未知语句 `Err`+建议列表用例；②补锥台**解析式**对照 `rel≤1e-9`；③订正文字 | `follow-up running` |
| WP-18.2 施工 | 裁决 | 第三处冲突测试 `wp_w10_cli_selection.rs::face_pair_measurement_is_refused_instead_of_approximated`（断言 `measure --faces` 必被拒）+ `docs/CLI.md` 旧口径 | **授权两处**：①该函数改为三条并存（空工作区诚实 exit 3 / 有几何+合法面对 exit 0 且值精确 / 非法面对仍显式拒绝）——缺第 3 条即退化为假绿；②docs 只许"文档追二进制"，禁为过 doc-gate 而缩短产品 usage；③要求一次性扫完全仓同类期望值并列表上报，禁止逐条往返 | `in progress` |
| WP-18.2 施工 | 裁决 | 两条既有测试（`wp_k5_default_occt.rs`、`occt_mcp_smoke.rs`）断言的正是本 WP 要消除的 M17 割裂（igs/hlr_svg/section_cut = 501） | **授权窄改**：仅这两个函数体；只翻真正解禁的通道（其余 `501` 必须原样保留）；新断言必须更强（IGES 实体可回读 / SVG 含真圆角弧 / 截面几何非空 / 距对得上解析式），禁 `!=501`/`is_ok()`/`#[ignore]`；REPORT §4 逐条贴 diff 原文 | `in progress` |
| WP-18.4 审查 | P1 | `REPORT.md:105` 把 504 与 422 写反（实测该路径为 422，0.42~0.45 ms） | 按实测全文订正 504/422 语义 | `follow-up running` |
| WP-18.4 审查 | P2 | 504 分支无确定性用例（现场手工可用，提交用例 3/3 都是 422） | 补"无布尔检查点 + 1 ns 预算 → 504 且部分结果标注为部分"用例 | `follow-up running` |
| WP-18.4 审查 | P3 | panic 根因归因过强：真根因是 `shell_signed_distance` 符号双重取负（`healing.rs:861`），`from_vec` 守卫是纵深防御（R2a/R2b 单撤仍绿、R2d 有牙） | 改正 REPORT §4 归因，守护一条不删 | `follow-up running` |
| WP-18.1 增量复审 | **P1 阻塞** | REPORT §5 #8 声称"法向有但曲率未定义"分支**不可达**，复审用实测证伪：同一锥面 `v ∈ (v_max−2.24e-7, v_max)` 返回 `Ok` + 四曲率全 `NaN` + `G1`，带宽约 9 个数量级；真门槛是 `\|D1\|² > theLinTol²`（`1e-7`，`analysis_ffi.cpp:488`），不是其援引的脐点推导（差 14 个数量级）；`\|D1u×D1v\|=4.47e-10` 时法向仍定义 | 补 `v=v_max−1e-9 → 四条 NaN + G1` 证人；改判 `resolved`；doc 写死 `NaN` 语义（法向有/曲率无），`Err` 只表示法向未定义 | `follow-up running` |
| WP-18.1 审查 | 记录 | 我（Lead）的任务书把"撤 `ensure_shell_removed_material` → 超厚用例红"写错了；实为**重抽壳**用例红（R4），超厚由 `has_cavities→Err`+删 `apply_holed_shell` 钉住（R3） | 已要求写进 REPORT §5，防后续代理照错映射验收 | `done` |
