# WP-S3 独立审查报告（REVIEW）

- 审查对象：`task/WP-S3`，worktree `G:/newcad/.worktrees/WP-S3`，HEAD `adbfbba`（2026-12-06 00:50:48），基线 `0f8e5cc`。
- 审查方式：无项目历史记忆的独立复核；只读代码/证据，另跑判据与破坏性验证。**未改代码、未改既有测试、未提交**。
- 说明：本文件是本次审查唯一写入仓库的文件（untracked）；所有临时日志在 `G:/newcad/target/tmp/`，不进仓库。
- 主仓 master 实际已推进到 `bd767e2`（2026-12-06 00:53:08，含 WP0.2 Gate-S），`adbfbba` 未合并；D-002 等 LEAD_DECISIONS 在 master 上，不在本分支树内（从主仓工作区读取）。

## ① 判定

**有条件可信**（代码/测试/证据三层都成立，未见作弊或掩盖回归）。

- 硬阻塞项：**0**。
- 合并前置条件：**2 条**（均为流程/门禁，不是代码缺陷）：
  1. `spec_baseline_volumes.json` 的 2 个既有期望值变更有完整因果证据与台账，但 `LEAD_DECISIONS.md` **没有**对应裁决留痕（D-002 只批准 write scope + 凸性口径 + 缝边要求，未提"重采 2 个 T12.2 体积"；REPORT §4.1 自称"按 Lead 裁决"）。按该文件头注"每个改动既有期望值的裁决都在此留痕"，需 Lead 在合并前补一条裁决/追认记录（或等价合并记录），否则日后不可交叉审计。
  2. 分支基于 `0f8e5cc`，master 已到 `bd767e2`；按 D-006，改产品代码的合并必须在 Gate-S baseline 之后并重跑 `tools/lead_gate/gates.sh`。需 rebase/merge 后由 Lead 跑门禁（本审查无法代替）。

最严重的一条：**fixture 期望值变更缺少 Lead 裁决留痕**（不是数值错误——数值已被本次审查独立证明为修复的因果结果）。

## ② 逐条判据复跑表

环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S3`、`OCCT_ROOT=…occt-8_0_1_rev4…`、`-j 1`，输出重定向到文件后读取。HEAD 工作区在每次复跑前后均 `git status --porcelain` 干净（最终验证见 ③）。

| # | 判据（§4.2 WP-S3 行 + REPORT §2） | 复跑命令 | 实测 | 结论 |
|---|---|---|---|---|
| 1 | `box_with_hole_convex_edge_count_matches_analytic`（默认构建） | `cargo test -j 1 -p aether-kernel --test wp_s3_convexity` | `1 passed; 0 failed`；打印 `15 edges, convex 14, concave 0, smooth 1` | **通过** |
| 2 | 同一用例 + `two_backends_convexity_agree`（occt 构建） | `cargo test -j 1 -p aether-kernel --features occt --test wp_s3_convexity` | `2 passed; 0 failed`，两后端均 14/0/1 | **通过** |
| 3 | `two_backends_convexity_agree` 真跑 OCCT | 同上 | 用例内实际构建 `OcctKernel` 并比对逐类计数与 `edges(convex)` 数量 | **通过** |
| 4 | `cargo test -j 1 -p aether-kernel` 全绿（REPORT 称 52/0） | 原命令 | `52 passed; 0 failed`（10 个可执行 test target） | **通过** |
| 5 | `aether-kernel-occt` 全绿（REPORT 称 64/0） | 经 `cargo test --workspace`（该 crate 默认 features=occt，必然执行） | `64 passed; 0 failed`（9 个可执行 target）；新增 `wp_s3_box_hole_convexity` 在内且 `ok` | **通过** |
| 6 | workspace 全绿（REPORT 称 243/0） | `cargo test -j 1 --workspace` | `243 passed; 0 failed`；共 38 个可执行 test target + 10 个 doc-test target | **通过** |
| 7 | T12.2 基线套件（REPORT 称 9/0） | `cargo test -j 1 -p aether-app --test spec_parameterization_eval` | `9 passed; 0 failed`（两次独立运行均 9/0，其中 `default_specs_reproduce_the_recorded_baseline_assemblies` ok） | **通过** |
| 8 | 格式 | `cargo fmt --all -- --check` | exit 0，无输出 | **通过** |
| 9 | 静态 clippy（REPORT 两项 exit 0） | — | 只核到 `raw/clippy_*.log` 两行"Finished"，**未复跑**（见 ⑦） | 未验证 |
| 10 | proven-red（修复前红） | 破坏性回退后重跑（见 ③） | exit 101，`got 9`，边 dump 的 id/label 与 `proven_red.json` 完全一致 | **通过** |
| 11 | 既有测试不删/不改/不放宽 | `git diff 0f8e5cc...HEAD --name-status` + 逐文件 diff | 既有测试文件 0 修改、0 删除、0 `#[ignore]`、容差 0 变化；唯一既有数据改动是 fixture 2 个数（走台账） | **通过** |

计数口径备注：REPORT 的"48/11/10 个 test binary"把 doc-test target 也计入了；实际可执行 test target 为 38/10/9（32 个文档测试 target 数为 10）。数值结论不受影响，但措辞不精确。

## ③ 破坏性验证记录

1. 备份并回退产品代码：仅 `crates/aether-kernel/src/exact_tessellator.rs` 整体替换为 `0f8e5cc` 版本（`git show 0f8e5cc:crates/aether-kernel/src/exact_tessellator.rs > <file>`），得到 reverse diff：`1 file changed, 6 insertions(+), 21 deletions(-)`（即完全撤掉切向符号修复）。
2. 红①：`cargo test -j 1 -p aether-kernel --test wp_s3_convexity` → **exit 101**，`assertion failed … expected 12 convex box edges + 2 convex hole rims = 14 convex edges, got 9`；15 条边 dump 中 id 7,9,10,12,14 为 `Concave/90°`，与 `docs/evidence/waves/WP-S3/proven_red.json` 记录逐项相同（同一批 id、同一角度）。
3. 红②（因果验证）：`cargo test -j 1 -p aether-app --test spec_parameterization_eval default_specs_reproduce_the_recorded_baseline_assemblies` → **exit 101**，仅 2 个件报漂移，且 rebuilding 值＝**旧 fixture 值**：
   - `porsche911/01_Chassis_Monocoque.stp`：`baseline 257147233.333333 vs rebuilt 257327600.000000`（dV=+1.803667e5，rel 7.014e-4）→ 旧 fixture `257327600.00000015`；
   - `porsche911/21_Brake_Caliper_6Piston.stp`：`baseline 727848.789044 vs rebuilt 732842.618425`（dV=+4.993829e3，rel 6.861e-3）→ 旧 fixture `732842.6184250963`。
   即：**旧 fixture 数值是修复前代码的精确产物，新 fixture 数值是修复后的产物**，fixture 变更是修复的因果结果，不是为掩盖回归而改。
4. 恢复：`git checkout -- crates/aether-kernel/src/exact_tessellator.rs`，`git update-index --refresh` 后 `git status --porcelain` 为空；`git hash-object` 恢复为 index blob `4e7d23f…`，修复代码存在于 `exact_tessellator.rs:1611`。
5. 恢复后复绿：① 默认 `wp_s3_convexity` 1/0；② `--features occt` 2/0；③ `spec_parameterization_eval` 9/0。复跑前后工作区始终干净。
6. 记录一次操作事故（不影响结论）：首次替换脚本里 `sha256sum` 不存在导致 `&&` 链中断，但命令中用 `;` 接的回退仍执行了，使文件提前变为基线版本并覆盖了备份文件；随后用 git blob（`HEAD:<file>`，sha256 `dd60971e…`）恢复并校验，最终工作区字节/索引状态与 HEAD 一致（`git status` 干净、`git hash-object`＝`4e7d23f`）。上述红/绿结果均由恢复后的独立复跑确认。

## ④ 独立验收：材料楔角法复核 14/0/1（不采信内核二面角公式）

**方法**（自写 Python，离线）：取 15 条边的中点/切向（来源：`raw/occt_probe_reference.log`，这是 OCCT 后端的独立 dump，含 12 箱边/2 孔口圈/1 缝边的 mid、tan、adj），按测试文件里的解析定义重建实体：`box [0,100]×[0,80]×[0,50]` 减去 `r=12、轴 +Z、穿过整板` 的圆柱孔（`wp_s3_convexity.rs:64-71` 的常量）。对每条边在中点处作垂直切平面，360° 均匀采样 720 条射线（半径 1e-3 mm），用**解析点包含判定**数出材料所占角度：<179°→凸、>181°→凹、其间→相切；不使用任何内核二面角/叉乘公式。

结果：15 条边全部对上——**14 条材料角 90°（凸）+ 1 条 180.5°（SmoothTangent）= 14/0/1，0 条不一致**。抽 3 条明细：

| 边 | 中点 / 切向 | 相邻面（解析） | 我的材料角 | 独立判定 |
|---|---|---|---|---|
| 箱棱 id=2（对应 REPORT 的 12 箱棱类） | `(0,40,50)`，tan +Y | 底面 x=0（外法向 −X）与侧面 z=50（+Z） | 90° | **Convex**（外二面角 270°） |
| 孔口圆边 id=10 | `(38,40,50)`＝孔心−r·x̂，tan −Y | 顶面 z=50（+Z）与孔壁（外法向指向孔内 = +r̂） | 90° | **Convex**（与箱棱同构，90° 材料楔） |
| 柱面缝边 id=15 | `(62,40,25)`＝孔心+r·x̂，tan +Z | 同一圆柱面两侧 | 180° | **SmoothTangent**（不计入凸/凹） |

拓扑自洽性：15 = 4×100 + 4×80 + (4×50 箱竖棱 + 1×50 缝边) + 2×75.398…(=2π·12) = 12 箱棱 + 2 孔口圈 + 1 缝边；与测试注释里的分母口径 `12+2+1=15` 一致。测试对缝边的显式处理见 `wp_s3_convexity.rs:60-62,115-118,169-183`（长度 50、二面角 180°、`SmoothTangent`），分母口径写在文件头 `1-44` 行，未静默混入 convex。

**局限**：mid/tan 来自仓库内 OCCT dump 日志，不是我从产品里另取的原始几何；但 classification 数学完全独立，且与解析边长清单、两后端实测互相印证。若该 dump 系伪造，此条单独不成立——不过它与 committed OCCT 测试、proven-red 的解析侧 dump 一致。

## ⑤ fixture 变更合法性核验（本次最高风险项）

a) **只改 2 个数**：`git diff 0f8e5cc...HEAD -- crates/aether-app/tests/fixtures/spec_baseline_volumes.json` = 4 行（+2/−2），无其它字段；文件共 82 个 `volume_mm3` 值，其余 80 个在文件里逐字节未动。旧/新值全精度：`257327600.00000015→257147233.33333346`（rel −7.00922352e-4）、`732842.6184250963→727848.7890443214`（rel −6.81432719e-3）。HEAD 行号：`spec_baseline_volumes.json:150,230`。

b) **因果（旧值精确复现）**：见 ③ 第 3 条——回退产品代码后，T12.2 基线断言报出的 rebuilt 值就是旧 fixture 值，且只有这 2 件超差。另外，我用本 worktree `target/` 里遗留的两个体积探针二进制**自己跑**了一遍（两者分别链接修复前/修复后的产品代码；`git diff 5015f1a..HEAD -- crates/*/src` 为空，说明探测时的产品源代码与 HEAD 相同）：
   - 修复前：`01_Chassis_Monocoque.stp = 2.57327600000000149e8`（=旧值）、`21_Brake_Caliper_6Piston.stp = 7.32842618425096269e5`（=旧值），逐位等于旧 fixture；
   - 修复后：`2.57147233333333462e8`（=新值）、`7.27848789044321398e5`（=新值），逐位等于新 fixture。

c) **其余 80/82 是否真逐位不变**（不只看报告）：同一批探针对 82 个件的全部 occurrence 做 f64 逐位比较——**修复前/修复后仅 2 个件不同，其余 80 个件逐位相同**（含重复 occurrence）。即修复只影响那 2 个含"布尔后选凸边再倒角/圆角"的件。

d) **台账** `docs/evidence/baseline_changes/ledger.jsonl`：2 行，字段齐全（`wp,date,file,key,old,new,rel_delta,why,proven_red_commit,evidence`）；`old/new` 与 0f8e5cc/HEAD fixture **精确相等**；`key` 的 JSON path 与实际结构一致；`rel_delta` 与 (new−old)/|old| 一致（台账写 7 位有效数字，属正常舍入）；`why` 含物理推导而非"测试挂了"；`evidence` 指向的 `raw/volume_probe_*.log`、`raw/selection_probe_*.log`、REPORT §4 均存在。

结论：**fixture 变更本身合法**（仅 2 数、因果可复现、其余 80 件无漂移、台账完整）。唯一缺口是 ① P1 的 Lead 裁决留痕。

## ⑥ 根因与修正确认（代码走读）

- **判据位置与根因**：exact B-Rep→`BRepSolid` 转换在 `crates/aether-kernel/src/exact_tessellator.rs:1598-1624`（HEAD）用 `d0`（exact 曲线在 `t_start` 的参数切向）直接代入 `n1 × d0`。`n1 × t` 只有在 `t` 是 face-1 沿其环路的前进方向时才指向**面内**（"left of travel"），而 exact 曲线的参数化方向与面的绕行方向无关，符号一半概率相反 ⇒ 外二面角被镜像（270°↔90°）⇒ 布尔后部分箱棱误判 `Concave/90°`。与 REPORT/proven_red 声称的根因一致。
- **修复**：① `exact_tessellator.rs:1258` 邻接表元素带上 `ce.orientation`；② `:1549-1552` 收集时 push 该 flag；③ `:1611-1612` `t_f1 = if forward { +d0 } else { -d0 }`，再 `b1_in = n1 × t_f1`。`orientation` 语义有代码内直接证据：`exact_brep.rs:1091`（`orientation==true` 时环路走 `start→end`），且同一 tessellator 自己的 coedge 采样 `:173`（`fwd = orientation == edge.same_sense`，调用点 `:244` 传 `ce.orientation`）与 `:849` 均把 `ce.orientation` 当作沿 +t 的判据。修复与既有遍历/采样口径一致，方向修正方向正确，不是"压症状"。
- **公式自洽性（我另行推导）**：交换两个相邻面时外二面角结果不变（`n1·(n2×t2) = n2·(n1×t1)` 且二者条件同号），所以取 `adj[0]` 作 face-1 不引入顺序依赖；`adj.len()>2` 取前两条为既有行为，本 WP 未改。
- **brep.rs 仅注释**：`brep.rs:849-857` 为说明性注释，公式 `b1_inward = n1 × t`（`t` 取首个相邻多边形自身 a1→b1 绕序）未动；BSP 回退实测 204 边全 Convex/0 Concave（`raw/bsp_fallback_check.log:6`），佐证其方向本就正确。
- **写范围**：diff 仅 `exact_tessellator.rs`(+21/−6，其中功能改动 3 个点，其余为注释)、`brep.rs`(+8/−1，纯注释)、2 个新测试文件、fixture 2 数、`docs/evidence/waves/WP-S3/**`、`docs/evidence/baseline_changes/**`；未碰 `aether-contracts`、`tools/gate_s/**`、`aether-kernel-occt/src/{topology,selector}.rs`（后两者确未改）。无越界。

## ⑦ 问题清单（按严重度）

1. **[中] fixture 期望值变更缺 Lead 裁决留痕**：`docs/evidence/waves/WP-S3/REPORT.md:121` 称"按 Lead 裁决只重采这 2 个件"，但 `docs/evidence/waves/LEAD_DECISIONS.md:12-15`（D-002）只批准 write scope/凸性口径/缝边要求，未含 fixture；该文件开头明确"每个改动既有期望值的裁决都在此留痕"。→ 合并前请 Lead 补 D-0xx 追认（引用 ledger + REPORT §4.1 + `raw/selection_and_volume_diff.json`），否则审计链断裂。**仅流程问题，数值本身已由本次审查证明。**
2. **[低] 修复的朝向口径只用了 `ce.orientation`，未含 `edge.same_sense`**：同文件另一处 `exact_tessellator.rs:849` 用 `(ce.orientation == edge.same_sense) == lp.orientation` 推曲线参数方向；本次修复等价于 `same_sense==true`。检查了全部 `TopoEdge` 构造点：除 `step_parser.rs:643`（STEP 导入，`same_sense: sense` 可为 false）外，内部构造全部 `same_sense: true`，所以布尔/特征/class-A 路径正确；但 `read_step`（`tessellator.rs:430`）会把 STEP 导入的 exact B-Rep 送进同一凸性计算，`.F.` 边可能符号相反。属既有局限、本 WP 范围外且无测试覆盖，建议记入后续 WP/遗留清单，不要在这一单里扩范围。
3. **[低] REPORT 的 test target 计数把 doc-test 也计入**（REPORT:66/67/69 的 48/11/10 对应实际可执行 target 38/10/9）。数字内部自洽（243/52/64 均复跑对上），只是措辞不精确。
4. **[低] 注释行数 vs 批准措辞**：D-002 说"~3 行"，实际 `exact_tessellator.rs` 功能改动确为 3 个点（+5 行等效），另加 15 行解释性注释；不改行为，属批准措辞内的合理偏差，建议 Lead 知悉即可。
5. **[信息] 分支落后 master**：`adbfbba` 基于 `0f8e5cc`，master 已 `bd767e2`；合并需 rebase/merge 并按 D-006 重跑 gate；Gate-S 基线（master 上、修复前状态）与本修复合并后的 gate 结果本审查未验证（WP0.2 统一补录任务尚未覆盖 WP-S3 用例）。

## ⑧ 未验证处（明确不做猜测）

1. **clippy 未复跑**：只复跑了 fmt（exit 0）；REPORT 的 clippy 结论只核对到 `raw/clippy_*.log` 存在"Finished"两行。
2. **基线 241 未单独重建验证**：未在 `0f8e5cc` 上重跑整个 workspace（代价大）；用静态 `#[test]` 属性数 268→271（+3；其中 1 个 `cfg(feature="occt")` 默认不编译）与默认 workspace 净增 2 → 243 自洽。
3. **`two_backends_convexity_agree` 的 proven-red（occt 构建下红）未逐条复跑**：由"解析侧回退后 got 9"（已实测）+ "OCCT 侧独立 dump 14/0/1"（`raw/occt_probe_reference.log`）+ 该测试首行先断言解析侧（`wp_s3_convexity.rs:301-302`）可必然推得为红，但没有第二次回退跑 occt 构建。
4. **两个 T12.2 件新体积的"物理正确性"未独立重算**：本次只验证了因果（旧值精确复现/新值即修复产物）与 80 件零漂移，另核对 REPORT §4.1 的倒角体积量级估算（chassis 预测 ~180,700 mm³ vs 实测 180,366.67，差 0.18%；caliper 预测 ~3,670+角部补丁 vs 实测 4,993.83，同量级同符号）；未独立重建这两个件逐边/逐体积重算。
5. **Gate-S 用例/基线、`tools/lead_gate` 未检查**（WP0.2 统一补录任务未覆盖，也不在本分支）。
6. **曲面-曲面边的面级法向近似、非流形边（>2 邻面取前两条）风险未测**（REPORT §5 已自行列为残留风险，本审查未构造夹具验证）。
7. **STEP 导入路径（`same_sense=false`）的凸性符号未测**（问题 2）。

## ⑨ 给 Lead 的合并建议

- 代码/测试/证据层面：**可合**。判据全绿、proven-red 可复现、fixture 仅 2 数且因果闭合、80/82 件逐位不变、未放宽/未删测试、未越界。
- 合并前请：① 在 `LEAD_DECISIONS.md` 追加 fixture 变更批准记录；② rebase 到 `bd767e2` 后跑 `tools/lead_gate/gates.sh` 并复核 Gate-S 计数（本修复会改变 A02 相关 lie/pass 分布与 2 个 T12.2 体积）；③ 把问题 2（same_sense/STEP 导入）与 REPORT §5 的曲面法向残留风险登记到后续 WP/遗留清单。
