# FSEC 128S1P 电池箱 · 交接文档 R4（2026-12-11 最终态）

> **状态**：**L0 / L1 / L2 / L3 全部 PASS；L4 部分达成**（7 视角已抓取但 CATIA 窗口受限、隐盖剖切需交互式工具）。
> **一句话**：`audit --strict` **P0=0、P1=0**；五维物理核验（防悬空 / 电气拓扑 / 风道密封 / 电气间隙）**全部 passed**；工程 P0-1…P0-7 全部处理完毕；余下唯一未覆盖项是 **CATIA 7 视角+隐盖剖切的实机出图**（工具限制，非模型缺陷）。
>
> **Git**：`ab1a5c8`（L2 达成）+ 本次文档改动；回滚点依次为 `fa01f8f`(R2) → `cd5ab62`(L3) → `ab1a5c8`(L2)
> **权威契约**：`docs/spec_contract.json`（含 DEC-01…DEC-05）
> **计划/完成逻辑**：`docs/FSEC_BATTERY_PLAN_R2.md`｜**工作日志**：`docs/FSEC_BATTERY_WORKLOG_20261209_R2.md`
> **证据**：`docs/evidence/fsec_battery_verify_20261209/`

---

## 一、五级门禁最终判定

| 级别 | 判据 | 判定 | 关键实测 |
|---|---|---|---|
| **L0** 机器门禁 | `audit --strict` 退出码 0（P0=0） | ✅ **PASS** | exit 0；**P0=0 / P1=0 / P2=0**（P2 于 2026-12-12 清零，见 §十） |
| **L1** 构建健康 | fmt / clippy / tests 全绿 | ✅ **PASS** | `fmt CLEAN`、`clippy -D warnings CLEAN`、**831 tests passed / 0 failed**、`tools/fsec_gate.sh --full` exit 0 |
| **L2** 结构可信 | **P1 = 0** | ✅ **PASS** | 见 §二；6 项 P1 全部清零 |
| **L3** 工程正确 | P0-1…P0-7 全修 + 五维全绿 + 零宽松断言 | ✅ **PASS** | 五维 `passed` 全 true；`fsec_battery_eval` **5 passed / 0 ignored** |
| **L4** 交付就绪 | CATIA 7 视角 + 隐盖剖切逐张审图 | ⚠️ **部分** | 7 视角已抓（`L4_01…07`），但 CATIA 窗口缩为 525×700 竖窗、模型被规格树遮挡；隐盖剖切需 CATIA 交互式 Section 工具（MCP 未暴露）。见 §五 |

---

## 二、L2 收口明细（6 项 P1 → 0）

| P1 类型 | 数量 | 处置 | 证据 |
|---|---|---|---|
| `FACETED_BREP_DEGRADATION` | 3 | `BOX-VLV-01` 弃用 `revolve_profile_brep`（40 段网格、无 exact），改为**同轴精确圆柱 + 精确圆台堆叠**（`make_exact_cone`，解析 `CONICAL_SURFACE`） | 全库 71 个 STEP 中 `FACETED_BREP` 出现 **0** 次；体积偏差 **3.8e-16 %**；`exact 63/63` |
| `MIXED_ACTIVE_LOD` | 1 | 20 个活跃 master 的 LOD 统一为 `LOD200`（文件名不变，几何不变） | 活跃 LOD 集合 `['LOD200']` |
| `PART_MASS_DRIFT` | 1 | **DEC-05 质量模型**：自制作（8 件）真实密度 + BOM=实测几何；外购/代理件（26 件）质量等效实体（BOM 权威，反算等效密度），manifest 记录 `mass_model`/`vendor_mass_kg`/`bom_mass_source` | 漂移件 **34 → 0** |

质量结果：BOM **71.204 kg** / 几何 **71.341 kg**（差 0.137 为两个零 BOM 线束分支代理，已由测试 ≤0.5 kg 守卫覆盖）；契约目标 71.8±1.5 → **PASS**。

---

## 三、L3 工程 P0 最终台账

| 编号 | 状态 | 机器判据 / 实测 |
|---|---|---|
| **P0-1 汇流排** | ✅ | `circuit_topology_report.passed=true`：短路 168→**0**、漏接 120→**0**、度数错误 128→**0**、未焊排 56→**0**；136 根排（120 串联 + 16 端子板）、128 芯 degree=112×2+16×1 |
| **P0-2 冷板/翅片** | ✅ | 面积 2.3127→**0.571457 m²**；`THM-FIN-01` 6.79→**1.2076 kg(+0.63%)**；进风 `channel_sight_fraction` 0.6→**1.0**、blocked 0；基板 gap 0.0 |
| **P0-3 风扇** | ✅ | 风扇 **Z 235–251 ≤254**；风口 120×124→**108×108 < 120 外框**；140×140 法兰 + 4×M4 同心偏差 **0.000000 mm**；补扇叶/护网 |
| **P0-4 主基准** | ✅ | **`Z_min` −25.000 → 0.000**（永久构建守卫 `P0_4_DATUM_Z_MIN_LIMIT_MM`）；支架 φ11 与 M10 同轴偏差 **0.000 mm** |
| **P0-5 密封/接插件** | ✅ | 8/8 侧壁孔 **Sealed**；O 型圈槽与端板板厚零容差重合（protrusion 0.0，2/2 seated）；穿板硬干涉 1.333 mm→**0** |
| **P0-6 防悬空/线束** | ✅ | `anti_float.passed=true`：floating 137→**0**；TSAL 移出箱外（Z 380→不超界）；NTC/从机/隔板/HVD/BSPD/MSD 全部贴装；`HV-BUS-01` 坐实 AIR 端子；线束端接；新增 `HV-CON-BSH-01` 衬套 ×2 |
| **P0-7 隔火** | ✅ | 按 DEC-02 隔板保持 190；新增 `BOX-LID-LINER-01`（0.2854 kg，贴盖 0.020）+ `BOX-RIM-01`（0.1222 kg）；密封带 **94/94 双侧闭合** |

### 五项物理核验（全部机器可判并已通过）

| 报告 | passed | 关键数字 |
|---|---|---|
| `anti_float_report` | ✅ true | floating **0**、unknown 0、marginal 70（正常间隙配合） |
| `circuit_topology_report` | ✅ true | 8 链 × 16 芯全 complete；short/missing/degree/unwelded **全 0** |
| `flow_seal_report` | ✅ true | 2 进风 direct(1.0)、8 孔 sealed、2 O 型圈 seated、密封带 closed、翅片基板接触 |
| `electrical_clearance_report` | ✅ true | violations **0**、裸导体最小间隙 **24.75 mm ≥12**、unknown 0 |
| `envelope_audit` | ✅ | Z_max **254.000 ≤254**、超界 **0**、风扇 251.0 |

---

## 四、关键数字（最终态）

| 指标 | R1 基线 | 现在 |
|---|---|---|
| `audit --strict` | exit 1 | **exit 0** |
| P0 / P1 / P2 | 12 / 30 / 67 | **0 / 0 / 0**（P2 于 R4.1 清零，见 §十） |
| 装配树 | 777 条扁平 NAUO | **6 个 L1 真分层**（865 NAUO / 7 父节点） |
| 实例 / master / BOM 行 | 777 / 59 / 42 | **861 / 63 / 46** |
| `exact_brep` | 51/59 | **63/63（faceted 0）** |
| Unified STEP | 26,701,890 B | **5,589,215 B** |
| 包络 | 869.2×322×254 | **不变** |
| BOM / 几何质量 | 70.17 / 72.32 kg | **71.204 / 71.341 kg** |
| 违规 `PRODUCT` 名 | 17 | **0** |
| 测试 | 宽松下界 + 全红 | **831 passed / 0 failed**；FSEC 专项 5 passed / 0 ignored |

---

## 五、L4 唯一未覆盖项（需人工 2 分钟补做）

**现象**：CATIA V5 窗口被缩为 **525×700 竖窗**，规格树占据大半视口，7 张截图模型中部分被遮挡；`move_component` 仅接受根级子项（现根级是 6 个 L1 组），故无法单独移出箱盖做隐盖视图；MCP 亦未暴露 CATIA 的 Section 工具。

**人工补做步骤**（不影响任何模型/门禁结论）：
1. 把 CATIA 窗口最大化（1920×1080）；
2. `File > Open` → `G:\newcad\exports\fsec_battery\BAT-ASM_电池箱总成_Unified.stp`；
3. `View > Fit All In`，依次抓 **Front/Back/Left/Right/Top/Bottom/Isometric** 7 张；
4. 用 **Section**（或其他剖切工具）沿 X=434.6（密封槽）、Y=−3.5（拉杆耳）、X=404.6（翅片）三处剖切，各抓 1 张；
5. 存至 `docs/evidence/fsec_battery_verify_20261209/`，命名 `L4_<view>_manual.jpg`。

**补偿证据（已存在）**：3 份**法向剖面 SVG**（`drawings/BOX-LID-01_盖板密封槽剖面.svg`、`BAT-EP-01_端板拉杆耳剖面.svg`、`THM-FIN-01_散热翅片截面.svg`）已按 X/Y 法向切割并带尺寸公差标注，可作剖切量化证据。

---

## 六、本次会话新增的 5 条契约裁决（`docs/spec_contract.json`）

| 编号 | 内容 |
|---|---|
| **DEC-01** | 外廓以手册 A-01 的 `869.2×322×254±0.3` 为准（否决 874.2） |
| **DEC-02** | 隔板保持 `190`，改用箱盖绝缘衬实现隔火 |
| **DEC-03** | 契约唯一权威副本放版控路径 `docs/spec_contract.json` |
| **DEC-04** | 整包质量目标 **71.8±1.5 kg**（手册 77.0 由已废弃的 6.79 kg 错误翅片推出） |
| **DEC-05** | 质量模型：自制作 BOM=实测几何×真实密度；外购/代理件质量等效实体（BOM 权威 + 等效密度），manifest 留 `vendor_mass_kg` |

---

## 七、复现命令

```powershell
$py = "C:/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/python.exe"
& $py .agents/skills/aether-cad-spec-modeling/scripts/audit_spec_cad.py `
  --export-dir G:\newcad\exports\fsec_battery `
  --contract G:\newcad\docs\spec_contract.json --strict     # 期望 exit 0，P0=P1=0
```
```bash
bash tools/fsec_gate.sh --full     # audit + fmt + clippy + cargo test --workspace
```

---

## 八、能力边界（`not_covered`，仍不得宣称达标）

沿绝缘表面爬电测地线（当前仅三维欧氏，`creepage = unknown`）、CATIA 原生参数化历史树与 `PUB_AXIS` 约束、SE3D/3DXML 轻量化容器、Ansys Fluent 共节点体积网格与流体域抽取、40 份 PDF 六段式件卡；以及 §五 的 CATIA 人工出图。

## 九、遗留风险

1. ~~`P2=71` 全部为 STEP `FILE_NAME` 时间戳写死 `2026-11-26`~~ → **已清零**（R4.1，§十）：写入实际导出时间，审计 `P2=0`；代价是 STEP 字节不再逐次可复现，需要时用 `AETHER_STEP_TIMESTAMP` 钉住。
2. `HV-BUS-01` 按「简化代理件」做质量等效（等效密度 28,763 > 真实 8,960），已在 manifest 另注真实材料密度；若改为自制件口径，整包 BOM 将 −0.124 kg。
3. 两个零 BOM 线束分支代理（`CAB-HV-01-BR`、`CAB-LV-01-CROSS`）质量已计入父件，不单列 BOM。

---

## 十、R4.1 元数据收口（2026-12-12）

**结果**：`audit --strict` 从 `P0=0 / P1=0 / P2=71` 变为 **`P0=0 / P1=0 / P2=0 / INFO=0`**（exit 0）。

**根因**（一处，四个写头点）：STEP 的 `FILE_NAME` 时间戳是**写死的字面量**——零件 `2026-11-26T00:00:00`（`step_io.rs` 精确/面片两条路径）、装配 `2026-11-29T00:00:00`（扁平/分层两条路径）。审计逐文件比对 mtime，于是每导出一个文件就报一条 `P2 STALE_STEP_TIMESTAMP`。71 条全是噪声，真正的结论被淹没，也违反技能铁律 #10（`FILE_NAME` 用实际生成时间）。

**修法**（`crates/aether-kernel/src/step_io.rs`）：新增 `step_export_timestamp()` —— `AETHER_STEP_TIMESTAMP` 环境变量优先（确定性构建/测试可钉住字节），否则取系统时钟 UTC，格式化 `YYYY-MM-DDTHH:MM:SS`（`civil_from_days` 闭式实现，零依赖）。四个写头点统一改用它，并补 4 条单测（历法 oracle、默认值=今天 UTC、钉住值原样进 `FILE_NAME`、两支装配写头一致）。

**不锁字节**：时间戳每次导出都会变，因此 `STEP` 字节不再可复现——这是**故意**的。需要逐字节复现时设 `AETHER_STEP_TIMESTAMP=...`；回归基线照旧只锁结构与计数（T12 教训）。

**复跑**

```powershell
$py = "C:/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/python.exe"
& $py .agents/skills/aether-cad-spec-modeling/scripts/audit_spec_cad.py `
  --export-dir G:\newcad\exports\fsec_battery --contract G:\newcad\docs\spec_contract.json --strict
```

**证据**：`docs/evidence/fsec_battery_verify_20261209/audit_strict_20261212.log`（P0=0/P1=0/P2=0），
模型未动：重导出仍为 861 实例 / 63 master / `exact 63/63` / Unified `5,589,215 B` / 五维全 passed。

**门禁**（`bash tools/fsec_gate.sh --full`，2026-12-12）：audit exit 0、`fmt CLEAN`、`clippy -D warnings CLEAN`、`cargo test --workspace` **835 passed / 0 failed**。

**提交**：`80bcf46`（含本文件与 `scripts/clean_stale_target.ps1`）。

---

## 十一、工作区瘦身（2026-12-12）

`target/` 曾占 **539.9 GB**（项目总计 542 GB，G: 盘仅剩 167 GB）。原因是并行的 sub-agent 门禁波次各用一个独立 `CARGO_TARGET_DIR`：`target/WP-K9` 70.4 GB、`WP-SLIE` 53.7 GB、`WP-I8` 51.1 GB、`WP-K11` 50.0 GB、`WP-I2` 21.1 GB、`t3b-*`/`t4-*`/`t65-*` 等 40 余个 5–8 GB 目录，另有 `analytic` 15.6 GB。

清理 261 个历史目录（保留 `debug` / `release` / `occt-prebuilt`）后：**target 76.7 GB，G: 可用 167 GB → 632.9 GB**。脚本 `scripts/clean_stale_target.ps1`（`-DryRun` 只列不动），可复用于后续波次。
