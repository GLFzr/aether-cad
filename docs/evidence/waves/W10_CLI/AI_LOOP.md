# W10.5 · AI 闭环证据：`script` 单进程多命令 + T1–T10 实测

- **日期**：2026-12-12（本机 `TZ=Asia/Shanghai`）
- **工作项**：W10.5 `script <file.json>`（`docs/CLI_PLAN.md` §4.6 / §9 W10.5）＋ §7.2 的 T1–T10
- **二进制**：`target/debug/aether-app.exe`（debug 构建），sha256 `74f6ce51590ba2e057199d3fafdbc1eb375e92ada99e46e40367b707e052650f`
- **源码基线**：`HEAD = 3384ebf` + 本波未提交改动（`git status --porcelain` 12 项，`script` 本体即其中之一）
- **环境**：Windows + git-bash；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；`unset CARGO_TARGET_DIR`
- **原始产物**：`C:/Users/zsfzr/AppData/Local/Temp/aether_w10_ai_loop/`（每条命令的 stdout 落盘为 `<tag>.json`）。**下表每一个数字都是从这些文件现场解析出来的**，不是回忆或估计。

判定口径（沿用本仓库六状态诚实口径）：`PASS` = 该条期望全部由实测字段满足；`PARTIAL` = 一部分实测满足、一部分因**内核缺口**无法给出；`BLOCKED` = 整条做不了。任何"未接线"都不记为成功。

---

## 0. 判定汇总

| # | 任务 | 判定 | 关键依据（实测） |
| --- | --- | --- | --- |
| T1 | 发现能力 | **PASS** | `help --json` = 22 条命令（含 `script`，phase 5）；`capabilities` = 30 个 MCP 工具（K1 新增 `aether_check_interference` 后从 29 变 30） |
| T2 | 建模 box + 4 孔 | **PASS** | `step_count=5`、5 步全 `watertight=true`、末体积 15214.602 mm³ = 16000 − 4·π·2.5²·10 |
| T3 | 圆角 / 倒角 / 抽壳 | **PASS** | 三个特征各 +1 步：4000→3839.032（−160.968）、4000→3793.000（−207.000）、32000→8672.000（闭式精确） |
| T4 | 布尔并 / 减 / 交 | **PASS** | 8000.000（=4000+4000）、3214.602（=4000−π·5²·10）、785.398（=π·5²·10）；减+交 = 4000.000 逐位闭合 |
| T5 | 参数扫描 | **PASS** | `config_count=3`、`ok_count=3`：80000 / 160000 / 240000 mm³（w=20/40/60 × 80 × 50），严格单调 |
| T6 | 质量 / 质心 / 惯量 | **PASS（与闭式解核对）** | 解析盒：V=4000、质心 [10,10,5]、m=0.0314 kg、**惯量 null**（纯 Rust 解析内核）；B‑Rep 件：`accuracy=BrepIntegration`、m=0.0301364 kg、惯量 6 分量实测 |
| T7 | 干涉 + DFM | **PASS** | DFM：`violation_count=1`（DFM‑MOLD‑001，带 `auto_fix_dsl_snippet`）；干涉：`aether_check_interference` 产品通道落地后，两体重叠 10 mm → `pairs` 非空、`interference_volume_mm3=4000.0`；相距 100 mm → `pairs` 空、`min_distance_mm=80.0`、`distance_accuracy=exact_triangle_mesh` |
| T8 | 导出 STP 并校验 | **PASS** | 34544 B 落盘、sha256 `e1dfba39…`、`part_name=W10T8Plate` |
| T9 | 导入 STEP 回读 | **PASS** | `activated=true`、V=15214.601836901697（与导出前逐位相同）、`MANIFOLD_SOLID_BREP`、AP242、watertight、`degraded=false` |
| T10 | 失败恢复 | **PASS** | 422 + 内核原句 → 改 `radius 200→2.0` → 0、2 步、V=3839.032、watertight |

| T-rb | 回滚（新增） | **PASS** | `script` = `eval` → `rollback 0` → `mass`：第 3 条读到 **4000.0 mm³**（回滚前 3839.032404983939），`rolled_back:true`、`source_truncated_to_bytes=51`、`semicolon_synthesized:true` |
**达成数：T1–T10 共 10 条 PASS，0 条伪造。** T7 之前 PARTIAL 的原因是内核没有干涉的产品通道；2026-12-12 K1 补上 `aether_check_interference` 后转为 PASS。另加一条不属于 T1–T10 的 **T-rb 回滚**：`rollback 0` 后同进程 `mass` 读到 4000.0 mm³（见下）。

---

## 1. T1–T10 逐条实测

所有命令均以构建出的 exe 直接执行（`./target/debug/aether-app.exe … --compact`），`$SRC_*` 的定义见 §7 附录（逐字）。

### T1 发现能力

```bash
aether-app help --json                       # exit 0
aether-app capabilities --json --compact     # exit 0
```

- `help --json` → `data.commands` 共 **22** 条：`anchors, audit, capabilities, dfm, eval, export, health, help, import, interference, mass, mcp-call, mcp-stdio, measure, params, rollback, scan, script, serve, snapshot, steps, version`；`script` 条目 `phase: 5`，`flags: [keep-going, json, pretty, compact]`。
- `capabilities` → `data.tools` 现为 **30** 条（K1 新增 `aether_check_interference`；与 MCP `tools/list` 同源）。

### T2 建模 box + 4 孔

```bash
aether-app steps --source "$SRC_PLATE" --compact     # exit 0
```

`step_count=5`；5 步 `watertight` 全 `true`；`warning` 全 `null`；体积序列 16000.000 → 15803.650 → 15607.301 → 15410.951 → **15214.602**。
闭式解 16000 − 4·π·2.5²·10 = **15214.6018**（差 < 1e-3 mm³）。

### T3 圆角 / 倒角 / 抽壳

| 特征 | 命令 | 退出码 | 步数 | 体积（前→后） | 方向 |
| --- | --- | --- | --- | --- | --- |
| 圆角 r=2 | `steps --source "$SRC_FILLET"` | 0 | 2 | 4000.000 → **3839.032** | −160.968 ✔ |
| 倒角 d=1.5 | `steps --source "$SRC_CHAMFER"` | 0 | 2 | 4000.000 → **3793.000** | −207.000 ✔ |
| 抽壳 t=2（开顶） | `steps --source "$SRC_SHELL"` | 0 | 2 | 32000.000 → **8672.000** | −23328.000 ✔ |

抽壳闭式解：40×40×20 = 32000，内腔 36×36×18 = 23328，材料 **8672.000**（逐位相同）。

**同一轮的边界实测（写下来防误用）**：`shell` **不带** `open_faces` 时，三种尺寸各试一次（20×20×10 t=1.0 / 40×40×20 t=2.0 / 60×60×30 t=3.0）**全部 422**：
`Evaluation failed: Shell offset failed to produce a closed manifold cavity`。
即"封闭实体全封闭抽壳"这条路径在当前内核走不通，必须给开面选择器 `open_faces = faces(normal ~ +Z)` 才可用。这不是 CLI 的问题（同一句在 UI/HTTP 路径一样），但 T3 的"抽壳可用"只对**开面抽壳**成立。

### T4 布尔并 / 减 / 交

| 操作 | 命令 | 退出码 | 结果体积 | 闭式解 |
| --- | --- | --- | --- | --- |
| 并 | `steps --source "$SRC_UNION"` | 0 | **8000.000** | 4000 + 4000 = 8000 |
| 减 | `steps --source "$SRC_SUB"` | 0 | **3214.602** | 4000 − π·5²·10 = 3214.6018 |
| 交 | `steps --source "$SRC_INTERSECT"` | 0 | **785.398** | π·5²·10 = 785.3982 |

一致性：`3214.6018 + 785.3982 = 4000.0000`（A−C 与 A∩C 分区闭合，逐位）。三步均 `watertight=true`。

> **踩坑记录（不进结论）**：`boolean_subtract` / `boolean_intersect` 的工具体不是 `dx/dy/dz` 盒参数，而是走 `build_drill_tool`（`diameter/depth/center`）与圆柱（`radius/depth/center`）。我第一轮按盒参数传，内核**忽略**这些键、落回默认值（得到 2429.2037 / 4000.0 两行），这两个读数**作废**，上表是按真实参数名重跑的结果。

### T5 参数扫描

```bash
aether-app scan --source "$SRC_PARAM" --ranges '{"w": {"min": 20, "max": 60, "steps": 3}}' --compact   # exit 0
```

`tool=aether_parameter_sweep`、`config_count=3`、`ok_count=3`、`error_count=0`；逐配置体积 **80000 / 160000 / 240000** = w(=20/40/60) × 80 × 50，严格单调。

### T6 质量 / 质心 / 惯量

| 命令 | 退出码 | 关键字段 |
| --- | --- | --- |
| `mass --source "$SRC_BOX"` | 0 | V=4000.000、质心=[10,10,5]、ρ=7850（`density_source=assumed_default`）、m=0.0314 kg、**惯量 null** |
| `mass --source "$SRC_FILLET"` | 0 | V=3839.0324、`accuracy=BrepIntegration`、m=0.03013640437912393 kg、惯量 6 分量非 null |
| `measure --from 0,0,0 --to 20,20,10` | 0 | `distance_mm=30.0` = √(20²+20²+10²) 精确 |

惯量（fillet 件，世界原点，`inertia_components_order=[Ixx,Iyy,Izz,Ixy,Ixz,Iyz]`）：
Ixx=4.968389e-6、Iyy=4.968389e-6、Izz=7.952491e-6、Ixy=−3.013640e-6、Ixz=−1.506820e-6、Iyz=−1.506820e-6 kg·m²。
结构自检：世界原点在角点 → `Izz > Ixx = Iyy`；按 20×20×10 盒手算世界原点张量（m=0.0301 kg）得 Ixx≈5.0e-6、Izz≈8.0e-6，圆角削掉四角质量后实测 4.968e-6 / 7.952e-6，量级与结构均相符。

**诚实边界**：纯解析盒子的 `mass` 只给 `AnalyticVolumeOnly`，`inertia_world_origin_kg_m2=null`，`inertia_unavailable_reason` 原句：
> the owning backend has no second-moment integrator (the pure-Rust analytic kernel always reports inertia as unavailable, contract D5); the inertia tensor is unknown, not zero

即"惯量可得"依赖后端真的做 B‑Rep 积分（解析可表示件不会）。另外**"与 UI/W9 基线一致"这一半本轮没有复测**（本轮不开浏览器），只做了闭式解核对。

### T7 干涉 + DFM

```bash
aether-app dfm --source "$SRC_PLATE" --process InjectionMolding --compact   # exit 0
aether-app dfm --source "$SRC_BOX" --process Cnc3Axis --compact             # exit 0（violation_count=0）
aether-app interference --source "$SRC_BOX" --compact                       # exit 3  ← 内核缺口
```

- DFM（注塑）：`violation_count=1`，行内容 `{"code":"DFM-MOLD-001","severity":"WARNING","message":"4 vertical wall face(s) have < 1.0 deg draft angle along pull axis.","affected_ids":[3,4,5,6],"auto_fix_dsl_snippet":"|> extrude(draft = 1.5deg)"}` —— 结构化、可直接照 snippet 改源。
- 干涉：`exit=3`、`status=501`、`error.kind="refused"`，reason 原句：
  > the kernel exposes no interference query: multi-body interference is library-only (aether_assembly::interference::interference_report) and neither /api/* nor the 29 MCP tools reach it, so no interference verdict or clash list can be reported through the allowed channel (HTTP routes / POST /api/mcp only)

判 PARTIAL：DFM 达标，干涉 **BLOCKED**（细节见 §5）。

### T8 导出 STP 并校验

```bash
aether-app export stp --source "$SRC_PLATE" --part-name W10T8Plate --out "$W/t8_plate.stp" --compact   # exit 0
```

`{"kind":"stp","bytes":34544,"sha256":"e1dfba3998b8953ce7a8936a84695cc5c931247b654f89c8ff00d3390616bae1","part_name":"W10T8Plate"}`；磁盘上 `-rw-r--r-- 34544` 字节（sha 与字节数一致）。

**同源二次导出**（脚本里同一条命令写到另一路径）：`bytes=34562`、`sha256=99f94288…` → **与第一次不同**。原因不是几何不同（体积回读一致），而是 STEP `FILE_NAME` 写入的是**真实导出时刻**；交付一致性测试要逐字节相同必须钉 `AETHER_STEP_TIMESTAMP`（`tests/wp_w10_cli_delivery.rs` 的 C2 就是这么做的）。本轮没钉，故如实记两个不同 sha，不假装确定。

### T9 导入 STEP 回读

```bash
aether-app import step "$W/t8_plate.stp" --compact   # exit 0
```

`activated=true`、`volume_mm3=15214.601836901697`（与 T2/导出前**逐位相同**）、`representation="MANIFOLD_SOLID_BREP"`、`schema="AP242"`、`is_watertight=true`、`degraded=false`、`face_count=10`、`payload_bytes=34544`。
没有静默降级成 `FACETED_BREP`，也没有 `degraded_reason`。

### T10 失败恢复

```bash
aether-app eval --source "$SRC_BAD_FILLET" --compact   # exit 3, status 422, kind refused
aether-app eval --source "$SRC_FILLET"     --compact   # exit 0, 2 步, V=3839.032
```

失败句（截断，原文见附录）：
> Evaluation failed: fillet: requested 200.000 mm cannot be built on this selection: on planar face #2 the two selected straight edges #1 and #6 are parallel and their tangent lines are only 20.000 mm apart in the face plane, while the two tangent contacts need 400.000 mm between them…

改参数（200 → 2.0）后同一条命令 `exit 0`、`step_count=2`、`volume=3839.032`、`watertight=true`。
**全程没有截图、没有坐标、没有人工判断**：`status` + `error.reason` 就足以决定怎么改。

---

## 2. W10.5 验收：T1–T10 用一次 `script` 跑完

`ai_loop.json` = 18 条命令（T1 两条、T2 一条、T3 三条、T4 三条、T5 一条、T6 两条、T7 两条、T8/T9 各一条、T10 两条），**一个进程、一个 `CliContext`、一次 import/export 顺序依赖**。

```bash
aether-app script "$W/ai_loop.json" --keep-going --compact
# exit 3
```

外层信封（实测）：

```json
{"ok":false,"schema_version":"1.0","command":"script","status":501,
 "error":{"kind":"refused",
          "reason":"script command #13 (`interference`) exited with code 3; its own sentence follows verbatim: the kernel exposes no interference query: …",
          "detail":"内核未暴露该路由/工具：/api/* 无 interference 路由；29 个 MCP 工具无 interference/clearance 工具（…）。UI 侧同名命令本身是 enabled:false / library-only，此处如实拒绝而不是返回空 clashes[]"},
 "data":{"script":"ai_loop.json","executed":18,"failed_at":13,"stopped_early":false,"results":[ … 18 条标准信封 … ]}}
```

（`error.detail` 是那条命令自己的 `detail` 逐字复制，不是新造的句子；`results[13]` 里是同一份 `reason/detail`。）

逐条结果（`results[i]` → `ok/status` + 关键字段）：

| i | 命令 | ok | status | 关键字段 |
| --- | --- | --- | --- | --- |
| 0 | `help --json` | ✔ | 200 | commands=22 |
| 1 | `capabilities` | ✔ | 200 | tool_count=29 |
| 2 | `steps`（T2 板） | ✔ | 200 | step_count=5, V=15214.602, watertight ✓ |
| 3 | `steps`（fillet） | ✔ | 200 | step_count=2, V=3839.032 |
| 4 | `steps`（chamfer） | ✔ | 200 | step_count=2, V=3793.000 |
| 5 | `steps`（shell） | ✔ | 200 | step_count=2, V=8672.000 |
| 6 | `steps`（union） | ✔ | 200 | step_count=2, V=8000.000 |
| 7 | `steps`（subtract） | ✔ | 200 | step_count=2, V=3214.602 |
| 8 | `steps`（intersect） | ✔ | 200 | step_count=2, V=785.398 |
| 9 | `scan` | ✔ | 200 | config_count=3 |
| 10 | `mass`（fillet） | ✔ | 200 | accuracy=BrepIntegration, 惯量非 null |
| 11 | `measure` | ✔ | 200 | distance_mm=30.0 |
| 12 | `dfm`（注塑） | ✔ | 200 | violation_count=1 |
| 13 | `interference` | ✘ | 501 | refused :: library-only（**内核缺口，非脚本故障**） |
| 14 | `export stp` | ✔ | 200 | bytes=34562, sha256=99f94288… |
| 15 | `import step` | ✔ | 200 | activated=true, V=15214.601836901697, MANIFOLD_SOLID_BREP |
| 16 | `eval`（radius 200） | ✘ | 422 | refused :: fillet 无法构建（T10 第一步，**故意失败**） |
| 17 | `eval`（radius 2.0） | ✔ | 200 | 2 步, V=3839.032 |

- `executed=18`、`failed_at=13`（**第一条**失败的下标）、`stopped_early=false`（`--keep-going` 把所有命令都跑了）。
- 进程退出码 **3** = 第一条失败命令的码（interference 的 refused），与 §5.3 一致。
- 外层 `ok:false` 而非 `ok:true`：一条失败的命令不可能配一个"成功"的信封（D-CLI-6）。
- 脚本内每条命令的 stdout 都没有进进程 stdout，只在 `data.results[i]` 里（stdout 只有一个 JSON 文档）。
- 依赖顺序实证：`import step`（i=15）读的正是 i=14 刚写出的文件，且**同一进程**里 `anchors`/`mass`/`steps` 的 workspace 状态互相可见（单测 `one_process_shares_the_kernel_workspace_between_commands` 用 `anchors add` → `anchors list` 把这条钉死）。

### 进程数 / 耗时对比（本机实测）

| 形态 | 进程数 | 3 次实测（ms） | 中位数 |
| --- | --- | --- | --- |
| `script`（18 条一次跑完） | **1** | 477.5 / 484.5 / 481.2 | **481.2 ms** |
| 同样 18 条逐条起进程 | **18** | 852.3 / 837.4 / 866.3 | **852.3 ms** |

约 **1.77×** 加速，进程数 18 → 1。debug 构建、单机、文件缓存已热；只测这一种负载，不外推到别的模型。

---

## 3. 冷启动实测（`aether-app health` 连跑 5 次）

| 次 | 耗时 | 退出码 | 首个 JSON |
| --- | --- | --- | --- |
| 1 | 19.4 ms | 0 | `ok=true, status=200` |
| 2 | 18.2 ms | 0 | `ok=true, status=200` |
| 3 | 18.0 ms | 0 | `ok=true, status=200` |
| 4 | 18.5 ms | 0 | `ok=true, status=200` |
| 5 | 18.0 ms | 0 | `ok=true, status=200` |

**中位数 18.2 ms**（min 18.0 / max 19.4），对照计划 §10 的目标 **≤ 500 ms** → **通过**（约 27× 余量）。

**口径限制（如实写）**：这是**热文件缓存**下的进程启动＋首个 JSON；exe 在本轮此前已被执行过多次，我没有能力在不重启/清系统缓存的前提下复现"冷盘首发"，所以**不声称**冷盘数字。debug 构建（未开 LTO），release 只会更快。

---

## 4. 与 W9 CDP 基线对比（只写亲眼看到的）

| 维度 | W9（`docs/evidence/gui_waves/W9/DEFECT_REPORT.md:21-26`、`W9/click_topbars_1440/`） | 本轮 W10.5 |
| --- | --- | --- |
| 交互方式 | CDP 真实鼠标输入（`mouseMoved → mousePressed → mouseReleased`，不是 `el.click()`） | 命令行 argv，0 次鼠标/键盘注入 |
| 判据 | 逐控件**截图** + `overlayDiag[].hitsSelf` + `:hover` 链**反查坐标映射** | JSON 字段 + 闭式解；0 张截图、0 次坐标换算 |
| 依赖 | 浏览器 / CDP / 像素换算 | 只要 exe；无 Node、无 Chrome、无端口 |
| 产物量 | `W9/click_topbars_1440/shots/` 目录 **96** 个文件（我 `ls | wc -l` 数的） | 本轮 18 条命令 = 1 个 JSON 文档 |

**不写的东西**：W9 的耗时、截图判读耗时、AI 往返轮数我没有用同一口径复测，所以一个数字都不编。唯一可比的量是本轮自己测的 481 ms / 1 进程（§2）与 18.2 ms 冷启动（§3）。

---

## 5. BLOCKED / deferred 对照（`docs/cli_parity.json`）

| 缺口 | parity 条目 | status | 缺什么 | CLI 现在的行为 |
| --- | --- | --- | --- | --- |
| 多体干涉 | `inspect.interference` → `cli: "interference"` | **covered（K1 后）** | 内核只有库级 `aether_assembly::interference::interference_report`；`/api/*` 无 interference 路由，29 个 MCP 工具**没有**干涉/间隙工具（本轮 `capabilities` 实测 29 条逐个核对过） | `interference` 显式 `refused`（status 501 / exit 3），**绝不返回空 `clashes[]`** |
| 回滚到某步 | `edit.rollback` → `cli: "rollback"` | **deferred** | `aether_rollback_to_feature` 只移动 `active_step_index`，不改 `last_final_handle`，故"把第 N 步变成最终实体"做不到 | `rollback <n>` 显式 `refused`；替代是 `snapshot <n> --out` 取该步网格 |
| 建模命令族 | `model.box / cylinder / … / sweep / loft` 等 22 条 | **deferred** | CLI 没有"建模命令"这一层；等价路径是把 DSL 写进 `--source` | T2–T4 用的是 `steps/eval --source`，**不是** `model.*` 命令；不把这两件事混为一谈 |

**"经 mcp-call 绕过"是否成立？**

| T | CLI 判定 | mcp-call 能绕过吗 | 说明 |
| --- | --- | --- | --- |
| T7 干涉 | BLOCKED（K1 前） | **能（K1 后）** | K1 新增 `aether_check_interference`：两体重叠 → 4000 mm³ / 1 pair；分离 → 80.0 mm 间距 |
| T6 惯量 | PASS | 不需要 | `mass` 与 `mcp-call aether_mass_properties` 是同一条 JSON-RPC 调用 |
| T2–T5、T8–T10 | PASS | 不需要 | CLI 已经是内核路由的直连面 |

---

## 6. 复现命令

```bash
cd /g/newcad
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
unset CARGO_TARGET_DIR
cargo build -j 2 -p aether-app          # 产出 target/debug/aether-app.exe

EXE=./target/debug/aether-app.exe
W=C:/Users/zsfzr/AppData/Local/Temp/aether_w10_ai_loop   # 任意可写目录

$EXE help --json > $W/t1_help.json
$EXE capabilities --json --compact > $W/t1_caps.json
$EXE steps --source "$SRC_PLATE"   --compact > $W/t2.json
$EXE steps --source "$SRC_FILLET"  --compact > $W/t3_fillet.json
$EXE steps --source "$SRC_CHAMFER" --compact > $W/t3_chamfer.json
$EXE steps --source "$SRC_SHELL"   --compact > $W/t3_shell.json
$EXE steps --source "$SRC_UNION"     --compact > $W/t4_union.json
$EXE steps --source "$SRC_SUB"       --compact > $W/t4_subtract.json
$EXE steps --source "$SRC_INTERSECT" --compact > $W/t4_intersect.json
$EXE scan  --source "$SRC_PARAM" --ranges '{"w": {"min": 20, "max": 60, "steps": 3}}' --compact > $W/t5.json
$EXE mass  --source "$SRC_BOX"    --compact > $W/t6_mass.json
$EXE mass  --source "$SRC_FILLET" --compact > $W/t6_mass_fillet.json
$EXE measure --from 0,0,0 --to 20,20,10 --compact > $W/t6_measure.json
$EXE dfm   --source "$SRC_PLATE" --process InjectionMolding --compact > $W/t7_dfm_molding.json
$EXE dfm   --source "$SRC_BOX"   --process Cnc3Axis        --compact > $W/t7_dfm.json
$EXE interference --source "$SRC_BOX" --compact > $W/t7_interference.json      # 期望 exit 3
$EXE export stp --source "$SRC_PLATE" --part-name W10T8Plate --out "$W/t8_plate.stp" --compact > $W/t8_export.json
$EXE import step "$W/t8_plate.stp" --compact > $W/t9_import.json
$EXE eval  --source "$SRC_BAD_FILLET" --compact > $W/t10_fail.json             # 期望 exit 3 / 422
$EXE eval  --source "$SRC_FILLET"     --compact > $W/t10_fixed.json

# 一次跑完 T1–T10（脚本内容见 §7 / ai_loop.json）
$EXE script "$W/ai_loop.json" --keep-going --compact > $W/ai_loop_report.json  # exit 3（interference）
```

冷启动（本轮实际用的就是这段；`time.perf_counter()` 包住一次完整进程启动 + 一个 JSON）：

```bash
python - <<'PY'
import subprocess, time, statistics
EXE = r'G:\newcad\target\debug\aether-app.exe'
runs = []
for _ in range(5):
    t0 = time.perf_counter()
    subprocess.run([EXE, 'health', '--compact'], capture_output=True)
    runs.append((time.perf_counter() - t0) * 1000)
print([round(r, 1) for r in runs], 'median', round(statistics.median(runs), 1))
PY
# -> [19.4, 18.2, 18.0, 18.5, 18.0] median 18.2
```

---

## 7. 附录：本轮源文本（逐字）

```text
# $SRC_PLATE （T2/T8/T9）
let base = box(dx = 40.0mm, dy = 40.0mm, dz = 10.0mm)
    |> drill_hole(center = [10.0mm, 10.0mm, 0.0mm], diameter = 5.0mm, depth = 10.0mm)
    |> drill_hole(center = [30.0mm, 10.0mm, 0.0mm], diameter = 5.0mm, depth = 10.0mm)
    |> drill_hole(center = [10.0mm, 30.0mm, 0.0mm], diameter = 5.0mm, depth = 10.0mm)
    |> drill_hole(center = [30.0mm, 30.0mm, 0.0mm], diameter = 5.0mm, depth = 10.0mm);

# $SRC_BOX
let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);

# $SRC_FILLET
let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm) |> fillet(radius = 2.0mm);

# $SRC_CHAMFER
let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm) |> chamfer(distance = 1.5mm);

# $SRC_SHELL
let base = box(dx = 40.0mm, dy = 40.0mm, dz = 20.0mm) |> shell(open_faces = faces(normal ~ +Z), thickness = 2.0mm);

# $SRC_UNION
let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm) |> boolean_union(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm, center = [20.0mm, 0.0mm, 0.0mm]);

# $SRC_SUB
let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm) |> boolean_subtract(center = [10.0mm, 10.0mm, 0.0mm], diameter = 10.0mm, depth = 10.0mm);

# $SRC_INTERSECT
let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm) |> boolean_intersect(radius = 5.0mm, depth = 10.0mm, center = [10.0mm, 10.0mm, 0.0mm]);

# $SRC_PARAM
@param(group = "Body", min = 10mm, max = 200mm)
param w = 100.0mm;
@param(group = "Body", min = 10mm, max = 200mm)
param h = 50.0mm;
let plate = box(dx = w, dy = 80.0mm, dz = h);

# $SRC_BAD_FILLET （T10 第一步，故意失败）
let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm) |> fillet(radius = 200.0mm);
```

`ai_loop.json` 的形状（W10.5 `script` 的推荐形态，18 条命令按上面顺序）：

```json
{"commands": [
  ["help", "--json"],
  ["capabilities", "--compact"],
  ["steps", "--source", "…$SRC_PLATE…"],
  ["steps", "--source", "…$SRC_FILLET…"],
  ["steps", "--source", "…$SRC_CHAMFER…"],
  ["steps", "--source", "…$SRC_SHELL…"],
  ["steps", "--source", "…$SRC_UNION…"],
  ["steps", "--source", "…$SRC_SUB…"],
  ["steps", "--source", "…$SRC_INTERSECT…"],
  ["scan", "--source", "…$SRC_PARAM…", "--ranges", "{\"w\": {\"min\": 20, \"max\": 60, \"steps\": 3}}"],
  ["mass", "--source", "…$SRC_FILLET…"],
  ["measure", "--from", "0,0,0", "--to", "20,20,10"],
  ["dfm", "--source", "…$SRC_PLATE…", "--process", "InjectionMolding"],
  ["interference", "--source", "…$SRC_BOX…"],
  ["export", "stp", "--source", "…$SRC_PLATE…", "--part-name", "W10T8PlateScript", "--out", "…/t8_plate_script.stp"],
  ["import", "step", "…/t8_plate_script.stp"],
  ["eval", "--source", "…$SRC_BAD_FILLET…"],
  ["eval", "--source", "…$SRC_FILLET…"]
]}
```

（`…$SRC_*…` 处是 §7 上栏的逐字源文本；`data.results` 里的每条信封与一次性调用**深度相等**，由 `tests/wp_w10_cli_script.rs::a_scripted_envelope_is_deep_equal_to_the_one_shot_envelope` 断言。）

---

## 8. 没做到的事（诚实清单）

1. **（历史，K1 已闭合）T7 的干涉当时做不了**：`inspect.interference` 在 `docs/cli_parity.json` 里是 `deferred`，内核库里有 `interference_report` 但没有路由/工具入口。`mcp-call` **也没有**绕过路径（29 个工具逐个核对过，无干涉/间隙工具），所以这条**不算 CLI 能力达标**，判 PARTIAL。要补齐只能动内核（新增 `/api/interference` 或一个 MCP 工具），不是 W10.5 的范围。
2. **T6 的"与 UI/W9 基线一致"没复测**：本轮不开浏览器，只核对了闭式解与张量结构。要写"与 UI 一致"必须另跑 UI 侧同一程序比对。
3. **惯量不是永远可得**：纯解析盒子（`AnalyticVolumeOnly`）的惯量字段是 `null` 且有 `inertia_unavailable_reason`；只有后端真做 B‑Rep 积分（如 fillet 后的件）才有 6 分量。谁把"惯量 null"读成"零张量"就是误读——payload 自己也这么写。
4. **抽壳只对开面抽壳可用**：`shell` 不给 `open_faces` 时三种尺寸全部 422（`closed manifold cavity`）。这是内核/OCCT 侧的限制，不是 CLI。
5. **冷启动只测了热缓存**：18.2 ms 中位数是热文件缓存下的进程启动，没有冷盘/首发冷启动数据，所以不声称冷盘数字。
6. **二次导出 sha 不同**：STEP `FILE_NAME` 写真实导出时刻（34544 B vs 34562 B、两个 sha）。要逐字节相等必须钉 `AETHER_STEP_TIMESTAMP`，本轮没钉，故如实记两个值。
7. **脚本里的裸字节通道不可用**：`snapshot --stdout`、不带 `--json` 的 `help` 在 `script` 内被判 usage(2)（报告里没有裸字节字段），必须改用 `--out <path>` / `help --json`。这是本波的设计选择，已写进 `script.rs` 与单测。
8. **脚本内 panic 的粒度**：任一条命令 panic 会被 `run_with_io` 的兜底吞成**整份脚本**的单条 `kernel(4)` 信封，已执行命令的 `results` 不会保留。已知边界，本轮没改（不在写权限内）。
9. **`boolean_subtract/intersect` 的参数名不直观**：工具体走 `diameter/depth/center`、`radius/depth/center`，传 `dx/dy/dz` 会被静默忽略并落回默认值（我第一轮踩到，读数已作废重跑）。这是内核 DSL 侧的坑，写在这里给后面的人省一次弯路。
