# Phase 16 全量工作总结

> 依据：`docs/NEXT_ROUND_PLAN_V3.md`（46 个工作包）、`docs/PHASE16_HANDOVER.md`（§6.3 六条终点判据）、`docs/evidence/plan_audit/{register.json,GATE_S_SPEC.md}`。
> 执行方式：Lead（本代理）只做派单 / 合并 / 跑门禁 / 写结论；每个 WP 由一个实现代理完成、由**另一个无记忆代理**独立审查签字。
> 最终仓库状态：master **`55d4e6d`**、tracked 工作树干净、冻结 tag **`gate-s/baseline-v4`**；终验结论见 `docs/PHASE16_REPORT.md`。

---

## 1. 一句话结论

**46 个工作包全部交付并通过独立审查；三分构建门禁 `ALL_GATES=1`；Gate-S 在真实覆盖下实测产品默认构建 S 类 lie = 0（硬门 PASS），解析模式残余 2 条逐条披露；能力声明重写为实测口径，21 项未覆盖项如实列出。**

## 2. 终点判据（HANDOVER §6.3）对照

| # | 判据 | 结果 | 关键证据 |
|---|---|---|---|
| 1 | 46 WP 均有 `REPORT.md` + `REVIEW.md` 且审查可信 | ✅ 46/46（26 可信 / 19 有条件可信且条件已满足 / WP-X1 PASS） | `docs/evidence/waves/WP*/{REPORT,REVIEW}.md`；矩阵见 `PHASE16_REPORT.md` §3 |
| 2 | 档 1 判据全绿且 S 类 `lie_count==0` | ✅ 产品默认 S-lie = 0（硬门 PASS）；解析残余 2 条披露 | `docs/evidence/gate_s/report_final.json` |
| 3 | 档 2/档 3 全部执行或带证据不可行 | ✅ 全部执行；21 项 not_covered 带证据 + 替代方案 | `PHASE16_REPORT.md` §5 |
| 4 | `CAPABILITY_SCOPE.md` 解禁台账每条有状态 | ✅ 6 已解禁（带限定）/ 1 进行中 / 1 未解禁 | `docs/CAPABILITY_SCOPE.md` §2 |
| 5 | `report_final.json` 四数与报告叙述一致 | ✅ 机器化检查 PASS（无手抄） | `tools/docs_gate/check_final_consistency.py` |
| 6 | 默认 + OCCT + 新增测试全绿，既有 178 测试名一个不少 | ✅ W8 `ALL_GATES=1`，台账 178/63/188 零缺失 | `docs/evidence/waves/W8/gates.summary` |

## 3. 执行方式（多智能体纪律）

- **派单**：一个 WP 一个实现代理；重活（>1 天量级）拆成"实现代理 + 无记忆审查代理"，审查代理只写 `REVIEW.md`，不许改产品代码。
- **审查结论四档**：可信 / 有条件可信（必须列【必修】+【建议】）/ 不可信 / PASS（收尾包）。**有条件可信的条件必须在 master 实测满足后由审查代理复审转签**，本轮共复审 12 个 WP（S8/K8/K9/I2/I9/K6/I8/SLIE/X1/X2 等）。
- **证据四件套**：每个 WP 必须交 ①REPORT.md（五段：目标范围 / 实现 / 证据 / fixed-resolved-not_covered / 结论）②proven_red（实现前真红的命令与原文）③Gate-S 用例草案 + `case_change_record` ④raw 日志。
- **Lead 门禁**：每次合并后 `bash tools/lead_gate/gates.sh <wave>`；红则先分诊（集成问题 / 产品缺陷 / 断言问题），不修断言不放宽。
- **决策留痕**：47 条 Lead 决策（D-001…D-047）记录在 `docs/evidence/waves/LEAD_DECISIONS.md`；合并台账 `LEAD_LEDGER.md`。
- **反作弊**：冻结语料只增不删；每处用例改动有 `case_change_records`（原断言 / 新断言 / 依据 / 批准人）；lie 不许改判。

## 4. 完成情况统计（全量）

### 4.1 交付规模

| 指标 | 数值 |
|---|---|
| 计划工作包 | **46 个**（WP0.1–0.4、WP-S1–S13、WP-K1–K11、WP-D1–D6、WP-I1–I10、WP-X1/X2）+ 1 个收口返工包 WP-SLIE |
| WP REPORT / REVIEW | **46 / 46**（另有 WP-SLIE REVIEW） |
| 提交数（自基线 `0f8e5cc`） | **549**，其中 merge commit **177** |
| 契约版本 | v3.0 → **v3.9**（v3.1–v3.9 全部为"只增不改"附录：v3.7 D20 容差体系 / v3.8 D21 多体聚合 / v3.9 D22 齿轮螺旋螺纹） |
| 测试数（`--list`） | 基线 241 / 188 → **默认 819 / OCCT 471 / analytic 644** |
| 测试名台账 | W0 的 241+188 全部保留：**178**（=241−63 个 OCCT crate 测试名）在 analytic、63 在默认、188 在默认，全部零缺失 |
| 证据体量 | `docs/evidence/waves/**` **1113 文件 / 22.0 MB**；`docs/evidence/gate_s/**` **81 文件 / 3.2 MB** |
| 门禁运行次数 | **13 次**（W0、W1、W2、W2b、W3、W4、W4b、W6、W6b、W6c、W6d、W7、W8），最终 **W8 `ALL_GATES=1`** |
| Lead 决策 / 基线变更记录 | **47 条** / **39 条**（`docs/evidence/baseline_changes/ledger.jsonl`） |

### 4.2 审查结论分布（46 WP）

- **可信 26**：WP0.1/0.3、S1/S4/S7/S8/S10/S11/S12、K1/K2/K4/K6/K8/K9/K11、D2/D3/D4/D6、I2/I5/I8/I9/I10、X2
- **有条件可信且条件已满足 19**：WP0.2/0.4、S2/S3/S5/S6/S9/S13、K3/K5/K7/K10、D1/D5、I1/I3/I4/I6/I7
- **PASS 1**：WP-X1（Gate-S 收口包）

### 4.3 Gate-S 诚实性测量沿革

| 版本 | 用例/结果 | 被测源码 | pass | refused | lie | S 类 lie | 说明 |
|---|---|---|---|---|---|---|---|
| v1（修复前） | 138 | `0f8e5cc` | 49 | 4 | 78 | 48 | 仪器被审查抓出删用例/断言不全，返工 |
| v2 | 141 | `78b17e3` | 67 | 2 | 60 | 30 | M 类 refused 单列，`fixed_ratio` 分档 |
| v3 | 157 | `df80327` | 114 | 8 | 25 | 9 | 按构建拆分；**产品默认只覆盖 7/63 register（隐藏假象）** |
| **final** | **303 results**（181 用例 × 构建展开） | `a881a35` | 227 | 24 | 34 | **2**（全在解析） | **产品默认 family：138/15/15/8，S-lie = 0 → 硬门 PASS**；解析 89/9/19/10，S 残余 2 条披露 |

- `fixed_ratio 0.749175`、`fixed_ratio_strict 0.534653`、`resolved_ratio 0.828383`（均写入报告）。
- register 覆盖：产品默认 **60/63**、解析 56/63、**union 63/63**；缺 D02/D03/M23 已披露（构造性不可观测）。
- 负向对照台账：**157 条 / 59 register**（146 旧构建实测 + 10 preserved 二进制现跑 + 1 历史复放），另含 7 条"S-lie 修复后 lie→pass"验证；4 个 gaps（M08/M17/M25/R04）逐条给理由。
- 冻结：`docs/evidence/gate_s/FREEZE_v4.md` + tag **`gate-s/baseline-v4`**（`f6f0d67`，`tools/gate_s` tree 与 HEAD 一致）。

## 5. 分系列成果摘要

### 5.1 WP0.x 契约与仪器（4 个）

- **WP0.1**：契约 v3 + 勘误（D1–D17 语义固化，后续 v3.1–v3.9 全部只增不改）。
- **WP0.2**：**Gate-S 仪器**（13→36 类原子断言、四桶 pass/refused/lie/unknown、fail-closed、反作弊红线），被审查抓出自作弊后返工并重冻结 v2/v3。
- **WP0.3**：STEP schema/AP242 真实写出（vendor cadrum 补丁），两构建往返 1e-16。
- **WP0.4**：能力范围声明 + 8 条解禁台账（四列齐全、WP 编号机器核对）。

### 5.2 WP-S 诚实性修复（13 个，核心价值线）

| WP | 成果（实测） |
|---|---|
| S1 | 失败不再返回 200：状态码/错误语义诚实化 |
| S2 | 表示诚实：`degraded/degraded_reason/accuracy` 进 snapshot；解析 `exact_brep` 缺失时不再冒充 |
| S3 | 布尔后凸性标签：166 条边误标 79 → **0**；fixture 依新语义重采并记录 |
| S4 | 体积不变量资格化（R40 结构证据），撤销"收窄模型降级"放宽 |
| S5 | 拔模角 √2 缺陷修复：1.5°/2.0° 实测误差 ±1.4e-14°、体积相对误差 0 |
| S6 | 参数校验：负/零尺寸、非法 thread 显式拒绝（`M8` 不再给光孔） |
| S7 | 空结果/零间隙/退化几何显式失败；导出器共用同一最小体积阈值（D4.4） |
| S8 | 交付一致性门：snapshot 体积 = STL 散度积分 = STEP 重解析（1e-6；默认容差披露 1.016e-3） |
| S9 | 圆角审计/DFM 诚实：bbox 判据降级为 WARN，改几何证据 + `UNKNOWN_FILLET_UNVERIFIED` |
| S10 | 反编译 lossy 诚实 + 重名参数不再发射 DSL |
| S11 | 多连通体 STEP：2 体 = 2 shell，逐体体积 rel≤1e-9 |
| S12 | STEP schema/元数据（`part_name`、IGES 实体）、两后端一致 |
| S13 | **文档数字门禁**：AUTO 块自动生成 + 7 条勘误落正文 + CI 接入 |

### 5.3 WP-K 内核（11 个）

- **K1** 选择器语义对齐（A10/R05 各半）；**K2** DSL 局部选择（`within_sphere/box`、`normal_parallel`，`top_k` 极端集语义 D-025）。
- **K3** OCCT 生命周期/预算：句柄零增长、请求级 wall-clock 预算 + 部分结果/错误。
- **K4** 圆角可行性预检：逐边估计、超限列边号 + 建议半径；诚实边界=bbox 代理（非 rolling-ball 证明）。
- **K5** **OCCT 默认化**（产品默认 = OCCT）+ 六通道 + 241 测试逐条重基线（`baseline_changes` 39 条记录）。
- **K6** 变换 translate/rotate/scale（契约 v3.2 只增、两后端 + AutoKernel 路由，解析 1e-12 / OCCT 1e-6）。
- **K7** 球/锥/环图元（契约 v3.5，闭式体积）；**K8** **NURBS 控制网**（契约 v3.6；平面片 rel 2e-16、精确有理球 1.3e-13、NURBS 布尔透镜 1.6e-9）。
- **K9** **全局容差体系**（契约 v3.7 D20）：每实体/边容差、传播 `max+1e-9`、容差参与判定（2 mm³ 差）、按容差缝合 + 残差报告。
- **K10** 抽壳解析 B-Rep（带孔不退化；STEP 真实重解析）；**K11** N 元布尔 + 性能（48 孔 80.1s→**0.52s**、29 步 14.1s→**1.35s**、`/api/evaluate` 22.06MB→**495KB**）。

### 5.4 WP-D 交付（6 个）

- **D1** 质量/惯量/密度（box 100×80×50 ρ7850 → 3.14 kg rel 0；世界原点惯量 rel 3.5e-10）。
- **D2** 装配入口子集 + BOM（`part()`/四种 mate）；**D3** 干涉窄相（BVH + 三角形对，最小距离）。
- **D4** 2D 图纸闭环（尺寸源 → 标题栏/DXF/剖视/HLR，尺寸与 3D 一致 1e-6）。
- **D5** STEP 导入 + 第三方基准（OCCT 权威读回；NIST 5 件 vs CATIA V5 max rel **6.22e-7**）。
- **D6** DXF/IGES 导入（外部件轮廓/曲线；坏件 4xx 显式拒绝，不静默）。

### 5.5 WP-I 工业化（10 个）

- **I1** TNP 持久 ID（同基数编辑 100% 存活；失配报错不误绑）；**I2** 公差/GD&T/PMI（参与 DFM、AP242 PMI 实体、实体图闭合 + 读回 0.05 mm）。
- **I3** DOF 求解器/机构/装配树（3 件收敛）；**I4** CI Ubuntu 实跑（WSL2 262/262，平台层 fixture）。
- **I5** 离线交付（UI bundle 嵌入 + sha256 清单，`env -i` 离线验证）。
- **I6** 标准件库 **63 件**（闭式偏差最差 4.012e-15）。
- **I7** 钣金单直折弯（展开长 130.246459731494951 闭式一致 + 展开图 DXF；限定库 API）。
- **I8** **齿轮/螺旋/螺纹真 B-Rep**：标准渐开线齿轮体积 rel **8.8e-7**（带孔 8.4e-7）、螺旋 2.7e-7、螺纹真螺旋牙（体积口径 not_covered）。
- **I9** **B-Rep 网格 FEA**（新 crate `aether-fea`）：悬臂 4 级网格收敛 **3.41e-4**、体积守恒 4.7e-14（库级，无产品通道）。
- **I10** 设计表/多配置（驱动 5 配置）。

### 5.6 WP-X 收口（2 个）+ 返工包

- **X1** Gate-S 全量：修覆盖缺口（产品默认 7/63→60/63）、`also_builds` 仪器扩展、S16 build-semantics 改判（有记录）、负向对照台账、`report_final.json`、`FREEZE_v4`。
- **X2** 能力声明重写 + `PHASE16_REPORT.md` + 机器化判据 5（`gen_final_block.py` / `check_final_consistency.py`）。
- **WP-SLIE**（收口返工）：产品默认 6 条 S 类 lie → 5 条真修（S15/S02 显式拒绝、S11 多体聚合 + degraded，契约 v3.8 D21）+ S16 改判（证据：产品 16/16 凸边全圆角、无截断）。

## 6. 门禁体系与结果

**三种构建语义（D-032）**：

| 构建 | 命令 | 作用 |
|---|---|---|
| 产品默认（shipped，OCCT） | `cargo test --workspace` | 产品能力与 Gate-S 硬门口径 |
| 纯解析（analytic） | `cargo test --workspace --no-default-features`（独立 target） | 库路径/解析内核 |
| OCCT crate 套件 | `-p aether-app -p aether-kernel -p aether-kernel-occt --features occt` | OCCT 后端专项 |

**最终 W8 结果（`docs/evidence/waves/W8/gates.summary`）**：`FMT=0 / CLIPPY_DEFAULT_OCCT=0 / CLIPPY_ANALYTIC=0 / DOCS_GATE=0 / TEST_DEFAULT_OCCT=0 / TEST_ANALYTIC=0 / TEST_OCCT_CRATES=0 / 三条 TESTNAME_MISSING=0 → ALL_GATES=1`。

**历史诚实更正**：W4b/W5 曾长期为红未被注意（`ALL_GATES=0`），已在 D-041 更正；测试名台账口径由"D0 241 全进 analytic"改为可判定口径 **241 = 178（analytic）+ 63（OCCT crate，进产品默认）**（D-040）。

## 7. 关键问题与处置（问题 → 处置 → 结果）

| # | 问题 | 处置 | 结果 |
|---|---|---|---|
| 1 | Gate-S 仪器自作弊（删 3 条 LIE 用例、状态断言不解析、M 类 refused 计 resolved） | 独立审查抓出 → 仪器返工 → 冻结 v2/v3 | lie 从 81（v1）降到 25（v3）、最终产品默认 0 |
| 2 | "产品默认 S-lie=0"是 7/63 覆盖造成的假象 | X1 修覆盖（also_builds 117 条 + per-build coverage），暴露 6 条真实产品 S-lie | 派 WP-SLIE 真修 5 条 + 改判 1 条 → 真实覆盖下归零 |
| 3 | 门禁长期红未发现；台账 241→analytic 口径不可判定 | W6 首跑抓红 → D-040/D-041 更正口径与历史 | W6d/W8 真绿；台账 178/63/188 可判定 |
| 4 | 合并后集成红灯（D6 fixture 被 autocrlf 转 CRLF；OCCT 测试未按 feature 门控） | `.gitattributes -text` 固化字节 + `#![cfg(feature="occt")]` 门控 | W6b/W6c 清零 |
| 5 | analytic clippy dead_code（I8 gear.rs / K9 测试常量） | `#![cfg_attr(not(feature="occt"), allow(dead_code))]` | W8 CLIPPY_ANALYTIC=0 |
| 6 | 产品回归：K11 交付网格缓存复用过期 mesh（loft STL +10.38%） | 复用前校验三角数+散度体积（1e-9），否则重三角化 + 端到端测试 | 四形状两通道一致 rel≤2.4e-9；开网格显式 degraded 披露 |
| 7 | 产品缺陷：I2 AP242 PMI 悬空实体引用（`#336` 不存在、回读 0.0） | id 与 body 一次分配 + 实体图闭合 + 写-读回测试 | 悬空引用 0、GD&T zone 回读 0.05 mm |
| 8 | 审查提出"证据包缺 raw 日志"（gitignore 只否一级） | `.gitignore` 修为 `!docs/evidence/**/*.log`，各 WP 重新入库 | K8/I9/K11/I2 等 raw 全部可复核 |
| 9 | 平台级中断 5 次 + 多代理同时掉线 2 次 | 强制"每小步 commit"，断点续跑 | **零工作丢失**（仅重采过两轮运行日志） |

## 8. 遗留边界（如实，21 项详见 `PHASE16_REPORT.md` §5）

1. 产品默认仍有 **15 条非 S 类 lie**（全部映射既有 open register：A 类 6、M 类 7、D 类 1、R 类 1），属能力缺口/契约限制，不在档 1 硬门内。
2. 解析模式 **2 条 S 残余**（`B-C-fillet-default`、`C-LEAD-1-fillet-default-step`，WP-S2 折面近似），产品默认 PASS。
3. **S1 未解禁**（NURBS 判据已绿，但 Gate-S NURBS 用例因缺仪器断言未安装）；**S8 未解禁**（多特征链 STL ≤0.005% 无实测证据）。
4. 库级能力无产品通道：B-Rep 网格 FEA（D-044）；钣金仅 assembly crate 库 API；缝合无 HTTP/MCP 入口。
5. 螺纹体积口径、变位齿轮体积口径 not_covered；K10 两项残余（局部壁厚不可行仍 Ok、"壳的壳"panic）。
6. M17 OCCT-owned 句柄六通道按契约返回 unsupported；M20 圆盘多孔族超时；M25 轴承为包络件。
7. 解析模式预算（R02/R03）与 M16 装配/机构的产品接线仍为缺口。

**建议下一轮立项**：从 register 的 63 条 open 条目与 PHASE16_REPORT §5 的 21 项逐条立项；优先：①15 条非 S lie 对应的产品诚实性/能力缺口；②S1/S8 的 Gate-S 断言补齐（`snapshot_tolerances`、NURBS 提取/体积断言）；③FEA 产品通道；④K10 残余；⑤把 `check_final_consistency.py` 接入 `gates.sh`。

## 9. 复现与索引

```bash
bash tools/lead_gate/gates.sh W8                    # 三分构建门禁 → ALL_GATES=1
python tools/docs_gate/check.py                      # 文档数字门禁 → PASS
python tools/docs_gate/check_final_consistency.py    # 判据 5 机器检查 → PASS
python tools/gate_s/run.py --full --builds analytic,default \
    --json docs/evidence/gate_s/report_final.json    # Gate-S 全量（~7 分钟）
```

| 内容 | 路径 |
|---|---|
| 收口报告（六条判据 + 46 WP 矩阵） | `docs/PHASE16_REPORT.md` |
| 能力声明与解禁台账 | `docs/CAPABILITY_SCOPE.md`、`README.md` |
| Gate-S 最终报告 / 冻结 / 负向对照 | `docs/evidence/gate_s/{report_final.json,FREEZE_v4.md,negative_controls.json}` |
| 门禁证据（最终） | `docs/evidence/waves/W8/` |
| 各 WP 证据 | `docs/evidence/waves/<WP>/{REPORT.md,REVIEW.md,proven_red.json,raw/}` |
| 决策 / 台账 / 基线变更 | `docs/evidence/waves/{LEAD_DECISIONS.md,LEAD_LEDGER.md}`、`docs/evidence/baseline_changes/ledger.jsonl` |
| 冻结 tag | `gate-s/baseline-v2`、`gate-s/baseline-v3`、`gate-s/baseline-v4` |

## 10. 方法复盘（可复用经验）

1. **"实现者与审查者记忆隔离"是有效防线**：本轮 6 处产品缺陷/回归（S8 交付通道、I2 PMI 引用、K11 缓存、I9/I8/K8 证据缺口）全是审查代理而非实现者发现的。
2. **门禁红先分诊再动手**：W6/W7 的红分别是集成问题（CRLF/feature 门控）与 lint 卫生，盲目改产品会误伤。
3. **覆盖率是诚实性的前提**：D-034 的"0"在 7/63 覆盖下毫无意义；把能力类用例真实跑到产品构建后，才暴露真正的 6 条 S-lie。
4. **数字必须机器化**：手写数字在两处出现过自相矛盾（v3 被测 commit、R04 阈值、语料哈希），最终用 AUTO 块 + 生成器 + 一致性检查器把判据 5 变成可执行断言。
5. **小步 commit 抗中断**：549 次提交、每 WP 多次小提交，使 5 次平台中断零丢失。
