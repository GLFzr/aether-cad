# WP-K7 独立审查报告（REVIEW.md）

> **审查对象**：`task/WP-K7`，worktree `G:/newcad/.worktrees/WP-K7`，tip `d376094`（代码 tip `36b7681`，其第二父为 `c85be59`；末两个 commit 仅加 `docs/evidence/waves/WP-K7/**`）。
> **基线**：任务书给定 base master `c85be59`；审查期间 master 已前进到 `b2cd361`（见 §4 P3-4）。
> **审查方式**：只读代码 + 复跑判据 + 临时破坏性验证（每次用 `git checkout --` 恢复），不提交任何 commit。
> **最终工作树状态**：`git status --porcelain` 为空（HEAD `d376094`），仅本 REVIEW.md 为新增未跟踪文件；未改代码/测试/契约/台账。
> **环境**：MSYS2 bash；`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K7`；`OCCT_ROOT=...occt-8_0_1_rev4...`；`RUST_TEST_THREADS=1`；`cargo -j 1`；全部输出重定向到 `G:/newcad/target/tmp/rev-k7/*.log` 后读取。审查用一次性探针测试（临时新增、已删除）用于读 STEP 实体/质量属性/诚实字段。

---

## 0. 判定摘要

**判定：有条件可信（Conditional Trust）。**
三条声称的完成判据全部可复现为绿，球/尖锥的"面片 + 闭式体积 + D17 degraded、STEP=FACETED 不冒充 MANIFOLD"属**如实披露**，与判据 1/2 的 PASS **不矛盾**（口径见 §1.2）；契约改动确为只增不改且 3 个默认 `Err` 方法不破坏既有 impl。

但审查发现 **3 条阻塞项**（均为小改可修，但其中 2 条属"返回成功但值不对/不诚实"类，按 V3 §0.3 不应带病合并）：

1. **P1**：解析后端"尖锥（r2=0）"在 `axis != +Z` 时 `center_of_mass` 恒错（`brep.rs:1953` 写死 `c.z + height*0.25`）。实测 `axis=+X, center=0, r1=20, h=50` 返回 `com=[0,0,12.5]`（应为 `[12.5,0,0]`），与同快照的 bbox（x 0..50）自相矛盾；审查探针实测 OCCT 后端同一请求 `com=[12.5, 0, 0]`（正确），故两后端在同一条 D18.1 放置约定上直接矛盾。这是合法输入下的静默错值（LIE 类），且破坏 D18.1"两后端逐位一致"。
2. **P1-2（诚实性）**：解析球是"12 纬度带 × 48 经度"的固定面片体（`brep.rs:1796-1797`），**没有**按可配置弦高容差细分；实测快照 `representation_honesty.accuracy = 0.05 mm`（`tessellator.rs:1058-1068` + 契约 `T15.0b_contract.md:653` 的冻结映射），但该网格在 R=30 时最大弦高约 **0.257 mm**（5.1×），交付网格散度体积比快照体积小 **1.98%**。D17 的 accuracy 字段因此是不实声明（不是"球是面片"本身的问题——那点已披露）。
3. **P2（契约自相矛盾）**：新增 trait 注释（`crates/aether-contracts/src/lib.rs:586-589`）称零长度 axis 返回 `Err`；D18.1（`T15.0b_contract.md:705,707`）与两后端实现都是"零轴 → +Z 回退"。实测 `axis=[0,0,0]` 的 cone/torus 均 `Ok`。契约两处文本必须对齐（实现与 D18.1 一致，应改注释；若要 `Err` 则三处一起改）。

另有 **1 条需 Lead 拍板**（P3-1）与 **3 组非阻塞观察**（P3-2…P3-4，均在 §4）。

---

## 1. 读代码判根因/诚实性

### 1.1 真实现 vs 包围盒/面片冒充

| 图元 | 实际实现 | 核对结果 |
|---|---|---|
| cone frustum (`r2>0`) | 精确 Dual-Domain B-Rep `ExactManifoldSolidBRep::make_exact_cone`（`exact_brep.rs:1634`）：1 个 `Conical` 侧面 + 2 个 `Plane` 端盖，seam 直线母线 + pcurve `v=height/L`；经共享 `exact_tessellator` 的 Gauss 曲面积分取体积。 | **真解析**。STEP 实测 `MANIFOLD_SOLID_BREP=1, ADVANCED_FACE=3, CONICAL_SURFACE=1, FACETED_BREP=0, AP242`；体积 rel=1.77e-16；非包围盒/非面片。 |
| torus | 精确 B-Rep `make_exact_torus`（`exact_brep.rs:1863`）：V=1/E=2/F=1、单 `Toroidal` 面、genus 1（测试断言 `validate_closed_manifold()==1`）。 | **真解析**。STEP 实测 `MANIFOLD_SOLID_BREP=1, ADVANCED_FACE=1, TOROIDAL_SURFACE=1, FACETED_BREP=0, AP242`；体积 rel=2.58e-15。 |
| sphere | `make_sphere_brep`（`brep.rs:1795`）：12×48 面片，无 `exact_brep`；体积/面积/质心/bbox 由闭式**赋值**（`brep.rs:1867-1871`），非网格或 Gauss 积分。 | **面片体 + 闭式属性**，非解析 B-Rep。D17 标 `FacetedBrep/degraded=true`；STEP 实测 `FACETED_BREP` 且 `FILE_DESCRIPTION` 含 `DEGRADED: exact analytic B-Rep unavailable`，`MANIFOLD_SOLID_BREP=0`（诚实，不冒充）。 |
| 尖锥 (`r2=0`) | `make_apex_cone_brep`（`brep.rs:1902`）：48 扇区竖面 + 底盘，无 `exact_brep`；体积/侧面积/质心由闭式赋值（`brep.rs:1950-1953`）。 | **面片体 + 闭式属性**；STEP 同球为 `FACETED_BREP`+degraded 标记、无 MANIFOLD。`exact_brep.rs:1626-1627` 文档声称 `make_exact_cone` 可直接建尖锥（V=2/E=2/F=2），但 `brep.rs:1883-1885` 把 r2=0 提前分流到面片体，该精确尖锥分支实际不可达（死代码，P3-2）。 |

**结论**：锥/环是货真价实的解析曲面 B-Rep；球/尖锥是面片体但**声明了降级**，不是"只做包围盒/面片冒充解析"。解析球/尖锥的"闭式体积"是**赋值常量**而非几何测量——这与报告/D18.2 的措辞一致（"取所表示解析曲面的闭式"），但意味着判据 1 的解析腿在几何上接近同义反复（见 §1.2）。

### 1.2 降级声明与判据 1/2 PASS 的口径是否矛盾（任务重点）

**不矛盾，口径如下**：

- 判据 1 `sphere_volume_matches_closed_form`（`crates/aether-kernel/tests/wp_k7_surface_primitives.rs:96-222`）：只断言球**体积/质心/bbox**（解析腿）与 OCCT 体积/惯量；解析腿还**显式断言 `honesty.degraded == true`**（`:155-163`）。它**没有**断言球的 STEP 表示。故"球是 FACETED"与判据 1 绿不冲突。
- 判据 2 `cone_torus_step_is_analytic`（`:229-364`）：`MANIFOLD_SOLID_BREP`+`ADVANCED_FACE`+`CONICAL_SURFACE`/`TOROIDAL_SURFACE`+`FACETED_BREP 计数 0` 的断言**只作用于 frustum cone 与 torus**（`:283-311`；apex 只断言体积 `:246-255`，不进 STEP 循环）。故"STEP=MANIFOLD"指锥/环，**不指球/尖锥**。
- 契约侧同口径：D18.3（`T15.0b_contract.md:742`）要求球/尖锥 `FACETED_BREP / degraded=true`；D18.4（`:755-763`）只要求 frustum cone/torus 出解析 AP242；`T15.0b_contract.md:653` 是既有的 degraded 表示映射。
- **实测对齐**：球/尖锥 STEP 确为 FACETED + degraded 文本标记、无 MANIFOLD；锥/环确为解析 + AP242。

**但**该口径下暴露了 1 条真问题：解析球的面片网格不满足 D17 accuracy 声称的 0.05 mm（P1-2）。也就是说"口径不矛盾"成立，**"降级本身诚实"只在表示标签层面成立，在精度字段层面有 1.98%/0.257 mm 的夸小**。

### 1.3 法向/曲率是否解析（非数值差分）

- `AnalyticalSurface::normal_at`（`brep.rs:68`）、`gaussian_curvature_at`（`:115`）、`principal_curvatures_at`（`:140`）全部为闭式：球 `(p-c)/|p-c|`、`1/r²`、`[1/r,1/r]`；锥 `cosα·radial − sinα·axis`、`K=0`、`[0, cosα/r(v)]`；环 `cos v·radial + sin v·axis`、`cos v/(r(R+r cos v))`、`[cos v/(R+r cos v), 1/r]`；`NurbsPatch` 返回 `None`（不编造）。**没有**任何有限差分/网格法向近似。
- 整环面代表法向用面内真实顶点的解析式刷新（`brep.rs:1985` `refresh_surface_primitive_face_normals`），避免通用 tessellator 对整环求和退化出的轴向假法向——代码检查成立，torus 测试用面内真实顶点独立复算（`:546-565`）。
- 注意：测试里**球面 12 个纬度带面的 `face.normal` 断言是自洽而非独立**——实现把 `face.normal` 设为"面质心的径向"，测试又用同一质心重算期望（`:408-424`）。强断言在解析通道（`normal_at` 与独立参数化对比）与锥/环面法向（用真实顶点复算），球的面法向断言偏弱（P3-3）。

### 1.4 契约只增不改 / 不破坏既有 impl

- `git diff master...HEAD --numstat`：`crates/aether-contracts/src/lib.rs` **+62/−0**；`docs/evidence/T15.0b_contract.md` **+89/−0**（纯文末追加，diff 上下文确认既有正文未动）。
- 3 个 trait 方法均带默认 `Err(Unsupported)`（`lib.rs:594/599/612`），`ConstructiveOpKind::SurfacePrimitive` additive（`:384`）；全 workspace 的既有 `impl GeometryKernelTrait`（含 mock/装配/工具 crate）无需改动即编译通过（243/171/96 套件复跑绿的隐含证据）。
- 授权可核：`docs/evidence/waves/LEAD_DECISIONS.md:164-165` 有 D-033（契约只增不改 + 两后端图元 + DSL 接线 + 新测试，REPORT §4 全列）。改动面与 D-033 授权一致，**未见越界**（`tools/`、`apps/` 零改动）。
- 唯一文本瑕疵：新增 trait 注释里的"zero-length axis → Err"与 D18.1/实现矛盾（§0-P2-1）。

### 1.5 与 WP-K5 默认 OCCT 的交互

- `AutoKernel` 对三个图元是 **analytic-first**（`auto_kernel.rs:884-965`，与既有 `create_box/create_cylinder` 同模式）；`INVALID_ARGUMENT` 不重试 OCCT，其它失败才回落并记账。
- 内核测试显式断言 **sphere 被路由到 Analytic**（`wp_k7_surface_primitives.rs:205-220`）。因此在**产品默认构建（app default = occt）**下：球/尖锥走解析 → STEP=FACETED（degraded）；锥/环走解析 → STEP=AP242 解析。OCCT 后端虽在二进制里，但这三个图元**不会**被产品路由到 OCCT（`case_change_record.json:82` 与 Gate-S 草案 `representation: honest` 均按此描述）。
- **两个后端行为**：体积/法向/参数域一致（实测两腿皆过）；但球/尖锥的**表示**不一致（OCCT 侧是精确 B-Rep STEP，解析侧是 FACETED）。产品路径选了低保真的一侧——这是一条应被 Lead 明确拍板的取舍（P3-1），不是隐藏行为（REPORT §2 #1、Gate-S 草案均披露）。
- 量化：审查探针实测同一 r=30 球，OCCT 后端 STEP 为 `MANIFOLD_SOLID_BREP=1` + `SPHERICAL_SURFACE=1` + `FACETED_BREP=0`，仅 2103 B；产品默认路径（解析）STEP 为 `FACETED_BREP`，**473,358 B**。即默认产品把"2 KB 精确球"换成了"473 KB 面片球"。

---

## 2. 判据复跑表（审查者实跑）

环境见报告头；每条命令输出重定向后读取，`RUST_TEST_THREADS=1`、`cargo -j 1`。

| # | 判据 | 复跑命令 | 实测结果 | 结论 |
|---|---|---|---|---|
| 1 | `sphere_volume_matches_closed_form`（两后端） | `cargo test -j 1 -p aether-kernel --features occt --test wp_k7_surface_primitives sphere_volume_matches_closed_form` | 1 passed / 0 failed，exit 0 | **绿**（解析腿=闭式常量断言；OCCT 腿独立积分） |
| 2 | `cone_torus_step_is_analytic`（解析+OCCT STEP） | `cargo test ... --test wp_k7_surface_primitives cone_torus_step_is_analytic`；`cargo test -j 1 -p aether-kernel-occt --test wp_k7_surface_primitives occt_cone_torus_step_is_analytic` | 各 1 passed / 0 failed，exit 0 | **绿** |
| 3 | `surface_primitives_normals_are_correct` | `cargo test ... --test wp_k7_surface_primitives surface_primitives_normals_are_correct` | 1 passed / 0 failed，exit 0 | **绿** |
| 4 | 新增 9 条测试整体 | 上述 3 个 test 二进制（kernel 4 + occt 3 + lang 2） | kernel 4/0、occt 3/0、lang 2/0，均 exit 0 | **9 绿 / 0 红** |
| 5 | 门禁 occt 套件 | `cargo test -j 1 -p aether-kernel -p aether-kernel-occt --features occt` | **243 passed / 0 failed / 46 suites**，exit 0（与 REPORT 一致） | **绿** |
| 6 | 默认 kernel+lang 套件 | `cargo test -j 1 -p aether-kernel -p aether-lang` | **171 passed / 0 failed / 42 suites**，exit 0（与 REPORT 一致） | **绿** |
| 7 | app 套件（产品默认 occt） | `cargo test -j 1 -p aether-app` | **96 passed / 0 failed / 19 suites**，exit 0（与 REPORT 一致） | **绿** |
| 8 | 格式 | `cargo fmt --all -- --check` | exit 0 | **绿** |
| 9 | 既有测试 0 改/0 删 | `git diff master...HEAD --name-status -- crates`；`-- '*tests*'`；`--numstat` | 测试树只有 3 个 `A`（新增）；全仓 0 个 `D`；非新增测试文件 0 改动；仅 `tessellator.rs` 2 行、`auto_kernel.rs` 1 行删除，均为 import/注释行替换；无 `#[ignore]`/`should_panic` 新增 | **属实** |
| 10 | 契约只增不改 | `git diff master...HEAD --numstat -- crates/aether-contracts/src/lib.rs docs/evidence/T15.0b_contract.md` | 62/0 与 89/0，纯追加 | **属实**（D-033 可核） |
| 11 | STEP 实体（审查探针，直接读字节） | 临时 test 调 `write_step` | cone：`MANIFOLD_SOLID_BREP=1, ADVANCED_FACE=3, CONICAL_SURFACE=1, FACETED_BREP=0, FILE_SCHEMA AP242`；torus：`MANIFOLD=1, ADVANCED_FACE=1, TOROIDAL_SURFACE=1, FACETED=0, AP242`；sphere：`MANIFOLD=0, FACETED_BREP=3, DEGRADED 标记=1, AP242`，无 `SPHERICAL_SURFACE`；apex cone 同 sphere；OCCT 球：`MANIFOLD_SOLID_BREP=1, SPHERICAL_SURFACE=1, FACETED_BREP=0`（2103 B，探针） | **与声明一致** |
| 12 | 诚实字段（探针） | 同上 | sphere：`FacetedBrep, degraded=true, accuracy=0.05mm`；apex cone：`FacetedBrep, degraded=true`；cone/torus：`AnalyticExact, degraded=false` | 标签正确，accuracy 数值错误（P1-2） |
| 13 | 体积/几何（探针） | 同上 | 解析球 113097.335529（=4/3π30³，赋值）；cone rel=1.77e-16、com 正确；torus rel=2.58e-15；apex rel=0（赋值），mesh 体积 −0.285%；解析球交付 mesh 体积 **−1.984%**；torus 交付 mesh −0.695%；apex `axis=+X` 的 com **错**（见 P1） | 判据量成立；P1/P2 另列 |

**判据整体结论：9/9 新测试绿、243/171/96 门禁绿、fmt 绿、既有测试零改动——与 REPORT §2 的 8 条自检逐条吻合**（REPORT 未虚报计数）。

---

## 3. 破坏性验证记录

方法：每次只改一个 hunk（sabotage），跑对应 witness，确认红；`git checkout -- crates/aether-kernel/src/brep.rs` 恢复；恢复后重跑确认绿。全程无 commit。

| # | 破坏点 | 改动 | 目标测试 | 结果 | 恢复后 |
|---|---|---|---|---|---|
| ① | 球体积闭式改错 | `brep.rs:1867` `4/3πr³` ×0.9 | `sphere_volume_matches_closed_form` | **exit 101，FAILED**：`analytic sphere volume r=1: actual=3.7699… expected=4.1888… rel=1.0e-1 > 1.0e-6`（`:35`） | 4 passed / 0 failed |
| ② | 锥 STEP 降级成面片 | `brep.rs:1888-1890` 在 `make_cone_brep` 内加 `solid.exact_brep = None` | `cone_torus_step_is_analytic` | **exit 101，FAILED**：`cone STEP must be an analytic MANIFOLD_SOLID_BREP, got length 69102`（`:286`） | 4 passed / 0 failed |
| ③ | 球法向改常量 | `brep.rs:94-99` `normal_at` 的 Sphere 分支改为常量 `[0,0,1]` | `surface_primitives_normals_are_correct` | **exit 101，FAILED**：`sphere radial normal component: actual=0.0, expected≈0.921, rel=9.211e-1 > 1.0e-6`（`:35`） | 4 passed / 0 failed |

恢复校验：破坏脚本前后 `git status --porcelain` 仅一次性探针文件；删除探针后 `git status` 为空、`HEAD=d376094`。三条 witness 对各自 hunk **确实敏感**（不是永远绿的装饰测试）。补充说明：①只能证明"闭式常量被正确赋值/报出"，不能证明球几何本身自洽（球体积是赋值，见 §1.1/§1.2），这是该 witness 的固有弱点，已如实记录。

---

## 4. 问题清单（按严重度；文件:行号为当前 worktree HEAD）

**P1-1（阻塞）尖锥 `center_of_mass` 与 axis 解耦错误。**
`crates/aether-kernel/src/brep.rs:1953`：`solid.center_of_mass = [c.x, c.y, c.z + height * 0.25];`
应为 `center + axis_unit * height * 0.25`。实测 `cone_solid(20,0,50, [0,0,0], [1,0,0])` → com `[0,0,12.5]`（应 `[12.5,0,0]`），而同快照 bbox 为 `[0,-20,-20]..[50,20,20]`；`center=[1,2,3], axis=[0,1,0]` → com `[1,2,15.5]`（应 `[1,14.5,3]`）。合法文档输入（D18.1 允许任意 axis）下返回成功但值错（V3 §0.3 LIE）；也使"两后端一致"不成立（审查探针实测 OCCT 同请求 com `[12.5,0,0]`，解析侧 `[0,0,12.5]`）。任何 `axis != +Z`（含 `-Z`）的尖锥快照/质量属性接口均受影响；现有 9 条测试未覆盖。

**P1-2（阻塞，诚实性）解析球的 D17 accuracy 不实。**
`brep.rs:1796-1797`（固定 12×48、无弦高细分）；`crates/aether-kernel/src/tessellator.rs:1052-1069`（`exact_brep=None` 的通用降级记录：`accuracy = EXACT_TESSELLATION_CHORD_TOL_MM = 0.05 mm`，reason 明写 "within 0.050 mm chord deviation"）；契约 `docs/evidence/T15.0b_contract.md:653` 冻结了"面片体 → APPROXIMATE 0.05 mm"映射。
实测 R=30 时纬度带弦高 `R(1−cos(π/24)) ≈ 0.257 mm`（经度向约 0.064 mm），交付 mesh 体积比快照体积小 **1.98%**（113097.3355 → 110853.2799 mm³）。即：球"降级标签"是诚实的，但"精度上界"夸小约 5 倍；STL/mesh 消费者看到的几何与 `accuracy` 字段不符。修复建议（注意 `T15.0b_contract.md:653` 已把"面片体 → APPROXIMATE 0.05 mm"冻结成映射，所以不能只把数值改成 0.257 了事，那需要契约勘误）：主修法是让球交付网格真正满足 0.05 mm（按弦高细分球带，与既有 `tessellate_exact_brep_with_facet_tolerance` 的交付路径对齐，约 28×64 网格即可）；若坚持 12×48 常量网格，则须走契约勘误流程把该映射改成"实测弦高"并说明闭式体积与 mesh 体积的关系。属 D17 诚实红线，建议合并前修。

**P2-1（阻塞，契约文本矛盾）零长度 axis 的语义两处不一致。**
`crates/aether-contracts/src/lib.rs:586-589` 称"zero-length axis → Err"；`docs/evidence/T15.0b_contract.md:705,707`（D18.1）称"axis 全零 → +Z"；实现（`brep.rs:2037-2045` `primitive_placement`；OCCT 侧 `primitives.rs:148-152` / `196-200`）与 D18.1 一致。实测 analytic `cone_solid/torus_solid(axis=[0,0,0])` 均返回 `Ok`。修法：改 trait 注释与实现/D18.1 对齐（最小改动），或三者一起改为 `Err` 并补测试。

**P3-1（非阻塞，需 Lead 决策）产品默认构建对球/尖锥选择了解析低保真路径。**
`auto_kernel.rs:884-965` analytic-first；`wp_k7_surface_primitives.rs:205-220` 断言必须路由 Analytic。结果：即使 app 默认带 OCCT，用户拿到的球/尖锥仍是 FACETED STEP，而 OCCT 本可给 `SPHERICAL_SURFACE`/精确 B-Rep。REPORT §2 #1 与 Gate-S 草案已披露，但这是"AP242 解析写出 vs OCCT 精确 STEP"的产品取舍，建议 Lead 在合并时明确追认。量化：同一 r=30 球，OCCT STEP = 2103 B（MANIFOLD+SPHERICAL_SURFACE，FACETED=0），产品默认解析路径 = 473,358 B（FACETED）；同请求质心解析侧还是错的（P1-1）。若追认"球可接受面片"，则同时应按 P1-2 把精度字段修正诚实。

**P3-2（非阻塞，证据文档瑕疵）证据引用与实际文件不符。**
- `docs/evidence/waves/WP-K7/REPORT.md:97` 与 `proven_red.json:113-119` 声称交付 `gate_occt_suite.log`、`default_suite.log`，但目录中只有 `final_suite_merged.log`（243/171/96 均在其中，已复核）。
- `gate_s_cases/wp_k7_surface.json:38,78,118,145` 引用 `docs/evidence/waves/WP-K7/proven_red.log`，实际文件是 `proven_red_kernel.log`。
- `proven_red_kernel.log:4-6` 头部只列 kernel/lang 两个测试文件，但正文含 occt 第三个命令（`EXIT_CODE_AETHER_KERNEL_OCCT=101`）；`proven_red.json:19-23` 列了三个。均不影响「编译红」结论本身（三条命令 exit 101 已核）。
- 术语：`register_ids: ["R21"]` 的 R21 并不在 `docs/evidence/plan_audit/register.json`（该表只有 S/A/M/R01-R05/D/F，共 72 行；R21 在 `docs/evidence/plan_audit/INDUSTRIAL_BAR.md:123`）。Gate-S 的 `gen_cases.py` 自检会把未知 register id 报为 `unknown`；草案直接安装会引入未知引用。安装前应把 `register_ids` 换成 register.json 真实 id（或由 gate-fix 裁定映射）。M12 确在 register.json 中（open/critical）。
- `REPORT.md:14` 写 `make_exact_cone` 的 V=2/E=3/F=3（frustum），而 `exact_brep.rs:1626-1627` 又声称其支持尖锥（V=2/E=2/F=2）；实际尖锥走 `brep.rs:1883-1885` 的面片体，该精确分支不可达（死代码/文档过度声明）。

**P3-3（非阻塞，测试强度）**
- 球面法向的 B-Rep 断言自洽而非独立：`wp_k7_surface_primitives.rs:408-424` 用"面质心径向"既构造又校验。
- 解析球体积断言是"常量==常量"（`:110-116` 对比 `brep.rs:1867` 赋值）；判据 1 的真正独立证据是 OCCT BRepGProp 腿。
- `surface_primitives_reject_illegal_parameters` 未覆盖零长度 axis（与 P2-1 相关）、未覆盖 apex 任意 axis。

**P3-4（流程）基线已前进。** 分支合并基线是 `c85be59`，审查期间 master 已到 `b2cd361`。本报告所有复跑基于分支树（`d376094` = `36b7681` + 仅证据文档）；合并前需重新 `merge master` 并重跑 243/171/96 三套件（D-006 合并纪律）。

---

## 5. 未验证处（明确"未验证"，不猜测）

1. **OCCT 体积的精确 rel 值**（REPORT 声称 1.3e-16 等）：只验证了在 1e-6 测试容差内通过，未独立量出 1e-16 量级数值。
2. **OCCT 球的 STEP 表示**：仓库内没有对 OCCT sphere STEP 的实体类断言（只有 OCCT cone/torus 的），产品默认路径也不走它；审查探针 ad hoc 验证其确为 `MANIFOLD_SOLID_BREP + SPHERICAL_SURFACE`（2103 B，FACETED=0），但仓库测试未钉住这一点。
3. **"整球/尖锥无法用本仓库 Dual-Domain 校验表达"**：这是实现方的设计性结论，未独立尝试构造精确球面 B-Rep 去证伪；只确认了当前交付是面片且如实标 degraded。
4. **4 条 Gate-S 草案未执行**：`tools/gate_s/**` 冻结未动，只验证了 `representation/schema/step_contains/watertight/must_fail/error_text` 断言词表存在；其通过/拒绝语义、以及 `register_ids: R21` 的未知 id 行为未实跑。
5. **Clippy / workspace 全量门禁**：未跑（不在该 WP 自检声明内；属 Lead 门禁）。
6. **产品端到端（app/server/MCP 导出）**未跑球/锥/环的实际导出请求；只在内核层验证 AutoKernel 路由与 STEP 字节。
7. **`REPORT.md:111` 的 OCCT `is_watertight` 假阴性说法**（D6）未验证（不影响本 WP 判据）。
8. 审查期间 master 前进到 `b2cd361`，未在最新 master 上重跑（见 P3-4）。
9. 现有测试的"编译红 proven-red"只证明基线缺能力/接口；没有在基线手工注入"球体积错但接口存在"的对照，不能排除未来实现错误被闭式常量掩盖（已被 §3 ① 部分覆盖）。

---

## 6. 复现命令（与日志）

日志目录：`G:/newcad/target/tmp/rev-k7/`（审查临时产物，不在仓库内；含 t1/t2/t3 三套新增测试、gate_occt/gate_default/gate_app、va1-3 破坏性、probe/probe2 STEP 与质量属性探针、post_* 恢复验证）

```
cd /g/newcad/.worktrees/WP-K7
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K7
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1

cargo test -j 1 -p aether-kernel --features occt --test wp_k7_surface_primitives
cargo test -j 1 -p aether-kernel-occt --test wp_k7_surface_primitives
cargo test -j 1 -p aether-lang --test wp_k7_surface_dsl
cargo test -j 1 -p aether-kernel -p aether-kernel-occt --features occt   # 243/0
cargo test -j 1 -p aether-kernel -p aether-lang                          # 171/0
cargo test -j 1 -p aether-app                                            # 96/0
cargo fmt --all -- --check
```

**给 Lead 的建议**：本 WP 的**完成判据与既有测试纪律可以签收**；合并前需修 P1-1、P1-2、P2-1 三个小 hunk（预计 <30 行）+ 由 Lead 追认 P3-1 的"球接受面片"取舍，并清理 P3-2 的证据引用/Gate-S register id 后再把 4 条草案交给 gate-fix 安装；最后按 D-006 重新 merge 最新 master 并重跑门禁。
