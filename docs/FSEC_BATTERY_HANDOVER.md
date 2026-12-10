# FSEC 128S1P 电池箱 · 交接文档 R3（2026-12-11 接管后）

> **接管状态**：**L0 机器门禁 / L1 构建健康 = 全绿；L2 结构可信 / L3 工程正确 = 未达成；L4 交付就绪 = 部分（CATIA 已验 2 项）。**
> **结论一句话**：`P0 机器门禁 = 0` 且 **电气短路、箱基准确认、密封、翅片、风扇 5 类工程缺陷已真实修复并由机器判据验证**；但 **P0-6（防悬空/TSAL 箱外）未修**，且五维中 `anti_float` / `electrical_clearance` 的**判定口径过宽**（把间隙配合与安装界面判成缺陷），因此 **L3 未达成，仍不可用于规则审核或 Fluent/结构仿真交付**。
>
> **Git 基线**：`32dfc50` + 本会话未提交改动（注意：`crates/aether-app/src/fsec_battery.rs` 与 `tests/fsec_battery_eval.rs` 仍是 **untracked**，无历史可回滚 —— 这是本轮最大的工程风险，见 §7）
> **权威契约**：`docs/spec_contract.json`（**唯一**，含 3 条用户裁决，已入版控）
> **计划与完成逻辑**：`docs/FSEC_BATTERY_PLAN_R2.md`
> **工作日志**：`docs/FSEC_BATTERY_WORKLOG_20261209_R2.md`
> **证据**：`docs/evidence/fsec_battery_verify_20261209/`（CATIA 实机截图）

---

## 一、五级完成逻辑（本轮的判定基准）

| 级别 | 判据 | 现状 |
|---|---|---|
| **L0** 机器门禁 | `audit_spec_cad.py --strict` 退出码 0（P0=0） | ✅ **达成** |
| **L1** 构建健康 | `fmt` / `clippy -D warnings` / `cargo test --workspace` 全绿 | ✅ **达成**（828 tests, 0 failed） |
| **L2** 结构可信 | **P1 = 0** | ❌ 未达成（P1=6） |
| **L3** 工程正确 | P0-1…P0-7 全修 **且**五维报告全绿 | ❌ 未达成（P0-6 未修；anti_float/electrical 口径未收敛） |
| **L4** 交付就绪 | CATIA 7 视角 + 隐盖剖切 + 子装配逐张审图 | ⚠️ 部分（已验 L1 分层 + 风扇下沉；7 视角未做全） |

**核心原则（上一轮踩坑的教训，必须继承）**
1. **P0 机器门禁 ≠ 工程安全**：本轮的 12 项机器 P0 全是导出/图纸卫生；真正的电气短路、翅片装反、箱壁漏孔，审计脚本一项都测不到。
2. **精确性只在建模源头解决**：禁止在 `step_io` 导出层"洗成 exact"。曾试过加 coalesce 兜底，`export_roundtrip_gate` 的反向对照立刻失败（会把 2 面片近似冒充精确体），已完整回滚。
3. **禁止下界断言**：测试必须 `==` 或明确区间，不得 `>=`。
4. **未验证即未完成**：每条结论必须给命令 + 数字 + 证据路径。

---

## 二、本轮量化成果

| 指标 | 接管基线 | 现在 |
|---|---|---|
| `audit --strict` | exit **1** | **exit 0** |
| P0 / P1 / P2 | **12 / 30 / 67** | **0 / 6 / 70** |
| `UNVERIFIED_5D_PHYSICS` INFO | 有 | **已消除**（四组报告入 manifest） |
| 违规 `PRODUCT` 名 | 17 | **0** |
| 装配树 | 777 条 NAUO 全扁平 | **6 个 L1 真分层**（CATIA 实机确认） |
| `exact_brep` 主件 | 51 / 59 | **61 / 62** |
| Unified STEP | 26,701,890 B | **5.6 MB 级** |
| `BAT-ROD-01` | 33,724,600 B（faceted） | **6.4 KB（exact）** |
| `STD-F-01` | 6,611,327 B（faceted） | **44 KB（exact）** |
| `BOX-LID-01` | 3,047,319 B（faceted 蛛网） | **exact** |
| SVG 出框 | 8 份 P0 | **0** |
| 实例 / master / BOM 质量 | 777 / 59 / 70.17 kg | **859 / 62 / 70.37 kg**（+82 为正确化增量，见 §4） |
| 包络 | 869.2×322×254 | **不变**（依 DEC-01） |
| 翅片面积 | 2.3127 m² | **0.5715 m²**（目标 0.50–0.60） |
| `THM-FIN-01` 质量 | 6.79 kg（+466%） | **1.2076 kg（+0.63%）** |
| `THM-FAN-01` 质量 / Z | 0.2296 kg / Z 254.05–279.05 | **0.1459 kg / Z 235–251（≤254）** |

### 已修复的工程 P0（每项都有机器判据）

| 编号 | 状态 | 证据 |
|---|---|---|
| **P0-1 汇流排短路/漏接** | ✅ **已修** | `circuit_topology_report.passed=true`：短路 168→**0**、漏接 120→**0**、度数错误 128→**0**、未焊排 56→**0**；128 电芯 degree = 112×2 + 16×1；新增 `BAT-XLINK-01` 端子板 16 件；汇流排 56→136 |
| **P0-2 翅片装反/堵风道** | ✅ **已修** | 面积 2.3127→**0.5715 m²**；质量 6.79→**1.2076 kg**；`flow_seal.fin_base_contacts` gap 0.0、进风 `channel_sight_fraction` 0.6→**1.0**、blocked=0 |
| **P0-3 风扇超外廓/无法兰** | ✅ **已修** | 风扇 **Z 235–251 ≤254**（`envelope_audit.fan_within_envelope=true` + 硬守卫）；风口 120×124→**108×108 < 120 外框**；140×140 法兰 + 4×M4 与盖板孔**同心偏差 0.000000 mm**；补扇叶/护网 |
| **P0-4 Z=-25 破基准/支架错孔** | ✅ **已修** | 实测 **`Z_min: −25.000 → 0.000 mm`**，并固化为**永久构建守卫**（`P0_4_DATUM_Z_MIN_LIMIT_MM`）；支架 φ11 孔改为竖直并与 M10 孔同轴（**偏差 0.000 mm**） |
| **P0-5 箱壁漏孔/接插件** | ✅ **已修** | 8/8 侧壁工艺孔 Sealed（盲凹槽保留 1.5 mm 实壁）；`HV-CON-01` O 型圈槽与端板板厚**零容差重合**（protrusion 0.0，2/2 seated）；接插件穿板硬干涉 1.333 mm→**0** |
| **P0-6 悬空件/断头线束** | ❌ **未修** | `anti_float` 仍 **137 floating**；`Lv_TSAL_Cockpit` **Z=380** 箱外；CATIA 视图仍见 1 个红色件脱离箱体 |
| **P0-7 隔板/隔火** | ⚠️ **部分** | 按 DEC-02 保持隔板 190；**已新增 `BOX-LID-LINER-01` 绝缘衬（0.2854 kg，贴盖 gap 0.020）与 `BOX-RIM-01` 密封框**，`seal_band` 94/94 双侧闭合；但"衬高过极耳"的等效性未单独出件卡 |

### 五项物理核验（已从"人工看图"变成"机器可判"）

| 报告（manifest 顶层） | passed | 说明 |
|---|---|---|
| `circuit_topology_report` | ✅ **true** | 16S×8 链全 complete |
| `flow_seal_report` | ✅ **true** | 进风直视/基板接触/孔封闭/O 型圈/密封带全通过 |
| `anti_float_report` | ❌ false（937 行全量：137 floating / 99 marginal / 623 contact） | **判定口径问题 + P0-6 真缺陷并存**：M5 螺母、拉杆属 φ5–φ5.5 正常间隙配合被误判 |
| `electrical_clearance_report` | ❌ false（242 violations） | **口径问题为主**：把 `HV-AIR ↔ 冷板托板 2.1 mm` 这类**安装界面**当成电气间隙违规；缺"裸带电体 vs 绝缘界面"区分 |

> **下一任必读**：在把 `anti_float`/`electrical` 逼绿之前，**先修判定口径**（见 §6），否则会去改正确的几何、破坏设计。

---

## 三、剩余 P1（6 项，L2 阻塞）

| 类型 | 数量 | 说明 | 建议 |
|---|---|---|---|
| `FACETED_BREP_DEGRADATION` | 3 | `BOX-VLV-01` 泄压阀含**锥面**，回转体无 `exact_brep`（3 项 = 该件 + unified + BOX-ASM） | 需锥面精确体构造能力，非契约强制项，优先级最低 |
| `MASS_BUDGET_MISMATCH` | 1 | BOM 70.37 kg vs 契约 77.0±1.5 | 需与手册 B-04 口径对齐（CSV 为唯一数据源） |
| `MIXED_ACTIVE_LOD` | 1 | 活跃实例混用 LOD100/LOD200 | 统一 LOD，并为 `THM-MOD-LOD100` 保留极耳/三分体/汇流排接触几何 |
| `PART_MASS_DRIFT` | 1 | **33 个活跃件**几何 vs BOM 偏差 >3%（`THM-PLATE-01` +9.7% 为最大） | 逐件对齐；`BAT-NTC-01` 93% 等系统性偏差需查 BOM 口径 |

---

## 四、实例数 777 → 859 说明（不是丢失）

- 汇流排：旧模型每模组仅 7 件（且定位错误）→ 128S1P 需 **127 个电芯间串联接头**；按五维契约"一根排最多焊 2 个端子"，改为每模组 15 个串联排 + 2 个串端端子板 = 8×17 = **136 件**（+80）
- 新增件：`BAT-XLINK-01` 端子板 16、`BOX-LID-LINER-01` 绝缘衬 1、`BOX-RIM-01` 密封框 1（+2 实例）
- 合计 777 − 56 + 136 + 2 = **859**

---

## 五、CATIA V5 实机复验（本轮已做，证据可查）

- 环境：CATIA V5-6R2022 SP6（`CNEXT.exe`）
- 导入 `BAT-ASM_电池箱总成_Unified.stp`（5.6 MB）
- **装配树实测**：`BAT-ASM → BAT-MOD-ASM / BOX-ASM / THM-ASM / HV-ASM / LV-ASM / CAB-ASM`，6 个 L1 全部展开为独立 PRODUCT —— R1 的扁平 777 与"打开子装配报错"已解决
- STEP 文本佐证：6 个 L1 `PRODUCT` 各 1 处；`NEXT_ASSEMBLY_USAGE_OCCURRENCE` **865** 条 = 859 实例 + 6 组；**NAUO 父节点 7 个去重**（根 + 6 L1）
- 目视：风扇已下沉并可见扇叶/护网（P0-3）；两个橙色高压接插件在端板；4 个外置安装支架；**仍见 1 个红色小件脱离箱体悬空**（P0-6）
- 截图：`docs/evidence/fsec_battery_verify_20261209/B1_iso_r2.jpg`、`A1_iso_new.jpg`、`A2_front_new.jpg`

---

## 六、下一任的第一优先级（不要直接去修 anti_float 的 137 项）

1. **先修五维判定口径**（改 `fsec_battery_5d.rs`，需 lead 批准）：
   - `anti_float`：**放行紧固件间隙配合**（沿螺栓轴线约束、或杆-孔径向间隙 ≤0.5 mm 视为受约束），只对真正无支撑件判 FLOATING；
   - `electrical_clearance`：区分**裸带电导体**与**带绝缘外壳的器件**/安装界面，仅对裸导体之间及对壳体判 12 mm。
2. 再修 **P0-6 真缺陷**：`Lv_TSAL_Cockpit`（Z=380，须移出电池包外廓或挂整车层）、`HVD/BMS_Master/BSPD/MSD/BMS_Slave/NTC` 支架、`HV-FR4-01` 安装孔、`HV_BusU2` 接 AIR/穿 `HV-CS-01` φ24/经 `HV-FU-01`、4 条 `CAB-*` 线束端接。
3. 最后做 L2 的 6 项 P1 与 **CATIA 7 视角 + 隐盖剖切**全审。

**注意**：`envelope_audit` 已列出 28 个仍在 Z>254 的既有实例（24×M6 盖螺栓头 260.05、2×盖标签 254.45、泄压阀体 271.90、TSAL 380），其中螺栓头/标签/阀体属既有设计取舍，需评审决定是否纳入整改。

---

## 七、风险与工程债（务必先处理）

1. **`fsec_battery.rs` 与 `tests/fsec_battery_eval.rs` 仍未纳入 git**（`??`）。本轮所有几何改动只存在于工作树，**无历史可回滚、无 diff 可审**。请**立即提交**：`git add crates/aether-app/src/fsec_battery.rs crates/aether-app/tests/fsec_battery_eval.rs`（连同本批未提交的 kernel 文件）后再继续。
2. **契约位置变更**：R1 把契约放 `exports/`（gitignore，导致丢失）；本轮改到 `docs/spec_contract.json`。审计时必须显式 `--contract docs/spec_contract.json`。
3. **不能只信 `P0=0`**：见 §一.1。
4. **能力边界（`not_covered`，不得宣称达标）**：沿绝缘表面爬电测地线（当前仅三维欧氏）、CATIA 原生参数化历史树与 `PUB_AXIS`、SE3D/3DXML 轻量化容器、Ansys Fluent 共节点体积网格与流体域抽取、40 份 PDF 六段式件卡。

---

## 八、可复现验收（PowerShell 5.1，禁 `&&`）

```powershell
$py = "C:/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/python.exe"

# L0 机器门禁（期望 exit 0，P0=0，P1=6）
& $py .agents/skills/aether-cad-spec-modeling/scripts/audit_spec_cad.py `
  --export-dir G:\newcad\exports\fsec_battery `
  --contract G:\newcad\docs\spec_contract.json --strict

# L1 构建健康（bash 下更顺：bash tools/fsec_gate.sh --full）
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:OCCT_ROOT = "G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD"
$env:RUST_TEST_THREADS = "1"
Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
cargo fmt --all -- --check
cargo clippy -j 2 --workspace --all-targets -- -D warnings
cargo test -j 2 --workspace
cargo run -p aether-app -- --build-fsec-battery

# 五维现状速查
& $py -c "import json,io;m=json.load(io.open(r'G:\newcad\exports\fsec_battery\fsec_battery_manifest.json',encoding='utf-8'));[print(k,m[k]['passed']) for k in ('anti_float_report','circuit_topology_report','flow_seal_report','electrical_clearance_report')]"
```

---

## 九、附：本轮改动的文件

| 文件 | 改动 | 状态 |
|---|---|---|
| `crates/aether-kernel/src/hlr_drafting.rs` | 视图放置改 sheet 空间（修 8 项 P0 出框）；剖面任意法向 + 尺寸公差标注 | modified |
| `crates/aether-kernel/src/mechanical_features.rs` | 新增 `hex_bolt_simplified_brep`、`double_ended_stud_brep`（全解析面） | modified |
| `crates/aether-kernel/src/step_io.rs` | 新增 `compile_assembly_to_stp_hierarchy_string`（L1 分层，旧 API 零改动） | modified |
| `crates/aether-app/src/fsec_battery.rs` | P0-1/2/3/4/5/7 几何修复 + T1/T2/T3 接线 + `envelope_audit`/Z 守卫 | **untracked（须提交）** |
| `crates/aether-app/src/fsec_battery_5d.rs` | 新增五维报告模块（约 2900 行，阈值集中、unknown 不判 PASS） | **untracked** |
| `crates/aether-app/tests/fsec_battery_eval.rs` | 零宽松断言 + 五维门禁 | **untracked（须提交）** |
| `crates/aether-app/src/lib.rs` | 注册 2 个模块 | modified |
| `docs/spec_contract.json` | 新增（唯一权威契约 + 3 条裁决 + not_covered） | **untracked** |
| `docs/FSEC_BATTERY_PLAN_R2.md` | 新增（完成逻辑 L0–L4 + 任务分解） | **untracked** |
| `tools/fsec_gate.sh` | 新增（L0/L1 一键门禁） | **untracked** |
