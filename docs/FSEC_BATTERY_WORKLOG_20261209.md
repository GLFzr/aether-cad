# FSEC 128S1P 电池箱全量建模与工程复核工作日志（2026-12-09）

> **仓库基线**：`G:\newcad`，Git HEAD `32dfc50`（`docs(handover): full Phase 17 + W9 handover for the next Lead`）+ 本轮未提交扩展  
> **对照规范**：`D:/方程式电车/FSEC电池箱全量建模要求手册.md`、`FSEC电池箱设计报告.md`、`FSEC电池箱_参数表.csv`、`FSEC电池箱_器件BOM.csv`、`FSEC电池箱_建模交接单.md`  
> **CATIA 证据目录**：[fsec_battery_catia_20261209](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209)（22 张桌面实机截图）  
> **配套 MCP Skill**：[SKILL.md](file:///G:/newcad/.agents/skills/aether-cad-spec-modeling/SKILL.md) 与自动化审计脚本 [audit_spec_cad.py](file:///G:/newcad/.agents/skills/aether-cad-spec-modeling/scripts/audit_spec_cad.py)

---

## 一、本轮工作全量时间线与产出清单

### Phase 1 · 需求梳理与全量 STEP 建模程序推进
1. 全面核对项目进展与需求手册、`器件BOM.csv`、`参数表.csv` 及 `交接单.md`，确认在当前 `aether-app` 能力下采用 **全 STEP AP242 + 解析 HLR 图纸 + BVH/DMU 审计 + 能力边界清单** 方案推进建模落地。
2. 在 `crates/aether-app/src/fsec_battery.rs`（`lib.rs` / `main.rs` 注册 `--build-fsec-battery`）及集成测试 `crates/aether-app/tests/fsec_battery_eval.rs` 中完成全量参数化建模、42 条 BOM 主件与扩展紧固件/标签实例化、19 条 STEP AP242 PMI 注入、10 张三视图（SVG + DXF）与 3 张剖面 SVG 生成、以及 `exports/fsec_battery/fsec_battery_manifest.json` 清单输出，共导出 **91 个文件**（含总装 `BAT-ASM_电池箱总成_Unified.stp`，`26,701,890 B`，777 个 `NEXT_ASSEMBLY_USAGE_OCCURRENCE` 实例）。
3. 完成初版 [FSEC_BATTERY_HANDOVER.md](file:///G:/newcad/docs/FSEC_BATTERY_HANDOVER.md) 交付，但后续实机开图排查证明该初版交接单对工程装配实质可用性过于乐观（见第四章问题台账）。

### Phase 2 · CATIA V5 实机载入与全面视觉体检
1. 在用户交互桌面拉起 `CNEXT.exe`（CATIA V5-6R2022SP6）打开 `BAT-ASM_电池箱总成_Unified.stp` 与子装配体，读取 CATIA 导入报告 `BAT-ASM_电池箱总成_Unified.rpt`：
   - **CATIA 文件互操作性实测结果**：`53/53` PRODUCT 成功导入、`777/777` 实例全部解析、`46,719` 个几何面全部 `OK`（`45 MANIFOLD_SOLID_BREP` + `7 FACETED_BREP`）。打开子装配（如 `BAT-MOD-ASM`）时 CATIA 弹出 `Part53..62.CATPart` 未保存命名警告（见 [diag_now.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/diag_now.png)）。
2. 全视角截屏与内部剖切审查（共归档 **22 张** PNG 至 [docs/evidence/fsec_battery_catia_20261209/](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209)）：
   - **外部 7 视角**：`view_01_iso.png`、`view_02_front.png`、`view_03_back.png`、`view_04_left.png`、`view_05_right.png`、`view_06_top.png`、`view_07_bottom.png`；
   - **内部剖切与去盖视角**：`view_08_nolid_iso.png`、`view_09_nolid_top.png`、`view_10_interior_cutaway_iso.png`、`view_11_interior_hv_front.png`、`view_12_interior_side.png`、`view_99_restored.png`；
   - **关键子装配特写**：`sub_01_mod_iso.png`、`sub_02_mod_side.png`、`sub_03_hv_iso.png`、`sub_04_hv_top.png`、`sub_05_thm_iso.png`、`sub_06_thm_bottom.png`、`sub_07_cab_iso.png`、`sub_08_cab_side.png`、`diag_now.png`。
3. 逐图视觉审查 + `fsec_battery.rs` / `fsec_battery_manifest.json` / `drawings/*.svg` 逐行核对后，集中暴露出汇流排短路、翅片装反堵死风道、风扇悬浮错孔、接插件 O 型圈外露、大面积悬空器件与断头线束、三视图出框裁剪、工程树扁平化及临时布尔命名等一批高危问题。

### Phase 3 · 根因反思、流程固化与 MCP 配套 Skill 建设（本轮重点）
1. **停止直接盲改模型，先固化规范与工具门禁**（本次严格不改 Rust 源码与 `.stp` 导出件）。
2. 盘点 Antigravity 定制发现机制（`.agents/skills/` 第一优先级发现，参考文献 `agy-customizations`）与 [crates/aether-mcp](file:///G:/newcad/crates/aether-mcp) 真实工具能力（29 个单工作区实体 JSON-RPC 工具，`aether-app --mcp-stdio`），识别出 **单件 MCP vs 多体总装** 的当前断层，以及 `mcp_config.json` 尚为空的现状。
3. 构建并落地项目级 MCP 配套 Skill：[aether-cad-spec-modeling](file:///G:/newcad/.agents/skills/aether-cad-spec-modeling/SKILL.md)：
   - [SKILL.md](file:///G:/newcad/.agents/skills/aether-cad-spec-modeling/SKILL.md)：6 阶段规范驱动建模工作流 + 10 条建模铁律 + 诚实能力路由表；
   - [mcp-tool-playbook.md](file:///G:/newcad/.agents/skills/aether-cad-spec-modeling/references/mcp-tool-playbook.md)：29 个 `aether-mcp` 工具分工手册、`~/.gemini/config/mcp_config.json` 挂载模板、以及必须补齐的 4 个总装/连通/风道 MCP 扩展规格；
   - [spec-to-contract-checklist.md](file:///G:/newcad/.agents/skills/aether-cad-spec-modeling/references/spec-to-contract-checklist.md)：机读 `spec_contract.json` 标准契约 Schema 与 **五维物理核验矩阵**（干涉 + 防悬空紧固 + 电气拓扑 + 热风道密封 + 命名图纸）；
   - [cad-visual-verification.md](file:///G:/newcad/.agents/skills/aether-cad-spec-modeling/references/cad-visual-verification.md)：AETHER-CAD 单件 VLM/真轴剖切 + CATIA V5 交互式桌面抽检规范；
   - [audit_spec_cad.py](file:///G:/newcad/.agents/skills/aether-cad-spec-modeling/scripts/audit_spec_cad.py)：零外部依赖的 Python 自动化审计门禁脚本。
4. 在未作弊硬编码条件下，使用 [audit_spec_cad.py](file:///G:/newcad/.agents/skills/aether-cad-spec-modeling/scripts/audit_spec_cad.py) 对现有 `G:\newcad\exports\fsec_battery` 执行双模式实测验证：
   - 无契约模式：扫描 `STEP=67, SVG=13`，检出 `P0=11, P1=25, P2=67, INFO=1`；
   - 挂载 FSEC `spec_contract.json` 测试：扫描 `STEP=67, SVG=13`，检出 `P0=13, P1=31, P2=67, INFO=1`（精准命中包络偏差 `-5.0 mm`、`HV-CON-01` 精确 B-Rep 退化、6 个 L1 子装配缺失、70.17 vs 77.0 kg 质量偏差、35 个活跃件质量漂移、`BAT-ROD-01` 33.7 MB、`STD-F-01` 6.6 MB、8/10 三视图越界与 3/3 剖面错轴无标注）。

---

## 二、深度根因分析：为什么会出现这么多问题？

1. **跳过“单件 MCP + VLM 闭环”，直接手写 3,700+ 行过程式装配代码（全程“盲画”）**：
   - `aether-mcp` 已有 `aether_audit_geometry_health`、`aether_render_multiview_vlm_sheet`、`aether_render_section_cut`、`aether_mass_properties` 等单件闭环工具，但当时全局 `~/.gemini/config/mcp_config.json` 为空未挂载，且 29 个工具仅服务“单一工作区实体”，未对 `BAT-BUS-01`、`THM-FIN-01`、`THM-FAN-01`、`BOX-LID-01` 逐件出图人工看图即全部进总装；导致极耳短路、翅片装反、盖板碎网格等一眼可见的问题在最后开 CATIA 时才集中爆雷。
2. **用 `hard_clashes == 0` 替代“工程正确性”（只检碰撞不检连接）**：
   - BVH 三态干涉矩阵只证明了“零件没有互相穿模”。空气中悬停、离目标端子差 4 mm 没接上、线束停在半空、底板支架缺螺栓、散热基板面向下堵死进风孔，这些在 BVH 里全部表现成完美绿灯 `hard_clashes = 0`。
3. **违背 §1.1 全局主基准原则，先局部建模后平移/旋转**：
   - 大量特征绕局部原点构型后再套偏移或旋转，直接酿成：底板裙边伸到 `Z=-25..0` 踩穿 `Z=0` 基准面、冷板翅片方向颠倒、`HV-CON-01` 被推到端板外空气中露出 O 型圈、`HV-CON-02` Z 向与端板开孔错位 4 mm、`BOX_X` 与契约相差 `-5.0 mm`。
4. **静默降级、硬编码质量账本与宽松断言掩盖真问题**：
   - OCCT 多次布尔后静默落回 `FACETED_BREP` 未触发门禁；M5 拉杆导出三角化实体膨胀到 `33.7 MB`；`THM-FIN-01` 几何质量高达 `6.79 kg`（面积 `2.313 m²`）而 BOM 字段硬编码写 `1.20 kg`；集成测试 `fsec_battery_eval.rs` 使用 `>= 770` 等下界放行；SVG 投影未自适应缩放 `420×297` 图框，剖面切图固定只切 `Z=` 水平面且无任何尺寸标注。
5. **缺少“机读契约 + 自动化门禁脚本 + 配套 Skill”**：
   - 仅有自然语言需求手册时，模型容易靠局部凑参数跑通单测；必须在写第一行几何代码之前就把规范固化成 `spec_contract.json` 与强制执行的工作流 Skill。

---

## 三、已固化的后续建模工作流与 MCP 配套 Skill 架构

为保证后续新项目与本轮 FSEC 修复不再重蹈覆辙，已确立 **6 阶段工作流** 并封装至 [aether-cad-spec-modeling](file:///G:/newcad/.agents/skills/aether-cad-spec-modeling/SKILL.md)：

1. **Stage 0 · 规范机器化（Spec Contract）**：拆解 M/S/O 条款为 `spec_contract.json`，在开工前对照 [CAPABILITY_SCOPE.md](file:///G:/newcad/docs/CAPABILITY_SCOPE.md) 明确声明 `not_covered`（禁止拿简化代替达标）。
2. **Stage 1 · 骨架基准与公差链冻结（Skeleton First）**：锁定全局唯一原点基准（如 `X=0/Y=0/Z=0`）与 `FIT >= tol_chain` 正余量，先定通道与公差再放实体。
3. **Stage 2 · 关键单件 MCP + VLM 逐件闭环**：通过 `aether-app --mcp-stdio` 逐件执行 **原位构型 → `aether_audit_geometry_health` → `aether_render_multiview_vlm_sheet` 读图 → `aether_render_section_cut`（按当前能力+扩展竖向剖轴要求核槽深/壁厚）→ `aether_mass_properties`（偏差 >3% 阻断）→ `aether_export_manufacturing_bundle` + STEP 回读防退化**。
4. **Stage 3 · 五维物理装配核验（5D Physical Gate）**：在 BVH 三态之外强制加查 **防悬空（表面间隙 ≤ 0.05 mm）与同轴紧固件配对、电气串并联连通/不短路/传感器穿心、热流道与密封闭合、BOM 命名与真分层 NAUO**。
5. **Stage 4 · 机检与真软件交互抽检**：强制运行 `python .agents/skills/aether-cad-spec-modeling/scripts/audit_spec_cad.py --export-dir ... --contract ... --strict`，并在桌面 CATIA 抓取外部 7 视角 + 隐盖/侧板剖切图逐张审查。
6. **Stage 5 · 零宽松门禁与双栏交接**：测试断言改用精确匹配，所有产物状态按 `PASS` / `FAIL(P0/P1/P2)` / `not_covered` 诚实入账。

> **关于 `crates/aether-mcp` 当前自身局限的诚实说明**（已同步写入 [mcp-tool-playbook.md](file:///G:/newcad/.agents/skills/aether-cad-spec-modeling/references/mcp-tool-playbook.md)）：
> 目前 `aether-mcp` 的 29 个工具面向**单一工作区实体**，尚无独立的多体装配上下文工具，且 `aether_render_section_cut` 仅支持 `section_z_mm` 水平剖切。因此当前采用 **“单件走 `aether-mcp` VLM 闭环 + 装配后走 `audit_spec_cad.py` 与五维检查”**，待后续在 `aether-mcp` 补齐 `aether_audit_assembly_5d`、`aether_audit_svg_drawings`、`aether_render_section_cut_plane` 与 CLI 批处理通道（对齐 [CLI_PLAN.md](file:///G:/newcad/docs/CLI_PLAN.md)）后实现全链 MCP 闭环。

---

## 四、当前还存在的全量问题台账（CATIA 截图 + 源码 + 脚本三重实证）

> 下文所有几何数值、源码行号与检测统计均经 CATIA 截图目视、`fsec_battery.rs` / `fsec_battery_manifest.json` 源码核查以及 `audit_spec_cad.py` 实测确认。

### 4.1 P0 级致命缺陷（影响电气安全、散热功能、结构承力、密封合规与图纸可读性）

| 编号 | 模块 / 件号 | 客观缺陷描述（含实测坐标 / 偏差） | 源码 / 产物位置 | 视觉与脚本证据 |
|---|---|---|---|---|
| **P0-1** | `BAT-BUS-01`（模组汇流排与极耳） | 1) 汇流排 Y 宽 `30 mm`（`Y ∈ [50.5..80.5]`），同时盖住同一电芯 `tab_neg [40.5..54.5]` 与 `tab_pos [76.5..90.5]` **直接发生同芯正负极短路**（`k=0, 2..12`）；<br>2) 底面处于 `Z=191.35..193.85` 浮空于极耳顶面 `Z=191.25` 之上 `+0.10..+2.30 mm`；<br>3) `Cell_15` / `Cell_16` 及奇偶排间过渡完全漏接；<br>4) LOD200 极耳缺少规范 §3 要求的 S 弯应力缓解与 4 mm 自由段。 | `fsec_battery.rs:702-730`, `2682-2691` | [sub_01_mod_iso.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/sub_01_mod_iso.png)<br>[sub_02_mod_side.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/sub_02_mod_side.png) |
| **P0-2** | `THM-FIN-01` / `THM-PLATE-01`（冷板与风道） | 1) `THM-FIN-01` **上下装反**：6 mm 实心基板置于底部 `Z=8..14`，直接从包内盖死底板 `2×100×124` 进风口，20 mm 翅片反而朝上顶到 `THM-PLATE-01`；<br>2) `THM-PLATE-01`（`Z=34..37`）是一整块无开口实心平板，彻底阻断底部进风向顶部风道的对流路径；<br>3) 翅片总换热面积达 `2.313 m²`（超出 `0.55 m²` 达 4.2 倍），几何真实质量 `6.79 kg`，清单 `register_master` 却硬编码 BOM 质量为 `1.20 kg`。 | `fsec_battery.rs:1195-1230`, `2060`, `2970-2974` | [view_07_bottom.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/view_07_bottom.png)<br>[sub_06_thm_bottom.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/sub_06_thm_bottom.png) |
| **P0-3** | `THM-FAN-01`（顶部出风风扇） | `120×120` 风扇放在箱盖 `120×124` 出风口正上方（X 向搭接余量 `0.0 mm` 随时跌落），无外扩固定法兰与 M4 安装角孔、底面落于 `Z=254.05..279.05` 高出 `BOX_Z=254` 外廓、内部缺少扇叶与防卷护网结构。 | `fsec_battery.rs:930-935`, `1232-1242`, `2975-2982` | [view_01_iso.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/view_01_iso.png)<br>[sub_05_thm_iso.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/sub_05_thm_iso.png) |
| **P0-4** | `BOX-BOT-01` / `BOX-BRK-01` / 壳体主基准与承力 | 1) 底板在 `Z=-25..0` 伸出四圈下垂裙边，**直接违反 §1.1 `Z=0` 基准面与禁负向凸出规定**；<br>2) 4 处支架安装 `φ11` 孔位于底板裙边 `Z=-12.5`，与 `BOX-BRK-01` 支架实际高度 `Z=30` **垂直错位达 `42.5 mm`**；<br>3) `BOX-BRK-01` 竖直翻边与 `BOX-SIDE-01` 侧板之间只有贴面没有 1 颗连接螺栓或铆螺母。 | `fsec_battery.rs:800-823`, `1091-1111`, `2843-2868` | [view_02_front.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/view_02_front.png)<br>[view_07_bottom.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/view_07_bottom.png) |
| **P0-5** | 气密防护与接插件安装（`BOX-SIDE` / `HV-CON`） | 1) 左右侧壁 `Side_PassBore` / `SideRH_PassBore` 留有 `4×φ25` **完全敞开的贯通工艺孔**，无闷盖/格兰头密封（直接丧失 IP65/防烟火密封）；<br>2) `HV-CON-01` 高压连接器被置于前端板外 `[bx+0.05..bx+40.05]`，导致 O 型圈密封槽裸露在空气中失效；<br>3) `HV-CON-02` 放置高度 `Z=185..207` 与端板开口 `End_SigHole (Z=189..211)` **Z 向偏心 4 mm**。 | `fsec_battery.rs:988-1040`, `1244-1262`, `1446-1451`, `3054-3069` | [view_01_iso.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/view_01_iso.png)<br>[sub_08_cab_side.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/sub_08_cab_side.png) |
| **P0-6** | 高低压器件、铜排及线束大面积悬空与断路 | 1) `LV-TSAL-01` 裸飘在箱外 `[bx+220, by/2, 350]` 空中，撑大总成外包络且无任何支架；<br>2) `Hv_HVD (Z=143)`、`Lv_BMS_Master (Z=149)`、`Lv_BSPD_Board (Z=149)`、`Hv_MSD (Z=189..229)`、模组从机 `BMS_Slave (Y=-17..-2)` 及 `NTC_7/8 (Y=-1.8)` **无立柱/支架直接悬浮**；`HV-FR4-01` 绝缘底板 `0` 个安装孔；<br>3) 高压主铜排 `HV_BusU2` 悬在 `Z=105..106.5` 高于 `AIR` 铜柱顶 `101.1`，且绕过 `HV-CS-01` φ24 穿心孔与 `HV-FU-01` 熔断器；<br>4) 全包 4 条 `CAB-*` 线束管道两端悬断在空气中，未接入接插件与继电器。 | `fsec_battery.rs:2760`, `2985-3093` | [view_03_back.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/view_03_back.png)<br>[view_11_interior_hv_front.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/view_11_interior_hv_front.png)<br>[sub_03_hv_iso.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/sub_03_hv_iso.png)<br>[sub_04_hv_top.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/sub_04_hv_top.png)<br>[sub_07_cab_iso.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/sub_07_cab_iso.png) |
| **P0-7** | 箱体包络、公差余量与隔板隔火不足 | 1) 实测包络 `869.2 × 322.0 × 254.0 mm` 与工程契约基准 `874.2 × 322.0 × 254.0 mm` 存在 `delta_X = -5.0 mm` 漂移；<br>2) `FIT_X = 0.0 mm` 零装配余量，无法吞吐模组 `±4.20 mm` 累加公差；<br>3) `BOX-SEP-01` 垂直隔板总高 `190 mm`（`Z=37..227`），顶端低于电芯极耳（`228.25`）与汇流排（`230.85`）。 | `fsec_battery_manifest.json:19, 36-40`, `fsec_battery.rs` | `audit_spec_cad.py` (`ENVELOPE_DRIFT`)<br>[view_08_nolid_iso.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/view_08_nolid_iso.png) |
| **P0-8** | 2D 三视图 SVG 大面积出界裁剪 | **8/10 份** 三视图 SVG 投影元素超出 `420 × 297` 图框并触发负坐标裁剪（仅 `BOX-BRK-01` 与 `BAT-BUS-01` 未越界），例如 `BOX-LID-01` 有 `10,777/14,608` 图元出界（`bbox=[10, -311.61, 1411.84, 287]`）、`BOX-BOT-01` `1,286/1,803` 出界、`BOX-SIDE-01` `550/758` 出界、`BAT-CELL-01` `65/430` 出界且漏绘极耳。 | `exports/fsec_battery/drawings/*.svg` | `audit_spec_cad.py` (`SVG_OUT_OF_VIEWBOX`, 8 个 P0) |
| **P0-9** | 关键密封件退化 & 单件体量失控 | 1) 盖板 `BOX-LID-01`（`3.05 MB`）与 `HV-CON-01` **降级为水密 `FACETED_BREP`（CATIA 表面布满碎裂三角蛛网）**；<br>2) 拉杆 `BAT-ROD-01` 单件 STEP 达 **`33,724,600 B`（32.2 MB）**、盖板螺栓 `STD-F-01` 达 **`6,611,327 B`（6.3 MB）**，均突破 5 MB 单件预算；且 `BAT-ROD-01` 实为带六角头螺栓而非手册要求的双头螺柱，装配态退化为 `169.3 mm` 光杆且缺少垫片。 | `fsec_battery_manifest.json`, `parts/BAT-ROD-01*`, `parts/BOX-LID-01*` | [view_01_iso.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/view_01_iso.png)<br>`audit_spec_cad.py` (`STEP_SIZE_BUDGET` ×2, `FACETED_BREP_DEGRADATION`) |

### 4.2 P1 级严重规范与工程交付缺陷

| 编号 | 模块 | 客观缺陷描述 | 实测依据 |
|---|---|---|---|
| **P1-1** | STEP `PRODUCT` 命名违规 | 全套共 **17 个** STEP `PRODUCT` 使用布尔中间临时名或内部名，而非 BOM 件号（Unified 总装含 14 个：`BMS_SubM3`, `Bot_SubRivet`, `Brk_SubM10`, `Bus_UnionB2`, `Cell_PlusTabNeg`, `EP_SubPocket`, `End_SubSig`, `Fan_UnionStrut`, `HV_BusU2`, `Lid_SubVlv`, `Sep_UnionEarR`, `SideRH_SubRivet`, `Side_SubRivet`, `Tray_SubM5` 等）。 | `audit_spec_cad.py` (`BAD_PRODUCT_NAME`) |
| **P1-2** | 扁平 `NAUO` 装配树 | Unified 总装内所有 **777 个 `NEXT_ASSEMBLY_USAGE_OCCURRENCE` 全部扁平直挂单父节点 `BAT-ASM`**，完全缺少 `BAT-MOD-ASM` / `BOX-ASM` / `THM-ASM` / `HV-ASM` / `LV-ASM` / `CAB-ASM` 6 个 L1 子装配层级节点；CATIA 打开 `BAT-MOD-ASM` 弹出 `Part53..62` 未保存告警。 | `audit_spec_cad.py` (`FLAT_ASSEMBLY_TREE`, `MISSING_SUBASSEMBLY_NODE` ×6)<br>[diag_now.png](file:///G:/newcad/docs/evidence/fsec_battery_catia_20261209/diag_now.png) |
| **P1-3** | 剩余 6 个 `FACETED_BREP` 主件 | 全清单 `59` 个主件中 `51` 精确 B-Rep / `8` 多面体（总装 53 PRODUCT 内 `45 MANIFOLD / 7 FACETED`）：除 P0 密封/接口件外，还包括 `BOX-VLV-01`、`BAT-ROD-01` 及 `STD-F-01 / M10-01 / M5-01 / RN-M5`。 | `fsec_battery_manifest.json:50-51` |
| **P1-4** | 混用 LOD 且热仿真包 `THM-MOD-LOD100` 缺关键体 | 同包实例混用 `['LOD100', 'LOD200']`；面向 Fluent 的 `THM-MOD-LOD100_热仿真单模组.stp` 省略电芯正负极耳、`cell/pos/neg` 三分体接口与汇流排，无法直接做电-热耦合导热仿真。 | `audit_spec_cad.py` (`MIXED_ACTIVE_LOD`), `subassemblies/THM-MOD-LOD100*.stp` |
| **P1-5** | 3 份剖面 SVG 切向与标注双失 | `BOX-LID-01_盖板密封槽剖面.svg` (`Z=238.50`)、`BAT-EP-01_端板拉杆耳剖面.svg` (`Z=27.00`)、`THM-FIN-01_散热翅片截面.svg` (`Z=16.00`) 全部错误采用 `Z=` 水平切片（无法表达槽深、耳厚与翅片高度截面），且均**缺少工程尺寸/公差标注文本**（每张仅 1 条 `SECTION A-A ...` 标题）。 | `audit_spec_cad.py` (`SECTION_MISSING_DIMENSIONS` ×3, `SECTION_WRONG_CUT_AXIS` ×3) |
| **P1-6** | BOM 与几何质量严重漂移 | 清单 `total_bom_mass_kg = 70.17 kg`（`geom = 72.32 kg`）偏离原需求 CSV 口径 `77.0 kg`；**35 个活跃件** 几何质量与 BOM 标称偏差超 `5%`（如 `THM-FIN-01` 几何 `6.79` vs BOM `1.20 kg`；`BOX-LID-01` 几何 `3.53` vs BOM `2.00 kg`；`BAT-BUS-01` 偏差 61%；`BAT-NTC-01` 偏差 93%）。 | `audit_spec_cad.py` (`MASS_BUDGET_MISMATCH`, `PART_MASS_DRIFT`) |
| **P1-7** | 紧固辅件缺失与测试门禁宽松 | 8.8 级振动所需的平垫片与弹垫全未建实体/实例化；`crates/aether-app/tests/fsec_battery_eval.rs` 仅验证 `total_pack_instances >= 770` 等宽松区间，缺防悬空、串并连通、风道连续、密封闭合断言。 | `tests/fsec_battery_eval.rs` |

### 4.3 P2 级一般缺陷与能力边界（`not_covered`）

1. **P2-1 STEP 元数据日期硬编码**：全部 67 个 `.stp` 文件 `FILE_NAME` 均写死 `'2026-11-26T00:00:00'` 或 `'2026-11-29T00:00:00'`，与真实生成日期不符（`audit_spec_cad.py` 检出 `STALE_STEP_TIMESTAMP` ×67）。
2. **P2-2 图纸标准化与 DXF 同步审计**：2D 三视图在修正 `viewBox` 缩放的同时，需逐张复核极耳特征完整度（`BAT-CELL-01`）及标题栏材料/图号与 BOM 一致性。
3. **能力边界保留项（`not_covered`）**：CATIA 原生 `.CATPart/.CATProduct` L3 历史特征树与 `PUB_AXIS` 约束、`SE3D/3DXML` 轻量化容器、40 份 PDF 六段式件卡、沿表面爬电测地线（当前仅空间欧氏间隙）、Ansys Fluent 共节点体积网格与流体域抽取、`aether-mcp` 多体装配与批处理 CLI（[CLI_PLAN.md](file:///G:/newcad/docs/CLI_PLAN.md)）均仍属待开发或外部软件边界项。
