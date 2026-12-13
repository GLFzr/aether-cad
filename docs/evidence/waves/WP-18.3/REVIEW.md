# WP-18.3 独立审查报告

- **被审 HEAD**：`f2df212`（`docs(WP-18.3): report §5 — OPEN-AAG-01 / OPEN-CAVITY-01 rulings …`，含 doc 披露增量）
- **基线**：`8cbc5bb`；**分支**：`task/wp-18-3`
- **审查者**：独立无记忆审查代理（未参与实现，只认代码、`git diff` 与现场实测输出）
- **审查环境**：`CARGO_TARGET_DIR=G:/newcad/target/wt/wp-18-3`，`OCCT_ROOT=…occt-8_0_1_rev4-x86_64…`，`RUST_TEST_THREADS=1`，`cargo -j 1`（clippy `-j 2`）
- **结论**：**有条件可信** → 经 `bf0b3ad` 改正后 **可信**（阻塞项 1 → 0，核销见 §9）
- **核销被审 HEAD**：`bf0b3ad`（`fix(WP-18.3): correct §5-4 with measured cavity values …`）

---

## 0. 一句话结论

代码侧五条判据 + 三条破坏性验证 + 全部现场门禁**实测成立**；越界 6 文件确为纯 `None`；但 `f2df212` 新加的 §5-4 表格把**解析后端孔壁写成了 `false`**，我实测是 **`true`**（同一 `HybridGeometryKernel` 公开 API），且其依据句"全仓唯一写 `true` 的是 `flip()`"被 `grep` 直接推翻（`brep.rs:2702`、`healing.rs:780`）。该条按 Lead 规则**记为阻塞**。

---

## 1. 写域与"机械连带"

### 1.1 越界 6 文件：纯 `None` 6/6

机械核验（`git diff 8cbc5bb..f2df212 -- <file>`，逐行过滤）：

| 文件 | +/− | 非 `persistent_id: None,` 的新增行 | 删除行 |
|---|---|---|---|
| `crates/aether-kernel/src/brep.rs` | +2/−0 | 0 | 0 |
| `crates/aether-decompiler/src/codegen.rs` | +13/−0 | 0 | 0 |
| `crates/aether-assembly/src/dfm.rs` | +1/−0 | 0 | 0 |
| `crates/aether-assembly/src/fea_lite.rs` | +1/−0 | 0 | 0 |
| `crates/aether-render/src/headless_vlm.rs` | +1/−0 | 0 | 0 |
| `crates/aether-app/tests/golden_cad_benchmarks.rs` | +3/−0 | 0 | 0 |

判定命令（对每个文件跑）：`git diff 8cbc5bb..HEAD -- F | grep -E '^\+[^+]' | grep -vE '^\+[[:space:]]*persistent_id: None,$'` → **六个文件全部零命中**；`^-[^-]` → **全部零命中**。无任何顺手的逻辑/断言改动。**6/6 通过。**

> 口径偏差（不影响授权）：REPORT §4 写"共 **24 处**"并把 `dfm.rs` 计为 `(2)`；实测 `dfm.rs` 只有 **1** 处，总数 **23**（6 个越界文件 21 处 + `aether-contracts/src/lib.rs` 的 mock 快照 2 处）。

### 1.2 其它敏感文件零改动

`git diff --numstat 8cbc5bb..f2df212 -- Cargo.toml Cargo.lock 'vendor/**' 'tools/gate_s/**' 'apps/workbench-ui/**' '*hlr_drafting.rs'` → **空**。改动文件全集仅 15 个（本轮审查前的 13 个代码/测试文件 + `REPORT.md` + `proven_red.json`），`REVIEW.md` 为本次审查新增。

---

## 2. TNP（判据 1/3）

### 2.1 参数编辑后同 id（实跑，非读代码）

```
cargo test -j 1 -p aether-kernel --features occt --test wp_18_3_tnp -- --nocapture   [exit 0]
WP-18.3 TNP top plane: id 0x617a0a73a884379a ordinal 6 -> 6
WP-18.3 TNP fillet blend: id 0x8c469e674ecec8c8 ordinal 3 -> 3
WP-18.3 TNP bore wall: id 0xf236cf8160a30422 ordinal 8 -> 8
persistent rebind: 26 bound / 0 lost (schema 1) ; 18 edge names and 8 face names carried
```
L 80→100、孔 r10→12 后三张面 `persistent_id` 相同，与 REPORT §2 判据 1 的数字**逐位一致**。

### 2.2 `26 bound / 0 lost` 是真实计数，未硬编码

计数链：`kernel.rebind_persistent_ids(before, after)` → `GeometryKernelTrait::rebind_persistent_ids` 默认实现 → `aether_contracts::persistent_ids::rebind(&old,&new)` → `PersistentRebindContract::bound_count()` 逐条数 `new_entity_id.is_some()`；`summary()` 只是把 `bound_count()/lost_count()` 格式化。**没有任何字面量 26**。实跑输出 `18 edge + 8 face` 与 26 自洽。配对规则是 `persistent_id` 相等 **且** `domain` **且** `structural_hash` 相等（`persistent_ids.rs:395-400`），任一不满足记 `lost`——即"配错"不可能记为 bound。

### 2.3 去掉孔 → 该名字 `lost`（不误绑）

同一用例内实测通过：`rebind(before, no_bore)` 中按 `old_persistent_id == bore_name` 找到条目，断言 `new_entity_id == None`（用例第 316-335 行），且 `lost_count() >= 1`。用例在 `--features occt` 下绿（见 §4）。**是**。

### 2.4 id 唯一且 ≠ 序号

- 实测 id 为 64 bit 散列（`0x617a…`/`0x8c46…`/`0xf236…`），与序号 6/3/8 无任何算术关系；`assert_names_are_not_ordinals` 对每面断言 `id != face_id as u64` 并查重。
- 契约层另有 `validate()`：同一 name 绑两实体、同一实体两 name 均 `Err`；`assign_*` 末尾 `reject_duplicate_names`。
- **破坏性反证**（§5 组 3）：把名字改成 `face_id as u64` 后，`every_published_name_is_unique_and_never_an_ordinal` 与 OCCT/解析两条判据用例**同时红**（"face 1 reports its ordinal as its persistent name"）。说明该断言不是空转。

**重要的口径更正（不阻塞，但报告没写清）**：OCCT 侧"同 id"这一现象，**不能**单独证明"不是按索引"，因为本夹具里序号根本没变——参数编辑 6→6 / 3→3 / 8→8，而我额外用探针实测**反序建模**（先钻孔后圆角）得到的顶面序号同样是 **6**、孔壁同样是 **8**。也就是说 OCCT 侧"序号互换"这一控制**没有真的换号**。真正的"序号互换后仍同名"证据在契约单测 `face_ids_survive_a_bbox_resize`（small 的 +Z 面是序号 1，large 的 +Z 面是序号 2）与 `edge_ids_ignore_the_ordinal_and_the_length`（两构建的序号 1↔2 互换）；我实测这两条在"按序号命名"下变红（§5 组 3）。**结论：id≠序号且唯一 = 是，但证据来源是契约单测，不是 OCCT 用例。**

### 2.5 契约侧 4 条单测确在测重绑

`cargo test -p aether-contracts --lib` → 4 passed。逐条看内容：
1. `face_ids_survive_a_bbox_resize`：两构建**故意交换序号**，断言同一拓扑面 id 相同、不同面 id 不同；
2. `population_growth_loses_names_instead_of_aliasing_them`：多一个孔 → `0 bound / 1 lost`（碰撞组基数入哈希）；
3. `a_channel_without_names_is_an_error_not_an_empty_map`：`None` 通道 → `Err` 而非空图（D17）；
4. `edge_ids_ignore_the_ordinal_and_the_length`：序号互换 + 长度 100→140，断言名字跟随几何、`rebind` 完整。

它们**不是**字符串相等测试：组 3 实测把 id 换成序号后，1、2 两条立刻变红（§5 组 3）。**是**。

---

## 3. 空腔与 AAG

### 3.1 空腔：三射线 + 奇偶表决 + 矛盾即 `Err`

代码路径（`crates/aether-kernel-occt/src/metrics.rs`）：`CavityProbe::is_inner_cavity` 构造 `[outward, outward+first·jitter, outward+second·jitter]` 三束（jitter = 0.02 rad ≈ 1.15°），逐束 `ray_meets_body`（Möller–Trumbore，跳过自身面），`match meeting { 0 => Ok(false), 3 => Ok(true), _ => Err(...) }`。**结构上不可能**在分歧时返回 `false`——`Err` 分支是穷举出来的，不是"另加一个 if"。

实测（OCCT，`--features occt`）：凸圆角 `is_inner_cavity == false`、孔壁 `true`（判据用例断言并通过）；纯盒全 `false`（`mesh_metadata.rs` 既有断言仍绿，见 §4 occt 构建 271 passed）。

**未做到的一步（如实记录）**：我**没能构造**出一个三射线分歧的真实夹具。要分歧，必须让主射线命中体、而两束 ~1.15° 抖动射线全部逃逸（例如带窄开口的倒扣腔）；本夹具族（盒/圆角/通孔/锥台）里三束总是同号。`Err` 分支的正确性由**代码穷举**保证，但**没有活体用例覆盖**。REPORT §1(b) 把"混合 → `Err`"写成实测能力，实际只到"代码可达成"。

另：`metrics.rs` 模块注释里"凹槽里法向射线撞到另一 boss 的情形会被三束一致性检查变成显式 `Err`"这句**过强**——该情形若三束都命中，就是一致的 `true`，不会 `Err`。属文档过claim（不阻塞，但建议与 18.5 一并改口径）。

### 3.2 AAG 真几何（实跑）

```
cargo test -j 1 -p aether-decompiler --test wp_18_3_aag -- --nocapture   [exit 0]
WP-18.3 AAG: frustum lateral area measured 5898.267390 mm² vs closed form 5619.851785 mm² (+4.954 %)
WP-18.3 AAG measured: box areas [4000.0, 4000.0, 5000.0, 5000.0, 8000.0, 8000.0];
                      frustum rims {"243.434949", "296.565051"}; lateral area 5898.267390 mm²
```

- 盒 100×80×50 六面 `[4000,4000,5000,5000,8000,8000]` 与尺寸**自洽**（80×50 / 100×50 / 100×80 各两片）；12 边 `270°/Convex`（外角约定下盒棱确为 270°），边长多集 `8×50, 8×80, 8×100`（每边被两邻面各记一次）。
- 锥台 `r30→10, h40`：半角 `atan(20/40)=26.565051°`，法向与轴夹角 `63.434949°`，外角 ⇒ 底圈 `180+(180−63.434949)=296.565051°`、顶圈 `180+63.434949=243.434949°`。我独立用 awk 复算得 `296.565051 / 243.434949`，与实测输出**逐位一致**，**不是**旧常量 270。用例同时断言 `|angle−270| > 1.0`。
- 真 STEP 往返：夹具经 `StepPart21Writer` 写成 `ISO-10303-21;` 文本再 `StepPart21Parser::parse_stp_to_solid` 解析后建 AAG，不是内存结构直喂。

### 3.3 曲面面积 +4.954%：已披露，但成因被 `aag.rs` 自己的文档说反了

- **披露面**：用例注释（`wp_18_3_aag.rs:264-279`）明写"参数平面扇形 = 弦近似，实测 5898.267 vs 闭式 5619.852 = +4.96%，bound 6% 不是精度承诺"，并 `println!` 打出闭式值；REPORT §5-1 复述 `+4.954%`。**没有悄悄放过**。数值我独立复算：`5898.267390/5619.851785−1 = +4.954145%`。
- **成因**：`aag.rs` 的 `AREA_CHORD_TOL_FRACTION` / `AREA_REFINE_MAX_DEPTH` / `measure_parameter_loop` 文档都在描述"逐三角形自适应细分到弦差 < 0.5%"，`AREA_REFINE_MAX_DEPTH` 的注释甚至写"3^6 = 729 children"，但常量值 **`= 0`**，`refine_triangle` 首行 `if depth == 0 || …` 直接落平面三角形 → **自适应细分是死代码，一次都不会跑**。所以 +4.954% 不是"这套方法固有的弦误差"，而是"细分被关掉后的裸扇形"误差。测试侧的说法（"参数扇形弦近似"）是对的，`aag.rs` 模块表里"chord-accurate"与 `measure_parameter_loop` 的"Refinement is what makes this a surface area"是**对未执行代码的描述**。不阻塞（行为已披露、下游不吃），但属文档与常量不一致，建议开包时一并修。
- **下游是否吃这个面积**：`grep -n area crates/aether-decompiler/src/recognizer.rs` → **零命中**；识别只用 `surface_kind` / `cylinder_radius_mm` / `bbox` / 邻接 / 凸性。REPORT"当前 AAG 识别只吃种类/邻接/凸性，面积只是伴随字段"**成立**。

---

## 4. 现场复跑（全部实跑，退出码为实测）

| # | 命令 | 退出码 | 结果 |
|---|---|---|---|
| 1 | `cargo fmt --all -- --check` | **0** | — |
| 2 | `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | **0** | — |
| 3 | `cargo clippy -j 2 --workspace --no-default-features --all-targets -- -D warnings` | **0** | — |
| 4 | `cargo test -j 1 -p aether-kernel` | **0** | **218 passed / 0 failed**（含 `wp_18_3_tnp` 2 passed） |
| 5 | `cargo test -j 1 -p aether-kernel --no-default-features` | **0** | **218 passed / 0 failed** |
| 6 | `cargo test -j 1 -p aether-kernel --features occt` | **0** | **271 passed / 0 failed**（`wp_18_3_tnp` 2 passed，OCCT 分支真跑） |
| 7 | `cargo test -j 1 -p aether-decompiler` | **0** | **9 passed / 0 failed** |
| 8 | `cargo test -j 1 -p aether-contracts` | **0** | **26 passed / 0 failed** |

两次 `--test wp_18_3_tnp` 的 `--nocapture` 复跑：`exit 0`（见 §2.1 输出）。

- **OCCT 分支真执行 = 是**：`--features occt` 下同名用例走 `#[cfg(feature="occt")] mod occt_backend`（真实 `OcctKernel` 建盒→圆角→通孔），输出 `26 bound`；无 `#[ignore]`（该构建全局唯一 ignored 是 `brep.rs` 的无关 doctest）。
- **analytic 分支同契约断言 = 是**：`--no-default-features` 下同名用例走 `#[cfg(not(feature="occt"))]` 分支（`HybridGeometryKernel`），仍断言"面名 ≠ 序号且唯一 / 顶面跨参数编辑同名 / `rebind` `lost_count()==0` 且 `is_complete()`"。**非空跑**——组 3 破坏下它变红（§5）。

---

## 5. 破坏性验证（3 组，红→绿，全部实测）

| 组 | 破坏 | 命令 | 红 | 失败点 | 还原后 |
|---|---|---|---|---|---|
| 1 | `aag.rs` 面积退回 `100.0` | `cargo test -p aether-decompiler --test wp_18_3_aag` | **101** | `left: [100.0×6]` vs `right: [4000,4000,5000,5000,8000,8000]`（`wp_18_3_aag.rs:101`） | **0**（1 passed） |
| 2 | `metrics.rs` 空腔退回 `false` | `cargo test -p aether-kernel --features occt --test wp_18_3_tnp` | **101** | `bore wall: expected exactly one matching face, got []`（找不到 `is_inner_cavity` 的孔壁） | **0**（2 passed） |
| 3 | `persistent_ids.rs` 按序号命名（`face_id as u64`） | `cargo test -p aether-contracts --lib` + `cargo test -p aether-kernel --no-default-features --test wp_18_3_tnp` | **101 / 101** | ①`face_ids_survive_a_bbox_resize`"the +Z face must keep its name across a resize"；②`population_growth_loses_names_instead_of_aliasing_them` → `1 bound / 0 lost`（本该 `0/1`）；③`every_published_name_is_unique_and_never_an_ordinal` 与判据用例"face 1 reports its ordinal" | **0 / 0** |

每组破坏后 `git checkout -- <file>` 还原，`git status --short` 只剩本次审查的临时日志（已在签发前 `rm -rf` 清除）；还原后重跑均为绿（上表右列）。

---

## 6. REPORT 诚实性

**三数名实相符 = 基本相符，1 处数值偏差**：`fixed = 3` / `resolved = 9` / `not_covered = 5` 的 5 条 `not_covered` 在 §5 逐条列全；§4 的"24 处机械连带"实测为 **23 处**（`dfm.rs` 是 1 不是 2）。

**`not_covered` 是否如实包含两条关键项**：
1. ✅ **曲面面积弦近似 +4.95%**：§5-1 有，写明 `+4.954%`、`5898.267390` vs `5619.851785`、"6% 是公开上界不是精度承诺"、"下游若吃面积必须先开包修 uv 三角化"。
2. ✅ **解析后端 `brep.rs` 的 `is_inner_cavity` 与 OCCT 语义不一致**：§5-4 有，且明写"**未统一**，路由 `WP-18.5`"。**没有**写成"已统一"。

**但 §5-4 新加的最小复现表有一行与实测相反（阻塞）**：

| 报告怎么说 | 我实测 |
|---|---|
| 解析：`HybridGeometryKernel::new()` → `create_box(80,80,50)` → `create_cylinder(r=10)` → `BooleanSubtract` → `face_metadata()` → 孔壁 **`false`** | **`true`**。探针（`crates/aether-kernel/tests/zz_review_probe.rs`，跑完即删）输出：`PROBE-AN face 7 kind Cylinder r Some(10.0) area 3138.363829 cavity true`；该方法断言"必须 `false`"，结果 **exit 101** |
| 依据："`brep.rs` 的 `is_inner_cavity` 仅在 `make_*` 写 `false`、布尔路径原样复制（`brep.rs:581/1069`），**全仓唯一写 `true` 的地方是 `flip()`（`brep.rs:366`）**" | `grep -rn "is_inner_cavity = true\|is_inner_cavity: true" crates/` → **`brep.rs:2702`（BooleanSubtract 里 `fp.is_inner_cavity = true`，正是被减刀具的保留面＝孔壁）**、**`healing.rs:780`（`inner.is_inner_cavity = true`）**，加 `flip()` 至少三处。该句被 grep 直接推翻 |

后果：报告据此推出的"两后端语义不一致"在**它自己给出的最小复现上并不成立**（两侧都是 `true`）。`OPEN-CAVITY-01` 的交接依据需要重做——不是"把 `false` 改成与 OCCT 同口径"，而是先在两构建上各测一次、把真实差异（若有）定位到具体壳体/特征类型上。报告自己也注明"**本 WP 未为该值单独跑测量**"，所以这一行本质是**未经测量的代码阅读结论被放进了"实测/判定"列**，且结论是错的。

**REPORT 诚实性判定：否（1 处事实性错误 + 1 处被推翻的依据句；其余披露真实）。**

---

## 7. 阻塞项与建议

**阻塞（1 条）**
1. `docs/evidence/waves/WP-18.3/REPORT.md` §5-4 的最小复现表：解析后端孔壁实测 `true`（`HybridGeometryKernel` 公开 API，`area 3138.363829`），报告写 `false`；依据句"全仓唯一写 `true` 的是 `flip()`"被 `brep.rs:2702` / `healing.rs:780` 推翻。**修正后才能作为 `OPEN-CAVITY-01` / WP-18.5 的交接依据。**

**非阻塞问题（建议随下一包处理）**
2. `aag.rs`：`AREA_REFINE_MAX_DEPTH = 0` 让文档描述的"自适应细分至弦差 <0.5%"永不执行（常量注释还写着 "3^6 = 729 children"），+4.954% 实为关闭细分后的裸扇形误差；模块表 "chord-accurate" 与 `measure_parameter_loop` 的 "Refinement is what makes this a surface area" 属对未执行代码的描述。
3. `metrics.rs` 模块注释"凹槽里撞到另一 boss 的情形会被三束一致性检查变成 `Err`"过强：三束都命中时是一致的 `true`，不会 `Err`。
4. OCCT 判据用例的"反序建模"控制**没有真的换序号**（两构建顶面均序号 6、孔壁均序号 8），故"序号互换后仍同名"的证据实际来自契约单测；建议报告把这一句的归属写清（或让反序构建改用真正会换号的夹具）。
5. 空腔 `Err` 分支（三射线分歧）**无活体夹具覆盖**，只有代码穷举保证。
6. REPORT §4 "24 处"应为 23 处（`dfm.rs` 1 处）。

---

## 8. 签发

判据 1-6 全部**现场实测**通过（含 `--features occt` 的 OCCT 分支与 `--no-default-features` 的解析分支）；3 组破坏性验证红→绿复现；越界 6 文件纯 `None`；敏感文件零改动。
唯一阻塞项是 §5-4 的**文档事实错误**，不涉及实现。据此签 **有条件可信**：代码可合并，`REPORT.md` §5-4 需按本报告 §6 更正后再作为 18.5 的交接依据。

---

## 9. 核销（closure）

- **日期**：2026-12-13；**核销被审 HEAD**：`bf0b3ad`（`f2df212..bf0b3ad` 只动 `aag.rs` 注释、`wp_18_3_tnp.rs` 新增 2 用例、`REPORT.md`；无实现逻辑改动，无断言期望值放宽）
- **核销结论**：**已关闭**，阻塞项 1 → **0**，签发口径由"有条件可信"改为**可信**

### 9.1 逐点复核（全部我自己复跑，未采信实现方数字）

**① 两侧 `true` —— 是。** `cargo test -j 1 -p aether-kernel --features occt --test wp_18_3_tnp -- --nocapture` [exit 0]：
`WP-18.3 cavity cross-check: analytic face 7 area 3138.363829 cavity true | OCCT face 7 area 3141.592654 cavity true`。
与我上一轮的独立探针（`PROBE-AN face 7 … cavity true`）**同值**。§5-4 的"两侧都 `true`、通孔孔壁不算分歧"成立，且现在是机器钉住的（`two_backends_inner_cavity_agree_on_a_drilled_plate`）。

**② 开口壳分歧 5 vs 4 面 / `7296 mm²` —— 可复现。** 同一命令 [exit 0]：
```
analytic: 5 inner face(s): [(3648.0,0.0), (3648.0,0.0), (4608.0,0.0), (4608.0,0.0), (7296.0, 1.0)]
OCCT:     4 inner face(s): [(3648.0,-0.0),(3648.0,0.0),(4608.0,-0.0),(4608.0,0.0)]
```
`96 × 76 = 7296 mm²`，外法向 `+Z`，只在解析侧出现 ⇒ `OPEN-CAVITY-01` 保留的依据**真实存在**，无需关闭。
报告 §5-4 的对照句（"顶/底两面都开时两侧都是 4 个侧壁、一致"）我也单独实测（临时探针，跑完即删）：
`bidirectional=true` → 解析 4 `[(3800),(3800),(4800),(4800)]`、OCCT 4 同值；`bidirectional=false` → 解析 5、OCCT 4。**对照句属实**。

**③ `depth=6` 的 `+6476%` —— 属实。** 把 `AREA_REFINE_MAX_DEPTH` 临时改成 `6`（临时改动，已 `git checkout` 还原）→ `cargo test -p aether-decompiler --test wp_18_3_aag` [exit **101**]：
`the frustum's lateral area must stay within the disclosed 6 % chord bound of … = 5619.851784832581, got 369560.1929250085`。
独立复算：`369560.1929250085 / 5619.851784832581 = 65.7598` ⇒ **+6476.0 %**，与报告数字逐位一致。**这套细分不只是关着，打开就是错的**（跨 `u = 2π↔0` seam 的扇形三角形参数质心落到对侧参数片），因此"保持 0 + 注释说实话"是正确取舍，结论比 `+4.95%` 严重得多这一点也成立。

**④ §5-4 不再有推理冒充实测 —— 是。** 上一版那两句（解析侧 `false`、"全仓唯一写 `true` 的是 `flip()`"）已**明确撤回并写明"作废"**；现存"实测"块均带命令 + 输出，关键结论由两个测试钉住；因果解释（`brep.rs:2702` 刀具保留面 / `healing.rs:780`）以代码位置标注，未被冒充为测量。§4 的 `24 → 23` 已订正（与我上一轮实测 23 一致）；判据 1 的三组来源拆分与我 §2.4 的更正一致。

### 9.2 核销后残留（均**非阻塞**，不改变签发）

1. "双面开 → 两侧 4" 目前只有 `REPORT` 散文 + 测试文档注释，**仓内无用例钉住**（我已实测为真）。建议随 18.5 补一条对照断言。
2. 空腔 `Err` 分支（三射线分歧）仍**无活体夹具**，只有代码穷举保证（上轮 §3.1 已记）。
3. `metrics.rs` 模块注释"凹槽…会被三束一致性检查变成显式 `Err`"的过强表述**未改**（上轮 §7-3）。
4. OCCT 判据夹具的"反序建模"仍**不换序号**；报告已把序号无关性的归属改到契约单测（上轮 §7-4 已采纳）。

### 9.3 核销判定

`bf0b3ad` 按实测改正了唯一阻塞项，且新增的两条用例我逐条复跑为绿、其中一个陷阱用例（开口壳）在其声称的构造上确实给出 5 vs 4。**阻塞项清零**，WP-18.3 签发口径：**可信**。

