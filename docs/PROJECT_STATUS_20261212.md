# AETHER-CAD 项目工作总结（2026-12-12）

> 依据：仓库内计划文档（`AETHER_CAD_EXECUTION_PLAN.md`、`NEXT_ROUND_PLAN_V3.md`、`PHASE16_REPORT.md`、
> `PHASE17_HANDOVER.md`、`FSEC_BATTERY_PLAN_R2.md`、`CLI_PLAN.md`、`CAPABILITY_SCOPE.md`）+ 今天的实测
> （`cargo test --workspace`、`audit_spec_cad --strict`、CLI 冒烟、Gate-S 冻结报告）。
> 本文只写**能指着证据说话**的部分；做不到的逐条写在 §3。

---

## 1. 一句话结论

AETHER-CAD 现在是一个**能对一个真实零件族（棱柱/回转/带孔/带圆角/带螺纹齿轮）做完"建模 → 自校验 → 多格式交付 → 实机审图"全链路**的工程内核 + AI 原生工作台，并且**五条工作线（内核、装配、GUI、FSEC 电池包、CLI）全部收口**。
它**不是**通用 CAD 替代品：NURBS 自由曲面造型、装配约束求解、制图标准库、安装分发这四块仍是缺口。
成熟度按维度打 **3.5 / 5**：工程可信度与交付能力高，产品化与生态低（详见 §4）。

---

## 2. 计划 → 完成情况

| 计划 | 原本要做什么 | 状态 | 关键证据 |
|---|---|---|---|
| **Phase 15 / 15A**：装配与交付闭环 | 装配入口、STEP/DXF/图纸、自校验 | ✅ 完成 | `PHASE15_HANDOVER.md`、`PHASE15A_REPORT.md` |
| **Phase 16**：工业化收口（46 个 WP） | 档 1 必须项 + 档 2/3 全量入册；Gate-S 诚实性仪器 | ✅ 完成 | 46/46 WP 均有 REPORT + 独立 REVIEW；`PHASE16_REPORT.md`：产品默认 **S 类 lie = 0**（硬门 PASS）、`fixed_ratio 0.749`、`resolved_ratio 0.828`、303 条用例；总体 lie 34 条（产品默认 15 条非 S）逐条映射 register |
| **Phase 17 + W9**：GUI 重做 | macOS 设计语言、工业 CAD 布局、真实交互审计 | ✅ 完成 | `GUI_OVERHAUL_REPORT.md`；UI **551 tests**；`dist` 与 `prebuilt.integrity.sha256` 绑定；桌面壳 `apps/desktop-shell/aether-workbench.bat`（单 exe + 无头浏览器窗口） |
| **FSEC 128S1P 电池包（R1 → R4.2）** | 从"能导 STEP"做到"能交付审图" | ✅ **L0–L4 全 PASS** | `FSEC_BATTERY_HANDOVER.md`：`audit --strict` **P0=0 / P1=0 / P2=0**；861 实例 / 63 master / **exact 63**（faceted 0）；整包 71.20 kg(BOM) vs 71.34 kg(几何)；统一 STEP 5.59 MB；**26 张 3064×1804 CATIA 实机图逐张审图**（`L4_REVIEW.md`） |
| **W10 CLI-first** | 不启浏览器、不让 AI 算像素就能做完整闭环 | ✅ 完成 | 22 条命令、`docs/CLI.md`；C1–C8 全绿；T1–T10 **10/10 PASS**；冷启动 `health` 中位 **18.2 ms**；`script` 1 进程 vs 18 进程 **1.77×** |
| 本轮补的内核缺口 | `rollback` 只能移游标、`interference` 无产品通道 | ✅ 完成 | `aether_rollback_to_feature` 真截断时间线（回滚到 0 体积 **4000.0 mm³**）；新增 `aether_check_interference`（两体重叠 1 pair / 4000 mm³；分离 80.0 mm）；工具数 29 → **30** |

**今天新落的四件事**（本轮之前的会话内完成）：
1. STEP `FILE_NAME` 时间戳从写死改为**真实导出时刻** → 审计 `P2 71 → 0`；
2. 工作区瘦身 `target/` **539.9 GB → 56.7 GB**（清掉 261 个历史 `CARGO_TARGET_DIR`，G: 可用 167 GB → 630 GB）；
3. L4 审图从"点按钮"变成**几何派生产物**（无盖总装 + 3 剖切 + 3 个 80 mm 试样），并写成机器判据；
4. CLI 的 `rollback`/`interference` 从"显式拒绝"变成**真命令**，parity 从 12 提到 **14 covered / 39 n_a / 37 deferred**。

---

## 3. 实测台账（今天）

| 指标 | 数值 |
|---|---|
| 代码规模 | **12 crates**、Rust **≈166k 行**；前端 TS/TSX **≈53k 行**；**728 commits** |
| 测试 | `cargo test --workspace` **926 passed / 0 failed**（单线程口径）；UI `vitest` **551**；W10 专项 **79**；MCP 内核通道 **11** |
| 机器门禁 | `fmt CLEAN`、`clippy --workspace --all-targets -D warnings` **CLEAN**、`audit --strict` **exit 0（P0=P1=P2=0）** |
| 能力面 | CLI **22 命令**；MCP **30 工具**；导出通道 **10 种**（stp/step/igs/iges/dxf/hlr_dxf/hlr_svg/stl/drawing_dxf/drawing_svg） |
| 诚实性 | Gate-S 303 用例：产品默认 **S 类 lie = 0**；解析路径 S 残余 **2**（逐条披露）；总体 lie 34（15 条产品默认非 S）全部进 register |
| 交付物 | FSEC 包：统一 STEP 5.59 MB + 10 SVG + 10 DXF + 3 剖面；L4 派生 STEP 7 个；26 张实机审图 |

---

## 4. 边界在哪里（四层，按"能不能承诺"排序）

### 4.1 能力边界（几何/工程）
- **能做**：参数化棱柱/回转件、孔/槽/凸台、圆角/倒角/抽壳、布尔（并/减/交/多体）、标准件库、钣金**单直折弯**、渐开线齿轮/螺旋扫掠/真螺旋牙、NURBS 控制网**输入**、装配入口子集（mate/BOM/干涉/DOF/机构）、STEP/DXF/IGES/STL、HLR 三视图 + 剖面 + 尺寸公差、质量/惯量/质心、DFM、公差/PMI/GD&T、TNP 持久 ID。
- **不做**（写进 `CAPABILITY_SCOPE.md`，不是"以后再说"）：大装配、Class-A 自由曲面（SSI/通用修剪/偏置）、接触/塑性/屈曲/模态/动力 FEA、CAM/PLM、完整 GB/ISO 制图标准库、CATIA 原生参数化历史树与 `PUB_AXIS` 约束、SE3D/3DXML、Fluent 共节点体网格、沿面爬电测地线、40 份 PDF 件卡。
- **口径陷阱**：`not_covered` 里的项**不得**用"STEP 里有这个东西"来冒充具备。
- 本轮仍如实标注：`model.*` 23 条 UI 算子模板、`edit.deleteFeature`、`inspect.material`（只支持密度）、`view.section.*`、`deliver.*`（跨代理验收口径）——parity 里记 `deferred`。

### 4.2 工程边界（可信度）
- Gate-S 全量 **34 条 lie** 仍存在（产品默认 15 条非 S + 解析 19 条），它们**不是**"已修好"，是"已披露并映射到 register"；`fixed_ratio 0.749` 意味着**仍有约 1/4 的被审行为没真修**。
- 解析（analytic）路径还有 **2 条 S 类残余**（圆角折面近似）——产品默认走 OCCT 不受影响，但库消费者会踩到。
- 性能：同轴多孔与长特征链达标，**圆盘多孔族仍超目标**（失败用例保留在 WP-K11 报告）。
- 估计器：圆角最大安全半径是 bbox/跨度**代理**，不是严格 rolling-ball 证明；轴承按包络件交付。

### 4.3 交付边界（产品形态）
- 交付形态 = **单 exe + `.bat` 启动器**：没有安装器、没有代码签名、没有自动更新、没有崩溃上报。
- **端口 7878 是硬编码在 UI bundle 里的**（Vite 构建期注入）；换端口 UI 能开但调不到内核——这条已写进文档与启动器报错。
- 只有 Windows 产品包；Linux 只在 WSL 上验证过**构建与测试**（`WP-I4` 日志），没有产品交付件。
- **CI 从未在 GitHub 上跑过**（仓库没有 remote）：`.github/workflows/ci.yml` 的状态是 **UNVERIFIED**，所有"绿"都来自本地/WSL 复现。

### 4.4 组织/流程边界
- 单人 + 代理协作；证据体量已经很大（`docs/evidence/` 数百 MB 级），维护成本是真实成本。
- **文档数字会漂移**：`CAPABILITY_SCOPE.md` 的自动块仍写"默认 819 / OCCT 471"（W8 时代快照），今天实际 **926**；`python tools/docs_gate/check.py` 仍是 **PASS**，因为它只校验"块内数字 ↔ `docs/evidence/docs_gate/test_counts.json` 一致"，而那份 JSON 本身没随波次更新——**门禁绿 ≠ 数字新**。
- L4 这类"实机审图"仍依赖人工读图（CATIA 截图），没有自动视觉判据。

---

## 5. 成熟度评分（1–5，附判据）

| 维度 | 分 | 判据 |
|---|---|---|
| 几何内核 | **4** | 解析路径可到闭式解级；OCCT 真 B-Rep 圆角/抽壳/布尔/齿轮/螺纹；扣分在 NURBS **造型**、全局容差体系、曲面修复 |
| 装配 | **3** | 有 mate/BOM/干涉/DOF/机构与 BVH 0 硬干涉；没有约束求解器级的装配产品化，大装配未验证 |
| 交付与可校验性 | **5** | STEP/DXF/IGES/STL/图纸/统一总装 + `audit_spec_cad` + Gate-S + 五维物理核验 + L4 派生审图 —— **这是全项目最强的一块**，同行少见的诚实性仪器 |
| 产品化 / UX | **3** | GUI 完整（551 测试）+ CLI 完整（22 命令）+ 离线单 exe；缺安装器/签名/更新/遥测/多语言发布流程 |
| 工程可信度 | **4** | 诚实性硬门（S 类 lie=0）、每条结论带可复现命令与数字、回归基线"锁结构不锁字节"；扣分在 CI 未验证、性能个别翻车、文档漂移 |
| 生态 / 协作 | **2** | 无 remote、无 issue/PR 流程、无包管理发布、无外部用户反馈闭环 |
| **综合** | **3.5 / 5** | 工程内核成熟、产品与生态不成熟 |

---

## 6. 所以：是不是一个足够成熟的产品？

**分场景回答，不含糊：**

- **可以拿来干活**（推荐场景）：给车队/小团队做**具体零件与中小装配**，尤其是"形状族明确 + 需要可核验交付（STEP + 图纸 + 审计报告）"的场合。FSEC 电池包就是完整样例：861 实例、五维物理核验、L4 实机审图、CLI 可复现。
- **可以当 AI 工作台用**：`aether-app <cmd>` + JSON 信封 + 稳定退出码 + `script` 单进程多命令，AI 不需要截图或算像素就能完成"建模 → 检查 → 导出 → 回读"。
- **不能拿来替代通用 CAD**：自由曲面造型、复杂装配约束、完整制图标准、大装配性能都不在能力内；`Gate-S` 的 34 条 lie 与 2 条解析 S 残余说明**已知缺陷仍然存在**。
- **三条红线**（必须写进任何对外说明）：
  1. 安全关键件不要直接投产，交付前**必须人工核验**；
  2. 不要假设它能做自由曲面/大装配/接触类 FEA；
  3. 不要把"产品默认 S 类 lie = 0"读成"没有已知缺陷"——它只表示**没有静默撒谎的成功**。

**判定**：**工程上成熟、产品上不成熟**。它更接近"一台校准过的专用机床"，而不是"一台通用加工中心"。

---

## 7. 若要继续投入，按 ROI 排序

| # | 事项 | 为什么值得 | 成本 |
|---|---|---|---|
| 1 | ~~**CI 真跑起来**~~ ✅ **已完成（2026-12-12）** | `GLFzr/aether-cad` 公开仓库 + 五个 job 的 CI；首个 hosted 全绿 [run 48981545191](https://github.com/GLFzr/aether-cad/actions/runs/48981545191)，随后两次推送连续绿。Linux 侧按平台门只证明构建/链接（NURBS 桥是 MSVC-only） | 已完成 |
| 2 | ~~**安装器 + 版本号 + 签名**~~ ✅ **已完成**：`tools/package/make_release.ps1` 产出便携 zip（23.8 MB）+ `SHA256SUMS.txt`，`install.ps1` / `uninstall.ps1` 做用户级安装（含开始菜单、可选 PATH、定向卸载），签名通道 `-SignPfx` 已接；**v0.1.0 归档仍未签名**（无证书），文档如实标注 | 剩签名证书 |
| 3 | ~~**文档数字自动化**~~ ✅ **已完成**：`tools/docs_gate/update_test_counts.py` 台账写入/校验 + `tools/fsec_gate.sh` 与 CI 的 docs gate 步骤（平台感知，跨平台只提示不误红） | 已完成 |
| 4 | **性能：圆盘多孔族** | 唯一公开承认未达标的性能场景 | 中 |
| 5 | **NURBS 造型 / 制图标注库 / Fluent 网格** | 决定它能否跨出"棱柱+回转"零件族 | 大（人月级） |
| 6 | TUI（W10.6） | 可选、非关键路径；CLI 已覆盖 AI 主路径 | 中 |

---

## 8. 结语（给下一个接手的人）

这个项目真正的资产不是"能画零件"，而是**一整套把"我以为做完了"变成"机器判定做完了"的机制**：契约冻结、Gate-S 负向对照、五级门禁、零宽松断言、证据归档、`not_covered` 台账。
接手时最容易犯的错，是把某一级的绿灯当成上一级（例如把 `P0=0` 当成工程安全、把 `S 类 lie=0` 当成没有缺陷）——这一点在 `FSEC_BATTERY_PLAN_R2.md` 与 `PHASE16_REPORT.md` 里都被踩过并写进了教训。
