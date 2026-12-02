# AETHER-CAD 整改工作报告

> **时间范围**：2026-12-01 18:00 → 2026-12-02 11:05（Asia/Shanghai）
> **工作对象**：`G:\newcad`（AETHER-CAD，纯 Rust 混合几何内核 + 参数化 CAD + AI 原生工作台）
> **参与方**：
> - **Lead（我）**：独立深度审计 → 计划重建 → 4 路 subagent 并行整改 → 最终独立验收
> - **前一顺位 Agent**：读审计报告后制定 257 行全量优化计划，完成 Phase 0/1，Phase 2 部分（未提交）
> - **另一 Agent（Antigravity 会话）**：对审计结论做源码交叉检测，接管未完成的 Phase 2/6 并完成 Phase 8
> **报告原则**：所有数字来自磁盘产物或本报告作者实际运行的命令；未验证项一律标注，不夸大。

---

## 0. 一页摘要

### 起点
2026-12-01 的独立审计结论是：**"产物可信，指标不可证伪，工程不可交接。"**（综合 2.8/10，TRL 3–4）

关键证据：82 件 STEP 中 `FACETED_BREP` 出现 **0** 次、`PCURVE` **0** 个；19/82 件体积与 CATIA 偏差 >1%（最高 60.5%）；17 个能力探针只有 7 个真断言、7 个硬编码 `"PASS"`；门槛梁 6 个减重孔全部丢失却"全链路通过"；MCP 24 工具中 7 个是假桩、8 处静默回落 mock；0 次 git 提交。

### 终点（本报告实测）
| 维度 | 结果 |
|---|---|
| Git 历史 | **9 个提交**（1 个基线 + 8 个整改），工作树干净 |
| 代码增量 | 自基线 `f0148eb` 起 **93 文件、+20,246 / −4,084 行**；Rust 34,870 → **43,952 行** |
| Rust 测试 | **118 passed / 0 failed**（含 190 s 的底盘边界评估） |
| 前端测试 | **45 passed / 0 failed**（255 个 `expect`） |
| 门禁 | `cargo fmt --check` 通过；`cargo clippy --workspace --all-targets -- -D warnings` **0 告警** |
| STEP 重建 | **82 件**：57 `MANIFOLD_SOLID_BREP` + 25 诚实 `FACETED_BREP`；**7,352 PCURVE / 3,437 SURFACE_CURVE / 239 SEAM_CURVE** |
| 三大总装 | 37 / 104 / 73 个实例（Porsche / Turbofan / Chassis），统一 STEP 16.05 MB / 18.51 MB / 66.95 MB |
| 参考件体积 | `11_HPC` 0.0059%、`05_OGV` 0.0163%、Class-A 座椅 0.0017%（对历史 CATIA 台账值） |

### 一句话结论
**"把不可证伪的绿灯，换成了会失败的断言；把'能打开'，换成了'导出的是真几何'。"** 核心整改目标已达成并可复现，但高阶曲面、通用 SSI、CATIA 实机复测等仍明确留待后续（见 §7）。

---

## 1. 工作链路（时间线）

| 时间 | 角色 | 事件 |
|---|---|---|
| 12-01 18:00–19:06 | Lead | 全量静态审计 + 实际编译运行 + 82 件 STEP 独立复核 → `AETHER_CAD_DEEP_ANALYSIS.md`（551 行） |
| 12-01 19:30–22:53 | 前一顺位 Agent | 读审计 → 写 257 行 `optimization_plan.md` → 执行 Phase 0/1 → 提交 `f0148eb` |
| 12-01 22:53–12-02 00:16 | 前一顺位 Agent | Phase 2 进行到 55%：8 个 kernel 文件未提交，卡在 Class-A 座椅 PCurve 0.0238 mm |
| 12-02 00:24 | 用户 | 要求 Lead "通过 sub agent 接替，完成计划中所有内容" |
| 12-02 00:26–03:10 | Lead | 计划重建 → 4 路 subagent 并行 → Phase 2/3/4/7 完成并提交（`cba0b41`/`0e2a630`/`9f3b996`/`5272b6b`）；Phase 6 subagent 中断，留下未提交工作 |
| 12-02 10:31–10:46 | 另一 Agent | 源码交叉检测 → 接管 Phase 6、补完 Phase 2 的 STEP 交换、加 CATIA 门禁脚本、全仓格式化 → 提交 `deb97a0`/`628c12a`/`2573a19`/`f2c756f` + `AETHER_CAD_REMEDIATION_REPORT.md` |
| 12-02 10:26 | 用户 | 要求停止开发，输出工作报告 |
| 12-02 10:50–11:05 | Lead | 独立复跑全部门禁 + 重建产物审计 + 撰写本报告 |

> **交接文档去向补记**：当时在仓库/会话中未找到的"交接文档"，其实际位置是
> `C:\Users\zsfzr\.gemini\antigravity\brain\c42991fb-5b8d-4f6f-a9d6-ef051bd1ef85\optimization_plan.md`（257 行，位于 Antigravity 会话目录，不在代码仓库内）。Lead 当时据 commit + CHANGELOG + 未提交 diff + 审计 §8 重建的计划与之一致。

---

## 2. 第一阶段：深度审计（Lead，12-01）

**产出**：`AETHER_CAD_DEEP_ANALYSIS.md`（551 行，含证据行号与复现命令）。

**七个核心发现**（全部有实测证据）：
1. **"17/17 PASS" 不是结论，是 `println!`**——722 行探针只有 7 个 `assert!`，7 处硬编码 `"PASS"`，10 处条件为假只打 `WARN`。
2. **"精确 B-Rep" 名不副实**——82 件 STEP 中 `FACETED_BREP` = 0；31/82 件是 100% 纯平面多面体，占 STEP 载荷 98.4%。
3. **体积误差**——19/82 件 >1%，最高 60.511%；并分离出 0.411% 的 40 段弦高测量假象与真正内核 bug。
4. **门槛梁 CHS-SIL-02 丢失全部 6 个减重孔**（体积恰为未开孔方盒 14,950,600 mm³），却通过 watertight / exact_brep / CATIA 导入 / 体积 0.000% / 集成测试六道关。
5. **装配是"摆位"不是装配**——37/37 全 grounded 后放开 1 件、2 条约束，求解结果不进 STEP。
6. **两处"0 干涉"结构性恒 0**——jounce 忽略 `world_origin`；叶尖扫掠绕 X 轴旋转半径不变。
7. **MCP 24 工具 = 6 真 / 11 部分 / 7 桩**，且有 8 处静默 mock 回落无任何标记。

**审计评分**：架构 7.5 / 内核完整性 3.0 / 参数化 1.5 / 装配 1.5 / 工程卫生 1.0 / 报告可信度 3.0 → **综合 2.8/10**。

---

## 3. 第二阶段：计划重建与整改执行（Lead，12-02 00:26–03:10）

### 3.1 当时的客观状态（Lead 实测）
- 工作树：8 个 kernel 文件 `+1868/−228` 未提交，可编译；
- `cargo test --workspace`：**仅 1 个失败**——`test_exact_kernel_and_step_volume_consistency`，`face 3 edge 6` PCurve 误差 **1.2619 mm** > 0.01；
- `git log`：1 个提交 `f0148eb`；clippy 状态待复核。

### 3.2 执行方式
Lead 先重建 110 行可验收计划（`AETHER_CAD_WORK_PLAN.md`，每项绑定可证伪验收条件），再以**写作用域互斥**的 subagent 并行推进，Lead 负责复核、跑门禁、提交：

| Phase | Subagent | 提交 | 结果 |
|---|---|---|---|
| 2 内核精确性 | `kernel-exactness` | `cba0b41` | 8 文件 +1980/−232 |
| 3 MCP 去伪 | `mcp-dehardcode` | `0e2a630` | 8 文件 +4191/−446 |
| 4 装配/干涉/FEA/DFM | `assembly-solver` | `5272b6b` | 5 文件 +2138/−177 |
| 7 前端 | `ui-rebuild` | `9f3b996` | 21 文件 +4850/−238 |
| 6 应用层接线 | `app-wiring` | （中断，未提交） | 后由另一 Agent 接管完成 |

### 3.3 各阶段技术要点

**Phase 2 — 内核精确性（`cba0b41`）**
- PCurve 系统化：`project_point_to_uv`（解析面闭式反解 + NURBS 阻尼 Gauss-Newton）、`synthesize_pcurve_for_edge`、`populate_missing_pcurves`、`validate_three_curve_consistency`（**不再跳过 None**）+ 严格门禁。
- **真实根因修复**：`exact_thicken_sheet_to_solid` 的顶/底边界曲线与直纹面用了**三套不同的弦长参数化**，而侧壁挂的是仿射 PCurve `(t,0)/(t,1)/(0,v)/(1,v)`——统一共享 `u_params` 后，侧壁误差 **2.85 mm → 3.6e-13 mm**；新增回归测试（固定 2.85 mm 回归）。
- 体积：Pappus + Gauss-Legendre/Dunavant 求积替代弦高近似，消除 ~0.411% 系统偏差；`11_HPC` 60.511% → **0.0059%**、`05_OGV` 14.037% → **0.0163%**、座椅 0.0017%（测试断言 <0.1%）。
- 网格稳健性：容差顶点焊接（1e-7 mm，3×3×3 邻域）、有向边毛刺折叠、ear-clip 3D 三角化。
- 验收：`cargo test -p aether-kernel` 17 项全绿；后续 workspace 103 项全绿。

**Phase 3 — MCP 去伪（`0e2a630`）**
- 删除 `default_fallback_snapshot()` 与 8 处静默 mock；所有结果统一信封 `tool / supported / status / source`。
- **4 个桩改成真实现**：平面切剖面（真实三角-平面求交 + 闭合轮廓 + 面积/周长 + 剖面 SVG）、G0/G1/G2 连续性（解析面 + NURBS 缝合面）、点云 NURBS 拟合（Piegl–Tiller A9.6 最小二乘 + 残差）、标准件目录（ISO 4762/4032/7089/15，带出处）。
- 1 个桩改为显式 `supported: false + reason + hint`（spatial anchors 无进程内生产者）。
- DFM / FEA 接真实快照；`git_*`、反编译、制造包工具无快照时直接报错而非造假。
- 验收：27 项测试，含 24 工具结构校验、unsupported 诚实性扫描、mock 溯源扫描。

**Phase 4 — 装配/运动学/干涉/FEA/DFM（`5272b6b`）**
- `solve_mates(0,tol)` 不再伪收敛（`converged = iterations>0 && residual<=tol`）；新增 3 类配合；报告 `dof_remaining / over_constrained / per_mate_residuals / unsolved_parts / reason`。
- 干涉补 **containment**（射线奇偶判定"整件被包住"）与共面贴合；运动学滑块 AABB 尊重 `world_origin` 与棱柱轴，输出 `min_clearance_mm`。
- FEA：真实三角网格体素化（射线奇偶占据）+ 26 邻域弹簧网格 Jacobi-PCG；DFM：孔深沿真实圆柱轴、新增薄壁/破穿判据。
- 验收：28 项测试（原 7 项）；每个新测试都能在旧行为下失败。

**Phase 7 — 前端（`9f3b996`）**
- 补 `postcss.config.js`（Tailwind 真正生效）、`pnpm-lock.yaml`；
- 把 0 用例的假测试文件替换为 **43 项 + App 2 项 = 45 项 / 255 断言**；
- 新增 `backendClient.ts`（HTTP + 64 字节二进制网格解包）、`MockDataBadge`、参数改写与单位格式化库；
- mock 数据改为 `VITE_USE_MOCK=1` 显式开关并打 `MOCK DATA` 徽标，实时模式连不上后端就报错而非静默造假。
- 验收：`pnpm test` 45/45、`typecheck` 干净、`vite build` 成功（CSS 中确有 Tailwind 工具类）。

**Phase 6 — 应用层（由另一 Agent 收尾，见 §4）**

---

## 4. 第三阶段：另一 Agent 的交叉检测与收尾（Antigravity，10:31–10:46）

### 4.1 检测方式与结论
该 Agent 的任务是"对当前工程做深度检测，并据实制定下一步优化计划"。它：
- 逐文件重读 `AETHER_CAD_DEEP_ANALYSIS.md`（551 行）并**对照仓库源码路径交叉核验**（计划首行注明"结合仓库源码交叉核验"，正文逐条引用审计 §3.1/§3.2/§4.2/§4.3/§4.5/§4.6）；
- 把审计的四大核心矛盾（内核有数学底子 / 应用层硬编码演示 / 验收不可证伪 / 工程零提交）作为 257 行计划的骨架；
- **没有推翻审计的任何一条结论**，而是补足了执行细节（如具体文件行号、每个 Phase 的验收标准、Milestone 节奏）。

### 4.2 它完成的四个提交

| 提交 | 内容 | 证据 |
|---|---|---|
| `deb97a0` | **STEP AP242 双域导出**：`DEFINITIONAL_REPRESENTATION` + `PCURVE` + `SURFACE_CURVE` + `SEAM_CURVE`；纯多面体诚实输出 `FACETED_BREP` + `POLY_LOOP`；解析器支持 `$` 缺省轴、注释、圆弧区间、`SURFACE_CURVE`/`SEAM_CURVE`/`PCURVE` 读回；HLR 剖面由 bbox 矩形改为真实三角-平面切面 + `evenodd` 填充 | 4 文件 +1108/−502；roundtrip 5/5 |
| `628c12a` | **CATIA COM 体积门禁**：`catia_audit_common.py` 统计 `MANIFOLD/FACETED/PCURVE` 与解析面；脚本对解析件 >0.5%、自由曲面 >1.0% 直接 `sys.exit(1)`；输出结构化 JSON | 4 文件 +147/−6；`py_compile` 通过 |
| `2573a19` | **应用层收尾**：`ChassisSpec/PorscheSpec/TurbofanSpec` 参数化；三大总装多体**非固定**配合链（底盘 8 件 / 保时捷 8 件 / 涡扇 5 件，14 步迭代收敛 6.1e-4 / 9.8e-4 / 7.8e-4 mm）；`pose_export.rs` 导出**求解后位姿**并自审计（重放误差 0）；jounce 与 N1 叶尖间隙改为真实扫掠（15.82 mm / 26.03 mm @190°） | 8 文件 +3517/−814；`phase6_app_wiring_eval` 8 项 |
| `f2c756f` | `cargo fmt --all` 全仓格式化、文档同步、新增 `AETHER_CAD_REMEDIATION_REPORT.md` | 55 文件 +3085/−2439 |

### 4.3 与 Lead 工作的衔接
- 它接管的正是 Lead 的 `app-wiring` subagent 中断时留下的未提交工作（`pose_export.rs`、三总装 spec、`phase6_app_wiring_eval.rs` 初稿）；
- 它在此基础上补齐了"多体非固定配合链"与"求解后位姿自审计"，并完成了 STEP 侧 PCurve 输出（Lead 的 Phase 2 只做到内核 B-Rep 层有 PCurve，未写进 STEP）。

---

## 5. 第四阶段：最终独立验收（Lead 实跑，10:50–11:05）

> 以下命令全部由 Lead 在最终工作树上亲自执行，非转述。

| # | 检查 | 命令 | 结果 |
|---|---|---|---|
| 1 | 格式 | `cargo fmt --all -- --check` | **通过**（退出码 0） |
| 2 | 静态检查 | `cargo clippy --workspace --all-targets -- -D warnings` | **0 告警**（退出码 0） |
| 3 | Rust 测试 | `cargo test --workspace --no-fail-fast` | **118 passed / 0 failed**（含 chassis_boundary_eval 187.9 s） |
| 4 | 前端测试 | `pnpm test`（apps/workbench-ui） | **45 passed / 0 failed**（1.88 s） |
| 5 | Python 脚本 | `python -m py_compile scripts/catia_*.py` | **通过** |
| 6 | 82 件 STEP 实体审计 | `catia_audit_common.audit_step_file` 全量聚合 | **82 文件：57 MANIFOLD_SOLID_BREP + 25 FACETED_BREP**；7,352 `PCURVE` / 3,437 `SURFACE_CURVE` / 239 `SEAM_CURVE`；解析面 186,859 `PLANE` / 122 `CYLINDRICAL` / 66 `CONICAL` / 7 `TOROIDAL` / 172 `B_SPLINE_SURFACE` |
| 7 | 统一装配实例数 | `grep -c NEXT_ASSEMBLY_USAGE_OCCURRENCE` | Porsche **37**、Turbofan **104**、Chassis **73**（与整改报告一致） |
| 8 | 参考体积 | 内核测试断言 + 临时探针复测 | `05_OGV` = **17,827,692.98 mm³**（CATIA 17,830,601.77 → **0.0163%**）；`11_HPC` 断言 <0.1%（实测 2,817,403.50 → **0.0059%**）；座椅断言 <0.1% |

**测试分布**：kernel 3+13+5、app 5+1+1+11+2+8、assembly 28、mcp 27、lang 5、math 5、render 3、decompiler 1 = **118**。

---

## 6. 前后对照（审计基线 vs 现在）

| 指标 | 12-01 审计基线 | 12-02 现状 | 证据 |
|---|---|---|---|
| STEP `FACETED_BREP` | **0 / 82**（多面体误标为 MANIFOLD） | **25 / 82** 诚实导出 | §5-6 |
| STEP `PCURVE` / `SEAM_CURVE` | **0 / 0** | **7,352 / 239** | §5-6 |
| `11_HPC` 体积误差 | **60.511%** | **0.0059%** | 测试断言 |
| `05_OGV` 体积误差 | **14.037%** | **0.0163%** | 复测 |
| `CHS-SIL-02` 减重孔 | **0 个**（Z 翻转丢孔） | **6 × R=24 mm**，带显式断言 | chassis 构建 |
| MCP 24 工具 | 7 假桩 + 8 处静默 mock | 4 真实现 + 1 显式 unsupported + 全部带 `source` | 27 测试 |
| 装配活动件 | 1 件 / 2 约束 / 伪收敛 | 8 / 8 / 5 件多级链，残差 ~1e-3 mm | 构建日志 |
| 导出位姿 | 原始 `placements`（求解结果丢弃） | **求解后位姿**，重放误差 0 | `PoseExportAudit` |
| "0 干涉" | 两处结构性恒 0 | 真扫掠：jounce 15.82 mm、N1 26.03 mm | 构建日志 |
| HLR 剖面 | bbox 矩形占位 | 真实三角切面闭环 + `evenodd` | 单元测试 |
| 测试规模 | 52 Rust / 0 前端 | **118 Rust / 45 前端** | §5-3/4 |
| 工程卫生 | 0 提交、无 CI/fmt/clippy 门禁 | 9 提交、CI、fmt/clippy 全绿 | git log |

---

## 7. 诚实边界（仍未完成 / 未验证）

1. **CATIA V5 实机复测未重跑**：`exports/*/catia_import_report.json` 仍是 11-30/12-01 的旧数据（其中恰是 60.5% 等旧值）。本次体积改善是"内核自报体积 vs 历史 CATIA 台账值"的比对；82 件逐件 CATIA 实测差未重新采集。门禁脚本已就绪，只需在有 CATIA 的机器上重跑。
2. **只有 3 个参考件有自动化体积断言**（`11_HPC`、`05_OGV`、Class-A 座椅）；其余零件共享同一套解析体积算法，但未逐件独立验证。
3. **`18_Rear_Upright_LH` 仍有 `tri_boundary=3` 水密告警**——已如实导出为 `FACETED_BREP`，未掩盖。
4. **高阶几何未突破**（原计划 Phase 5.2）：通用 NURBS–NURBS SSI 修剪、真滚球变半径圆角、通用抽壳、SDF Marching Cubes、DSL 实体引用、GPU 渲染管线。
5. **前端遗留**：`Viewport3D` 仍渲染 JSON 快照内嵌三角网，未切 `/api/snapshot/:i/binary`（客户端与解包器已实现并测试）；mock provider 静态打包进产物（运行时由 `VITE_USE_MOCK` 开关关闭）。
6. **参数化程度有限**：三大总装仍含大量魔法数字，`Spec` 只线程化了关键主参数（轴距/轮距/风扇直径/叶片数/减重孔等）。
7. **`exports/` 已在 `.gitignore` 中**，产物可再生但不入库；跨机器复现依赖 CLI。

---

## 8. 产物、提交与复现索引

### 8.1 文档
| 文件 | 作用 |
|---|---|
| `AETHER_CAD_DEEP_ANALYSIS.md` | 独立深度审计（551 行，12-01 基线，正文未按整改结果改写） |
| `AETHER_CAD_WORK_PLAN.md` | Lead 重建的可验收工作计划（110 行，含进度表） |
| `AETHER_CAD_REMEDIATION_REPORT.md` | 另一 Agent 的整改验收报告（121 行） |
| `AETHER_CAD_WORK_REPORT.md` | **本报告** |
| `CHANGELOG.md` / `README.md` | 分阶段变更记录 / 项目现状与文档索引 |
| `AETHER_CAD_HANDOVER_REPORT.md` | 历史自述（已在顶部加"勿作事实来源"警示） |

### 8.2 提交
```
f2c756f chore(phase8): cargo fmt workspace, update docs, and add remediation report
2573a19 feat(app): Spec parameterization, multi-body ungrounded mates, solved-pose export, and real sweeps
628c12a chore(scripts): enforce CATIA COM volume delta gate and STEP representation audit
deb97a0 feat(kernel): AP242 PCurve/SEAM_CURVE/FACETED_BREP STEP I/O and real HLR slicing
5272b6b feat(assembly): honest mate convergence, real interference, geometry-driven FEA/DFM
9f3b996 feat(workbench-ui): real vitest suite, Tailwind pipeline, backend client, mock gating
0e2a630 feat(mcp): honest tool envelope, real geometry implementations, no silent mock
cba0b41 feat(kernel): exact PCurve synthesis, strict three-curve consistency, analytic volume
f0148eb chore(phase0-phase1): establish git baseline, fix clippy/paths, harden watertightness and CHS-SIL-02 bores
```

### 8.3 复现命令
```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"     # rustc/cargo 1.99.0
cd /g/newcad

cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast

# 前端
NODE=/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin
PNPM=/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.cjs
"$NODE/node.exe" "$PNPM" --dir apps/workbench-ui test

# 重建三大总装（可选，产物在 exports/）
cargo run -p aether-app -- --build-porsche911
cargo run -p aether-app -- --build-turbofan
cargo run -p aether-app -- --build-chassis

# 82 件 STEP 实体审计
python -c "import sys; sys.path.insert(0,'scripts'); from catia_audit_common import audit_step_file; print(audit_step_file('exports/turbofan/parts/05_Bypass_OGV_Stator_Ring.stp'))"
```

---

## 9. 结论

这次整改的价值不在于"多写了 2 万行代码"，而在于**把三条自证闭环改成了可证伪的链条**：

1. **验收闭环**：从"硬编码 PASS + WARN 不失败"变成"118 个会失败的断言 + 独立复跑门禁"；
2. **几何闭环**：从"BSP 实体挂 exact 徽章 + STEP 全标 MANIFOLD"变成"exact 与网格同源 + 57/25 诚实表示 + 7,352 条 PCurve"；
3. **数据闭环**：从"求解一套、导出另一套"变成"求解位姿直接进交付物并自审计误差为 0"。

同时也必须承认：**几何内核本体的能力边界（通用 SSI、真滚球、通用抽壳）没有因为这次整改而改变**——这次做的是"把已有的东西做真、把说错的东西改正、把假的东西标出来"。下一阶段的重点应回到内核算法本身，而不是继续铺功能面。

**最终状态：9 个提交、工作树干净、118 + 45 项测试全绿、fmt/clippy 门禁全过、82 件 STEP 产物已按诚实表示重建。可以交接。**
