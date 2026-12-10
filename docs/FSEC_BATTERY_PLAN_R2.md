# FSEC 128S1P 电池箱 · 下一阶段计划与「完成逻辑」重定义（R2-PLAN）

> 生成：2026-12-09（接管 lead）｜基线：`32dfc50` + 本轮未提交改动
> 权威契约：`docs/spec_contract.json`（唯一，含 3 条用户裁决）
> 状态文件：`docs/FSEC_BATTERY_HANDOVER.md`（R2）

---

## 一、重新定义「完成」——五级门禁，禁止跨级宣称

上一轮的核心失误是把**低级别的绿灯**（`hard_clashes=0`、后来我又一度用 `P0=0`）当成“快做完了”。
下面把“完成”拆成 5 个**互不可替代**的级别，每级都有机器判据；**只有 Ln 全绿才允许宣称 Ln，且不得用 Ln 冒充 Ln+1**。

| 级别 | 名称 | 判据（全部必须满足） | 现状 |
|---|---|---|---|
| **L0** | 机器门禁 | `audit_spec_cad.py --strict` 退出码 `0`（P0=0） | ✅ **已达成**（P0=0 / P1=0 / P2=71） |
| **L1** | 构建健康 | `cargo fmt --check` / `clippy -D warnings` / `cargo test --workspace` 全绿；导出可完整重建 | ✅ **已达成**（831 tests, 0 failed） |
| **L2** | 结构可信 | 全部 **P1 = 0**：L1 `NAUO` 分层、剖面合规带公差、命名、LOD 统一、质量口径统一、无 `FACETED` 主件；且 `FACETED`/命名/SVG 类判定在 CATIA 实机可打开子装配 | ✅ **已达成** |
| **L3** | 工程正确 | **P0-1…P0-7 全部修复**，且五项物理核验进入 `manifest` 成为机器可判：`anti_float_report`、`circuit_topology_report`、风道直视、密封带闭合、电气间隙；断言为**零宽松**（`==` 而非 `>=`） | ✅ **已达成**（四维全 passed；eval 5 passed / 0 ignored） |
| **L4** | 交付就绪 | CATIA V5 实机 **7 视角 + 隐盖剖切 + 关键子装配**逐张审图通过；`not_covered` 台账签字；方可恢复“可对外交付” | ⚠️ **部分**（7 视角已抓但 CATIA 窗口受限；隐盖剖切需交互式 Section 工具，见 HANDOVER §五） |

**判定原则**
1. **P0 机器门禁 ≠ 工程安全**：本轮 12 项 P0 全是导出/图纸卫生，真正致命的电气短路、翅片装反、箱壁漏孔、器件悬空，审计脚本**一项都测不到**。L3 才是能否用于规则审核/仿真的门槛。
2. **精确性只在建模源头解决**：禁止在 `step_io` 导出层“把事情洗成 exact”。已有反例：加 coalesce 兜底会让 `export_roundtrip_gate` 的反向对照失败（把 2 面片近似冒充精确体），已回滚。
3. **每条结论必须可复现**：给出命令 + 数字 + 截图路径；无证据即视为未完成。
4. **不得用下界断言**：`>= 770` 这类宽松断言视为未通过。

---

## 二、本轮已完成（L0 + L1，含证据）

| 指标 | 基线 | 现在 |
|---|---|---|
| `--strict` | 退出码 1 | **0** |
| P0 / P1 / P2 / INFO | 12 / 30 / 67 / 1 | **0 / 20 / 67 / 1** |
| `exact_brep` 主件 | 51 / 59 | **58 / 59** |
| Unified STEP | 26,701,890 B | **5,570,112 B** |
| `BAT-ROD-01` | 33,724,600 B（faceted） | **6,358 B（exact）** |
| `STD-F-01` | 6,611,327 B（faceted） | **44,241 B（exact）** |
| `BOX-LID-01` | 3,047,319 B（faceted） | **1,056,839 B（exact）** |
| 违规 `PRODUCT` 名 | 17 | **0** |
| SVG 出框 | 8 P0 | **0 P0** |

**5 个根因已定位到行**（详见 HANDOVER §2）：
1. `hlr_drafting.rs` 视图间距用未缩放模型毫米 → A3 出框（8 项 P0 一次清零）
2. 螺旋牙 = `NurbsPatch` → 永不可 exact + 面数爆炸 → 改简化圆柱+PMI
3. `BOX-LID-01` 切序：先方窗后圆柱孔 → 混态拓扑丢精确
4. `revolve_profile_brep` 不带 `exact_brep` → 回转密封件必 faceted；`HV-CON-01` 改圆柱堆叠（体积 112,976.8 mm³ 与原体完全一致）
5. `k_bool` 把最后布尔标签当 `solid.name` → 临时名泄漏到总装

CATIA 实机：777 实例载入、件号全部正确、风扇在盖面、接插件在端板；**同时目视确认仍有红色件脱离箱体漂浮**（P0-6 未修）、装配树仍扁平。

---

## 三、未完成（L2 + L3 的全部内容）

### 3.1 工程 P0（L3，全部未动）
| 编号 | 缺陷摘要 |
|---|---|
| P0-1 | `BAT-BUS-01` Y 跨 30 mm 同盖同芯正负极（**短路**）、浮空 0.1–2.3 mm、`Cell_15/16` 与排间跨接漏接、缺极耳 S 弯 |
| P0-2 | `THM-FIN-01` **装反**（基板朝下堵进风口）、`THM-PLATE-01` 整板阻断风道、翅片面积 2.313 m²（应 ≈0.55）、质量 6.79 vs 1.20 kg |
| P0-3 | `THM-FAN-01` 120×120 骑在 120×124 洞口、无法兰/4×M4、底面 Z=254.05–279.05 **超 254 外廓**、无护网 |
| P0-4 | 底板 `Z=-25..0` 裙边**破坏 Z=0 基准**；支架 φ11 孔错位 42.5 mm；支架与侧板零紧固 |
| P0-5 | 侧壁 4×φ25 敞开；`HV-CON-01` O 型圈槽露箱外；`HV-CON-02` 偏心 4 mm |
| P0-6 | `LV-TSAL-01` 箱外裸飘；HVD/BMS/BSPD/MSD/从机/NTC 无支架；`HV-FR4-01` 零孔；`HV_BusU2` 未接 AIR/未穿 CS-01 φ24/绕开 FU-01；4 条线束两端悬空 |
| P0-7 | 隔板按裁决保持 190 → 需**新增箱盖绝缘衬实体**（未建） |

### 3.2 结构/规范 P1（L2，20 项）
L1 NAUO 分层 ×7、剖面错误切向×3 + 缺尺寸×3、质量漂移 35 件 + BOM 口径 70.17 vs 77.0 张 ×2、混用 LOD ×1、`BOX-VLV-01` 锥面 faceted ×3、`BOX-SIDE-01` 4 图元越界 ×1、五维报告缺失（INFO）。

---

## 四、任务分解（交由 sub-agent 执行）

**写入范围严格互斥**；同一文件**只允许一个 owner**。构建由 lead 统一把关（同 target 目录并发会锁竞争）。

| 任务 | owner 建议 | 写入范围（disjoint） | 依赖 | 验收 |
|---|---|---|---|---|
| **T1** 内核 L1 分层 NAUO | `agent-kernel-nav` | `crates/aether-kernel/src/step_io.rs`（**仅新增** API） | — | 新增层次化编译 API，旧 API 不变；root 编译通过 |
| **T2** 内核剖面图合规 | `agent-kernel-draft` | `crates/aether-kernel/src/hlr_drafting.rs` | — | 剖面沿指定法向切且带 ≥1 组尺寸公差文本；root 编译通过 |
| **T3** 五维物理报告模块 | `agent-5d-physics` | **新文件** `crates/aether-app/src/fsec_battery_5d.rs` + `crates/aether-app/src/lib.rs` | — | 暴露 `pub fn emit_reports(manifest, parts, instances) -> 报告`；root 编译通过 |
| **T4** 工程 P0-1…P0-7 几何 | `agent-geometry` | `crates/aether-app/src/fsec_battery.rs`（**唯一 owner**） | T1/T2/T3 代码就绪 | 逐项修复 + 重建 + 审计 + CATIA 看图 |
| **T5** 门禁与测试收紧 | `agent-gates` | `crates/aether-app/tests/fsec_battery_eval.rs` | T4 | 断言零宽松，接入五维判据 |
| **T6** 文档与证据归档 | `agent-docs` | `docs/FSEC_BATTERY_WORKLOG_*.md`、`docs/evidence/**` | T4/T5 | 按 L0–L4 如实标注，附命令与截图 |

**执行波次**
- 波次 1（并行）：T1、T2、T3 —— 三个互斥文件，**不跑 cargo**（避免锁竞争），交付后由 lead 统一编译纠错。
- 波次 2（串行，独占）：T4 —— 唯一能改 `fsec_battery.rs` 的 agent，期间允许自行构建/导出/审计。
- 波次 3（并行）：T5、T6 —— 基于 T4 结果。

**协作纪律**
1. 只改自己任务 `write_scopes` 内的文件；需要跨范围改动，先报 lead。
2. 不改 `docs/spec_contract.json`（用户裁决已冻结）；如需变更契约，报 lead。
3. 不弱化既有测试或断言来“通过”；`export_roundtrip_gate` 的 D17 反向对照必须保持失败语义。
4. 每完成一项，回给 lead：改了什么、命令、输出数字、证据路径。
5. 波次 1 的 agent 禁止执行 `cargo build/test`（由 lead 编译），以免 target 目录锁竞争与 OCCT 环境冲突。

---

## 五、L3 判据细化（T4 必须逐条自证）

1. **P0-1 电气**：`BAT-BUS-01` Y 跨距不得同时覆盖同芯正负极耳（正/负极耳 Y 区间互不重叠）；焊面贴合间隙 `≤0.05 mm`；16S 逐串导通度数：首尾=1、中间=2、无 0；`Cell_15/16` 与排间跨接必连通。
2. **P0-2 热流**：翅片实心基板贴 `THM-PLATE-01`，齿朝进风口；`THM-PLATE-01` 开孔使进风→翅片→出风连续；翅片面积 `0.5–0.6 m²`；几何质量与 BOM `1.20 kg` 偏差 ≤3%。
3. **P0-3 风扇**：`W_hole < W_fan_frame`；4×M4 与面板孔同心；整包 `Z_max ≤ 254.0`。
4. **P0-4 基准**：全部几何 `Z ≥ 0`（`forbid_negative_protrusion`）；支架 φ11 孔与支架同轴；支架-侧板有紧固件实例。
5. **P0-5 密封**：无敞开工艺孔；`HV-CON-01` O 型圈槽落在端板板厚区间内；`HV-CON-02` 中心与 `End_SigHole` 同心（偏差 ≤0.1 mm）。
6. **P0-6 防悬空**：每个实例与支撑件最小间隙 ≤0.05 mm 或有紧固件贯穿；`HV_BusU2` 实接 AIR、穿 `HV-CS-01` φ24、经 `HV-FU-01`；4 条线束两端落在接插件容差球 2 mm 内。
7. **P0-7 隔火**：`BOX-LID-01` 增加绝缘衬实体（独立件号，进 BOM/图纸）。

---

## 六、风险与回滚

| 风险 | 处置 |
|---|---|
| 并发改同一文件导致互相覆盖 | 已用互斥 `write_scopes`，`fsec_battery.rs` 单 owner |
| 并发 cargo 锁 / OCCT target 隔离冲突 | 波次 1 禁止跑 cargo；构建由 lead 串行执行 |
| 为过门禁而弱化诚实性 | 明确禁止；D17 反向对照为红线 |
| 几何改动破坏既有 777 实例/质量口径 | 每次改后必须重建 + 审计 + `cargo test --workspace` |
| 契约被擅自修改 | `docs/spec_contract.json` 只读，变更须 lead 批准 |

---

## 七、当前可复现验收命令（PowerShell 5.1，禁 `&&`）

```powershell
$py = "C:/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/python.exe"
& $py .agents/skills/aether-cad-spec-modeling/scripts/audit_spec_cad.py `
  --export-dir G:\newcad\exports\fsec_battery `
  --contract G:\newcad\docs\spec_contract.json --strict        # 期望 0

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:OCCT_ROOT = "G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD"
Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
cargo fmt --all -- --check
cargo clippy -j 2 --workspace --all-targets -- -D warnings
cargo test -j 2 --workspace
cargo run -p aether-app -- --build-fsec-battery
```
