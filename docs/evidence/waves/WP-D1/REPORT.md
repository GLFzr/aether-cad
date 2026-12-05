# WP-D1 报告（质量/惯量/密度，M07）

- 分支：`task/WP-D1`（worktree `G:/newcad/.worktrees/WP-D1`）
- 基线：`e915490`（= master，含已合入的 WP-S1 / WP-S5）
- 测试提交：`3da64d8`（只加测试与证据，产品代码仍是基线）
- 修复提交：`e51515c`
- 证据目录：`docs/evidence/waves/WP-D1/`（proven_red.json、前后日志、两构建 live HTTP 探针、Gate-S 报告）

## 1. 做了什么（逐条对应 §4.4 WP-D1 动作）

| 动作 | 落地 |
|---|---|
| 1. `ConstructiveStepSnapshot` 增加质量字段 | 新增 `density_kg_m3`、`mass_kg`、`inertia_world_origin_kg_m2`（世界原点 3×3，kg·m²）、`mass_property_accuracy`、`mass_property_note`、`density_source`（全部 `#[serde(default)]`，旧快照 JSON 仍可反序列化）。转换集中在 `aether-contracts`：`mass_kg = volume_mm3 × 1e-9 × density_kg_m3`、`inertia[kg·m²] = I_unit[mm⁵] × 1e-15 × density_kg_m3`。**解析后端没有二阶矩积分器 → `inertia = null` + 明确 reason（契约 D5：未知不等于零矩阵）**，但体积是闭式精确值，质量照常精确。 |
| 2. OCCT 真 B-Rep 体积/质心/惯量 | 复用既有 `SolidMetricsContract`（cadrum/OCCT BRepGProp 的 `volume/center/area/inertia`，世界原点、单位密度 mm⁵），只在产品层乘密度换算到 kg / kg·m²，accuracy 标 `BrepIntegration`；解析后端标 `AnalyticVolumeOnly`。两条路径都在 `SolidMetricsContract::mass_properties_at` 一处实现，MCP 与 snapshot 共用。 |
| 3. MCP 新增工具 | `aether_mass_properties`（第 25 个工具）：返回 `volume_mm3 / centroid_mm / density_kg_m3 / density_source / mass_kg / inertia_world_origin_kg_m2 / inertia_unavailable_reason / accuracy{source,density,volume_and_centroid,inertia} / units`；`aether_apply_code_patch` 增加可选 `density_kg_m3`（省略=沿用，null=回到默认材料；赋值会清 DAG 缓存，避免快照复用旧材料）。 |
| 4. snapshot 序列化 / server 响应 | 字段随 `ConstructiveStepSnapshot` 序列化，`POST /api/evaluate` 响应里的每个 snapshot 直接可见（两构建 live 探针见 §2/§3）。`crates/aether-app/src/server.rs` 未改（serde 自动带出，遵守“只加响应字段”）。 |
| 5. 单位写清 | `aether-contracts` 文档注释 + 常量 `MM3_TO_M3`、`UNIT_DENSITY_MM5_TO_KG_M2`；MCP 响应含 `units`（mass=kg、density=kg/m^3、length=mm、inertia=kg*m^2）；快照字段名自带单位。 |
| 附加：默认材料诚实 | 无材料赋值时使用**文档化默认材料（结构钢 7850 kg/m³）**，并在 `density_source="assumed_default"` 与 `density_note` 里明确“这是假设不是实测”；显式赋值 → `Assigned`。理由：Gate-S 的 M07 用例 `B-H-mass` oracle 就是“裸 evaluate 的 100×80×50 盒 = 3.14 kg（steel 7.85 g/cm³）”，若硬性拒绝该用例只能保持 UNKNOWN；D17 要求假设必须标注，故以显式标签实现而不是静默取钢。 |
| 附加：Gate-S 用例 | `tools/gate_s/**` 属 gate-build 写范围，4 条 WP-D1 用例以 `gate_s_cases.json` 交付供其导入（默认材料 3.14 kg / 显式 2700 密度 1.08 kg / OCCT 惯量键存在 / 10 mm 立方 7.85 g）。 |

## 2. 完成判据自检

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `box_100x80x50_density7850_mass_3p14kg` 绿（1e-9 rel） | `volume=400000.0 mm³`，`density=7850.0`，**`mass=3.14 kg`，rel=0.0**，centroid=[50,40,25]；`/api/evaluate` 快照同值；解析后端 inertia=null + reason | `cargo test -j 1 -p aether-app --test wp_d1_mass_properties`（默认构建） | **通过** |
| 2 | `inertia_world_origin_consistent` 绿（平行轴 + 闭式解） | OCCT 构建下（0.001 mm 圆角强制 OCCT 归属）：`Ixx=9.315333330166662e-3`、`Iyy=1.308333332934927e-2`、`Izz=1.716533332921290e-2`、`Ixy=-6.279999998788284e-3`、`Ixz=-3.924999998484921e-3`、`Iyz=-3.139999998788205e-3` kg·m²；闭式解 9.315333333333335e-3 / 1.308333333333334e-2 / …，最大相对误差 < 3.5e-10；平行轴 `I_world = I_cm + m(|c|²δ−ccᵀ)` 正反两向均验（反向残差 ≤1e-10 kg·m²，对称性 1e-15）；mass=3.1399999993940004 kg（rel 1.93e-10，来自 0.001 mm 桥接圆角） | `cargo test -j 1 -p aether-app --features occt --test wp_d1_mass_properties` | **通过** |
| 3 | 两条都有 proven-red | 基线 `e915490`：默认构建 0 passed/3 failed、OCCT 构建 0 passed/5 failed（两条验收用例都在其中），另有 baseline server 的 live HTTP 探针（24 工具、无 mass 字段、Unknown tool） | 见 §3 | **通过** |
| 4 | `cargo test -j 1 -p aether-contracts -p aether-mcp` 全绿 | contracts 0 + mcp **28 passed / 0 failed** | 同左 | **通过** |
| 5 | `cargo test -j 1 -p aether-app` 全绿 | **54 passed / 0 failed**（新增 3 条；基线既有 51 条一个不少） | 同左 | **通过** |
| 6 | 既有测试一个不少 | 既有测试仅 2 条“精确计数断言”因新增工具由 24 改 25（见 §4），其余未动；无删除/skip/ignore，无容差变更 | — | **通过** |
| 7 | 解析后端无惯量必须 None/明确说明 | `analytic_backend_inertia_is_none_with_reason`、`occt_workspace_still_reports_analytic_inertia_as_unavailable`、`default_material_density_is_disclosed_as_an_assumption` 三条；payload 中 `inertia_world_origin_kg_m2=null` + 非空 `inertia_unavailable_reason`，零矩阵永不出现 | 默认/OCCT 两次测试运行 | **通过** |
| 8 | 额外回归（受影响 crate） | kernel+assembly+render 默认 **88 passed / 0 failed**；OCCT 特性门 `-p aether-app -p aether-kernel -p aether-kernel-occt --features occt` → `passed=199 / failed=0`（见 §5 关于一次 OCCT 线程 flake 的记录） | 见证据日志 | **通过** |
| 9 | Gate-S WP 用例 | `B-H-mass` UNKNOWN→**PASS**、`B-H-inertia` UNKNOWN→**PASS**；fast 全量 138 例：pass 54 / refused 20 / LIE 59 / unknown 5（S 类 LIE 30） | 见 `gate_s_fast_after_fix.json` | **通过** |

报数（V3 §1）：**fixed = 1（M07）**，**resolved = 1**，**not_covered = 0**（M07 `coverage=full`；F02 在 15A 已 fixed，本包不重复计）。

验收数值（闭式解对照）：

- 质量：`400 000 mm³ × 1e-9 m³/mm³ × 7850 kg/m³ = 3.14 kg`；解析与 OCCT 两后端实测均 3.14（解析 rel 0.0；OCCT rel 1.93e-10，来自强制 OCCT 的 0.001 mm 圆角，非算法误差）。
- 世界原点惯量（kg·m²，盒 [0,100]×[0,80]×[0,50]、m=3.14）：
  `Ixx=m(b²+c²)/3=9.3153333333e-3`、`Iyy=m(a²+c²)/3=1.3083333333e-2`、`Izz=m(a²+b²)/3=1.7165333333e-2`、
  `Ixy=−mab/4=−6.28e-3`、`Ixz=−mac/4=−3.925e-3`、`Iyz=−mbc/4=−3.14e-3`；实测与闭式解、与“质心张量 + 平行轴”均一致（<3.5e-10 rel）。
- Live HTTP（两构建）：解析 build 无材料赋值时快照 `mass=3.14, density=7850, density_source=AssumedDefault, inertia=null, accuracy=AnalyticVolumeOnly`；OCCT build 同一情形 `inertia` 为真实 3×3 张量；显式 2700 kg/m³ 时 `mass=1.08`；非法密度 −5 被拒绝且无 mass 字段。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

- 基线：`e915490b779d387531dd10b4fd48919c3d9cceb7`；测试-only 提交：`3da64d8`；修复：`e51515c`。
- 测试用**只依赖产品入口的 JSON-RPC/HTTP 断言**编写（不引用新 API），因此在未修复基线上可编译、可运行、并且真红。

| 构建 | 命令 | 退出码 | 摘要 |
|---|---|---|---|
| 默认 | `cargo test -j 1 -p aether-app --test wp_d1_mass_properties` | 101 | `FAILED. 0 passed; 3 failed`；三条均 `aether_mass_properties answered a JSON-RPC error ... Unknown MCP tool 'aether_mass_properties'` |
| OCCT | 同命令 + `--features occt` | 101 | `FAILED. 0 passed; 5 failed`；两条验收用例都在其中（含 `inertia_world_origin_consistent`） |
| 基线 live server | `aether-app --serve 7994` + `python probe_red.py` | 0（探针本身） | `tools/list`: 24 工具、`mass_tool_present=false`；`/api/evaluate` 快照无 `mass_kg/density_kg_m3/inertia...`（控制量 volume=400000、centroid=[50,40,25] 正常）；工具调用返回 `Unknown MCP tool` |

修复后：同一测试 默认 3 passed / OCCT 5 passed；live 探针显示 25 工具、字段齐全、数值如上。原始日志：`test_run_before_fix_default.txt`、`test_run_before_fix_occt.txt`、`live_probe_before_fix.json`、`test_run_after_fix_default.txt`、`test_run_after_fix_occt.txt`、`live_probe_after_fix_{analytic,occt}.json`。

## 4. 影响面

**改动文件（12 个产品/测试文件 + 证据目录，统计见 `git diff --stat e915490..e51515c`）**

| 文件 | 改动 | 理由 |
|---|---|---|
| `crates/aether-contracts/src/lib.rs` | +241 行 | 质量属性类型/常量/换算、snapshot 5+1 字段、trait `set_mass_density_kg_m3`/`mass_density_kg_m3`（默认 Err/None，不支持的 kernel 显式失败）、mock 快照字段 |
| `crates/aether-kernel/src/tessellator.rs` | +46 | 解析 kernel 的密度状态、snapshot 填充（inertia 恒 None+reason） |
| `crates/aether-kernel/src/auto_kernel.rs` | +13 | 密度 setter/getter 路由到两后端 |
| `crates/aether-kernel-occt/src/lib.rs` / `mesh.rs` | +29 / +32 | OCCT kernel 密度状态、B-Rep 二阶矩 → kg·m² |
| `crates/aether-mcp/src/tools.rs` | +187 | 新工具 + 密度接线 + DAG 缓存失效 + 默认材料披露 |
| `crates/aether-mcp/src/server.rs` | +21 | 工具数 24→25、名称表 +1；测试内 snapshot 字面量补齐新字段 |
| `crates/aether-app/tests/wp_d1_mass_properties.rs` | 新增 598 | 3 条默认构建 + 2 条 OCCT 构建验收/诚实测试 |
| `crates/aether-assembly/src/{dfm,fea_lite}.rs`、`crates/aether-render/src/{headless_vlm,visual_diff}.rs` | 各 +6 | **唯一越出任务书写范围的地方**：这 4 处是 `#[cfg(test)]` 辅助函数里的 struct 字面量，Rust 加字段即必须补齐（否则 workspace 测试编译失败）；只加 6 行 `None`/`NotComputed`，零断言变更。 |

**既有测试改动（2 条，均为“精确计数断言”）**：`aether-mcp/src/server.rs::test_mcp_tool_list_is_stable_and_structurally_valid`（24→25 且名称表 +1）、`aether-mcp/src/tools.rs::tool_count_and_names_are_stable`（24→25 且断言含新工具名）。断言仍是精确相等（不是放宽）；理由=新增第 25 个 MCP 工具。**无断言放宽、无删除/skip、无容差修改。**
**契约**：未改 `docs/evidence/T15.0b_contract.md`，未改任何 D1–D16 语义；新增类型在 `aether-contracts` 内，按 D17 的“表示诚实”精神给质量通道带 `accuracy/reason/density_source`（WP0.1 的 `contract_v3` 尚未并入本基线，本包不依赖它、也不与之冲突）。
**Gate-S / W0**：未触碰 `tools/gate_s/**`、`docs/evidence/waves/W0/**`；Gate-S 用例以 JSON 交付（见上）。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **Gate-S 判定变化归属（需要 Lead 决策）**：本次 fast 全量 138 例 pass 54 / refused 20 / LIE 59 / unknown 5（S 类 LIE 30），基线报告为 pass 49 / refused 4 / LIE 78 / unknown 7（S 类 48）。其中 **WP-D1 的贡献只有 `B-H-mass`、`B-H-inertia` 两条 UNKNOWN→PASS**；其余变化来自基线已合入的 WP-S1/WP-S5（基线报告二进制是更早的 `tested_source_commit=0f8e5cc`）。特别地，新增的 2 条 LIE（`A-S3b-default/occt`）**不是本包造成**：把源码临时回退到基线 `e915490` 重新构建的二进制实测同一模型 volume=`1714042.7162238068`（与含 WP-D1 的二进制完全相同；证据 `baseline_volume_attribution.txt`），即该差异继承自先前合入的几何改动。请 Lead 把 A-S3b 的 2 条 LIE 归到对应 WP，不要记在 WP-D1。
2. **默认材料策略（需要 Lead 确认口径）**：无材料时产品使用文档化默认结构钢 7850 kg/m³，并在 `density_source=assumed_default` + `density_note` 明示“假设非实测”。这是为过 Gate-S `B-H-mass`（其 oracle 即“裸 evaluate → 3.14 kg”）而选的折中；若 Lead 要求“无材料必须拒绝”，则 B-H-mass 会退回 UNKNOWN，本包的 `default_material_density_is_disclosed_as_an_assumption` 需改成拒绝断言。
3. **DAG 缓存与材料耦合**：`aether-lang` 的增量 DAG 缓存只按 source 哈希，本包在 MCP 层于密度变化时 `clear_cache()` 规避“复用旧材料快照”；若后续 WP 把材料纳入 DSL，缓存 key 应包含密度（不在本包写范围，记录为风险）。
4. **OCCT 测试并发 flake（既有问题）**：全量 OCCT 门（`-p aether-app -p aether-kernel -p aether-kernel-occt --features occt`）曾在 `aether-kernel --test auto_kernel` 出现一次 `STATUS_HEAP_CORRUPTION`（OCCT 进程内非线程安全，该 test binary 未加串行锁；单跑该二进制 15/15 通过）。已在 §2 用重跑结果记录；Lead 门禁若复现，属既有 flake，非 WP-D1 引入。
5. **格式门**：`cargo fmt --all -- --check` 仍报 2 个既有文件（`crates/aether-app/tests/wp_s1_status_honesty.rs`、`crates/aether-app/src/server.rs`）——两者在本包基线上就未格式化、非本包改动；本包改动文件已全部 rustfmt 干净（`fmt_check.txt`）。
6. **MCP 工具面变化**：工具数 24→25 是公共 MCP 契约的可观测变化（有 2 条既有测试按精确数字锁住，已按新值更新并在 §4 说明）；若 Lead 有对外工具清单文档，需要同步。
7. **未覆盖**：`/api/evaluate` 请求体仍不接受 density（遵守 server.rs“只加响应字段”），密度只能经 `POST /api/mcp` 的 `aether_apply_code_patch.density_kg_m3` 赋值；HTTP-only 客户端的默认材料体验是“钢 + 显式披露”。
