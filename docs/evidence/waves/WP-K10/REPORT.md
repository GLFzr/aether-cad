# WP-K10 报告

- WP: **WP-K10 抽壳解析 B-Rep（R09，档 2；连带 F01 / F08 / F05 类）**
- 分支: `task/WP-K10`（基线 `master` = `20354e0`；测试先行提交 `6082337`，product 修复提交见文末）
- 代理: `wp-k10`，日期 2026-12-06
- 写范围: `crates/aether-kernel/src/{exact_brep,healing,tessellator,step_io}.rs` + 新测试 `crates/aether-kernel/tests/wp_k10_shell_brep.rs` + `docs/evidence/waves/WP-K10/**` + `docs/evidence/gate_s/case_change_records/WP-K10.json`；**未改** `tools/gate_s/**`、未碰契约、未改既有测试/断言/容差。
  - 说明：PLAN_V3 §4.3 把本 WP 的 scope 写成 `exact_features.rs`，但抽壳实现实际在 `healing.rs`（`apply_shell_with_self_healing`），B-Rep 转换在 `exact_brep.rs`/`tessellator.rs`，STEP 写出在 `step_io.rs`；四个文件均为「相关轻量 hunk」，无契约改动。

## 1. 做了什么（逐条对应任务书动作）

1. **`exact_brep` 继承补 shell（F01/R09）** — 新增 `exact_brep::closed_shell_exact_brep(base, shell)` + `ExactManifoldSolidBRep::add_flipped_void_shell(void)`：
   - **闭合抽壳**（无开面）满足 `shell = base - erosion(base, t)`：外边界就是 `base.exact_brep` 的 boundary（逐面继承，不再写出未抽壳原体）；空腔边界是 `erosion` 的解析等距体，用与布尔链同一套 `coalesce_solid_to_analytic_exact_brep` 把已有水密网格重归到精确曲面，再作为 **void shell** 追加。
   - `add_flipped_void_shell` 只翻转 `same_sense`（trim loop 保持），于是整条 B-Rep 的散度积分体积恰为 `outer - void`，同时空腔壁法向朝材料外（渲染/网格正确）；顶点/边/面/环 id 全部重编号，`validate_closed_manifold()` 通过（V-E+F-(L-F)=2(S-G)）。
   - `HybridGeometryKernel::apply_shell`（`tessellator.rs`）在 healing 之后调用它，并把结果换成 `tessellate_exact_brep_to_solid` 的精确网格：体积走解析通道（1e-6 可达），`exact_brep` 带正确的 `outer_shell + void_shells` 归属。开面（托盘）壳无 void shell，仍显式 `exact_brep = None`（保留 WP-S8 的诚实降级，绝不继承父体 B-Rep）。
2. **带孔抽壳不退化：STEP 仍是 MANIFOLD（多壳 + 每壳闭合 + 孔壁存在）** — `step_io.rs` 精确写出新增 `BREP_WITH_VOIDS` 路径：外层 `CLOSED_SHELL`（外边界）+ 每个 void 一个 `CLOSED_SHELL`（内部按「标准实体边界」正向书写，即把存储的 `same_sense` 翻回）+ `ORIENTED_CLOSED_SHELL(.F.)`（ISO 10303-42 对 voids 的 WR1 要求）。**不再**把空腔当成第二个 `MANIFOLD_SOLID_BREP`（那是"两个重叠实体"）。
3. **F08 误杀修复（开顶合法）** — `healing.rs` 新增**分轴 + 开面感知**的可行性前置条件：开放轴需要 `t < extent`，闭合轴需要 `2t < extent`；开放顶面永远允许（`t=30/35/39` 在 100×80×50 上不再被误杀，体积 384,000/395,500/399,516 精确），只有真正塌陷（`t=40` 的闭合 y 轴 80）才 Err。该规则刻意不做成全局 `2t < min_extent`（那就是 F08 的复现）。
4. **非法抽壳（`t≥最小壁厚`/`t≤0`）→ Err** — 同一前置条件让"offset 什么都去不掉"的请求显式失败（2 mm 开顶板 `t=2/2.5` 过去返回 **Ok + 未改变的 16,000 mm³ 原体**，即 F05 类静默 no-op）；错误文案点名轴、轴跨度与 offset 侧数。`t<=0.05` 的既有拒绝保留。
5. **附带修复（本 WP 内、被 R09 暴露的真实缺陷）** — `build_analytic_inner_polys` 里"offset 曲面重标注"的符号用了**已被 hint 定向过**的法向，导致空腔圆柱的解析半径被算成 `r - t` 而不是 `r + t`（Ø20 孔抽壳的空腔孔写成半径 5 而非 15）。网格体积看不出来（顶点解算是对的），但解析 B-Rep 归属一算就错 11.2%。改为用曲面自身的几何法向定符号（新增 `shell_surface_normal`）。
6. **Gate-S 用例草案 + case_change_record（不改 `tools/gate_s/**`）**：
   - `docs/evidence/waves/WP-K10/gate_s_case_draft.json`：3 条（F08 合法厚壁开顶壳；超厚开顶壳必须拒绝；闭合带孔壳 = `BREP_WITH_VOIDS` + 1e-6 闭式体积）。
   - `docs/evidence/gate_s/case_change_records/WP-K10.json`：additive；前两条可直接用既有断言类型合并；第三条需要仪器扩展（`parse_step()` 目前只数 `MANIFOLD_SOLID_BREP`/`FACETED_BREP`，会把 `BREP_WITH_VOIDS` 判成 `NONE`），已写成 **instrument change request** 交 Lead 决定，未擅自改仪器。

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

环境（照抄）：

```bash
cd /g/newcad/.worktrees/WP-K10
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K10
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
cargo test -j 1 -p aether-kernel --test wp_k10_shell_brep
```

| 判据 | 命令 | 实测值 | 结论 |
|---|---|---|---|
| `shell_with_holes_step_is_manifold` 绿（100×80×50 盒 + Ø20 通孔，t=5，体积=闭式解 1e-6；STEP 多个 CLOSED_SHELL 且每壳闭合） | 上表命令 | `test result: ok. 3 passed; 0 failed`；体积 `160566.370614359` = `148000 + 4000π`（rel 0 < 1e-6）；`exact_brep.void_shells.len()==1`；STEP：`BREP_WITH_VOIDS` 1 + `CLOSED_SHELL` 2 + `ORIENTED_CLOSED_SHELL` 1 + `CYLINDRICAL_SURFACE` 2，两个 CLOSED_SHELL 的每条 EDGE_CURVE 恰好正/反各一次（测试内解析 STEP 字节核对），无 `FACETED_BREP`，honesty `degraded=false` | **通过** |
| `shell_volume_matches_closed_form` 绿 | 同上 | 闭合盒壳 `64,384`（1e-6）；闭合圆柱壳 `π(20²·50 − 18²·46)=5,096π=16,009.6605…`（1e-6，40-gon 网格只能到 4.1e-3，故该判据只能由解析曲面满足）；两者 `exact_brep.void_shells.len()==1` 且 `validate_closed_manifold()` 通过 | **通过** |
| `open_top_shell_is_allowed` 绿（F08 开顶 t=30 不再误杀） | 同上 | 开顶 100×80×50：t=30/35/39 → Ok，体积 `384,000/395,500/399,516`（1e-6）；t=40 → `Err`；开顶 100×80×2 板：t=1.5 → Ok `12,265.5`（1e-6），t=2.0/2.5 → `Err`（不再静默 no-op） | **通过** |
| 三条都有 proven-red（基线 master 上红） | `git checkout 6082337 -- .`（仅测试提交，产品码=master 20354e0）后同命令 | `test result: FAILED. 0 passed; 3 failed`：① `160514.757203218 vs 160566.370614359 (rel 3.214e-4)`；② `the planar closed shell must carry an exact B-Rep`；③ `got Ok with volume 16000.000 mm^3`（静默 no-op） | **通过**（§3 + `proven_red_baseline.log`） |
| `cargo test -j 1 -p aether-kernel` 全绿 | `cargo test -j 1 -p aether-kernel --no-fail-fast` | **25 个测试 target / 95 passed / 0 failed（exit 0）**，含 3 条新测试（`kernel_suite_after_fix.log`） | **通过** |
| 既有测试一个不少 | `git grep -h '#\[test\]' master -- 'crates/aether-kernel/**' \| wc -l` vs 分支 | master **124** → 分支 **127**（= 124 + 新 3 条）；`git diff --stat master` 只改 4 个 src 文件 + 1 个新测试文件，无既有测试改动 | **通过** |
| 格式 / 静态 | `cargo fmt --all -- --check`；`cargo clippy -j 1 -p aether-kernel --all-targets -- -D warnings` | 均 exit 0（`fmt_check.log` / `clippy.log`） | **通过** |
| 相邻 crate 不回归 | `cargo test -j 1 -p aether-lang` | **8 个测试 target / 35 passed / 0 failed（exit 0）**（`lang_suite_after_fix.log`）：DSL 开顶抽壳路径（`wp_k2_local_selectors` 等）不受影响 | **通过** |

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

- 基线 commit：**`20354e0`**（分支起点 master）；测试先行 commit：**`6082337d8a9baadcca27d6fdd098a8182d5b360b`**（只加测试文件，产品码未动）。
- 命令：`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K10 cargo test -j 1 -p aether-kernel --test wp_k10_shell_brep`
- 修复前结果：`test result: FAILED. 0 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out`（exit 101）
  1. `shell_with_holes_step_is_manifold` — `closed shell of a 100x80x50 box with a Ø20 bore: measured volume 160514.757203218 mm^3 vs closed form 160566.370614359 mm^3 (relative error 3.214e-4 > 1e-6)`；
  2. `shell_volume_matches_closed_form` — `the planar closed shell must carry an exact B-Rep`（闭合壳 `exact_brep` 为 `None`；圆柱闭合壳体积走 40-gon 面片，0.41% 偏差）；
  3. `open_top_shell_is_allowed` — `an open-top 2 mm plate shelled by t=2 mm has no floor left and must be refused; got Ok with volume 16000.000 mm^3 (the unchanged 16,000 mm^3 input is a silent no-op)`。
- 完整日志：`docs/evidence/waves/WP-K10/proven_red_baseline.log`（该 log 是"新测试 + master 产品码"的实跑输出）。
- 修复后：`docs/evidence/waves/WP-K10/green_after_fix.log`（`3 passed; 0 failed`）。

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

| 文件 | 改动 | 说明 |
|---|---|---|
| `crates/aether-kernel/src/exact_brep.rs` | +≈260 行 | 新增 `add_flipped_void_shell`、`component_signed_volume`、`component_solid`、`closed_shell_exact_brep` |
| `crates/aether-kernel/src/tessellator.rs` | ≈20 行 | `apply_shell`：闭合壳升级为精确 B-Rep，开面壳保持诚实 `exact_brep=None` |
| `crates/aether-kernel/src/step_io.rs` | +≈80 行 | `BREP_WITH_VOIDS` 写出；void 面 `same_sense` 翻回；S11 多体路径原样保留（无 void 时逐字节不变） |
| `crates/aether-kernel/src/healing.rs` | +≈85 行 | 分轴/开面感知可行性前置条件；`shell_surface_normal` 修 offset 曲面符号（空腔圆柱 r+t） |
| `crates/aether-kernel/tests/wp_k10_shell_brep.rs` | 新增 3 测试 | 判据唯一 witness |
| `docs/evidence/waves/WP-K10/**`、`docs/evidence/gate_s/case_change_records/WP-K10.json` | 新增 | 四件套 |

- **既有测试/断言/容差：零改动**。特别地，WP-S8 的 `shell_export_honesty::shelled_solid_declares_no_parent_analytic_brep`（开顶 2 mm 壳必须 `exact_brep=None`）与 `shelled_solid_exports_its_own_geometry_not_the_parent_block` 保持原样且仍绿 —— 本 WP 只升级**闭合**壳；开面壳的诚实降级语义没有被放宽，也没有被"顺手"改成继承父体 B-Rep（那正是 F01）。
- **契约：未触碰**（`aether-contracts`、`T15.0b_contract.md` 无 diff）。
- **数据模型语义**：`ExactManifoldSolidBRep.void_shells` 从此真正被赋值（此前恒空）。约定写进 `add_flipped_void_shell` 文档：存储的 void 面是"材料外向"（`same_sense` 相对标准实体边界取反），故散度体积=outer−void、网格法向正确；STEP 写回时取反 + `.F.`。这不需要改契约（字段已存在）。
- **S11 兼容**：`BREP_WITH_VOIDS` 分支只在 `void_shells` 非空时走；无 void 的多体/单体导出仍走原 `partition_exact_brep_shells` 逻辑，S11 的两条测试仍绿。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **开面（托盘）抽壳仍是 FACETED_BREP**（S05 的 shell(盒+通孔) 场景）：open-face 壳没有 void shell，要做解析 B-Rep 需要"外边界减开面 + 开口 rims"的精确 trim 拓扑（等价于一次开放布尔），不在本 WP 写范围且无 witness。当前是**诚实降级**（`exact_brep=None` + `degraded=true` 带原因），不是假 MANIFOLD。**需要 Lead 决策**：是否开一个后续 WP（建议 WP-K10b/WP-I1x）用同一套 coalesce 把单连通开面壳也升级；这会改变 app 侧 `spec_parameterization_eval` 的 FACETED 基线计数，需要同步重基线。
2. **闭合壳解析化有前提**：① 只支持"1 个外边界 + 1 个 void"（多 void、多体+void 回退诚实 mesh）；② base 必须自带解析 `exact_brep`（若 base 是上一轮遗留的纯网格则回退）；③ void 的解析重归属过了 2% 体积审计门（`coalesce` 自带）。这些回退都是 `None` → 老路径，不会写出错体。
3. **OCCT 后端（`--features occt`）的 R09 未变**：`AutoKernel` 的抽壳结果在 OCCT handle 上，不经过 `BRepSolid.exact_brep`；本 WP 只修纯 Rust/解析通道。若 K5 默认化 OCCT，R09 的判据需要按 OCCT 通道另立（或走 D5 导出）。
4. **Gate-S 仪器缺 `BREP_WITH_VOIDS` 识别**：`tools/gate_s/model.py:parse_step()` 只数 `MANIFOLD_SOLID_BREP`/`FACETED_BREP`，闭合壳新导出会被判 `NONE`。已写 `case_change_records/WP-K10.json` 的 instrument change request，**未擅自改仪器**；第三条 Gate-S 用例因此只处于草案态（staged, not merged）。
5. **DSL 没有"闭合抽壳"入口**：`shell` 的 `open_faces` 选择空集在解析通道可用但契约 D15.5 在 OCCT 通道要求 Err。R09 的 STEP 化目前经 kernel API 可达（本 WP 3 条测试即 kernel 级）；是否给 DSL 一个显式 `closed = true`/空选择语义需要**契约决策**（不在本 WP 范围）。

---

### fixed / resolved / not_covered（口径三数）

- **fixed**：3 —— F01（抽壳件导出未抽壳原体 / 无解析 B-Rep 表示）、R09 的闭合壳解析 B-Rep + 精确体积通道、F08 的"单轴前条件误杀合法开顶抽壳"（改为分轴规则后 t=30/35/39 仍精确）；
- **resolved**：2 —— F05 类"抽壳静默 no-op"（非法厚度现在显式 Err）、以及 cavity 圆柱 offset 半径符号错误（`r-t` → `r+t`）；
- **not_covered**：5 —— 开面壳解析化、多 void/多体闭合壳、无解析 base 的抽壳、OCCT 通道 R09、DSL 闭合抽壳入口（详见 §5）。
