# 从建模规范到工程契约（Spec-to-Contract）核查清单

> 用途：在动手写任何 `.aether` / Rust / CATIA 脚本前，先把客户/车队给的文字手册拆解为可机读的 `spec_contract.json` 与五维门禁判据。

---

## 1. `spec_contract.json` 最小契约 Schema（先写此文件，再写建模代码）

```json
{
  "project_name": "FSEC-2026-128S1P-BAT-ASM",
  "datum": {
    "origin_rule": "outer_bottom_left_rear",
    "axes": { "+X": "front", "+Y": "right", "+Z": "up" },
    "planes_mm": { "Z_bottom": 0.0, "Y_left": 0.0, "X_rear": 0.0 },
    "forbid_negative_protrusion": true
  },
  "nominal_envelope_mm": [874.2, 322.0, 254.0],
  "envelope_tolerance_mm": 0.5,
  "required_fit_clearance_mm": { "FIT_X": 5.0, "FIT_Y": 0.0 },
  "exact_brep_required_parts": ["BOX-LID-01", "BOX-BOT-01", "BAT-EP-01", "HV-CON-01", "BOX-BRK-01"],
  "max_single_step_bytes": 5242880,
  "max_unified_step_bytes": 41943040,
  "forbid_product_name_patterns": [
    "^Part\\d+", "^_?NPart", "Symmetry", "_Sub", "_Union", "^Bus_Union", "^Cell_Plus"
  ],
  "required_subassemblies": ["BAT-MOD-ASM", "BOX-ASM", "THM-ASM", "HV-ASM", "LV-ASM", "CAB-ASM"],
  "mass_budget_kg": { "target": 77.0, "tolerance": 1.5, "geom_vs_bom_max_pct": 3.0 },
  "required_drawing_viewbox": [420.0, 297.0],
  "exempt_external_instances": []
}
```

> 说明：`exempt_external_instances`（如放在驾驶舱的 `LV-TSAL-01`）原则上**应从电池箱总成外廓包络中移至整车总成**；若合同要求留在装配体中，必须显式写入白名单并在报告/视觉中带支架或标注外部硬点，禁止隐身撑大电池箱外廓。

---

## 2. 必须通过的五维物理核验矩阵（替代“0 干涉即通过”）

### 维度 1：干涉矩阵（三态全检，零宽松）
- `CFG_Design`（弹性件自由态）：仅允许弹性件（导热垫/密封圈）产生预期压缩干涉，其余硬干涉 = **0**。
- `CFG_Assembly`（全包装配压缩态）：全部实例（含紧固件、垫片、防松螺母、线束）硬干涉 = **0**。
- `CFG_Service`（可维修性 DMU 扫掠）：非接触配对最小净空与抽出方向均 **0 碰撞**。

### 维度 2：防悬空与紧固配对（Anti-Float Gate — FSEC 最重灾区）
- **无孤立悬浮件规则**：总成内每一个零件实例 `i`，必须至少与 1 个相邻支撑件的三角网/包围盒接触（表面间隙 $d_{\min} \le 0.05\text{ mm}$）；凡 $d_{\min} > 0.2\text{ mm}$ 即判 **`FLOATING_PART`（悬空缺陷）**。
- **孔—紧固件同轴配对**：
  - 凡零件几何体上开出安装孔（`BOX-BOT`、`THM-PLATE`、`BOX-BRK`、`HV-FR4`、`BMS-SLV`、`THM-FAN`），**装配体内必须有对应同轴紧固件（或显式标注“外部车架连接点”）**；
  - 紧固件直径、螺距、旋向必须与孔径配对；螺栓轴线与孔轴线偏差 $\le 0.05\text{ mm}$；
  - 8.8 级振动环境按规则需配齐**平垫 + 弹垫/防松螺母**，不得漏装。

### 维度 3：电气连通与拓扑审计（针对电芯/高压/线束）
- **串联回路闭环**：
  - 按 `Cell_1 → Cell_N` 校验相邻电芯极性排布与汇流排焊接点投影覆盖率；
  - **禁用布尔同一性假设**：严禁同一根汇流排同时重叠同一颗电芯的正极耳与负极耳（$Y$ 跨距短路检查）；
  - 第 `1` 到最后一颗电芯（如 16S 的第 15/16 颗）的串接度数必须为 `2`（首尾端口为 `1`），不允许存在度数 `0` 的裸电芯。
- **高压主回路与传感器穿心**：
  - 高压铜排端头必须实触（$\le 0.1\text{ mm}$ 接触或搭接螺栓）至 AIR、熔断器、预充回路、MSD 端子；
  - 穿孔式电流传感器 `HV-CS-*` 中心孔内必须存在被测母排/主线束穿过，不允许孔内空无一物。
- **线束端接检查**：
  - 高/低压线束起点与终点中心必须在目标接插件尾端、BMS 主/从机或器件端子的接插容差球内（$\le 2.0\text{ mm}$），禁止端头停在半空；
  - 高/低压物理分侧与正交交叉角（$90^\circ \pm 5^\circ$）。
- **电气间隙与爬电距离**：
  - 除三维欧氏最小距离（$\ge 12\text{ mm}$）外，若未计算沿绝缘表面测地线爬电距离（$\ge 20\text{ mm}$），必须在审计报告中显式标记 `creepage = unknown (Euclidean only)`。

### 维度 4：热风道与密封闭合审计（针对热管理与箱体）
- **风道单向/双向连续性**：
  - 进风口开孔投影区内（底板 Z 向投影）必须直视冷板翅片通道，严禁实心基板面向进风口反向堵死；
  - 冷板**实心基板面**必须紧贴发热托板 `THM-PLATE-01`（全表面积贴合传导，而非仅靠翅片尖端线接触）。
- **风扇—开孔几何相容**：
  - 面板开孔尺寸必须小于风扇外框且内接于风扇法兰螺栓圆（$W_{\text{hole}} < W_{\text{fan\_frame}}$）；风扇安装角孔与面板 M4 安装孔同心，带风扇扇叶/护网包络。
- **气密与隔火防线**：
  - 壳体任何非功能性通孔（如闲置 `φ25` 工艺过孔）必须彻底删除或配置实物级闷盖/防水格兰头；
  - 面板接插件密封面与 O 型圈槽必须落于端板厚度区间 `[X_wall_start, X_wall_end]` 内，禁止 O 型圈悬露在箱体外部；
  - 模组间垂直隔板高度不仅满足 $\ge 75\%$ 箱内高，且**上缘须高过电芯正负极耳及汇流排最高点**（或加顶盖绝缘衬）。

### 维度 5：制造、文件、命名与图纸合规
- **命名与层级**：L0 (`BAT-ASM`) 下按子系统建 L1 子装配，8 个模组必须共享同一 `BAT-MOD-ASM` 定义；所有 STEP `PRODUCT` 名称严格等于 BOM 件号（正则禁止 `_Sub*` / `_Union*` / `PartNNN` / `Symmetry of`）。
- **B-Rep 与轻量化**：关键配合/密封/加工零件必须为 `MANIFOLD_SOLID_BREP`；单件 STEP 严控 $\le 5\text{ MB}$（螺纹特征必要时采用简化圆柱+工程图/PMI螺纹标注，禁止单根 M5 拉杆 33 MB）。
- **图纸与剖面硬门禁**：
  - 导出全部 SVG 三视图内所有 `<line>/<path>/<text>` 坐标必须严格落在 `0 <= x <= width`, `0 <= y <= height`（含图框内留白），禁止出现负坐标或右/下越界视图；
  - 剖面图的切平面法向**必须垂直于目标待检特征**（如密封槽深沿 X/Y 切、翅片截面沿 X 切），且图中须标出至少 1 组工程尺寸及公差文本，不允许只留 `SECTION A-A` 一行标题。
- **时间戳与文档一致性**：STEP 头时间戳使用构建实际日期；单件几何质量与 BOM 质量偏差 $>3\%$ 时必须在表内解释具体减重/线束折算原因并保持代码表与 CSV/手册唯一数据源一致。
