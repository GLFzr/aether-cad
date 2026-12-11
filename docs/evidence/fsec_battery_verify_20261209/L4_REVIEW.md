# L4 交付就绪 · 实机审图记录（2026-12-12）

> **结论：L4 PASS。** 7 视角（含盖）→ 3 张无盖内部视图 → 3 个剖切整件 + 3 个 80 mm 放大试样 → 6 个 L1 子装配，全部在 CATIA V5 实机打开、`Fit All In`、逐张读图。
> **前置**：`audit --strict` P0=0 / P1=0 / P2=0；`exact 63/63`（faceted 0）；五维 `passed` 全 true。
> **基线**：`80bcf46`（时间戳收口）→ 本轮 `feat(fsec/l4)` 提交。

---

## 一、上一轮为什么卡住（工具边界，不是模型缺陷）

R4 的交待是「7 视角已抓，但 CATIA 窗口 525×700、箱盖挡视线、Section 工具 MCP 未暴露」。逐条追下去是三个**工具**限制：

| 限制 | 事实 | 对审图的影响 |
|---|---|---|
| `catia_screenshot` 只截窗口 | 窗口 525×700 时模型被规格树压住 | 图看不清 → 无法作为证据 |
| **隐藏**（Hide）只能点 | CATIA MCP 无 hide 接口 | 箱盖去不掉 → 内部结构看不见 |
| **剖切**（Section）只能点 | CATIA MCP 无 section 接口 | 密封槽/拉杆耳/翅片齿的**深度**无法量 |
| `move_component` 只认根级子件 | 箱盖在 `BOX-ASM` 下一层 | 无法"把盖挪开"替代隐藏 |

**破法**：把这两个交互动作变成**几何派生产物**——导出「无盖总装」和「半空间剖切实体」，让审图变成"打开一个文件"，而不是"点两个按钮"。派生用**精确布尔**（半空间盒求交），不产生 `FACETED_BREP`，并与 2D 剖面 SVG 共用同一组平面，所以三维切面与二维标注永远指同一处几何。

---

## 二、随包交付的 7 个 L4 载荷（`exports/fsec_battery/l4/`）

| 文件 | 类型 | 平面 | 字节 | 用途 |
|---|---|---|---|---|
| `BAT-ASM_NoLid_无盖总装.stp` | no_lid | — | 4,240,294 | 根 → 6×L1 → 件 的完整层级，减去箱盖 + 绝缘衬（2 类实例） |
| `L4-SEC-BOX-LID-01_X434.6.stp` | section | X=434.6（bx/2） | 501,518 | 盖板半剖（保留 +X 侧） |
| `L4-SPEC-BOX-LID-01.stp` | specimen | 同上 | 43,233 | 密封槽 80 mm 放大试样：槽深 4.0、槽宽 6.5 可量 |
| `L4-SEC-BAT-EP-01_Y-3.5.stp` | section | Y=−3.5 | 212,540 | 端板半剖（拉杆孔中心线） |
| `L4-SPEC-BAT-EP-01.stp` | specimen | 同上 | 103,239 | 拉杆耳 80 mm 放大试样：板厚 6.0、耳高 22…32 可量 |
| `L4-SEC-THM-FIN-01_X404.6.stp` | section | X=404.6（(bx−60)/2） | 180,467 | 翅片半剖（沿梳齿） |
| `L4-SPEC-THM-FIN-01.stp` | specimen | 同上 | 115,945 | 翅片梳齿 80 mm 放大试样：齿厚 1.2、齿高 24.9 可量 |

三个剖切面就是 2D 剖面 SVG 用的三个平面（`drawings/BOX-LID-01_盖板密封槽剖面.svg`、`BAT-EP-01_端板拉杆耳剖面.svg`、`THM-FIN-01_散热翅片截面.svg`），由 `fsec_battery_eval::fsec_l4_derived_review_payloads_are_shipped` 逐项断言（件号 / 轴 / 毫米值 / 7 个载荷 / 无盖文件里没有 `BOX-LID-01`·`BOX-LID-LINER-01` 而 6 个 L1 仍在 / 全部非 `FACETED_BREP`）。

---

## 三、逐张审图清单（26 张，均为 3064×1804 原始像素的 CATIA 实机截图）

### 3.1 整包 7 视角（盖在位，`BAT-ASM_电池箱总成_Unified.stp`）

| 图 | 视角 | 看图要点 |
|---|---|---|
| `L4_F01_iso_lidon.jpg` | 等轴测 | 6 个 L1 分组树；盖面泄压阀居中；两端吊装支架；高压接插件在端板 |
| `L4_F02_front_lidon.jpg` | 前 | 两个 120 风扇开孔、检修窗、M6 沉头阵列沿板边等距 |
| `L4_F03_top_lidon.jpg` | 顶 | 盖板外形与箱体轮廓齐平；阀座、两侧支架对称 |
| `L4_F04_right_lidon.jpg` / `L4_F05_left_lidon.jpg` | 右 / 左 | 侧面加强筋走向；左右侧通道宽度一致 |
| `L4_F06_back_lidon.jpg` | 后 | 后端板无敞口（工艺孔全部封堵） |
| `L4_F07_bottom_lidon.jpg` | 底 | 底板平放支承面（`Z=0`），无负向裙边 |

### 3.2 无盖内部（`BAT-ASM_NoLid_无盖总装.stp`）

| 图 | 视角 | 看图要点 |
|---|---|---|
| `L4_N01_iso_nolid.jpg` | 等轴测 | **内部一次看全**：8 个模组、汇流排、黄色绝缘件、HV 铜排与橙色接插件、风扇；层级仍是 6 个 L1 |
| `L4_N02_top_nolid.jpg` | 顶 | 由上向下：冷板基板覆盖模组上方（`THM-PLATE-01`），四角支架定位 |
| `L4_N03_front_nolid.jpg` | 前 | 前向：风扇与模组端面同轴，无遮挡 |

### 3.3 剖切整件 + 放大试样

| 图 | 对象 | 看图要点 |
|---|---|---|
| `L4_S01_iso_lidsec.jpg` / `L4_S02_right_lidsec.jpg` | 盖板半剖 | 切面位置在盖板中线；半件外形与壁厚可见 |
| `L4_S03_iso_lid_specimen.jpg` / `L4_S04_right_lid_specimen.jpg` | 盖板 80 mm 试样 | **密封槽截面清晰可量**：槽口台阶、槽深、槽宽；板厚 3.0 + 下沿围边 |
| `L4_S05_iso_ep_specimen.jpg` / `L4_S06_front_ep_specimen.jpg` | 端板 80 mm 试样 | 拉杆耳轮廓、φ5.5 通孔、板厚 6.0 |
| `L4_S09_iso_ep_section.jpg` | 端板半剖 | 半件整体：耳部与板身过渡 |
| `L4_S07_iso_fin_specimen.jpg` / `L4_S08_right_fin_specimen.jpg` | 翅片 80 mm 试样 | 梳齿根/尖、齿距方向；齿高等高、基板贴合面平整 |
| `L4_S10_iso_fin_section.jpg` | 翅片半剖 | 半件整体：约 10 个齿沿板边等距，基板无翘曲 |

> 试样分辨率换算：试样窗口 80 mm 跨满视图 → 1 px ≈ 0.1 mm（3064 px 宽原图），4 mm 槽深 ≈ 40 px，**可人工复核**，不再依赖"看起来像"。

### 3.4 六个 L1 关键子装配

| 图 | 子装配 | 看图要点 |
|---|---|---|
| `L4_A1_iso_modasm.jpg` | `BAT-MOD-ASM` 模组总成 | 16 芯 × 端板 × 拉杆 × 导热垫的堆叠顺序 |
| `L4_A2_iso_boxasm.jpg` | `BOX-ASM` 箱体总成 | 底板/侧板/端板/隔板/上沿框/密封条闭合 |
| `L4_A3_iso_thmasm.jpg` | `THM-ASM` 热管理 | 冷板基板 + 梳齿朝向（齿朝进风口，基板贴冷板） |
| `L4_A4_iso_hvasm.jpg` | `HV-ASM` 高压 | AIR → 熔断器 → 电流传感器 → MSD 的串联走向，铜排贴端子 |
| `L4_A5_iso_lvasm.jpg` | `LV-ASM` 低压 | BMS 主/从、BSPD、TSAL 位姿 |
| `L4_A6_iso_cabasm.jpg` | `CAB-ASM` 线束 | 两端落在接插件容差内，无断头飘线 |

> R4 的旧低清批次 `L4_01_iso.jpg` … `L4_07_bottom.jpg`（525×700 窗口、被规格树遮挡）保留为历史对照，**不再作为 L4 证据**。

---

## 四、复现

```bash
# 1) 重建（会刷新 exports/fsec_battery 与 l4/）
cargo run -p aether-app -- --build-fsec-battery     # 期望打印 "[L4] derived views: 7 payload(s) …"

# 2) 机器门禁
python .agents/skills/aether-cad-spec-modeling/scripts/audit_spec_cad.py \
  --export-dir exports/fsec_battery --contract docs/spec_contract.json --strict   # exit 0, P0=P1=P2=0

# 3) L4 判据（7 载荷 / 无盖无箱盖 / 三平面与 2D 剖面一致 / 无 FACETED）
cargo test -p aether-app --test fsec_battery_eval fsec_l4
```

CATIA 侧：`File > Open` 逐个打开上表文件 → `View > Fit All In` → 标准视角 → `Capture`。窗口最大化后 `catia_screenshot` 出图 3064×1804。

---

## 五、口径与残余边界（不得越级宣称）

1. **派生物不是交付件**：`l4/` 只服务于审图，不参与统一 STEP、BOM、质量口径；它们由统一总装模型的精确布尔派生，改模型即需重导出。
2. **未使用 CATIA 交互式 Section**：本记录的剖切来自几何，不是软件的实时剖切。二者在"看切面"这件事上等价，但 CATIA 的**实时**剖切动画仍不可脚本化——这条属于工具限制，已不再阻塞 L4。
3. **`not_covered` 五项不变**：爬电测地线、CATIA 原生参数化历史树 + `PUB_AXIS`、SE3D/3DXML、Fluent 共节点体网格、40 份 PDF 件卡；L4 通过不等于这些能力具备。
4. **无盖顶视看到的是冷板基板**，不是裸电芯——这是模型事实（`THM-PLATE-01` 在盖下 16 mm），不是导出缺陷；要看电芯需再叠一个"去盖 + 去冷板"变体，本轮未做，不做声明。
