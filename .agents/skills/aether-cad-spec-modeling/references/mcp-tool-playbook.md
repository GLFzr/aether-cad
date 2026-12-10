# AETHER-CAD MCP 工具手册与装配扩展路由

> 对应源码：`crates/aether-mcp/src/tools.rs`、`crates/aether-mcp/src/server.rs`、`crates/aether-app/src/main.rs`、`docs/CLI_PLAN.md`。

---

## 1. 本地接入配置（`~/.gemini/config/mcp_config.json`）

构建产物为产品默认构建（含 OCCT 权威后端，**构建与运行时均不可设错 `CARGO_TARGET_DIR`**）：

```json
{
  "mcpServers": {
    "aether-cad": {
      "command": "G:\\newcad\\target\\release\\aether-app.exe",
      "args": ["--mcp-stdio"],
      "env": {
        "OCCT_ROOT": "G:\\newcad\\target\\occt-prebuilt\\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD",
        "PATH": "G:\\newcad\\target\\occt-prebuilt\\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD\\win64\\vc14\\bin;C:\\Windows\\System32"
      }
    }
  }
}
```

> 自检命令：用单行 JSON-RPC 探测初始化与工具清单（确认 `tools` 返回 29 项，且不包含 `mock`）：  
> `{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}`

---

## 2. 现有 29 个 MCP 工具分组与适用阶段

### 2.1 参数化建模与拓扑选择（Stage 2 起步）
- `aether_apply_code_patch`: 编译 `.aether` 参数化 DSL，绑定材质密度 `density_kg_m3`，输出健康诊断与快照。
- `aether_inspect_ast_and_params`: 校验 `@param` 声明、单位（`mm/deg/kg`）与特征 DAG 步骤。
- `aether_rollback_to_feature`: 回退时间轴至 `step_index`，排查哪步特征导致退化或失败。
- `aether_query_topology_selector`: 在激活实体上计算 Zero-TNP 语义选择器（验证端面/边缘筛选命中）。
- `aether_parameter_sweep`: 按 `table`（Design Table）或 `ranges` 扫描配置参数（最多 256 组），用于预验包络与容差极值配置（例如自由态 vs 压缩态），单行异常不吞错误。
- `aether_search_standard_parts`: 查询内置 63 件有出处的 ISO 标准件目录，生成对应 `.aether` 代码（禁止手写拍脑袋尺寸）。

### 2.2 几何健康、曲面与诚实性审计（Stage 2 核心硬门）
- `aether_audit_geometry_health`: 审计全时间线快照——检测 no-op 布尔、灾难性减材、圆角半径静默缩小、非流形壳体、碎面与 BBox 偏移提示。
- `aether_measure_spatial_distance`: 显式计算两个三维坐标点间欧氏距离及 X/Y/Z 分量差。
- `aether_mass_properties`: 计算体积（`mm^3`）、质心（`mm`）、质量（`kg`）及 OCCT 惯量张量（`kg*m^2`）。
- `aether_check_dfm_manufacturability`: 3 轴 CNC / 注塑 DFM 检查（凹角可达性、深宽比、最小壁厚）。
- `aether_evaluate_surface_continuity`: 检验相邻解析面与 NURBS 接缝处的 G0/G1/G2 连续性（不虚构 G3）。
- `aether_render_zebra_and_curvature`: 采样高斯/平均/主曲率。
- `aether_fit_nurbs_from_point_cloud` / `aether_optimize_topology_sdf` / `aether_run_fast_fea_static`: NURBS 拟合、TPMS 晶格、悬臂理想化快速静力评估。

### 2.3 视觉渲染与真实剖面（Stage 2/4 零盲区防线）
- `aether_render_multiview_vlm_sheet`: 生成 `1024×1024` 四象限 VLM 检查图（Top / Front / Right X-Ray / Isometric Normal+Ghost+Warnings）。**注意：`allow_mock` 仅显式测试可用，正常设计严禁使用 mock。**
- `aether_render_section_cut`: 在 `section_z_mm` 切片输出封闭截面面积/周长/BBox 与填充 SVG。**重要限制**：当前接口仅支持 `Z = section_z_mm` 水平截面；若要验证竖直槽深（如盖板密封槽深 4.0）或沿 X 方向拉伸的翅片断面（如冷板翅片），必须先在单件测试代码中临时旋转零件使特征平行 Z 切片，或显式扩展 `section_axis`，绝不能交一张水平空白截面交差！

### 2.4 导入、反编译与制造交付（Stage 2/5 闭环）
- `aether_export_manufacturing_bundle`: 导出 STEP AP242、HLR 三视图 SVG/DXF、顶视图 DXF、STL/3MF。**导出后必须检查文件是否带 `DEGRADED / FACETED_BREP` 字样及 SVG 视图是否越出 `viewBox`。**
- `aether_import_step` / `aether_import_dxf` / `aether_import_iges`: 将导出的 `.stp` 真实回读进 OCCT 内核，校验 D17 诚实字段（`representation`/`degraded`/`schema`/`boundary_count`），确保单文件多实体拒绝与闭环闭合。
- `aether_decompile_step_to_dsl`: 从激活实体 AAG 反编译回 `.aether` 参数化脚本。
- `aether_trigger_self_healing_loop`: 自动将合法圆角降级或 DFM 修补回写 `.aether` 源。
- `aether_git_commit_3d_snapshot` / `aether_git_visual_diff_branches`: 3D 快照分支存档与双分支对称体差对比。
- `aether_play_constructive_animation` / `aether_get_spatial_anchors`: 构造时间线动画与前端 3D 锚点读取。

### 2.5 已有运动学工具（已知产品未完全接线限制）
- `aether_assemble_kinematic_joint` / `aether_simulate_mechanism_motion`: 仅支持简化刚体包络盒与曲柄滑块运动扫描（见 `docs/CAPABILITY_SCOPE.md` 限制 2：M16 完整多体 DOF 尚未全部接上产品 HTTP/MCP 通道）。

---

## 3. 当前 MCP 的能力空白与必须遵守的补位协议

经 FSEC 128S1P 全包实战验证，现有 `crates/aether-mcp`（29 工具）存在以下 **6 项缺口**，在使用本 Skill 时必须知道边界并靠脚本/装配器补齐：

1. **无多件装配树状态机**：`McpWorkspaceState` 仅存单一激活实体，无法直接经 MCP 放置 777 个子件与子装配层（`NAUO` 层级）——需通过 `aether-app` 装配器 + `scripts/audit_spec_cad.py` 协同检查。
2. **缺多件装配级 VLM 渲染器**：`aether_render_multiview_vlm_sheet` 只能渲染当前单个 `.aether` 零件，看不到多件装配后的相对位置错位（如 TSAL 飞出箱外、风扇悬孔）。必须补充 CATIA 桌面多视角+剖切截图或离屏多网格渲染验证。
3. **缺机械接触图（Anti-Float）与紧固件配对工具**：BVH 只检穿透不检悬空。凡不参与干涉的悬浮小件（MSD/HVD/BMS 从机/线束），必须额外做最近邻表面间隙检查（接触件间隙 $\le 0.05\text{ mm}$）和紧固件轴线配对校验。
4. **缺电气连接拓扑与沿面爬电检查**：无法直接通过现成 MCP 工具检查串联汇流排是否导通或短路同芯，必须在装配构造层显式做图论连通校验 + 端口配对校验。
5. **缺任意剖面轴 `section_axis` 暴露**：当前 `aether_render_section_cut` 只有 `section_z_mm`，缺失 X/Y 法向剖切参数。
6. **缺装配级 BOM/属性表核对**：`aether_mass_properties` 只算单件质量。多件包总质量与 BOM 逐行对账需走 `audit_spec_cad.py` + `manifest.json`。

### 建议下一波在 `crates/aether-mcp` 与 W10 CLI 中固化的 4 个 MCP 新工具
1. `aether_audit_assembly_manifest`：对输出目录执行本文档对应的接触图/无悬空/包络超限/BOM 一致性/命名检查；
2. `aether_render_step_assembly_views`：离屏将任意多体 `.stp`（含隐去指定件名如盖板/侧板的 cutaway 模式）渲染为 6+2 视角检查图供 VLM 读图；
3. `aether_check_circuit_and_flow_paths`：输入端口与导体/风道白名单，验证串联/支路无短路断路、风道上下贯通；
4. 升级 `aether_render_section_cut` 增加 `axis: "X" | "Y" | "Z"` 并输出 SVG 实测尺寸标注。
