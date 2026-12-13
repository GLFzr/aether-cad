# AETHER-CAD Phase 18–25 演进 · 阶段交接文档

> **编写时间**：2026-12-14T00:20+08:00
> **交接原因**：总控 Lead 按用户指示停止推进，交下一任 Agent 接力。
> **基线**：`master @ ec52384`（干净工作树，领先 `origin/master` **138** 个提交）
> **本文件定位**：**唯一可信的现状快照 + 接手清单**。凡与其他文档冲突，以本文件的实测数字为准，并优先复核。

---

## 0. 30 秒速览

| 维度 | 现状 |
|---|---|
| Wave 1–3 | ✅ **全部 closed**，三构建门禁 `ALL_GATES=1` + FSEC `PASS`，证据在 `docs/evidence/waves/W{1,2,3}/WAVE_SUMMARY.md` |
| Wave 4 | ⚠️ **半成品**：3/4 已合并但**未过门禁**、**两份独立审查未完成**、1 包（WP-19.1）被从崩溃代理手里**抢救成未审提交** |
| Wave 5–8 | ⬜ 未开始（19 个 WP） |
| 测试计数（W3 门禁口径） | default **1067** / analytic **843** / occt 套件 **621**，全 0 failed |
| ⚠️ 计数已过期 | `master` 之后又合入 Wave 4 三包，**当前真实计数未知**，必须重跑门禁 |
| 未关闭缺陷 | 5 个 `OPEN-*` 跟踪项（4 个未排期、1 个路由 WP-18.5） |
| 最大风险 | 不要相信任何 `REPORT.md` 的自述；本文件 §10 列了**四种"看起来绿"的形态**，前三波每一种都真实发生过 |

**你要做的第一件事不是写代码**，而是按 §6 的顺序把 Wave 4 收口。Pipeline 里有 ~7700 行未审提交在等着被验证或退回。

---

## 1. 已完成：Wave 1–3（每波都有门禁 + FSEC 双绿）

### Wave 1 —— 内核底座（3 包，基线 `36b5091`）

| WP | 内容 | 合并 | 独立审查 | 关键实测 |
|---|---|---|---|---|
| 18.1 | OCCT 跨平台 FFI 编译基建 + `BinTools` 分析桥（5 入口） | `1279310` | 可信 + 核销 | kernel-occt **114** passed；`wp_i8_gear` 5 passed |
| 18.4 | `disc32` 性能、抽壳缺陷根治、`budget_ms`/S09 接线 | `e00604f` | 可信（二轮） | disc32 **0.22 s**（基线 5.49 s）；kernel 207 / app 218 / spec_eval 9 |
| 20.1 | `PlanarSketchSolver` 工业化（弧 + 11 类约束 + 诚实失败） | `bf3bc38` | 两轮可信 | `aether-math` **34** passed；panic 可达路径 0 |

- 门禁：`ALL_GATES=1`（977/763/586），FSEC PASS，three-build 台账缺失 0。
- 本波最有价值的证据：`disc32` 提速 **24.5×** 经审查强制走 BSP 对照，体积 rel `1.1e-15`、面积 `1.3e-16`、质心 `1.8e-15`；5 个近似边界件准入计数全 0。

### Wave 2 —— 七通道 + 草图语言（2 包，基线 `de24702`）

| WP | 内容 | 合并 | 关键实测 |
|---|---|---|---|
| 18.2 | M17 七通道打通（Path A），契约 `+266/−0`（11 方法全默认 `Err`） | `3678fdf` | 四通道 exit 0；IGES `126/128/144` 各 26 条且随模型变；`measure --faces` 50.0 exact |
| 20.2 | `.aether` 草图修复 + AST 全节点 Span + `solve_sketch_json` | `89586a9` | lang 92 passed；环域 rel `1.7e-15`；solve 冷 0.36 ms |

- 门禁：`ALL_GATES=1`（1014/794/601），FSEC PASS。
- ⚠️ **本波埋了一个雷**：`20e84ca` 在 `sketch.rs` 引入了 `HashMap` 迭代序依赖，导致后续非确定性（Wave 3 才被发现）。**Wave 2 的绿含运气成分**，见 §10 形态 ③。

### Wave 3 —— TNP / 重写器 / 工程图（3 包，基线 `8cbc5bb`）

| WP | 内容 | 合并 | 关键实测 |
|---|---|---|---|
| 18.3 | TNP `PersistentId` 进契约；空腔改**壳归属**；AAG 读真几何 | `fa4f775` | 26 bound / 0 lost；删孔则 lost；AAG 盒 `4000/4000/5000/5000/8000/8000` |
| 20.3 | 双向 AST 重写器 v2 + DSL v2 | `c8a7d31` | 无损重写（未触及区间逐字节同）+ **修好三条既有算术谎言** |
| 21.1 | HLR 原生曲线 + 阶梯剖 + 局部放大 | `78d0e17` | DXF 按规范可读（组码 `0/3/9/5`，控制点 5） |

- 门禁：`ALL_GATES=1`（1067/843/621），FSEC PASS。
- **门禁红了三次**，每次暴露一个真问题（详见 `W3/WAVE_SUMMARY.md` §4）：
  1. NIST STEP 导入 422（空腔探针拒绝整个拓扑报告）
  2. SVG 写出 panic（Boehm 插入 `k - degree` usize 下溢，普通二次 Bézier 即触发）
  3. 圆角测试单跑绿多跑红（`HashMap` 迭代序）
  4. 修好后"恒绿"但引擎恒定只上 8/9 条倒角

---

## 2. 半成品：Wave 4 的真实状态（**这是你接手的主战场**）

**基线 `d31ecfe`，四个 WP 并发。真实完成度如下——不要看板上写的 `dispatched`。**

| WP | 代码 | 合并 master | 独立审查 | 真实状态 |
|---|---|---|---|---|
| 24.1 CSR + 热分析 + TNP 面载荷 | 已提交 `848184c` | ✅ `7f3f557` | ❌ **审查代理中途失败** | 自述 6/6，**未签** |
| 22.1 OCCT 自由曲面 FFI | 已提交 `98bc0b5` | ✅ `88fc1c5` | ❌ **审查代理中途失败**（留下未跟踪探针） | 自述 3/3，**未签** |
| 21.2 TNP 尺寸 + GD&T + 图框/BOM | 已提交 `75a96c3`+`205bbdd` | ✅ `1827435` | ❌ **从未派审查** | 自述 2/2，**未签**；另有 2 条已授权未执行的小改动 |
| 19.1 SessionHub + SSE/Ack + `--live`/`ui` | **已抢救提交 `929b747`**（34 文件 / +7722 行） | ❌ **未合并** | ❌ 从未派审查 | 代理写完代码与报告后崩溃、**死前没提交**；我按原样抢救到 `task/wp-19-1`，并在提交信息里标注"unverified" |

**Wave 4 门禁从未运行。** 因此当前 `master` 上的测试计数是 **W3 的 1067/843/621，已经过期**。

### 2.1 WP-19.1 抢救内容（可直接接手，不必重写）

工作树 `G:/newcad/.worktrees/wp-19-1`，分支 `task/wp-19-1` @ `929b747`，相对基线 `d31ecfe`：

- 新增：`session_hub.rs`(1188) / `jobs.rs`(442) / `cli/live.rs`(604) / `cli/edit.rs`(342) / `cli/ui/` / `routes/`（10 个模块，含 `session.rs` 的真 `text/event-stream`）/ `tests/wp19_1_live_bus.rs` / `docs/evidence/waves/WP-19.1/`（含 REPORT、proven_red、两构建测试日志）
- 修改：`server.rs`(+228) / `main.rs`(+83) / `cli/mod.rs` / `lib.rs` / `docs/CLI.md` / `docs/cli_parity.json`
- 它的自测日志声称两构建绿（5/15/20 + evidence 14），**但那是自述，你必须自己复跑**。

⚠️ **一个陷阱**：我在派单时把 `routes/mod.rs`、`cli/ui/mod.rs` 写成"总表入口，由 Lead 波尾接线"。该代理**自己接了**（`lib.rs` +7 注册模块）。**审查时按实际必要性判断，不要因为字面白名单而判废**——这属于"不接线则功能不可达"的机械必需（见 §8 例外清单）。

---

## 3. 未开始：Wave 5–8（19 个 WP）

| Wave | WP | 要点 |
|---|---|---|
| 5 | 19.2 / 23.1 / 24.2+24.3 | 前端实时桥 + 装配 AutoKernel 化 + 稀疏 LDLT/模态/四面体网格（🟠 ONLINE-GATED） |
| 6 | 19.3 / 20.4 / 21.3 / 22.2 / 23.2 / 24.5 | Tauri 原生壳（🟠 ONLINE-GATED）/ 草图画布 / 矢量 PDF / Zebra 曲率 / 机构 / 接触 |
| 7 | 22.3 / 23.3 / 24.4 / **18.5** | 多折弯钣金 / 装配 UI / FEA 云图 / **Gate-S 两构建 S 类 lie = 0** |
| 8 | 25.1 | Fuzzing + CSRF + Windows OCCT CI + 全链路验收 + `v1.0.0` |

---

## 4. 跟踪项台账（5 个 OPEN + 3 条路由 + 1 条口径）

| 项 | 内容 | 状态 |
|---|---|---|
| `OPEN-BEVEL-01` | **analytic 后端**第 9 条凸边倒角被 `is_watertight` 拒绝（**OCCT 产品默认 9/9 不受影响**）。拒收诚实（网格真有 3 条 boundary tri）；线索＝BSP/ear-clip 在**镜像侧**数值不对称（孪生切刀具体积只差第 13 位，一个 watertight 通过、一个留洞）。绊线用例已按构建分支断言（occt 9/9、analytic 8/9） | 未排期 |
| `OPEN-TESS-01` | `exact_tessellator` 对被裁剪球面（三圆角交汇 corner blend）三角化失真：12×R1 **1.2005%**、12×R2 **8.7408%**（单边 R2 为 0）。20% 是**临时失效护栏非精度承诺**；绊线用例断言缺陷存在 | 未排期 |
| `OPEN-AAG-01` | AAG 曲面面积弦近似 **+4.954%**（平面精确）；`AREA_REFINE_MAX_DEPTH=0` 是**打开就错**——depth=6 时同一锥台侧壁 `369560 mm²`（**+6476%**），因扇形三角形跨 `u=2π↔0` seam 落到对侧参数片 | 未排期 |
| `OPEN-DSL-01` | `if/for` 读 `@param` 显式拒绝（解析期折叠会固化第一个参数值）。真做需**逐语句执行 + 改 `app`/`mcp` 的 features 读取面** | 未排期 |
| `OPEN-CAVITY-01` | 两后端腔体语义分歧：`100×80×50` 内抽 2mm 只开 `+Z` → analytic **5** 面（含腔底 `7296 mm²`）/ OCCT **4** 面。**原"通孔孔壁"依据已被推翻**（两侧都 `true`），现依据是开口壳 | 路由 **WP-18.5** |
| Gate-S 过时用例 | `WP-K5-M17-occt-owned-iges-refusal`、`-section-refusal` 断言"M17 必拒"，已被 WP-18.2 合法解除 | 路由 **WP-18.5** |
| 五种图纸画法未接线 | 阶梯剖/局部放大/半剖/装配交替剖面线/中心线+螺纹线 仅"内核 API + 独立 DXF 导出"，**未接 `DrawingSpec`/CLI**。交接清单在 `WP-21.1/REPORT.md §5.1`（13 个 API 签名 + 需加的 6 字段 + 3 处字面量 + 3 条机器判据） | 路由 **WP-21.3** |
| UI 面距未接线 | `context.faces.minDistance` 仍 `pending`（内核已有 `face_a/face_b`） | 路由 **WP-20.4 / 23.3** |
| 能力口径 | 每波收尾须更新 `docs/CAPABILITY_SCOPE.md` 的 AUTO 数字块（`update_test_counts.py --default --occt --analytic` + `gen.py` + `check.py`）。**脚本只刷 default，另两项必须手动传** | 每波必做 |

---

## 5. 环境与已修的坑（照抄即可）

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1          # OCCT C++ FFI 并发会 0xc0000005
cargo -j 1                          # clippy 可 -j 2
```
- **每棵工作树必须独立 `CARGO_TARGET_DIR=G:/newcad/target/wt/<wp>`**，波尾 `rm -rf` 回收（每棵 8–12 GB）。
- **本机没有 `tee`**：输出一律 `> file` 再 `tail`。`tee | tail` 会截断并误报（历史事故 32/188 → 14/325）。
- **OCCT 预编译只有 20 个静态库**，无 `TKHLR`/`TKDEIGES`。**但 WP-22.1 的 Spike 已证明 Path A 够用**：pipe shell / filling / splitter / offset / thick solid / draft / 变半径 fillet / 周期 B-spline **12/12 全可行**。
- `crates/aether-kernel-occt/build.rs` 现有 `CPP_SOURCES` 4 项（含 `surfacing_ffi.cpp`）与 `has_surfacing_ffi` cfg；**未置位时 Rust 侧返显式 `Err`**。
- **`.git` 的 Windows ACL 曾对沙箱令牌只给 `(S,X)`**，导致 `git commit` 报 `index.lock: Permission denied`。已用单命令诊断+修复（`WRITE_OWNER` 已验证），恢复脚本留在 `G:/newcad/.acl-recovery/`。若复发，按 `diagnose-windows-sandbox-acl` 技能再跑一次。
- **不要用 `python -c "... \`...\` ..."` 写含反引号的中文文档**：bash 会做命令替换并静默吞掉内容（我踩过，看板被写坏）。

### 门禁命令（**必须在零代理编译的窗口跑**）

```bash
bash tools/lead_gate/gates.sh W4          # 三构建 + 测试名台账；--with-gate-s 另跑 Gate-S 快档
bash tools/fsec_gate.sh --full            # L0 audit --strict(P0=0) + fmt + clippy + workspace tests + 数字台账
python tools/docs_gate/check.py
python tools/docs_gate/check_final_consistency.py
python tools/ui_gate/regen_manifest.py --check   # 触前端时
```
`gates.sh` 产出 `docs/evidence/waves/<wave>/{gates.log,gates.summary,test_names_*.now}`。**不要只看 `ALL_GATES=1`**，按 §7 自己 `comm` 一遍。

---

## 6. 你接手后按序做的六件事

### 第 1 件：接手并验证 WP-19.1（最大的一块）
```bash
cd G:/newcad/.worktrees/wp-19-1
git log --oneline -1                    # 应为 929b747（我抢救的 wip 提交）
export CARGO_TARGET_DIR=G:/newcad/target/wt/wp-19-1
cargo test -j 1 -p aether-app                       # 复跑，别信 REPORT
cargo test -j 1 -p aether-app --no-default-features
```
- 复跑通过 → 派**独立无记忆审查**（破坏性验证：把 SSE 端点改成一次性返回、把 undo 改成独立栈、把 `/api/health` 塞回内核锁，各看用例是否变红）；
- 复跑失败 → 按失败点修，**不要重写**（架构与文档都对，缺的可能只是收尾）。

### 第 2 件：补完 WP-24.1 与 WP-22.1 的独立审查
两个原审查代理都中途死了，**工作树里留着它们的未跟踪探针**，先清：
```bash
rm -f G:/newcad/.worktrees/wp-22-1/.review_destructive.sh G:/newcad/.worktrees/wp-22-1/.review_run1.sh G:/newcad/.worktrees/wp-22-1/crates/aether-kernel-occt/tests/zzz_review_probe.rs
rm -f G:/newcad/.worktrees/wp-24-1/crates/aether-fea/tests/zz_review_probe.rs
```
审查要点（我已拟好、但没跑完）：
- **24.1**：`wp24_1_csr_invariance` 的黄金值必须**来自基线**而非改后重录；瞬态对 Fourier 级数的 `3.6e-4` 与 Δt 比 `2.34` 复算；TNP 面载荷 100→120 mm 重绑是真拓扑重绑还是字符串巧合。
- **22.1**：`build.rs` **恰 3 处**改动（数组追加项 + `rustc-check-cfg` + 成功分支 `rustc-cfg`），前三项源文件顺序不变；契约 `156 0`（零删除）；**变半径圆角 `z=1` 实测 2.102286 vs 线性律 2.2 的 0.098 mm 端部偏差**是"实现没跟上"还是"量具只能读成品剖面"——**这条判定决定该判据是真达标还是看起来绿**。

### 第 3 件：补完 WP-21.2 的两条已授权未做的小改动
1. `crates/aether-mcp/tests/wp_i2_tolerance_pmi.rs` 的 `FLATNESS` 断言**加 datum A 的显式校验**（只许更严，不许改弱）；
2. 根除测试副产物污染：`crates/aether-kernel/tests/wp_21_1_{drawing,views}.rs` 的 `write_evidence` 改为写 `std::env::temp_dir()`，并 `git rm` 掉 `docs/evidence/waves/WP-21.1/raw/wp_21_1_{drawing,detail}.dxf`（**已确认只有写、没有读**）。这两次门禁都被它害得"工作树不干净"。

### 第 4 件：跑 Wave 4 权威门禁
```bash
bash tools/lead_gate/gates.sh W4
bash tools/fsec_gate.sh --full
```
自己 `comm` 三份台账；用本次实测刷新 `docs/evidence/docs_gate/test_counts.json`（**三项都传**）；写 `docs/evidence/waves/W4/WAVE_SUMMARY.md`。

### 第 5 件：合并与回收
```bash
cd /g/newcad
git merge --no-ff task/<wp> -m "..."
git worktree remove G:/newcad/.worktrees/<wp> --force
git branch -d task/<wp>
rm -rf G:/newcad/target/wt/<wp>
```
⚠️ **审查代理的 `REVIEW.md` 必须在分支 lineage 里**，否则每次核销都会产生 add/add 冲突（我遇到过，解法是取被合并分支版本，但要人工确认内容含核销节）。

### 第 6 件：开 Wave 5
按 `docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md` §4 派 3 路（19.2 / 23.1 / 24.2+24.3）。⚠️ `24.2`/`24.3` 是 🟠 `ONLINE-GATED`（要 `crates.io` 拉 `faer`/`robust`/`parry3d`），**断网则按计划里的止损备选**（纯 Rust AMD+LDLT / 自研 BSP-Tet），不许卡死。

---

## 7. 完成的定义（判据，不是态度）

一个 WP 只有在**同时**具备下列五项时才算完成：

1. 限域代码 + 新增测试（**越界=判废**，机械必需例外见 §8）；
2. `docs/evidence/waves/<WP>/proven_red.json`：**修复前**在基线跑红的记录（commit sha + 用例名 + 命令 + 退出码 + 输出摘要）；
3. `docs/evidence/waves/<WP>/REPORT.md`：五段式，且**必须同时给出 `fixed / resolved / not_covered` 三个数**；
4. **独立无记忆审查代理**签署的 `REVIEW.md`，结论为**可信**（"有条件可信"必须把阻塞项清零）；
5. 波尾门禁：`gates.sh` ALL=1（三构建 + 台账零丢失）+ `fsec_gate.sh --full` PASS（`audit --strict` exit 0）。

**Lead 不写业务功能、不代签审查、不宣布某 WP 通过。** 我只做：建 worktree、派单、批量机械授权、跑门禁、合入、裁决阻塞、写波次报告。

---

## 8. 写域白名单的"机械必需"例外（已形成的先例，按此判）

新增字段/新增文件**必然**波及其它文件时，允许**限定范围的机械改动**，条件是：① 新增行只有那一句；② 删除行为 0；③ 无顺手逻辑改动；④ REPORT §4 贴 diff 原文；⑤ 审查逐处核。

已批过四类，供你沿用：
1. `pub mod sketch;`（新增模块注册，WP-20.2）
2. `persistent_id: None,`（新增契约字段导致所有 literal 补值，WP-18.3，6 文件 23 处）
3. `build.rs` 的 `CPP_SOURCES` 追加 + `rustc-check-cfg` + `rustc-cfg`（新增 C++ 源必须注册，WP-22.1，恰 3 处）
4. `wp_i8_gear.rs` 的 3 行注释更正（旧注释已成假话，WP-18.1）

**注意**：第 4 类说明"改注释"也可能是必需的——如果旧注释描述的行为已经不成立，留着它就是留一句谎。

---

## 9. 十二条纪律（前三波血的教训，逐条都有事故对应）

1. **Proven-Red 必须先红**，且必须是**行为红/能力红**（`0 passed / N failed`），不能拿"编译错误"冒充（新增 API 的 `E0432/E0599` 是可接受的"能力红"，但要与行为红分开列）。
2. **不许照抄文档行号去写红**。计划里的位置经常与现状不符（例：`100×80` 回退的真实位置是 `extrude` 缺 `section` 的默认参数，不是"草图空轮廓"；`aag.rs` 的 `is_inner_cavity` 早已不是写死 `false`）。**以实测定位**，定位结论写进 REPORT。
3. **断言只能更强，不许放宽**。改既有断言必须：贴 diff 原文 + 论证"为什么更强" + 说明不是为过测试。允许"修正被证明错误的期望值"，不允许"降低门槛"。
4. **两构建都要跑**：`cargo test --workspace` 与 `--workspace --no-default-features`。W2 的 `TEST_ANALYTIC=101` 就是只跑一种构建漏掉的。OCCT 专属能力用 `cfg` 分离，无 occt 时给**显式拒绝**。
5. **判据要读交付物**（导出的 DXF/STEP/PDF 文件），不要只断言内存对象。WP-21.1 的 B2 就是"内存对、DXF 错位"。
6. **不许自证**：写端和读端用同一个错误约定，测试会绿而文件全错（WP-21.1 的 B1：SPLINE 组码错位，判据 `group(72)==5` 用写端约定自证）。要引入**第三方规范/独立解析器**读。
7. **不许用条目计数当证据**（"137 处 `A` 命令"不算真弧；要半径、轴比、端点落位）。
8. **缺陷要么修，要么立 `OPEN-*` + 绊线用例**。绊线用例断言"缺陷存在"，修复日**必须变红**，强制更新常量与台账。不许塞进容差、不许改判据、不许 `#[ignore]`。
9. **门禁必须在零代理编译的窗口跑**（`gates.sh` 与 `fsec_gate.sh` 期间不要有代理在编），否则 OCCT 并发崩溃会造成假红。
10. **报告 ≤25 行**，三数（fixed/resolved/not_covered）必须与实测对得上；`not_covered` 不许混进 `fixed`。
11. **同一判据连续 3 次修不过 → 停手**，写"阻塞分析报告"（现象/已试/根因判断/需要什么），不许硬猜、不许降判据。
12. **代理有权顶回 Lead**。本阶段有三处我的指令是错的（见 §11），都是代理拿实测顶回来的，结果是好的。**你要允许并鼓励这种顶回**。

---

## 10. 四种"看起来绿"的形态（识破方法）

| 形态 | 案例 | 如何识破 |
|---|---|---|
| ① **自证闭环**：写端/读端同一个错误约定 | WP-21.1 SPLINE 组码错位 | 用**第三方规范或独立解析器**读交付物 |
| ② **对象错位**：断言内存、交付文件错 | WP-21.1 局部放大边界圆 vs 弧坐标错位（内存 2.0 ≤ 4.0，文件 5.85/9.55） | 判据**只读导出文件** |
| ③ **顺序依赖/非确定** | `sketch.rs:971` 走 name-keyed `HashMap` → 三角形首顶点随机旋转 → 边 id 变 → 倒角接受/拒绝翻转 | **同一输入连续跑 16 次 + 两个独立进程**，结果必须逐位相同 |
| ④ **期望值固化了缺陷** | `wp_s9_honesty` 的 `0.03046` 钉的是 8/9 倒角的残缺体 | 用**完整几何**重算一遍期望值；差值本身就是缺陷量 |
| ⑤（附带）**跨测试共享状态** | 单跑绿、多跑红 | `-- "<任意前一个测试>" <目标测试>` 逐对试；若"任意前一个"都触发，说明是进程级状态 |

**另有一条已经证实的历史假绿**：Wave 2 的 `1014 passed` 含运气成分——确定性问题自 `20e84ca` 就在，只是当次哈希种子恰好命中好分支（基线实测 6/12 是硬币）。**"恰好绿"不等于"正确"。**

---

## 11. 我（上一任 Lead）犯过的错，供你避开

1. **派单写了错的基线 sha**（`4198d10` vs 实际工作树 `e00604f`）。→ 每份任务书的基线以 `git -C <worktree> log -n1` 为准。
2. **给 WP-21.2 的指令写反了**："断言 `≈0.0362` 不是 `0.0304`"——缺陷态才是 `0.03046`，完整体是 `0.03624`。代理按事实纠正了我。
3. **让 WP-21.2 用"默认 vs `--no-default-features`"验 OCCT 分支**，但 `occt` 不是 `aether-mcp` 的默认特性，两条命令其实都是 analytic。**核 `Cargo.toml` 的 default features 再用 `cfg`/`--features`**。
4. **任务书里的破坏性验证映射写错**：我说"撤 `ensure_shell_removed_material` → 超厚内腔用例红"，实测是**重抽壳**用例红；我说"改坏 `extract_drafting_brep` → drawing/hlr 红"，实测它们消费 `drafting_solid`，红的是 app 断言。→ 破坏性验证的映射必须由**执行者**按实际调用链确认。
5. **一次错误前提被写进了"实测"列**：WP-18.3 报"解析后端孔壁 `false`"，实际两侧都 `true`。这是代理的问题，但**我应该更早要求它给复现命令**。→ 凡"实测"列，必须能贴出可复跑命令。
6. **我用 `python -c` 写含反引号的中文文档**，bash 命令替换把看板写坏。→ 改文档用编辑工具，不要走 shell heredoc/`-c`。

---

## 12. 关键文件索引

| 用途 | 路径 |
|---|---|
| 唯一执行蓝图（27 WP / 8 波） | `docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md` |
| 作战交接罗盘（8 条硬边界 / 派单模板 / 门禁体系） | `docs/PHASE18_25_LEAD_HANDOVER.md` |
| 进度看板（27 WP 明细 + 裁决日志 + 遗留项） | `docs/evidence/waves/V3_BOARD.md` |
| 波次报告 | `docs/evidence/waves/W{1,2,3}/WAVE_SUMMARY.md` |
| 门禁读数与台账 | `docs/evidence/waves/W{1,2,3}/{gates.summary,test_names_*.now}` |
| 测试数单一数据源 | `docs/evidence/docs_gate/test_counts.json` |
| 能力口径（对外声称的红线） | `docs/CAPABILITY_SCOPE.md` |
| 各 WP 证据 | `docs/evidence/waves/<WP-ID>/{REPORT.md,REVIEW.md,proven_red.json,raw/}` |
| Wave 4 未审代码 | `task/wp-19-1`(`929b747`) / `task/wp-21-2`(`205bbdd`) / `task/wp-22-1`(`98bc0b5`) / `task/wp-24-1`(`848184c`) |

---

## 13. 最后：这套制度唯一值得继承的东西

不是"能画零件"，而是**把"我以为做完了"变成"机器判定做完了"**。

本阶段一共出现 **7 次"代理说绿了、实际没有"**，每一次都是靠"回原始证据 + 独立复现"抓出来的，没有一次是靠读报告发现的。所以你接手时请保持同一个默认假设：

> **任何 `REPORT.md` 都是待核实的声明，不是事实。**

具体到操作层面就三件事：**① 回基线复现红；② 读交付物不读内存；③ 同一输入多跑几次看是否稳定。** 这三件事抓住了，本阶段四种"看起来绿"全都跑不掉。

祝顺利。
