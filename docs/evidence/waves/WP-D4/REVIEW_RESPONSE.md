# WP-D4 审查响应（Review response）

- 审查对象：`docs/evidence/waves/WP-D4/REVIEW.md`（独立审查，结论：有条件可信，2 阻塞 + 7 非阻塞）
- 响应分支：`task/WP-D4`；本文件逐条记录处理方式与证据。
- 复跑（收尾合并 `master b2cd361` 后）：见 §"复跑"。

## 阻塞项

### 阻塞 1（图纸错误）：自称第三角但俯视图在前视图下方

**处理：选 (b) 保持 THIRD ANGLE、把俯视图移到前视图上方**，即改成严格第三角：

- `layout_projected_views_with_section`：下排 `FRONT` + `RIGHT`（共享 Z、底边对齐）+ `ISO`；上排 `TOP`（在 FRONT **上方**）+ 剖面槽位（TOP 右侧）；`ThreeViewLayout` 新增 `section_origin`，剖面尺寸参与标准比例选择，避免出图越界。
- 测试不再钉死错误摆放：
  - `view_layout_is_projection_aligned`：断言 `top.origin.y >= front.origin.y + front.sheet_height()`（第三角），right 在 front 右侧，front/top 共 X、front/right 共 Y 基线。
  - `dxf_has_dimension_and_text`：**符号与摆位一致性**断言——标题栏 `TEXT` 必须含 `THIRD ANGLE`，且同一 DXF 里 `TOP VIEW` 标签的 y 坐标必须高于 `FRONT VIEW` 标签（从 DXF `TEXT` 的 group 10/20 解析，端到端）。
- 实测：`front=(97.93,61.00)`、`top=(97.93,232.77)`、`right=(261.52,61.00)`；`THIRD ANGLE printed=true`，`top_label_y > front_label_y`。

### 阻塞 2（自述失真）：三处口径订正

1. **"标准 R2000 结构" → "DXF R2000 (AC1015) 子集"**：REPORT 明列**不写**实体句柄 group 5、owner group 330、子类标记 group 100；并给出 DIMENSION 定义点约定（linear 70=0：`10`=尺寸线点、`13/14`=两尺寸界线原点；diameter 70=3：`10`=圆上点、`15`=圆心；radius 70=4：`10`=圆上点、`15`=圆心、`40`=引线长度；`42`=精确测量；`1001/AETHER` XDATA=来源标签）。同时**修掉实现里的两处错误**：直径 DIMENSION 不再重复输出 group 10；group 40 改为引线长度（不再写半径）。
2. **"CIRCLE/ARC/ELLIPSE" → 如实**：只有 `CIRCLE` / `ELLIPSE` 原生实体，**没有 ARC 实体**；部分可见/侧向闭合曲线回退为 `Polyline` 弦线；模块文档/代码注释里的 `ARC` 表述已全部删改。
3. **"A11 三个缺陷都修" → "A11 三项主症状已修，两项表示粒度残余未做"**：主症状 = X/Y 向孔圆 + 曲边原生、三视图共享比例/第三角对正、标题栏符号与摆位一致；残余（REPORT §5-3）= ①球/锥/环 silhouette 未生成；②部分可见曲线回退 polyline、无 ARC 实体。

## 非阻塞项（逐条处理）

| 审查项 | 处理 |
|---|---|
| 斜孔图两条未解释 HIDDEN_DASHED 椭圆 | **定位为夹具 bug，不是内核泄漏**：`create_cylinder` 的 `center` 是圆柱底面中心，原"45° 通孔"从板中面开始 → 实际是盲孔，其平底环是真实隐藏边。夹具已改为真正通孔（底面移到板下方、height=200），俯视图给出 **2 个**原生椭圆（近孔口 Visible / 远孔口 Hidden，半轴 5.6569×4.0 解析一致）；测试断言 2 个且层分布正确。原 REPORT §5-2"第二出口椭圆未做"表述撤销。广义内部参数环过滤（对所有闭合曲线、严格位于圆柱面轴向区间内部）保留。 |
| 尺寸源按数值匹配会张冠李戴 | REPORT §5-6 新增披露（数值撞车 → provenance 可能不是设计意图；`label/measured_value_mm/residual_mm` 保证数值真实；按几何位置绑定未做）。 |
| 草图约束不驱动几何 | REPORT §5-7 扩写：改 `distance(p0,p1,120→130)` 不会改 3D 模型，130 进 `unmatched_seeds`（诚实拒绝）；根因在 evaluator 忽略求解结果，属 WP-D4 写范围之外。 |
| `section_axis != 2` 无 A-A 剖切线 | REPORT §5-8 + 代码注释明确：A-A 线只在 Z 向剖面绘制。 |
| `SECTION_*` 报数是字符串计数 | 测试改为**按实体记录计数**（`0\nLINE\n8\n<layer>\n`）：hatch ≥20、SECTION_VIEW ≥50、SECTION_LINE ≥1 + A 标记 TEXT ≥2；REPORT/proven_red 同时给出实体数与字符串数（20/158/(1+2) vs 21/159/4）。 |
| Gate-S 提案覆盖面/期望下调 | `gate_s_case_draft.json` 的 `dxf_contains` 补计数口径说明；新增 `B-G-drawing-dims-housing-corpus` 冒烟用例（真实 `gbx45_housing.aether` 语料，≥1 尺寸 + 2xx，数值 oracle 留给门禁 owner 钉值）；`C-AUDIT-A11-hlr-xhole` 的 2→1 写明是"通孔两孔口投影重合"的去重设计选择（基线 0 在 2/1 下都红），并建议后续加圆心/半径断言。 |
| master 已到 `b2cd361` | 已 `git merge master`（merge commit `bf1dbe7`），随后复跑三 crate 全套。 |

## 复跑（收尾合并 master 后：`bf1dbe7` = b2cd361；`1105e37` = ce63ed1/WP-D5，server.rs 一处冲突已按“两组路由都保留”解决）

- `cargo test -j 1 -p aether-kernel -p aether-render -p aether-app`：**52 个测试二进制 / 264 passed / 0 failed / exit 0**（最终合并树，含 WP-D5；合并 WP-D5 前为 51/259）。
- 验收：`wp_d4_drawing` **6/6**、`wp_d4_drawing_export` **4/4** 全绿（`acceptance_kernel_green.txt`、`acceptance_app_green.txt`）。
- fmt / clippy：`cargo fmt --all -- --check` = 0；`cargo clippy -p aether-kernel -p aether-app --all-targets -- -D warnings` = 0（`fmt_check.txt`、`clippy.txt`）。
- 阻塞 1 修法的实测：`front=(97.93,61.00)`、`top=(97.93,232.77)`、`right=(261.52,61.00)`；`THIRD ANGLE printed=true` 且 `TOP VIEW` 标签 y > `FRONT VIEW` 标签 y。
- 阻塞 2 修法的实测（实体数/字符串数）：DIMENSION=4、TEXT=20、CIRCLE=3、ELLIPSE=6；`SECTION_HATCH` LINE=20（字符串 21）、`SECTION_VIEW` LINE=158（字符串 159）、`SECTION_LINE` LINE=1 + TEXT=2（字符串 4）；比例 1:2。
