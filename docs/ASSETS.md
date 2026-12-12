# 展示图清单（ASSETS）

README 里用的图全部是**仓库内的真实产物**，没有渲染的概念图、没有 AI 生成图、没有 PS 过的"效果图"。
本文件记录每张图的来源路径、原始尺寸、压缩参数和它能证明什么。

约束（下一个人加图时照做）：

- 宽 **1280**（高度按比例），单张 **≤ 250 KB**；
- 只从 `docs/evidence/` 里已有且**已入库**的图派生，不新造图；
- 每张图必须能回答"这张图证明了什么"，答不上来就不要放。

---

## 1. 图片清单

| # | 文件 | 来源（仓库内路径） | 原始尺寸 / 大小 | 输出尺寸 / 大小 | 处理 |
|---|---|---|---|---|---|
| 1 | [`battery-module-iso.jpg`](./assets/battery-module-iso.jpg) | `docs/evidence/fsec_battery_verify_20261209/L4_A1_iso_modasm.jpg` | 3064×1804 / 473,968 B | 1280×754 / 115,862 B | LANCZOS 缩放到宽 1280 → JPEG q82、progressive |
| 2 | [`battery-nolid-iso.jpg`](./assets/battery-nolid-iso.jpg) | `docs/evidence/fsec_battery_verify_20261209/L4_N01_iso_nolid.jpg` | 3064×1804 / 230,169 B | 1280×754 / 48,594 B | 同上 |
| 3 | [`battery-l4-iso.jpg`](./assets/battery-l4-iso.jpg) | `docs/evidence/fsec_battery_verify_20261209/L4_F01_iso_lidon.jpg` | 3064×1804 / 183,308 B | 1280×754 / 38,913 B | 同上 |
| 4 | [`battery-fin-specimen.jpg`](./assets/battery-fin-specimen.jpg) | `docs/evidence/fsec_battery_verify_20261209/L4_S07_iso_fin_specimen.jpg` | 3064×1804 / 141,615 B | 1280×754 / 26,352 B | 同上 |
| 5 | [`workbench.png`](./assets/workbench.png) | `docs/evidence/gui_waves/W8/screenshots/1440x900_light.png` | 1440×900 / 208,353 B | 1280×800 / 137,523 B | LANCZOS 缩放到宽 1280 → 256 色 palette PNG（保文字锐度；直接存 PNG 会到 320 KB，超限） |
| 6 | [`cli-json.png`](./assets/cli-json.png) | 由 [`render_cli_card.py`](./assets/render_cli_card.py) 从**真实 stdout** 渲染 | — | 1015×565 / 34,805 B | Pillow ＋ Consolas 13px，深色卡片 |

---

## 2. 每张图证明了什么

1. **`battery-module-iso.jpg`（16 芯模组子装配）**
   证明三件事：① 导出的 STEP 能被 CATIA V5 打开且不炸；② 装配树里是 **BOM 件号**
   （`BAT-EP-01` / `BAT-INS-01` / `BAT-CELL-01` / `BAT-PAD-01` / `BAT-GRP-01`），不是 `Part1`/`SubPocket`
   这类布尔中间名；③ 电芯堆叠、绝缘片、汇流排是**真几何**，不是空壳占位。
   对应门禁：L2（`exact 63/63`、违规 `PRODUCT` 名 0）。

2. **`battery-nolid-iso.jpg`（无盖总装）**
   证明装配树是**真分层**（`BAT-MOD-ASM`/`BOX-ASM`/`THM-ASM`/`HV-ASM`/`LV-ASM`/`CAB-ASM` 六个 L1，
   `NAUO_L1_1…6`），且箱内的风扇、汇流排、高压接插件在无盖状态下可见、不是"贴图"。
   这张图替代的是 CATIA 里的交互式 *Hide*——仓库里用**精确布尔派生的无盖 STEP**（`exports/fsec_battery/l4/BAT-ASM_NoLid_无盖总装.stp`）实现，
   因为 CATIA 的 Hide/Section 无法脚本化。注意 `exports/` 按 `.gitignore` 不入库，这个文件要用
   `bash tools/fsec_gate.sh --full`（或 FSEC 流水线）在自己机器上重生成。

3. **`battery-l4-iso.jpg`（带盖整包）**
   证明交付件是封闭的整包：869.2×322×254 mm 包络、密封箱体、安装支架、面板接插件到位。
   对应数字：统一 STEP 5,589,215 B / 861 实例 / 63 master。

4. **`battery-fin-specimen.jpg`（冷板翅片剖面试样）**
   证明"派生审图物"这条路走得通：从总装做精确布尔求交得到 80 mm 立方窗口，用来人工量翅片-基板接触与槽深。
   它服务的是 P0-2（冷板/翅片面积 2.3127 → 0.571457 m²、`channel_sight_fraction` 0.6 → 1.0、
   基板 gap 0.0）——这些数字在 `docs/FSEC_BATTERY_HANDOVER.md` §三。

5. **`workbench.png`（Workbench UI）**
   证明界面里**诚实状态是显式的**：右侧橙色两条写着"质量由〔默认 7850 kg/m³〕推导，属估算而非材料实测"和
   "惯量张量（世界原点）不可用（原因：the owning backend has no second-moment integrator …；the inertia tensor
   is unknown, not zero）"。也就是说，做不到的字段**不填 0 冒充**。
   另一条信息是左侧构造时间线（L1…L5 每步的体积增量与水密状态）和底部步进条。

6. **`cli-json.png`（CLI 的 stdout）**
   证明"一条命令恰好一个 JSON 信封"这个契约：`version` 与 `steps --pretty` 两条命令的**完整、逐字**输出
   （未截断）。`steps` 是 `eval` 的投影视图（`view: "projection"`），所以图上出现的几何量
   （`volume_after_mm3: 4000.0`、`watertight: true`）就是内核返回值本身。

---

## 3. 为什么没有用 W9 的 `key_shots`

`docs/evidence/gui_waves/W9/key_shots/` 下 8 张是 **W9 交互审计的原始截图**（`01_after_menu_visible_headless.png`、
`06_context_menu_portaled.png` 等），它们全部**带着打开的菜单/右键面板**——因为审计目的就是"点开这个控件之后是否可见"。
拿菜单挡着工具栏的图当门面会误导读者，所以改用 **W8 布局/主题审计**的 `1440x900_light.png`（干净、无弹层、1440×900）。
W9 的图仍在仓库里，作为交互审计证据，只是不作为展示图。

## 4. 为什么 `cli-json.png` 是渲染的

它不是伪造的终端：文本来自真实二进制（`446fd24`，2026-12-12）的 stdout，逐字写入 `render_cli_card.py`，
脚本可重跑复现同一张图。之所以渲染成图而不是直接贴代码块，是因为 README 里同时给了**可复制的代码块**——
图负责"一眼看清"，代码块负责"能复制去验证"。

未采用 `eval --pretty` 作图：它的完整输出是 523 行 / 5,850 字节，塞进一张图必然要截断，而截断容易被误读成"全部输出"。
改用同一进程、同一信封、同一 `dispatch_http` 返回的 `steps` 投影（24 行，可完整呈现）。

## 5. 重新生成（幂等）

```bash
PY="C:/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/python.exe"

# 1–4：CATIA 实机图缩放
"$PY" - <<'EOF'
from PIL import Image
jobs = [
 ("docs/evidence/fsec_battery_verify_20261209/L4_A1_iso_modasm.jpg", "docs/assets/battery-module-iso.jpg"),
 ("docs/evidence/fsec_battery_verify_20261209/L4_N01_iso_nolid.jpg", "docs/assets/battery-nolid-iso.jpg"),
 ("docs/evidence/fsec_battery_verify_20261209/L4_F01_iso_lidon.jpg", "docs/assets/battery-l4-iso.jpg"),
 ("docs/evidence/fsec_battery_verify_20261209/L4_S07_iso_fin_specimen.jpg", "docs/assets/battery-fin-specimen.jpg"),
]
for src, dst in jobs:
    im = Image.open(src)
    im.resize((1280, round(im.size[1] * 1280 / im.size[0])), Image.LANCZOS).save(
        dst, "JPEG", quality=82, optimize=True, progressive=True)
EOF

# 5：UI 截图（palette PNG 才压到 250 KB 以下）
"$PY" - <<'EOF'
from PIL import Image
im = Image.open("docs/evidence/gui_waves/W8/screenshots/1440x900_light.png").convert("RGB")
im.resize((1280, 800), Image.LANCZOS).quantize(
    colors=256, method=Image.MEDIANCUT, dither=Image.FLOYDSTEINBERG).save(
    "docs/assets/workbench.png", optimize=True)
EOF

# 6：CLI 卡片（脚本里内嵌了真实 stdout）
"$PY" docs/assets/render_cli_card.py
```

## 6. 未采用的候选图（以及原因）

- `L4_S01_iso_lidsec.jpg`、`L4_S03_iso_lid_specimen.jpg`（箱盖剖切/试样）：构图是一块板材，读不出"这是电池箱"，
  信息量低于翅片试样。
- `L4_A4_iso_hvasm.jpg`（高压子装配）、`L4_01…07`（R4 的低清 525×700 历史图）：前者与第 2 张信息重叠，
  后者分辨率不足（`L4_REVIEW.md` 已把它标为"历史对照，不再作证据"）。
- 其余 22 张实机图仍在 `docs/evidence/fsec_battery_verify_20261209/`，逐张看图要点见 `L4_REVIEW.md`。
