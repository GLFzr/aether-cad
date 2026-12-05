# cadrum 0.9.2 API 侦察报告（Phase 15A 执行者手册）

> **性质**：纯静态阅读，未运行 cargo / 未构建 / 未修改任何仓库文件（本文件除外）。
> **源码**：`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/cadrum-0.9.2/`
> **版本**：`cadrum 0.9.2`，MIT，`repository = https://github.com/lzpel/cadrum`（`Cargo.toml:42-43`），git sha1 `ee88dd0267038d4fce58480e103d3c10d573404f`（`.cargo_vcs_info.json`）。
> **OCCT 版本修正**：`build.rs:7` 为 `const OCCT_VERSION: &str = "V8_0_1";` → 实际链接 **OCCT 8.0.1**，不是计划/契约里写的 8.0.0。
> **证据约定**：§1 表格的「证据」列省略 `cadrum-0.9.2/` 前缀（`src/lib.rs:155` 即 `cadrum-0.9.2/src/lib.rs:155`）；§2–§5 全部写全路径。
> **`[需实测]` 含义**：静态读不出确定答案，必须跑代码才能定论；本报告不猜。
> **已有实测可复用**：`docs/evidence/plan_review/probe_behaviour.log`（本仓库已有的 OCCT 行为探针输出，下面称 `probe.log`）与 cadrum 自带 `tests/` 互相印证，已在相关条目引用。

---

## 0. 一屏结论

1. **能做**：图元（6 种含 `half_space`）、布尔（DNF 单遍 CellsBuilder）、`extrude/revolve/sweep/loft(含 ruled)/bspline/sew/offset/clean`、等半径 `fillet_edges`/`chamfer_edges`、`shell`（含向内/向外/封闭内腔）、体积/面积/质心/**世界原点惯量**/bbox/`contains`、STEP+BRep 读写（带颜色）、三角网格（逐顶点曲面法线 + 每三角形 face_id + 边折线）、SVG/PNG/STL/GLB 导出、`Face::surface` 五类解析面 1:1、`Solid::iter_history`（面级派生关系）。
2. **不能做（原生无 API）**：水密/`BRepCheck` 判定、壳个数、拔模（全 crate 无 `draft` 字样）、变半径圆角、feature 标签、**边→面**邻接、边长度、面级 bbox、`is_inner_cavity`、顶点（`TopoDS_Vertex`）枚举、网格 `dist_to_intersection`、装配式 STEP（多零件命名）、真图纸（尺寸/标题栏/HLR 标准视图）。
3. **坑一（用户已踩）**：`shell` 的 `open_faces` 为空**不是错误**——`ffi.cpp:1409-1436` 走 `MakeOffsetShape` + 双壳合成，封闭盒 `-0.5` 成功且体积 271（`tests/solid_shell.rs:26-32`）。"封闭盒 → `Err(Shell)`"只在**几何塌陷**时成立（100×80×50 的 `-30`，`probe.log` §3b）；写成"任意封闭盒必 Err"会在 `-2` 上直接红。
4. **坑二**：`Face::id()/Edge::id()/Solid::id()` 是 **`TopoShape` 裸堆指针地址**（`ffi.cpp:866-876`）——不能跨 solid 持久化（地址会被复用），`Solid::clone()`/`Edge::clone()`/`scale`/`mirror` 全部重建 TShape 换 id，只有 `translate/rotate/color` 保留；`Face` **没有 `Clone`**。
5. **坑三**：`Error` 既无 `PartialEq` 也无 `Clone`（`src/common/error.rs:2-54`），测试只能 `matches!(e, Error::Fillet(_))` + `e.to_string().contains(..)`；且变体名是 `Tesselation`（少一个 s），`Display` 文本 `"Tesselation failed"`（`error.rs:11,61`）——断言 `"Tessellation"` 必失败。
6. **水密只能代理**：`is_watertight` 唯一可行实现是 `Solid::sew(iter_face(), 1e-6).is_ok()`（`src/occt/solid.rs:296-311`），它判的是"**恰好一个闭合壳**"，对多壳实体（带内腔）**假阴性**（`ffi.cpp:157-162` `"result contains more than one shell"`）；对"闭合但自交"的壳**假阳性**。契约 D6 的写法必须原样保留。
7. **`FromFeature` 与 `EdgeConvexity` 是唯二需要决策的谓词**：前者 cadrum 无 feature 概念（只能靠 `iter_history` 的 `[post_face_id, src_face_id]` 做"来源体"级仿真，`tests/solid_boolean.rs:178-189`）；后者无邻接 API，但可用"反查邻面 + `contains` 探针"推导（§3.3 给配方）。
8. **扩展很便宜**：`BRepCheck_Analyzer`（`ffi.cpp:49`）、`BRep_Tool`（44）、`TopExp`（16-17）**已经 include 在 ffi.cpp 里**，加水密/壳数/面-边邻接各只需 ~15–40 行 C++ + 4 处改动（`ffi.h`/`ffi.cpp`/`ffi.rs`/`traits.rs`，`lib.rs` 由 `examples/codegen.rs` 生成），**不需要动 OCCT**。
9. **`source` feature 不是"vendored OCCT"**：它是构建期从 `github.com/Open-Cascade-SAS/OCCT` tag `V8_0_1` 下载源码 + 打 3 个 patch + CMake 构建（`build.rs:303-345`），本机（无 cmake/cl）**不可用**，计划已禁止启用（正确）。
10. **15A 结论**：现有 cadrum 够用，按契约执行；`is_watertight` 用 sew 代理 + 文档化限制，`FromFeature`/`EdgeConvexity` 返 `Err`；不要 fork，不要启用 `source`。

---

## 1. 完整公共 API 清单

### 1.1 crate 根导出（`src/lib.rs:1-43`）

| 路径 | 精确签名/形态 | 语义 | 注意 |
|---|---|---|---|
| `cadrum::Solid` | `pub use occt::solid::Solid`（`lib.rs:12-13`） | B-rep 实体句柄 | `feature="pure"` 时**不存在**（`lib.rs:4-13`；`src/pure.rs` 未实现） |
| `cadrum::Face` | `pub use occt::face::Face` | 面查询句柄 | **无 `Clone`**（`occt/face.rs:15-18` 只有字段 + `OnceLock`） |
| `cadrum::Edge` | `pub use occt::edge::Edge` | 边查询句柄 | `Clone` 是**深拷贝**（`occt/edge.rs:11-15`，`ffi.cpp:1320-1323`）→ id 变 |
| `cadrum::Boolean` | `pub use common::boolean::Boolean` | 惰性布尔表达式树 | 见 §1.6 |
| `cadrum::Mesh`/`Scene2D`/`SceneOption` | `pub use common::mesh::{..}`（`lib.rs:34`） | 网格与 2D 场景 | 见 §1.7 |
| `cadrum::Tessellation`/`BSplineEnd`/`ProfileOrient` | `pub use traits::{..}`（`lib.rs:27`） | 参数类型 | `Transform` **故意不导出**（`lib.rs:22-26`） |
| `cadrum::Surface`/`SurfaceKind` | `lib.rs:35` | 解析曲面 | 见 §1.5 |
| `cadrum::Color` | `lib.rs:30` | RGB 0..1 | 见 §1.9 |
| `cadrum::Error` | `lib.rs:33` | 错误枚举 | 见 §1.10 |
| `cadrum::glam` + `DVec3/DVec2/DMat3/DMat4/DQuat` | `pub use glam;`（`lib.rs:42-43`） | 数学类型 | **必须**经 cadrum 再导出使用，否则 glam 版本冲突（`lib.rs:37-41` 注释） |

crate 无 `#[non_exhaustive]`、无 `unsafe` 公共 API、无 `Send/Sync` 手工实现暴露给用户（内部 `unsafe impl Send`，见 §1.11）。

### 1.2 `Solid`（`src/lib.rs:150-294` 为最终签名；trait 声明在 `src/traits.rs:521-805`）

**构造器**（全是裸返回值，不是 `Result`）

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `Solid::cube` | `fn cube(corner0: DVec3, corner1: DVec3) -> Solid`（`lib.rs:155`） | 轴对齐盒，两对角点 | 传反了会自动 min/max（`ffi.cpp:311-316`） |
| `Solid::sphere` | `fn sphere(radius: f64) -> Solid`（`lib.rs:158`） | 球心在原点 | 负半径→OCCT 抛异常→进程 panic（`ffi.cpp:340-347` 无校验）[需实测] |
| `Solid::cylinder` | `fn cylinder(r: f64, height: DVec3) -> Solid`（`lib.rs:161`） | **`height` 是向量**：方向+长度；底面圆心原点 | `ffi.cpp:327-338`；要放别处必须再 `translate` |
| `Solid::cone` | `fn cone(r1: f64, r2: f64, height: DVec3) -> Solid`（`lib.rs:164`） | 圆台/圆锥，`r1` 底面、`r2` 顶面 | `r2=0` 合法 |
| `Solid::torus` | `fn torus(r1: f64, r2: f64, axis: DVec3) -> Solid`（`lib.rs:167`） | `r1`=大半径（管心到轴），`r2`=小半径；原点 | `ffi.cpp:361-371` |
| `Solid::half_space` | `fn half_space(plane_origin: DVec3, plane_normal: DVec3) -> Solid`（`lib.rs:170`） | **法向所指那一侧的无限半空间** | `ffi.cpp:192-211`；**不要**对它调 `volume/bbox/mesh` [需实测]；只当布尔刀具 |

**拓扑遍历**

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `Solid::iter_edge` | `fn iter_edge(&self) -> impl Iterator<Item = &Edge> + '_`（`lib.rs:173`） | 全部**去重**边 | `TopExp::MapShapes` 去重（`ffi.cpp:817-828`）；**含缝边/退化边**；顺序无契约 |
| `Solid::iter_face` | `fn iter_face(&self) -> impl Iterator<Item = &Face> + '_`（`lib.rs:176`） | 全部面（**跨所有壳**） | `TopExp_Explorer` 递归（`ffi.cpp:830-837`）；多壳实体的内腔面也在里面，无壳标记 |
| `Solid::iter_history` | `fn iter_history(&self) -> impl Iterator<Item = [u64; 2]> + '_`（`lib.rs:179`） | 结果面 ← 输入面 的 `[post_id, src_id]` | 见 §2.5；`history` 字段 `occt/solid.rs:54-67` |

**查询**

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `Solid::id` | `fn id(&self) -> u64`（`lib.rs:152`） | TShape 指针地址 | 见 §2.6 |
| `Solid::volume` | `fn volume(&self) -> f64`（`lib.rs:182`） | 体积（密度 1） | `BRepGProp::VolumeProperties`（`ffi.cpp:670-674`）；多壳实体**已扣内腔**（`tests/solid_shell.rs:26-32` 实测 271=10³−9³） |
| `Solid::area` | `fn area(&self) -> f64`（`lib.rs:185`） | 总表面积 | **纯 Rust 默认实现**=`iter_face().map(area).sum()`（`traits.rs:557-560`）；多壳含内腔面 |
| `Solid::center` | `fn center(&self) -> DVec3`（`lib.rs:188`） | 质心 | `ffi.cpp:676-683` |
| `Solid::inertia` | `fn inertia(&self) -> DMat3`（`lib.rs:191`） | 惯量张量，**关于世界原点**、密度 1 | 已含平行轴项（`ffi.cpp:685-709`，注释 690-694）；`probe.log` §6 实测 rel 2.8e-16 |
| `Solid::contains` | `fn contains(&self, point: DVec3) -> bool`（`lib.rs:194`） | 点是否在体内 | **只判 `TopAbs_IN`，不判 `ON`**（`ffi.cpp:711-713`）→ 表面上的点返回 `false`，与 `traits.rs:565` 文档"inside (or on)"**矛盾**；边界行为 [需实测] |
| `Solid::bounding_box` | `fn bounding_box(&self) -> [DVec3; 2]`（`lib.rs:197`） | `[min, max]` | `Bnd_Box` 是**含公差膨胀**的松包围盒（`ffi.cpp:716-723`，`BRepBndLib::Add` 不做 `SetGap(0)`）→ 可能比真 bbox 大 ~1e-7 |

**颜色**

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `Solid::color` | `fn color(self, color: impl Into<Color>) -> Solid`（`lib.rs:200`） | **消费 self**；整实体着色，**清空**已有面颜色 | `occt/solid.rs:467-473` |
| `Solid::color_clear` | `fn color_clear(self) -> Solid`（`lib.rs:203`） | 消费 self；清空全部颜色 | `occt/solid.rs:475-477` |
| `Solid::colormap` / `colormap_mut` | `fn colormap(&self) -> &HashMap<u64, Color>` / `fn colormap_mut(&mut self) -> &mut HashMap<u64, Color>`（`occt/solid.rs:108-115`） | 面 id→色 表 | **不在 `lib.rs` 的 codegen 列表里，是 `impl Solid` 的普通 inherent 方法**，可直接用（`tests/solid_iter_history.rs:126-140` 用法） |

**编辑/特征**（全部 `&self` + `Result`，不改原体）

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `Solid::clean` | `fn clean(&self) -> Result<Solid, Error>`（`lib.rs:206`） | 合并共面/共线（`ShapeUpgrade_UnifySameDomain`） | 失败→`Error::Clean(原始 OCCT 文本)`（`occt/solid.rs:341-346`，**无自定义前缀**） |
| `Solid::extrude` | `fn extrude<'a>(profile: impl IntoIterator<Item=&'a Edge>, dir: DVec3) -> Result<Solid, Error>`（`lib.rs:209`） | 闭合轮廓沿向量拉伸 | 轮廓**自动按回到起点拆环**，第 2+ 环为孔（`traits.rs:582-592`，`ffi.cpp:1520-1604`）；方向零长→`Err(Extrude)`；**无拔模参数**（`ffi.cpp:1606-1618`） |
| `Solid::revolve` | `fn revolve<'a>(profile: …, axis_origin: DVec3, axis_direction: DVec3, angle: f64) -> Result<Solid, Error>`（`lib.rs:212`） | 绕轴旋转，**弧度**，负角反向 | 角度∈(0,2π]（`ffi.cpp:1629`）；触点合法/穿越失败（`traits.rs:597-611`） |
| `Solid::shell` | `fn shell<'a>(&self, thickness: f64, open_faces: impl IntoIterator<Item=&'a Face>) -> Result<Solid, Error>`（`lib.rs:215`） | 抽壳，`thickness` 符号带方向 | **空 `open_faces` 走另一条分支**（见 §2；`ffi.cpp:1409-1436`） |
| `Solid::fillet_edges` | `fn fillet_edges<'a>(&self, radius: f64, edges: impl IntoIterator<Item=&'a Edge>) -> Result<Solid, Error>`（`lib.rs:218`） | **单一半径**圆角 | 空 edges=**Ok(克隆)**（`traits.rs:642-643`，`ffi.cpp:1464-1470`，`tests/solid_fillet.rs:45-50`） |
| `Solid::chamfer_edges` | `fn chamfer_edges<'a>(&self, distance: f64, edges: …) -> Result<Solid, Error>`（`lib.rs:221`） | 对称倒角（两面各退同样距离） | 空 edges=Ok 克隆（`ffi.cpp:1495-1501`） |
| `Solid::sweep` | `fn sweep<'a,'b,'c>(profile: impl IntoIterator<Item=&'a Edge>, spine: impl IntoIterator<Item=&'b Edge>, orient: ProfileOrient<'c>) -> Result<Solid, Error>`（`lib.rs:224`） | 轮廓沿脊线扫掠 | 轮廓必须闭合否则"壳不是实体"（`ffi.cpp:1698`） |
| `Solid::loft` | `fn loft<'a, I: IntoIterator<Item=&'a Edge>, S: IntoIterator<Item=I>>(sections: S, ruled: bool) -> Result<Solid, Error>`（`lib.rs:227`） | ≥2 截面蒙皮；`ruled=true` 直纹 | 每截面必须独立闭合成 1 条 wire（`occt/solid.rs:262-292`）；`ruled` 语义见 `traits.rs:687-698` |
| `Solid::sew` | `fn sew<'a>(faces: impl IntoIterator<Item=&'a Face>, tolerance: f64) -> Result<Solid, Error>`（`lib.rs:230`） | 缝合为**恰好一个闭合壳**→实体 | 见 §2.1/§2.4 |
| `Solid::offset` | `fn offset<'a>(&self, offset: f64, faces: impl IntoIterator<Item=&'a Face>) -> Result<Solid, Error>`（`lib.rs:233`） | 面沿法向偏移，join=Intersection | `ffi.cpp:1748-1772`；**空 faces = 全偏移？**否：空 faces 时无 `SetOffsetOnFace` → offset=0 的 `MakeOffset`，结果≈原体 [需实测] |
| `Solid::bspline` | `fn bspline(u: usize, v: usize, u_periodic: bool, v_periodic: bool, point: impl Fn(usize,usize) -> DVec3) -> Result<Solid, Error>`（`lib.rs:236`） | 由 u×v 点阵插值出实体 | `u.min(v)<3`→Err；`u_periodic && !v_periodic`→Err（`ffi.cpp:1805`）；两向都非周期=半空间（`ffi.cpp:1825-1837`） |

**布尔（延迟表达式）**

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `Solid::boolean` | `fn boolean<'a>(solids: impl IntoIterator<Item=&'a Solid>, clauses: impl IntoIterator<Item=i64>) -> Boolean<Solid>`（`lib.rs:239`） | 组 DNF 表达式；**shallow copy 保留 TShape** | `occt/solid.rs:350-360`；这是拿 `iter_history().src_id` 能对上输入面 id 的根本原因 |
| `Solid::boolean_build` | `fn boolean_build(b: &Boolean<Solid>) -> Result<Vec<Solid>, Error>`（`lib.rs:242`） | 单遍求值 | 一般不直接用，用 `b.build()`/`b.build_vec()` |
| 运算符 | `Add/Sub/Mul` for `Solid|&Solid` × `Solid|&Solid|Boolean<Solid>` → `Boolean<Solid>`（`lib.rs:295-323`） | `+`并 `-`差 `*`交 | 9 或 12 个 impl，全部输出 `Boolean` 而非 `Solid` |

**序列化**

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `Solid::read_step` | `fn read_step<R: std::io::Read>(reader: &mut R) -> Result<Vec<Solid>, Error>`（`lib.rs:245`） | 读 STEP→实体列表 | 失败→`Error::Io(...)`，文本前缀 `"step: "`（`occt/io.rs:85`）；**读不到实体会返回 `Ok(vec![])`，不报错**（`ffi.cpp:2147` + `173-179`） |
| `Solid::read_brep` | `fn read_brep<R: Read>(reader: &mut R) -> Result<Vec<Solid>, Error>`（`lib.rs:248`） | 读 OCCT `BinTools` 二进制 | **只支持二进制**，ASCII BRep 不支持（`traits.rs:775-777`）；会把整个流读进内存（`occt/io.rs:91-95`）；尾部多余字节被忽略（`tests/solid_read_write.rs:10-38`） |
| `Solid::write_step` | `fn write_step<'a, W: Write>(solids: impl IntoIterator<Item=&'a Solid>, writer: &mut W) -> Result<(), Error>`（`lib.rs:251`） | 写 STEP（AP214 风格颜色） | 见 §2.10；多实体=**一个 COMPOUND 产品** |
| `Solid::write_brep` | `fn write_brep<'a, W: Write>(solids: …, writer: &mut W) -> Result<(), Error>`（`lib.rs:254`） | 写 BinTools + `CDCL` 颜色尾 | 尾格式 `occt/io.rs:12-73` |

**网格/预览**

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `Solid::mesh` | `fn mesh<'a>(solids: impl IntoIterator<Item=&'a Solid>, options: Tessellation) -> Result<Mesh, Error>`（`lib.rs:257`） | 多实体一次三角化成一个 `Mesh` | 唯一错误是 `Error::Tesselation`（**无消息**，`occt/io.rs:154-156`）；网格后清掉 solid 上的三角化（`ffi.cpp:809-810`） |
| `Solid::write_multiview_png` | `#[cfg(feature="png")] fn write_multiview_png<W: Write>(&self, writer: &mut W) -> Result<(), Error>`（`lib.rs:260-263`） | 固定 4 视 1024×1024 PNG | 见 §2.11 |

**变换（全部消费 `self` 且返回裸 `Solid`，不是 Result）**

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `translate` | `fn translate(self, translation: DVec3) -> Solid`（`lib.rs:264`） | 平移 | `Moved()` 共享 TShape→**id 不变**（`occt/solid.rs:483-490`） |
| `rotate` | `fn rotate(self, axis_origin: DVec3, axis_direction: DVec3, angle: f64) -> Solid`（`lib.rs:267`） | 绕轴旋转，**弧度** | 同上；OCCT 失败→**panic**（`occt/solid.rs:493`） |
| `rotate_x/y/z` | `fn rotate_x(self, angle: f64) -> Solid` 等（`lib.rs:270-278`） | 绕世界原点轴 | 默认实现 `traits.rs:155-163` |
| `scale` | `fn scale(self, center: DVec3, factor: f64) -> Solid`（`lib.rs:279`） | 均匀缩放 | **重建拓扑→新 id、history 清空**（`occt/solid.rs:497-514`）；失败 panic |
| `mirror` | `fn mirror(self, plane_origin: DVec3, plane_normal: DVec3) -> Solid`（`lib.rs:282`） | 镜像 | 同上（`occt/solid.rs:516-520`） |
| `align_x/y/z` | `fn align_x(self, new_x: DVec3, y_hint: DVec3) -> Solid` 等（`lib.rs:285-293`） | 把本地轴旋到给定方向 | **零/平行输入直接 panic**（`traits.rs:166-189` 的 `expect`） |

### 1.3 `Face`（`src/lib.rs:126-149`；trait `src/traits.rs:440-505`）

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `Face::face` | `fn face<'a>(surface: &Surface, profile: impl IntoIterator<Item=&'a Edge>) -> Result<Face, Error>`（`lib.rs:128`） | 由解析面 + 闭合环构造单面 | 环走向有语义：外环 CCW、孔 CW（`traits.rs:443-458`）；空 profile 仅球/环面合法（`ffi.cpp:225-229`）；越界→`Error::Validation`（`tests/face.rs:160-179`） |
| `Face::id` | `fn id(&self) -> u64`（`lib.rs:131`） | TShape 指针 | §2.6 |
| `Face::area` | `fn area(&self) -> f64`（`lib.rs:134`） | 裁剪后面积 | `BRepGProp::SurfaceProperties`（`ffi.cpp:878-882`） |
| `Face::surface` | `fn surface(&self) -> Option<Surface>`（`lib.rs:137`） | 解析面；**非解析面→None** | `occt/face.rs:54-68`；None 覆盖 B-spline/Bezier/**offset** 面（`common/surface.rs:1-8`） |
| `Face::center` | `fn center(&self) -> DVec3`（`lib.rs:140`） | **面积加权**质心（可能落在面外） | `traits.rs:474-477` 明说曲面/凹面会跑到面外 |
| `Face::project` | `fn project(&self, p: DVec3) -> (DVec3, DVec3)`（`lib.rs:143`） | `(最近点, 该点外法向)` | **返回裸元组，且 OCCT 出错时 `assert!` panic**（`occt/face.rs:80-87`）；退化点法向为零向量（`ffi.cpp:1021-1025`）；这是拿"面法向"的**唯一**官方途径（`tests/solid_query.rs:148-150` 就是 `project(center())`） |
| `Face::iter_edge` | `fn iter_edge(&self) -> impl Iterator<Item=&Edge> + '_`（`lib.rs:146`） | 该面边界边（外环+内环，去重） | `ffi.cpp:839-850`；**这是"面→边"方向的唯一邻接信息**，反向不存在 |

### 1.4 `Edge`（`src/lib.rs:48-125`；trait `src/traits.rs:310-430`）

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `Edge::id` | `fn id(&self) -> u64`（`lib.rs:50`） | TShape 指针 | 见 §2.6；**clone 后变** |
| `Edge::start_point` / `end_point` | `fn start_point(&self) -> DVec3` / `fn end_point(&self) -> DVec3`（`lib.rs:53,56`） | 曲线首/末参数点 | `ffi.cpp:1235-1248`；**按曲线参数方向**，不是按拓扑方向（`ffi.cpp:1534` 注释） |
| `Edge::start_tangent` / `end_tangent` | `fn start_tangent(&self) -> DVec3` / `end_tangent(&self) -> DVec3`（`lib.rs:59,62`） | 单位切线 | 退化边（锥顶/球极）→**零向量**（`traits.rs:328-332`，`ffi.cpp:1262-1269`） |
| `Edge::approximation_segments` | `fn approximation_segments(&self, tessellation: Tessellation) -> Vec<DVec3>`（`lib.rs:65`） | 折线近似点列 | `GCPnts_TangentialDeflection`（`ffi.cpp:1043-1074`）；失败静默返回**空 Vec**（1070-1072） |
| `Edge::project` | `fn project(&self, p: DVec3) -> (DVec3, DVec3)`（`lib.rs:68`） | `(最近点, 单位切线)` | 同样 `assert!` panic（`occt/edge.rs:66-73`） |
| `Edge::precision_distance` | `fn precision_distance() -> f64`（`lib.rs:71`，**关联函数无 self**） | `Precision::Confusion()`=1e-7 | `ffi.cpp:1273-1275`；`tests/edge.rs:83` 断言 ==1e-7 |
| `Edge::is_loop` | `fn is_loop<'a>(edges: impl IntoIterator<Item=&'a Edge>) -> bool`（`lib.rs:74`，**关联函数**） | 是否首尾相接成环 | 纯 Rust 实现 `traits.rs:341-360`；**不做方向翻转**（反向走不算环） |
| `Edge::helix` | `fn helix(radius: f64, pitch: f64, height: f64, axis: DVec3, x_ref: DVec3) -> Result<Edge, Error>`（`lib.rs:77`） | 螺旋线（圆柱面 2D 直线映射） | `ffi.cpp:1076-1109`；半径/螺距/高度须>0，`x_ref` 不得平行轴 |
| `Edge::polygon` | `fn polygon<'a>(points: impl IntoIterator<Item=&'a DVec3>) -> Result<Vec<Edge>, Error>`（`lib.rs:80`） | 闭合多边形→边列表 | **自动闭合**（末点连首点）；≥3 点；不校验共面（`traits.rs:379-384`） |
| `Edge::circle` | `fn circle(radius: f64, axis: DVec3) -> Result<Edge, Error>`（`lib.rs:83`） | 整圆，**圆心在原点** | 起点方位由 OCCT 任选（`traits.rs:386-395`，`ffi.cpp:1126-1140`）→ 要确定起点须自己旋转 |
| `Edge::line` | `fn line(a: DVec3, b: DVec3) -> Result<Edge, Error>`（`lib.rs:86`） | 线段 | `a==b`→`Err(Edge)` |
| `Edge::arc_3pts` | `fn arc_3pts(start: DVec3, mid: DVec3, end: DVec3) -> Result<Edge, Error>`（`lib.rs:89`） | 三点圆弧 | 共线/重合→`Err(Edge)`（`ffi.cpp:1154-1169`） |
| `Edge::bspline` | `fn bspline<'a>(points: impl IntoIterator<Item=&'a DVec3>, end: BSplineEnd) -> Result<Edge, Error>`（`lib.rs:92`） | 三次 B 样条**插值**（过点） | 点数：`Periodic`≥3，其余≥2；`Periodic` 首末点不得重合（`occt/edge.rs:102-139`） |
| `Edge::translate/rotate*/scale/mirror/align_*` | 同 `Solid` 形态，`fn translate(self, t: DVec3) -> Edge`（`lib.rs:95-124`） | 消费 self | 全部走 `BRepBuilderAPI_Transform`（`ffi.cpp:1327-1332`）→**id 全变**；失败 panic |

### 1.5 `Surface` / `SurfaceKind`（`src/common/surface.rs:9-44`）

```rust
pub struct Surface { pub origin: DVec3, pub axis_z: DVec3, pub axis_x: DVec3, pub kind: SurfaceKind }
pub enum SurfaceKind {
    Plane,
    Cylinder { radius: f64 },
    Cone { radius: f64, semi_angle: f64 },   // radius = 过 origin 平面处半径, semi_angle 弧度（带符号）
    Sphere { radius: f64 },
    Torus { major_radius: f64, minor_radius: f64 },
}
```

- 与 `SurfaceTypeTag`（契约）**1:1 同名对应**，`None` → `NurbsFreeform`。
- **`axis_z` 不一定是外法向**（`surface.rs:5-8` 明确说明，面朝向不折进来）；外法向必须 `Face::project(p).1`。
- 坐标系右手系，Y = `axis_z × axis_x`（不单独携带）；镜像面会被归一化成右手（`ffi.cpp:930-931`）。

### 1.6 `Boolean`（`src/common/boolean.rs`）

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `Boolean<S>` | `pub struct Boolean<S: SolidStruct> { solids: Vec<S>, clauses: Vec<i64> }`（`boolean.rs:14-17`，字段 `pub(crate)`） | 延迟 DNF 表达式 | 只能由 `Solid::boolean` / 运算符 / `From` 构造 |
| `Boolean::solids` | `pub fn solids(&self) -> &[S]`（`boolean.rs:26`） | 操作数 | `pub`，可读 |
| `Boolean::clauses` | `pub fn clauses(&self) -> &[i64]`（`boolean.rs:29`） | DNF 字面量 | `pub`，可读 |
| `Boolean::build` | `pub fn build(self) -> Result<S, Error>`（`boolean.rs:33-40`） | **消费 self**；结果必须恰好 1 个 solid | 0 个或多个→`Error::NotOne(n)` |
| `Boolean::build_vec` | `pub fn build_vec(self) -> Result<Vec<S>, Error>`（`boolean.rs:43-48`） | 消费 self；返回全部碎片 | 空表达式→`Err(NotOne(0))` |
| `TryFrom<Boolean<S>> for Vec<S>` | `boolean.rs:121-126` | 同上 | — |
| `From<S>` / `From<&S>` | `boolean.rs:134-145` | 单元素表达式 `[1,0]` | — |
| `+ - *`（`Boolean` 左） | `boolean.rs:149-193` | DNF 合成（union/intersect/subtract） | `dnf_subtract` 用德摩根展开（`boolean.rs:83-108`）→**子句数指数增长**风险 |
| `Default` | `boolean.rs:202-206` | 空式 = ⊥ | union 的单位元、intersect 的零元（`boolean.rs:195-201`） |

### 1.7 `Mesh` / `Scene2D` / `SceneOption`（`src/common/mesh.rs`）

```rust
pub struct Mesh {
    pub vertices: Vec<DVec3>,              // 顶点位置
    pub normals: Vec<DVec3>,               // 逐顶点、来自真实曲面（不是三角形平均）
    pub indices: Vec<usize>,               // 每 3 个一个三角形
    pub face_ids: Vec<u64>,                // 每三角形一个：该三角形所属面的 TShape 指针
    pub colormap: HashMap<u64, Color>,     // face_id -> 颜色
    pub edges: Vec<DVec3>,                 // 拓扑边折线，DVec3::NAN 分隔
}
```
（`mesh.rs:8-30`）

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| `Mesh::write_stl` | `pub fn write_stl<W: Write>(&self, writer: &mut W) -> Result<(), Error>`（`mesh.rs:86`） | 二进制 STL，颜色塞进 attribute 字段 RGB555 | `Color::as_u16`（`color.rs:93-100`） |
| `Mesh::write_gltf_binary` | `pub fn write_gltf_binary<W: Write>(&self, writer: &mut W) -> Result<(), Error>`（`mesh.rs:132`） | GLB（三角形 + `mode:1` 边线原语） | 手写 JSON，无 serde |
| `Mesh::scene` | `pub fn scene(&self, option: SceneOption) -> Scene2D`（`mesh.rs:281`） | 正交投影 + 画家算法 + 轮廓边 + 遮挡分类 | `projection_basis` 在退化 view/up 时 **panic**（`mesh.rs:399-404`） |
| `Mesh::write_multiview_png` | `#[cfg(feature="png")] pub fn write_multiview_png<W: Write>(&self, writer: &mut W) -> Result<(), Error>`（`mesh.rs:894`） | 固定 4 视 PNG | 见 §2.11 |
| `Scene2D` | `{ triangles: Vec<[DVec2;3]>, color: Vec<[u8;3]>, edges_visible: Vec<DVec2>, edges_hidden: Vec<DVec2> }`（`mesh.rs:44-55`） | 2D 场景（三角形已按深度排序） | NaN 分隔折线约定 |
| `Scene2D::viewbox` | `pub fn viewbox(&self) -> [DVec2; 2]`（`mesh.rs:660-668`） | 投影包围盒 | 空场景回退 `[0,0]-[1,1]` |
| `Scene2D::write_svg` | `pub fn write_svg<W: Write>(&self, writer: &mut W) -> Result<(), Error>`（`mesh.rs:700`） | SVG | 无固定 width/height（响应式） |
| `Scene2D::write_png` | `#[cfg(feature="png")] pub fn write_png<W: Write>(&self, dimensions: [usize; 2], writer: &mut W) -> Result<(), Error>`（`mesh.rs:785`） | 位图 | 背景透明；`tiny-skia` |
| `SceneOption` | `{ view: DVec3, up: DVec3, hidden_edges: bool, shading: bool }`，`Default = { view: ONE, up: Z, hidden_edges: true, shading: false }`（`mesh.rs:62-81`） | 相机/渲染开关 | `up` 与 `view` 平行→panic |

### 1.8 `Tessellation`（`src/traits.rs:116-136`）— 只有 3 个字段

| 字段 | 类型 | 默认值 | 语义 | 注意 |
|---|---|---|---|---|
| `deflection_linear` | `f64` | `0.004` | 弦高误差：面片/线段与真实曲面/曲线的最大距离；`relative_linear=true` 时是**相对**局部特征尺寸的比例 | 直通 `BRepMesh_IncrementalMesh(shape, linear, relative, angular, false)`（`ffi.cpp:732-733`）与 `GCPnts_TangentialDeflection`（`ffi.cpp:1060-1061`） |
| `deflection_angular` | `f64` | `0.5` | **弧度**，相邻面片/线段方向最大夹角 | 0.5 rad ≈ **28.6°** → 默认对圆柱很粗；要圆滑给 0.1–0.2 |
| `relative_linear` | `bool` | `true` | 线性误差是否相对 | 边折线时以"该边 bbox 最大边长"为基准（`ffi.cpp:1048-1058`）；面片时交给 OCCT 的 `isRelative` |

`Default` 注释（`traits.rs:130-135`）："相对 0.4% + 0.5 rad，尺度无关"。**无**并行开关、无面级控制、无"最小三角形数"。

### 1.9 `Color`（`src/common/color.rs`）

| 路径 | 精确签名 | 语义 | 注意 |
|---|---|---|---|
| 字段 | `pub r/g/b: f32`（0.0..=1.0）（`color.rs:3-8`） | RGB，与 STEP `COLOUR_RGB` 同色空间；PNG/SVG/glTF 假定 sRGB | — |
| `FromStr` | `fn from_str(s: &str) -> Result<Color, Error>`（`color.rs:10-50`） | CSS 名（约 30 个）或 `#rgb`/`#rrggbb` | 未知名→`Error::Validation(原文)` |
| `From<&str>` | `fn from(s: &str) -> Color`（`color.rs:52-56`） | 同上但**非法输入 panic** | 注意不是 Result |
| `Color::to_linear` | `pub fn to_linear(&self) -> [f32; 3]`（`color.rs:87-91`） | sRGB→线性 | glTF 用 |
| `Color::as_u16` | `pub fn as_u16(&self) -> u16`（`color.rs:93-100`） | RGB555 + 高位置 1 | STL attribute 约定 |
| `Color::from_hsv` | `pub fn from_hsv(h: f32, s: f32, v: f32) -> Color`（`color.rs:102-118`） | HSV→RGB | 全 0..1 |

`Solid::color(impl Into<Color>)` 因此接受 `"red"`、`"#ff0000"`、`Color` 三种。

### 1.10 `Error`（`src/common/error.rs`）— 全部 17 个变体 + `Display` 精确文本

| 变体 | 载荷 | `Display` 文本（`error.rs:56-78`，逐字） |
|---|---|---|
| `Validation` | `String` | `Validation failed: {msg}` |
| `Io` | `std::io::Error` | `IO failed: {e}` |
| `Tesselation` | — | `Tesselation failed` ← **拼写是 Tesselation（单 s）** |
| `Boolean` | `String` | `Boolean operation failed: {msg}` |
| `NotOne` | `usize` | `Expected exactly one resulting Solid, got {n}` |
| `Edge` | `String` | `Edge failed: {msg}` |
| `Clean` | `String` | `Clean failed: {msg}` |
| `Extrude` | `String` | `Extrude failed: {msg}` |
| `Revolve` | `String` | `Revolve failed: {msg}` |
| `Sweep` | `String` | `Sweep failed: {msg}` |
| `Shell` | `String` | `Shell failed: {msg}` |
| `Fillet` | `String` | `Fillet failed: {msg}` |
| `Chamfer` | `String` | `Chamfer failed: {msg}` |
| `Loft` | `String` | `Loft failed: {msg}` |
| `Sew` | `String` | `Sew failed: {msg}` |
| `Offset` | `String` | `Offset failed: {msg}` |
| `Bspline` | `String` | `Bspline failed: {msg}` |

- `impl std::error::Error`（`error.rs:80`）、`From<std::io::Error>`（`error.rs:82-86`）。
- **没有** `Clone`、**没有** `PartialEq`、**没有** `source()` 覆写 → 测试只能 `matches!` + `to_string()`。

**上层测试真正会看到的完整文本（payload 由 `occt/solid.rs` 拼）**：

| 操作 | 真实 `Display` 全文 | 证据 |
|---|---|---|
| fillet 半径过大 | `Fillet failed: radius=50 does not fit the local geometry on 1 edge(s): BRepFilletAPI_MakeFillet did not complete` | `error.rs:70` + `occt/solid.rs:231` + `ffi.cpp:1477`；`probe.log` §2 实测同文 |
| chamfer 过大 | `Chamfer failed: distance=… does not fit the local geometry on N edge(s): BRepFilletAPI_MakeChamfer did not complete` | `error.rs:71` + `occt/solid.rs:242` |
| shell 几何失败 | `Shell failed: thickness=-30 incompatible with the geometry, or self-intersecting offset (0 open face(s)): result contains no solid` | `error.rs:69` + `occt/solid.rs:218` + `ffi.cpp:151`；`probe.log` §3b 实测同文 |
| sew 多壳/开壳 | `Sew failed: sew: N faces do not form exactly one closed shell within tolerance 1e-6: <occt 原因>` | `error.rs:73` + `occt/solid.rs:309` |
| sew 空输入 | `Sew failed: sew: no faces given (need a face set forming one closed shell)` | `occt/solid.rs:306-308` |
| 布尔空结果 | `Expected exactly one resulting Solid, got 0` | `error.rs:63` + `boolean.rs:38`；`tests/solid_boolean.rs:132-138` |
| 网格失败 | `Tesselation failed` | `error.rs:61` + `occt/io.rs:155` |

### 1.11 自动 trait / 所有权矩阵（**决定 `OcctKernel` 能怎么写**）

| 类型 | `Debug` | `Clone` | `Send` | `Sync` | 证据 |
|---|---|---|---|---|---|
| `Solid` | ✅ 自定义（`occt/solid.rs:130-134`） | ✅ **深拷贝**（`occt/solid.rs:523-531`） | ✅ | ❌ | `unsafe impl Send for TopoDS_Solid`（`ffi.rs:234`）；**Sync 故意不实现**（`ffi.rs:231-233` 注释） |
| `Face` | ✅（`occt/face.rs:27-31`） | ❌ **无 Clone** | ✅ | ❌ | `ffi.rs:235` |
| `Edge` | ✅（`occt/edge.rs:17-21`） | ✅ **深拷贝→id 变**（`occt/edge.rs:11-15`） | ✅ | ❌ | `ffi.rs:236` |
| `Boolean<S>` | ❌ | ✅ 特化（`boolean.rs:111-117`） | 随 `S` | 随 `S` | — |
| `Mesh`/`Scene2D` | ✅ | ✅（derive） | ✅ | ✅ | `mesh.rs:8,44` |
| `Surface`/`Color`/`Tessellation` | ✅ | ✅ `Copy` | ✅ | ✅ | `surface.rs:9`、`color.rs:3`、`traits.rs:116` |
| `Error` | ✅ | ❌ | ✅ | ✅ | `error.rs:1` |

**结论**：`Mutex<HashMap<u64, Solid>>` 是唯一可行形态（与契约 D1 一致）；`Face`/`Edge` **不能**存进句柄表，只能每次按 id 从 `Solid` 重新借出。

---

## 2. 能力矩阵

### 2.0 「不能做」清单（汇总；逐条证据见对应小节）

| # | 不能做 | 性质 | 唯一替代 / 代理方案 | 详见 |
|---|---|---|---|---|
| 1 | **水密/合法性判定**（`BRepCheck`/`IsClosed`/`IsValid` 全部未暴露） | 架构性缺失 | `Solid::sew(iter_face(), 1e-6).is_ok()`，对多壳假阴性、对自交壳假阳性 | §2.1 |
| 2 | **壳个数 / 壳归属**（无 `iter_shell`，`TopoDS_Shell` 未进 FFI） | 架构性缺失 | 无；`is_inner_cavity` 只能恒 `false` | §2.4 |
| 3 | **拔模（draft）** | 架构性缺失（全 crate 无 `draft`） | `loft(&[下截面, 上截面], ruled=true)` 重建；`cone(r1,r2,h)` 仅圆截面 | §2.2 |
| 4 | **变半径圆角**（`fillet_edges` 只有单个 `f64`） | 签名锁死 | 不同边不同半径=**链式多次调用**；同一条边渐变=**做不到**（无切边 API） | §2.3 |
| 5 | **feature 标签 / provenance**（无 feature tree、无 tag 参数） | 架构性缺失 | `iter_history()` 只能回答"面来自哪个输入面"，达不到 `feature_name` 语义 | §2.5 |
| 6 | **边→面邻接**（只有 `Face::iter_edge` 单向） | 架构性缺失 | 全脸扫一遍建反查索引 O(F·E) | §2.9/§3.3 |
| 7 | **边长度 `Edge::length()`** | 缺失 | `approximation_segments` 折线求和（近似）；直线边可精确 | §2.9 |
| 8 | **面级 bbox** | 缺失 | 从 `Mesh` 按 `face_ids` 聚合，或边界折线 bbox（曲面会偏小） | §2.9 |
| 9 | **`is_inner_cavity`** | 缺失（无壳归属） | 无可靠代理 → 建议恒 `false` + 文档标注 | §2.4/§2.9 |
| 10 | **顶点（`TopoDS_Vertex`）枚举** | 缺失（`ffi.h` 只有 Solid/Face/Edge/Wire） | 边端点去重合成（丢拓扑身份） | §3.2 |
| 11 | **网格 `dist_to_intersection`** | 缺失 | 填 0 或常数占位，必须标注 | §2.8 |
| 12 | **装配式 STEP（多零件命名）** | 缺失（`FlatActorWrite::IsAssembly` 恒 false，产品名硬编码 `"COMPOUND"`） | 一个 COMPOUND 装 N 个 solid；零件名无处放 | §2.10 |
| 13 | **真图纸**（尺寸/标题栏/HLR 标准视图/DXF） | 缺失 | `write_multiview_png` 只能当预览（4 视 + 轮廓边 + 画家算法） | §2.11 |
| 14 | **非 OCCT 后端**（`pure` feature 空壳，`src/pure.rs` 不存在） | 架构性缺失 | 无；cadrum 必须链 OCCT | §1.1 |
| 15 | **相切布尔的精确体积保证** | 未验证 | 需实测（`probe.log` §4 那次是几何放错，不是精度） | §2.7/C1 |

### 2.1 水密/拓扑校验 —— **原生没有；只能 `sew` 代理，且双向都会错**

**结论**：`cadrum 0.9.2` **不暴露任何**闭合/合法性判定 API。

- `BRepCheck_Analyzer` 在 `ffi.cpp:49` 被 `#include`、在 `ffi.cpp:278` 被用，但**只在 `make_face` 内部**，没有任何 FFI 函数把它暴露给 Rust（`ffi.h` 全文 436 行无 `Analyzer`/`IsValid` 导出）。
- `BRep_Tool::IsClosed` 同理：只在 `ffi.cpp:163,224,1568,1847` 内部使用，无导出。
- `TopExp_Explorer`/`TopExp` 只用于内部枚举（`ffi.cpp:16-17`），Rust 侧只看得到 `solid_faces`/`solid_edges`/`face_edges` 三个扁平列表（`ffi.h:195-200`）。
- 公共 API 里没有 `is_valid`、`is_closed`、`is_watertight`、`is_solid`、`shell_count` 中任何一个（`src/lib.rs` 323 行全表见 §1.2）。

**`sew` 的确切语义**（`traits.rs:703-718` + `occt/solid.rs:296-311` + `ffi.cpp:1732-1744` + `ffi.cpp:156-170`）：

1. `BRepBuilderAPI_Sewing(tolerance)` 缝合所有面（`ffi.cpp:1737-1740`）；
2. 结果里必须**恰好一个 `TopoDS_SHELL`**，否则抛错（`ffi.cpp:158-162`）：
   - 没有壳 → `"result contains no shell"`
   - **多于一个壳 → `"result contains more than one shell"`** ← 多壳实体（带内腔）就走这条
   - 壳不闭合 → `"the shell is not closed"`（`ffi.cpp:163`）
3. 通过后 `shell.Closed(true)` + `BRepBuilderAPI_MakeSolid` + `BRepLib::OrientClosedSolid`（`ffi.cpp:164-168`）→ 体积恒正。

**报错文本**（上层可断言）：`Sew failed: sew: {count} faces do not form exactly one closed shell within tolerance {tolerance}: {上述原因}`（`occt/solid.rs:309`），空输入是 `Sew failed: sew: no faces given (need a face set forming one closed shell)`（`occt/solid.rs:306-308`）。

**`is_watertight` 用 sew 代理的准确边界**：

| 输入 | sew 代理结论 | 真值 | 类型 |
|---|---|---|---|
| 单壳合法实体（盒/圆柱/布尔结果） | `true` | `true` | ✅ 正确 |
| 多壳实体（`shell` 空 open_faces 造出的实心带内腔，`ffi.cpp:1409-1436`） | `false`（多壳） | `true` | ❌ **假阴性** |
| 拓扑闭合但几何自交/退化 | `true`（`IsClosed` 只看拓扑） | `false` | ❌ **假阳性** |
| 开放壳 | 构造不出 `Solid`（cadrum 所有构造器都要求实体） | `false` | — |

**→ 要真水密判定必须 fork/patch cadrum**，但成本很低：`BRepCheck_Analyzer` 已 include，加 4 处约 15 行（见 §4）。

### 2.2 拔模（draft）—— **完全没有**

- 全 crate `src/`、`README.md` 中 `grep -in "draft"` **零命中**（含 `ffi.cpp` 2282 行、`ffi.h` 436 行）。
- `Solid::extrude` 无 taper/角参数：`ffi.cpp:1606-1618` 直接 `BRepPrimAPI_MakePrism(face, dir)`，无 `MakeDraft`。
- `BRepOffsetAPI_MakeDraft` 未被 include（`ffi.cpp:74-89` 的 builder 段没有）。
- `Solid::offset` 的 `join=GeomAbs_Intersection` 是"延伸/裁剪邻面"，**不是拔模**（`ffi.cpp:1755-1762`）。

**能组合出来的近似**（可行，但有前提）：

| 路线 | 可行性 | 签名依据 |
|---|---|---|
| `loft(&[下截面, 上截面], ruled=true)` 造锥台/带斜壁的凸台 | ✅ **可行**：两截面精确过点、section 间直纹（`traits.rs:687-698`；`ffi.cpp:1709-1724` 的 `ThruSections(isSolid=true, isRuled=ruled)`） | 需自己构造两圈闭合 wire（可用 `Edge::polygon` + `scale`/手算顶点） |
| `Solid::cone(r1, r2, height)` 造圆形拔模 | ✅ 可行（`ffi.cpp:349-359`） | 只能圆截面 |
| 对**已有实体**的指定面加拔模（真 draft） | ❌ **不可行**：无 API、无 `MakeDraft`、无法按面旋转 | — |
| `bspline` 点阵造自由曲面斜壁 | ✅ 但代价高（要自己算网格点） | `ffi.cpp:1800-1856` |

**判断**：15A/15B 计划把 draft 列为"未覆盖"是**正确的**（`2026-12-03-phase15a-occt-kernel.md:439`）。若 15C 要，`loft(ruled=true)` 是唯一低风险近似；真 draft 必须 patch（`BRepOffsetAPI_MakeDraft` 需新 include + 新 FFI + 新 trait 方法，约 60 行，见 §4）。

### 2.3 变半径圆角 —— **没有入口；只能"多边不同半径"，不能"单边变半径"**

- `fillet_edges(&self, radius: f64, edges)` **只有一个标量**（`lib.rs:218-220`，`occt/solid.rs:225-234`）。
- C++ 侧 `builder_fillet(solid, edges, radius)` 对**所有边用同一半径**：`mk.Add(radius, e)`（`ffi.cpp:1474`）——`BRepFilletAPI_MakeFillet::Add` 本身有 `(radius, edge)` 重载可逐边给不同值，但 cadrum 的 FFI 签名把它锁成了单值。
- 没有任何 `variable`/`per_edge`/`radius_law` 入口（`ffi.h:121-132` 注释明确 "uniform radius"）。

**近似方案与代价**：

| 目标 | 能否 | 做法 | 风险 |
|---|---|---|---|
| 不同边不同半径 | ✅ | **链式多次调用**：`s.fillet_edges(r1, [e1])?.fillet_edges(r2, [e2])?`（每次 `&self` + `Result<Solid>`，可链） | 第二次的输入是第一次的结果；**后续圆角看到的相邻面已被改**，可能 `did not complete` [需实测]；且第二次的 `e2` 必须从**新 Solid** 的 `iter_edge()` 重新取（id 变了！旧 `&Edge` 属于旧体） |
| 同一条边从 r1 渐变到 r2 | ❌ | 无切边 API（无 `Edge::split`/`BRep_Tool::Range` 暴露）→ 无法"分段" | 若要，只能对该边所在的两面重构造（loft/bsurf） |
| 分段折中：把长边拆成多条短边再分别倒角 | ❌ | 同上，**cadrum 不提供边分割** | — |

### 2.4 多壳实体 —— `iter_face()` **是全部壳的面**，壳个数**拿不到**

- `Solid::iter_face` = `TopExp_Explorer(shape, TopAbs_FACE)` 递归（`ffi.cpp:830-837`）→ **包含所有壳的面，无壳归属信息**；`iter_edge` 是 `TopExp::MapShapes` 全局去重（`ffi.cpp:817-828`）。
- 公共 API 无 `iter_shell`/`shell_count`/`is_multi_shell`；`TopoDS_Shell` 甚至没出现在 `ffi.h` 的类型别名里（`ffi.h:17-20` 只有 Solid/Face/Edge/Wire）。
- **多壳实体的唯一量产途径**是 `shell(thickness, 空 open_faces)`：`ffi.cpp:1409-1436` 显式构造 `outer shell + inner.Reversed()` 的 `MakeSolid`，注释写明"OCCT permits multi-shell solids"（1408）。`tests/solid_shell.rs:26-50` 断言体积 271 和 324.086（内腔被正确扣掉）。
- `sew` 对多壳实体会 `Err`（`ffi.cpp:162`）→ 与 §2.1 的假阴性同源。
- 判定"这个面是不是内腔面"**没有任何 API**（无壳归属、无 `BRep_Tool::IsClosed` 暴露、无 `TopExp` 层级）→ `FaceMetadataContract::is_inner_cavity` **只能填 `false` 或按启发式猜**（例如"面法向朝内"的 $n\cdot(c-p)<0$ 判据，对非凸内腔不可靠）。→ **必须标为不可实现**。

### 2.5 历史/来源（provenance）—— **它记录的是"面从哪个输入面来"，不是"哪个特征产生"**

**`iter_history()` 到底是什么**（`occt/solid.rs:54-67` 字段注释 + `ffi.cpp:460-530` 的 relay 机制）：

- 类型是扁平 `[post_id, src_id]`：`post_id` = 本 Solid 里某面的 TShape 指针；`src_id` = 产生它的**输入面**的 TShape 指针（a/b 两个操作数的区分**故意丢失**，靠 TShape 全局唯一性让调用方自己按集合过滤，`occt/solid.rs:58-62`）。
- 内容 = **identity（未变面，post==src）∪ Modified（被改面）**，**不含 Generated**（新生成面，如圆角弧面、抽壳内壁、offset 壁）——`ffi.h:126-128`、`tests/solid_iter_history.rs:1-6`。
- 哪些操作会填：**boolean（`ffi.cpp:534-586`）、shell（1409-1456）、fillet（1458-1487）、chamfer（1489-1518）、offset（1748-1772）、clean（592-622）**。
- 哪些不填（空）：`cube/sphere/cylinder/cone/torus/half_space/extrude/revolve/sweep/loft/bspline`、`read_step/read_brep`、`scale/mirror/Clone`。证据：各构造处 `Solid::new(.., Default::default())`（`occt/solid.rs:150,155,160,165,170,175,202,207,258,291,336`）与 `Clone`（529）、`scale`（513）、`mirror`（519）。
- **文档有 bug**：`occt/solid.rs:64-66` 声称 "Empty for … builders (extrude/sweep/loft/bspline/**shell/fillet/chamfer**)"，与实现矛盾（shell/fillet/chamfer 明明填了，`solid.rs:220,233,244`），也与 `tests/solid_iter_history.rs:50-140` 矛盾。**以测试与实现为准**。

**它能回答"这个面是哪次特征操作产生的"吗？→ 不能（直接），但能间接仿真**：

| 问题 | 能否回答 | 依据 |
|---|---|---|
| 这个结果面来自哪个**输入面** | ✅ | `history` 的 `src_id` 就是输入面的 `Face::id()`；`tests/solid_boolean.rs:178-189` 用半空间切环面后按 `cutter_ids.contains(&s)` 反查 |
| 这个结果面来自哪个**特征（feature 名）** | ❌ | cadrum 无 feature 概念：无 `draft`/无 tag 参数/无 feature tree；`GeometryKernelTrait` 的 `feature_tag` 在 cadrum 侧无对应物 |
| 这个面是**新生成**的还是老面 | ✅（可推） | 结果面 id 不在任何 `[.., src]` 的 src 集合里 → 新生成（圆角弧面、内壁） |
| 这个面是**哪一步**产生的 | ⚠️ 需内核自己记账 | 每次操作前把输入体面 id 存成集合，操作后用 `[post,src]` 反查；**但 `scale/mirror/Clone` 会清空 history**（`solid.rs:510-520,527-529`），链路断 |

**→ 结论**：契约 D7"`FromFeature` 显式 `Err`"是**正确且必要**的（cadrum 无 feature 标签）。可选的未来仿真方案写在 §3.3。

### 2.6 id 的语义与稳定性

**来源：都不是哈希、不是递增计数，而是 `reinterpret_cast<uint64_t>(TopoDS_TShape::get())`——进程内堆地址**：

```cpp
uint64_t face_tshape_id(const TopoDS_Face& face)  { return reinterpret_cast<uint64_t>(face.TShape().get()); }   // ffi.cpp:866-868
uint64_t solid_tshape_id(const TopoDS_Solid& shape){ return reinterpret_cast<uint64_t>(shape.TShape().get()); } // ffi.cpp:870-872
uint64_t edge_tshape_id(const TopoDS_Edge& edge)  { return reinterpret_cast<uint64_t>(edge.TShape().get());  } // ffi.cpp:874-876
```
`face.rs:50-52` / `edge.rs:24-26` / `solid.rs:142-144` 只是转调。文档也承认"数值本身除相等/哈希外无意义"（`traits.rs:460-465`）。

| 场景 | id 是否稳定 | 证据 |
|---|---|---|
| 同一个 `Solid` 上多次调 `iter_face()/iter_edge()` | ✅ 稳定（`OnceLock` 缓存 + 同一 TShape） | `occt/solid.rs:186-192`；`traits.rs:545-547` |
| `translate` / `rotate` | ✅ 保留（`shape.Moved()`，TShape 共享、只换 Location） | `occt/solid.rs:483-495`；`ffi.cpp:626-644` |
| `color` / `color_clear` | ✅ 保留 | `occt/solid.rs:467-477` |
| `Solid::clone()` | ❌ **全变**（`BRepBuilderAPI_Copy` 深拷贝，建新 TShape） | `occt/solid.rs:523-531`；`ffi.cpp:373-376` |
| `scale` / `mirror` | ❌ **全变**（OCCT 从 7.6 起 Location 不接受非刚性变换，只能重建，注释在 `occt/solid.rs:497-505`） | `ffi.cpp:646-666` |
| `clean()` | ⚠️ **未被合并的面保留原 TShape → id 不变**（源码作者的显式断言，未实测）；被合并的面变 | `ffi.cpp:602-620`（`mods.IsEmpty()` 时 push `old_id,old_id`，注释在 610 行） |
| `fillet/chamfer/shell/offset` | ⚠️ 未受影响面 id 不变（identity），被改面/新面变 | `ffi.cpp:470-530` relay；`tests/solid_iter_history.rs:75-96` 实测"6 面全部作为 src 出现，相邻 2 面 post≠src" |
| `Edge::clone()` | ❌ **变**（深拷贝） | `occt/edge.rs:11-15` + `ffi.cpp:1320-1323` |
| `Edge::translate/rotate/scale/mirror` | ❌ **变**（`BRepBuilderAPI_Transform`） | `ffi.cpp:1327-1371` |
| 两次独立构造**同一几何** | ❌ **不同**（不同 TShape） | 由"id=地址"直接推出 |
| 旧 Solid 释放后新 Solid 复用地址 | ⚠️ **可能撞号** | 地址复用；这是"绝不能持久化 id"的根本原因 |

**执行者必知**：
1. id 只在"某个 `Solid` 实例存活期间"有意义；跨 `clone`/`scale`/`mirror`/重建必须重新取。
2. `iter_history()` 的 `src_id` 能对上**输入 Solid** 的面 id，前提是输入体用 `Solid::boolean()`（shallow copy，保 TShape，`occt/solid.rs:350-360`）而不是 `Solid::clone()`（深拷贝，`boolean.rs:113-115` 注释明说 `self.solids.clone()` 不可用）。
3. 绝不能用 `Edge::clone()` 得到"同一条边"再传给 `fillet_edges`——那是 foreign edge，OCCT 会 `did not complete`（`ffi.h:124` 注释 "edges not belonging to solid"）。

### 2.7 布尔健壮性

**clause 语义 —— 逐字引用 `src/ffi.h:88-99`**：

```
// Evaluate an arbitrary boolean expression on N solids in a single pass
// using BOPAlgo_CellsBuilder. The expression is encoded as DIMACS-flat DNF:
//   - clauses は signed literal の列、`0` で 1 clause 終端 (末尾 0 必須)
//   - `+i` (i≥1) は solids[i-1] を AddToResult の toTake に
//   - `-i`         は solids[i-1] を toAvoid に
// 例: (A ∪ B) − C → solids=[A,B,C], clauses=[1,-3, 0, 2,-3, 0]
// 全 clause で同一 material を使い RemoveInternalBoundaries() で内部境界を除去。
// `out_history` の形式は builder_boolean と同じ。
```

**C++ 消费端（`ffi.cpp:559-576`）的关键行为**：

- `0` 是子句终止符：遇到 0 时若 `take` 非空才 `AddToResult(take, avoid, 1)`，然后清空（`ffi.cpp:563-570`）。
- **末尾没有 0 → 最后一个子句被丢弃**（循环结束不 flush）；`debug_assert!(clauses.last()==Some(&0))` 只在 debug 生效（`occt/solid.rs:367`）。
- **空子句（连续 0 / 开头 0）被静默忽略**，不会报错。
- 字面量越界 → `"clause literal out of range"`（`ffi.cpp:572`）→ `Error::Boolean`。
- 单 solid + 恰为 `[1,0]` 走快速路径：只做 `BRepBuilderAPI_Copy`（`ffi.cpp:543-550`）——**这也是 `From<Solid>` 的路径**（`boolean.rs:134-139`）。

**`build()` vs `build_vec()`**：

| 项 | `build(self)` | `build_vec(self)` |
|---|---|---|
| 签名 | `boolean.rs:34` | `boolean.rs:43` |
| 返回 | `Result<Solid, Error>` | `Result<Vec<Solid>, Error>` |
| 空表达式 | `Err(NotOne(0))` | `Err(NotOne(0))`（`boolean.rs:44-46`） |
| 结果 0 个 | `Err(NotOne(0))` | `Ok(vec![])` |
| 结果 ≥2 个 | `Err(NotOne(n))` | `Ok(vec![...])` |
| 典型失误 | 不相交 union / 无交求交 都会 Err | 必须自己再判断个数 |

**实测/源码可确认的边界行为**：

| 场景 | 行为 | 证据 |
|---|---|---|
| 两体相离的并集 | `build_vec` → **2 个 Solid**；`build` → `Err(NotOne(2))` | `tests/solid_boolean.rs:26-35`（4 个不相连圆柱 → 2 组） |
| 无交求交 | `build` → `Err(NotOne(0))` | `tests/solid_boolean.rs:132-138`（crate 测试实测） |
| 空表达式 `Boolean::default()` | `Err(NotOne(0))` | `tests/solid_boolean.rs:150-157` |
| `A ∪ B − C` DNF 手工编码 | `[1,-3,0, 2,-3,0]` → 正确 | `ffi.h:93` + `tests/solid_boolean.rs:159-174`；`probe.log` §7 实测 700/300/1700 |
| 自我并集 `a + a` | `solids=[a,a]`, `clauses=[1,0,2,0]` → 对同一 shape `AddToResult` 两次 | **源码可读，结果 [需实测]**（预期仍 1 个体，但 `RemoveInternalBoundaries` 对重复参数的行为未定义） |
| 单 solid 但 clauses 非 `[1,0]`（如 `[1,-1,0]`） | 走 CellsBuilder 单参数分支 | **注释说 CellsBuilder 假定 N≥2**（`ffi.cpp:541-542`）→ 行为 **[需实测]** |
| 单操作数 `boolean(&[a], [1,0])` | 快速路径，深拷贝 + 全 identity history | `ffi.cpp:543-550` |
| 布尔内部报错 | `Error::Boolean("BOPAlgo_CellsBuilder reported errors")` 或无 solid 时 `"result contains no solid"` | `ffi.cpp:557`、`ffi.cpp:151` |
| 结果多块时 history 归属 | 每块只保留自己的 `post_id` | `ffi.cpp:94-103`（`from_ffi` 按 local face 集合过滤）+ `tests/solid_iter_history.rs:161-176`（实测两块的 post 不相交） |

**精度**：布尔是 OCCT 的 BRepAlgoAPI 精度（`Precision::Confusion()`=1e-7 级）；相切布尔**不保证**体积精确不变——`probe.log` §4 里"轴心 x=100 的圆柱"减出来 392146.018（正好是嵌入 10 mm 的解析值 π·100·50/2），说明该次是几何放错而不是精度问题；真外切（x=110）的体积保持 **[需实测]**（计划 T2 的断言就是这个，必须先测再写死 1e-9）。

### 2.8 网格

**输出结构**：`Mesh { vertices: Vec<DVec3>, normals: Vec<DVec3>, indices: Vec<usize>, face_ids: Vec<u64>, colormap, edges: Vec<DVec3> }`（`mesh.rs:8-30`）。

**生成流程（`ffi.cpp:727-813` + `occt/io.rs:132-193`）**：

1. 把所有输入 solid 装进一个 `TopoDS_Compound`（`ffi.cpp:182-188`），**一次** `BRepMesh_IncrementalMesh(shape, linear, relative, angular, /*isInParallel=*/false)`（`ffi.cpp:732-733`）。→ **并行关闭**，这是确定性的关键。
2. 逐面 `TopExp_Explorer(TopAbs_FACE)`；`BRep_Tool::Triangulation` 拿三角化（`ffi.cpp:740-743`）。
3. **顶点法向来自曲面**（`BRepLib_ToolTriangulatedShape::ComputeNormals`，`ffi.cpp:755`），并做 `location` 变换 + `REVERSED` 翻转（`ffi.cpp:763-783`）。→ 圆柱侧面光滑、棱边硬（`mesh.rs:12-15` 文档，`tests/solid_mesh.rs:19-32` 用球面法向验证到 1e-6）。
4. 索引展开时按 `face.Orientation()==REVERSED` 交换 2/3 顶点（`ffi.cpp:794-802`）→ 全网格绕向一致、外法向。
5. 每个三角形 push 一次 `face_tshape_id`（`ffi.cpp:786,803`）。
6. **网格完立刻 `BRepTools::Clean(shape)`**（`ffi.cpp:809-810`）→ solid 上不留三角化，重复 mesh 不同参数不会复用粗网格（`tests/solid_mesh.rs:38-52` 实测）。
7. `edges`：对**每条去重拓扑边**跑 `GCPnts_TangentialDeflection`，折线间插 `DVec3::NAN`（`occt/io.rs:163-180`）。

| 问题 | 答案 | 证据 |
|---|---|---|
| `Tessellation` 各参数怎么影响精度 | `deflection_linear`=弦高（绝对 mm 或相对比例）；`deflection_angular`=**弧度**，控制曲率方向的分段数；`relative_linear`=前者的解释方式。默认 0.004 / 0.5 rad / true → **角向很粗（28.6°）**，圆柱面明显多边形化 | `traits.rs:116-136`、`ffi.cpp:732-733`、`ffi.cpp:1043-1074` |
| 有没有"每个面单独精度" | ❌ 没有，全局一套参数 | `ffi.cpp:727-733` 单一 mesher |
| 同一输入两次调用，顶点数/顺序稳定吗 | **同一 `Solid` 实例：稳定**（无随机源、`isInParallel=false`、面序由 `TopExp_Explorer` 决定、节点序由 `Poly_Triangulation` 决定；`HashMap` 只用于 `colormap`，不影响输出顺序） | `ffi.cpp:727-813`、`occt/io.rs:132-193` |
| 两次独立构造同几何 | **顶点数与顺序大概率相同，但值不可保证**（面序取决于 OCCT 内部拓扑顺序） | **[需实测]** |
| 跨进程/跨 OCCT 版本 | 不保证 | **[需实测/无契约]** |
| `face_ids` 的数值稳定吗 | **不稳定**：是 TShape 地址（`ffi.cpp:786`）→ 同一次 mesh 内可用作分组键，跨重建无效 | §2.6 |
| 多个 solid 一起 mesh | ✅ 支持（顶点全局偏移，`ffi.cpp:738,806`），但**不同 solid 的面 id 会混在同一 `face_ids` 里** | `occt/io.rs:136-153` |

**`Mesh` 能不能填满 `TessellatedSolidContract`？逐个字段对照：**

| 契约字段 | cadrum 对应 | 能否填 | 说明 |
|---|---|---|---|
| `positions: Vec<f32>` | `Mesh.vertices: Vec<DVec3>` | ✅ 需 `f64→f32` 降精度 | 转换处 `occt/io.rs:158` |
| `normals: Vec<f32>` | `Mesh.normals: Vec<DVec3>` | ✅（需降精度） | 逐顶点、曲面法向，语义完全对得上 |
| `dist_to_intersection: Vec<f32>` | **无** | ❌ | cadrum 不产生"到交线距离"（渲染圆角过渡用的场），无任何字段/API |
| `indices: Vec<u32>` | `Mesh.indices: Vec<usize>` | ✅ 需 `usize→u32` 截断 | 顶点数 >4G 才会溢出 |
| `triangle_face_ids: Vec<u32>` | `Mesh.face_ids: Vec<u64>` | ⚠️ **能填但危险** | 源是 **48 位地址**，`as u32` 会截断 → 不同面可能撞号；必须先建 `u64→u32` 稠密映射表 |
| `edge_polylines: Vec<f32>` | `Mesh.edges: Vec<DVec3>`（NaN 分隔） | ✅（需降精度 + 保留 NaN） | 语义一致 |

**缺失项**：只有 `dist_to_intersection` 一个字段需要"编造"（填全 0 / 填 `deflection` 常数都可，但**必须在文档里写明是占位**）。另需注意 `TessellatedSolidContract` 是 `Vec<f32>` 而 cadrum 全 `f64`——这是**有意的降精度**，不要试图"用 f64 保住精度"。

### 2.9 面/边元数据 —— 两类契约逐字段对照

**`FaceMetadataContract`（`aether-contracts/src/lib.rs:131-142`）**

| 契约字段 | cadrum API | 能否填 | 风险/做法 |
|---|---|---|---|
| `face_id: u32` | `Face::id() -> u64` | ⚠️ 需映射 | id 是地址（§2.6）→ 建 `u64→u32` 局部映射，别直接截断 |
| `surface_kind: SurfaceTypeTag` | `Face::surface() -> Option<Surface>` → `SurfaceKind` | ✅ **1:1** | `None`→`NurbsFreeform`（含 offset/Bezier 面，不只是 NURBS）；`Any` 不用 |
| `area_mm2: f64` | `Face::area() -> f64` | ✅ | `ffi.cpp:878-882` |
| `centroid_mm: [f64;3]` | `Face::center() -> DVec3` | ✅ | **面积加权质心，可能落在面外**（`traits.rs:474-477`），不要当"面上一点"用 |
| `normal: [f64;3]` | **无直接 API**，用 `Face::project(face.center()).1` | ✅（间接） | 唯一官方途径（`tests/solid_query.rs:148-150`）；曲面在质心处的法向；退化点返回零向量（`ffi.cpp:1021-1025`）；**`Surface::axis_z` 不是外法向**（`surface.rs:5-8`） |
| `bbox_min_mm` / `bbox_max_mm` | **无面级 bbox** | ⚠️ 需自算 | ①从 `Mesh` 按 `face_ids` 聚合（推荐，节点在真实曲面上）；②从 `Face::iter_edge()` 的 `approximation_segments` 求边界 bbox（对球冠/圆锥顶等"边界不覆盖极值"的曲面**会偏小**） |
| `provenance_feature: String` | **无** | ❌ | 只能填 `""`/占位；见 §2.5 |
| `is_inner_cavity: bool` | **无** | ❌ | 无壳归属；启发式（法向朝内）不可靠 → 建议恒 `false` + 文档标注 |
| `cylinder_radius_mm: Option<f64>` | `SurfaceKind::Cylinder{radius}` | ✅ | `ffi.cpp:900-904` |

**`EdgeMetadataContract`（`aether-contracts/src/lib.rs:145-153`）**

| 契约字段 | cadrum API | 能否填 | 风险/做法 |
|---|---|---|---|
| `edge_id: u32` | `Edge::id() -> u64` | ⚠️ 需映射 | 同 face_id |
| `length_mm: f64` | **无 `Edge::length()`** | ⚠️ 近似 | ①`approximation_segments` 折线长度求和（用绝对弦差，误差 ≲ n·deflection）；②直线边可用 `start_point/end_point` 精确；③圆/弧边无半径 API → 只能折线 |
| `midpoint_mm: [f64;3]` | 无直接 | ⚠️ 近似 | 折线中点；或用 `project(端点中点)` 投到曲线上（更准） |
| `tangent: [f64;3]` | `Edge::start_tangent()` / `end_tangent()` | ✅ | 单位向量；退化边为零向量（`traits.rs:328-332`） |
| `dihedral_angle_deg: f64` | **无** | ⚠️ 可推导 | 需先反查相邻两面（§3.3），再用两个 `project` 外法向夹角 |
| `convexity: EdgeConvexityTag` | **无** | ⚠️ 可推导 | 见 §3.3 的 `contains` 探针法 |
| `adjacent_face_ids: Vec<u32>` | **无反向邻接**，但可反查 | ✅（可算） | `solid.iter_face().filter(|f| f.iter_edge().any(|e| e.id()==edge_id))` → O(F·E)，<200 面可接受 |

**结论**：`EdgeMetadataContract` 的 7 个字段里 **4 个需要自己算**（length/midpoint/dihedral/convexity），2 个可映射，1 个可直接用。`FaceMetadataContract` 里 2 个不可实现（provenance、inner_cavity）、2 个需自算（normal、bbox）。

### 2.10 序列化

| API | 签名 | 语义差异 | 注意 |
|---|---|---|---|
| `read_step` | `fn read_step<R: Read>(&mut R) -> Result<Vec<Solid>, Error>`（`lib.rs:245`） | 文本 STEP，**带颜色**（AP214 styled item） | 读进内存流（`ffi.cpp:2096-2099`）；**自动缝合孤立面**（`try_sew_orphan_faces`，`ffi.cpp:401-458`）；读不到实体→**`Ok(vec![])`**（`ffi.cpp:2147` + `173-179`）；错误是 `Error::Io` 且文本前缀 `"step: "`（`occt/io.rs:85`） |
| `read_brep` | `fn read_brep<R: Read>(&mut R) -> Result<Vec<Solid>, Error>`（`lib.rs:248`） | OCCT `BinTools` **二进制** | ASCII BRep 不支持（`traits.rs:775-777`）；必须整块读入（`BinTools::Read` 会回退 seek，`occt/io.rs:91-95`/`ffi.cpp:1955-1957`）；尾部多余字节被忽略（`tests/solid_read_write.rs:10-38`）；读不到实体同样 `Ok(vec![])`（`ffi.cpp:1972` + `173-179`） |
| `write_step` | `fn write_step<'a, W: Write>(solids, &mut W) -> Result<(), Error>`（`lib.rs:251`） | 文本 STEP，颜色→styled item | 见下 |
| `write_brep` | `fn write_brep<'a, W: Write>(solids, &mut W) -> Result<(), Error>`（`lib.rs:254`） | BinTools + 自定义 `CDCL` 颜色尾 | 尾格式 `[b"CDCL"][u32 count][count×(u32 idx,f32 r,g,b)]`（`occt/io.rs:12-73`）；不带三角化（`ffi.cpp:1979`） |

**`write_step` 能不能写多个 solid（装配）？→ 能写多个，但不是装配，是"一个 COMPOUND 产品"。**

- 所有 solid 装进一个 `TopoDS_Compound`（`ffi.cpp:182-188, 2244`），`Transfer(shape, STEPControl_AsIs)`。
- `FlatActorWrite::IsAssembly` **恒返回 false**（`ffi.cpp:2150-2155`）→ 永远不会拆成 assembly/产品结构。
- 产品名被**硬编码成 `"COMPOUND"`**（`ffi.cpp:2261-2263`）→ **无法给零件命名**。
- 颜色通过 styled item 写出（`StyleWriter`，`ffi.cpp:2189-2236`；solid 色会覆盖到面、面风格优先于 solid 风格）。

| 边界输入 | 行为 | 证据 |
|---|---|---|
| 多个 solid | ✅ 一个 COMPOUND，N 个 `MANIFOLD_SOLID_BREP` | 同上；`probe.log` §5 实测 1 个 solid 写出再读回体积 rel=0 |
| 空输入 `write_step(iter::empty(), w)` | 空 compound → `Transfer` 很可能失败 → `Err(Io("step: STEPControl_Writer could not transfer the shape"))` | `ffi.cpp:2253`；**[需实测]** 确认是否真的失败 |
| 非实体输入 | **构造不出来**：cadrum 公共类型只有 `Solid`（`lib.rs:12-13`），所有构造器保证 `TopAbs_SOLID` | — |
| 开放壳 | `shell(open_faces)` 结果仍是**闭合壳的杯状实体**（有壁厚），不是开放壳 → 能写；但若某操作产生"无 solid 的 compound"，`to_solid` 抛 `"result contains no solid"`（`ffi.cpp:145-152`） | `ffi.cpp:156-170` |
| 读 STEP 里是纯壳/纯面 | 先 `try_sew_orphan_faces` 尝试缝成 solid；仍无 → **`Ok(vec![])`**（不是 Err！） | `ffi.cpp:2127,2147` + `173-179` |

→ **计划 T2 "`read_step` 校验返回恰好 1 个 Solid（否则 Err）"是必须的**，否则空 `Vec` 会被当成功。

### 2.11 `write_multiview_png` —— 它到底画什么

**两个入口**：`Solid::write_multiview_png(&self, w)`（`lib.rs:260-263`，`Tessellation{deflection_linear: bbox.diag*0.001, relative_linear:false, ..}`）→ 内部造 mesh 后调 `Mesh::write_multiview_png`（`mesh.rs:894-1007`）。

**固定 4 视，2×2 网格，1024×1024**（`mesh.rs:897,928-933`）：

| 面板 | view 方向 | up | 说明 |
|---|---|---|---|
| 左上 TL | `(1,1,1)` | `+Z` | ISO |
| 右上 TR | `+Z` | `-Y` | 俯视（+Z 视点） |
| 左下 BL | `+X` | `+Z` | 正视 +X |
| 右下 BR | `+Y` | `+Z` | 正视 +Y |

- **投影**：正交（`projection_basis`，`mesh.rs:399-404`），**不是**第一/第三角法的投影视图布局，而是"坐标轴 cyclic 顺序"（`mesh.rs:917-922` 注释明说）。
- **隐藏线**：有，但是**逐三角形画家算法 + 逐线段深度采样**，不是真 HLR：
  - 三角形按质心深度排序后填充（`mesh.rs:408-470`）；
  - 边只画**轮廓边**（相邻两面朝向不同的边 / 边界边，`mesh.rs:500-528`）→ **不是 B-rep 拓扑边**；
  - 轮廓段按中点是否被前向三角形遮挡分成可见/隐藏（`mesh.rs:537-610`，`eps=1e-4`），可见黑实线、隐藏灰虚线（`mesh.rs:836-848`）。
- 每面板右下角 3 轴 gnomon（`mesh.rs:1085-1110`）+ 图像中心两条分割线 + 底部 2 根**无单位** scale bar（`mesh.rs:980-1003`），背景**透明**（`mesh.rs:951`）。
- **没有**：尺寸、公差、标题栏、图框、剖视、剖面线、明细表、文字标注（只有 X/Y/Z 与 scale bar 的 0/1/2/5/. 字形，`mesh.rs:1029-1041`）。

**能不能当"最小图纸"的临时方案？→ 只能当"预览"，不能当图纸。** 理由：①无尺寸/标注/标题栏（TB2 的全部交付物）；②视图布局不是工程制图规范（`mesh.rs:917-922`）；③边是轮廓边而非拓扑边，无法承载"面/边 id 标注"；④隐藏线是 painter 近似，密集模型会漏/穿。**建议**：15A 只把它当"导出后肉眼 sanity check"，图纸仍走 TB2（`2026-12-03-phase15a-occt-kernel.md:104`）。

### 2.12 其它能力（plan 没提但有用）逐条判断

| API | 对 Phase 15 有用？ | 怎么用 | 证据 |
|---|---|---|---|
| `Solid::half_space(origin, normal)` | ✅ **很有用** | 万能切刀：把实体切成半（`tests/solid_boolean.rs:183-188` 就是 `torus * half_space`）；也可做"分模面" | `ffi.cpp:192-211` |
| `Solid::contains(point)` | ✅ | 点到体判定（拾取/干涉粗筛/凸凹探针）；**表面点返回 false**（§1.2） | `ffi.cpp:711-713` |
| `Solid::offset(offset, faces)` | ✅ | 直接建模推拉、模具余量；`iter_face()` 全偏移=整体偏置 | `ffi.cpp:1748-1772`；空 faces 语义 [需实测] |
| `Solid::sweep(profile, spine, orient)` | ✅ | 管路/线束/弹簧；`ProfileOrient::Up(Z)` 保重力方向 | `ffi.cpp:1642-1700`；`traits.rs:192-245` |
| `Solid::loft(sections, ruled)` | ✅ **替代 draft 的唯一低风险路线**（§2.2） | 锥台/变截面梁；`ruled=true` 直纹 | `ffi.cpp:1709-1724` |
| `Solid::bspline(u,v,up,vp,point)` | ⚠️ 用处有限 | 自由曲面实体；两向非周期=半空间（配合布尔切） | `ffi.cpp:1800-1856` |
| `Edge::helix` | ✅ | 弹簧/螺纹扫描路径（配 `sweep`） | `ffi.cpp:1076-1109` |
| `Edge::polygon(points)` | ✅ **极常用** | 任意平面轮廓→闭合 wire（自动闭合），喂 `extrude/revolve/loft/Face::face` | `ffi.cpp:1111-1124` |
| `Edge::arc_3pts` | ✅ | 圆角轮廓、非圆孔 | `ffi.cpp:1154-1169` |
| `Edge::bspline` | ⚠️ | 过点自由曲线，可当 loft 截面 | `ffi.cpp:1191-1233` |
| `Solid::mirror(origin, normal)` | ✅ | 对称件；**注意 id/history 全失**（§2.6） | `occt/solid.rs:516-520` |
| `Solid::align_x/y/z(new_axis, hint)` | ✅ | 把零件从"局部轴"摆到装配方向（比手算四元数省事）；退化输入 **panic** | `traits.rs:166-189` |
| `Solid::scale(center, factor)` | ⚠️ | 均匀缩放；**非刚性→重建拓扑**，别在需要 id 稳定的步骤里用 | `occt/solid.rs:507-514` |
| `Solid::rotate*` | ✅ | 保持 id 的旋转 | `occt/solid.rs:492-495` |
| `Solid::color` / `colormap_mut` | ✅ | 面级配色（渲染/STEP 颜色）；`color` 会清面级色 | `occt/solid.rs:108-127,467-477` |
| `Solid::clean()` | ✅ | 布尔后合并共面（减少面数/让 STEP 干净）；**会改 id（被合并面）** | `ffi.cpp:592-622` |
| `Mesh::write_stl/glb`、`Scene2D::write_svg/png` | ✅ | 渲染/派发/文档预览 | §1.7 |
| `Face::face(surface, profile)` | ✅ | **从曲面直接造面**：真图纸/薄壳/缝合建模的唯一入口（`tests/face.rs` 全套） | `ffi.cpp:215-282` |
| `Solid::sew(faces, tol)` | ✅ | 由面组重建实体（也是水密代理） | §2.1 |
| `Solid::area()` | ✅ | 默认实现逐面加（`traits.rs:557-560`） | — |
| `Boolean::build_vec` + 逐块 volume 求和 | ✅ | 处理"布尔结果分裂" | §2.7 |
| 遍历集合做聚合（`solids.iter().map(volume).sum()`） | ✅ | **crate 明确不提供集合 trait**，用迭代器惯用法（`traits.rs:11-21, 807-812`） | — |

---

## 3. `SemanticSelectorContract` 映射表

> **先纠一个数**：任务书写"11 个谓词变体"，`aether-contracts/src/lib.rs:87-118` 实际是 **12 个** = 9 个叶子谓词（`NormalParallel, AxisExtreme, WithinSphere, SurfaceKind, EdgeConvexity, EdgeParallel, FromFeature, AdjacentToFaces, AreaRange`）+ 3 个组合子（`And, Or, Not`）。**执行者按 12 个写表驱动测试，否则会漏一个。**
> 域枚举：`TopologyDomain::{Faces, Edges, Vertices}`（`lib.rs:60-65`）。

### 3.1 逐个映射

| # | 变体（域） | 能否实现 | 用什么 API | 精度/歧义风险 |
|---|---|---|---|---|
| 1 | `NormalParallel{dir, angle_tol_deg, bidirectional}`（Faces） | ✅ 能 | `n = face.project(face.center()).1`；`cos = n.normalize().dot(dir.normalize())`；`bidirectional` 时取 `abs`；与 `angle_tol_deg` 比 | ①退化点法向为**零向量**（`ffi.cpp:1021-1025`）→ 必须跳过或 `Err`；②"面法向"只对**平面**有全局意义——圆柱/球/环面的法向随位置变，用质心处法向是**约定**而非"该面平行于 dir"；③`Surface::axis_z` 不可用（非外法向，`surface.rs:5-8`） |
| 2 | `AxisExtreme{axis, top_k}`（Faces/Edges） | ✅ 能 | 面：`face.center().dot(axis)` 排序取前 k；边：用边中点（折线中点或 `project(端点中点)`） | ①并列（对称件、等距面）时**排序不稳定**→ 必须先定义 tie-break（按 id 升序）否则测试偶发红；②曲面用质心会偏离"极值点"（如圆柱面质心在轴线上）→ 建议对曲面先用 `project` 极点；③`top_k > 元素数` 时**返回全部而不是 Err**（契约未规定，需在 kernel 里定） |
| 3 | `WithinSphere{center, radius_mm}`（Faces/Edges/Vertices） | ⚠️ 部分 | Faces: `face.center()`；Edges: 折线中点（更稳：折线上离球心最近的点）；Vertices: **无顶点枚举**（见 §3.3） | ①语义歧义："代表点在球内"≠"整个面在球内"→ 必须在 kernel 文档写死用**代表点**；②Vertices 域只能由边端点去重合成（丢拓扑顶点身份）；③`vertex` 端点去重要用 `Edge::precision_distance()`（1e-7） |
| 4 | `SurfaceKind(tag)`（Faces） | ✅ **能，1:1** | `face.surface()` → `SurfaceKind`；`None`→`NurbsFreeform`；`Any`=不筛 | ①`None` 是"非解析面"的**桶**，含 B-spline/Bezier/**offset**（`common/surface.rs:1-8`）→ 标成 `NurbsFreeform` 是约定，不是严格 NURBS；②退化面（如抽壳后的小圆角面）可能 `None` → 会被归进 `NurbsFreeform` |
| 5 | `EdgeConvexity(tag)`（Edges） | ❌ **不能直接** | 无邻接/无二面角 API；需自建（§3.3 配方） | ①缝边/退化边**只有 1 个相邻面**（`TopExp::MapShapes` 把 seam 当普通边，`ffi.cpp:817-828`）→ 凸凹无定义，必须 `Err` 或跳过；②`SmoothTangent` 需要角度阈值，契约给 `EdgeConvexityTag` 但**没给容差**→ 需 kernel 定常数；③符号约定必须实测标定（凸=外角>180° 还是 <180° 的定义要在测试里钉死） |
| 6 | `EdgeParallel{axis, angle_tol_deg}`（Edges） | ⚠️ 有条件 | 直线边：`(end_point - start_point).normalize()`（最稳，与切线一致）；一般边：`start_tangent()` | ①**圆/圆弧边的"方向"不唯一**（整圆无起点意义，切线随参数转）→ 圆边必须 `Err` 或恒 `false`，不能拿 `start_tangent` 冒充；②Spline 边两端切线不同 → 用端点切线会漏；③`Edge::start_tangent` 在退化边为零向量（`traits.rs:328-332`） |
| 7 | `FromFeature{feature_name}`（任意） | ❌ **不能** | 无 feature 概念；只能 `iter_history` 做"来源**面**"级反查（§2.5） | 契约 D7 要求 `Err`；**不要**返回空集合冒充"没选中"（计划 T4 Step 2 已明确） |
| 8 | `AdjacentToFaces(inner)`（Faces） | ✅ 能 | ①先解析 `inner` → 面 id 集合 `S`；②`candidate.iter_edge().any(|e| S.iter().any(|t| t.iter_edge().any(|f| f.id()==e.id())))` | ①`Face` **无 `PartialEq`、无 `Clone`**（`occt/face.rs:15-18`）→ **必须用 id 比较**，不能 `==`；②复杂度 O(F·E²)，面数 <200 可接受，>1000 需缓存 edge→face 索引；③只共享**顶点**不共享边的面不算相邻（符合几何直觉，但要写进文档）；④"自己与自己"是否算相邻需明确排除 |
| 9 | `AreaRange{min_mm2, max_mm2}`（Faces） | ✅ 能 | `face.area()`（`ffi.cpp:878-882`） | ①多壳实体的**内腔面也参与**筛选（`iter_face` 全壳，§2.4）→ 可能选出意料之外的面；②单位 mm²（cadrum 全局 mm/rad，`ffi.cpp` 无单位换算） |
| 10 | `And(Vec<..>)` | ✅ | 交集；空 Vec 语义需定义（建议 `true`） | 组合子 | 
| 11 | `Or(Vec<..>)` | ✅ | 并集；空 Vec 语义需定义（建议 `false`） | 组合子 |
| 12 | `Not(Box<..>)` | ✅ | **域全集减去子集**——需要先枚举域全集（Faces=`iter_face`，Edges=`iter_edge`，Vertices=合成集） | 组合子；`Not` 是唯一需要"全集"的组合子，逐面求值会算 F 次全集 |

### 3.2 做不了的 → 返回 `Err` 还是近似值

| 变体 | 结论 | 建议返回 | 理由 |
|---|---|---|---|
| `FromFeature` | **做不了** | `Err("FromFeature is not supported by the OCCT backend: cadrum exposes no feature provenance (only face-level [post,src] history)")` 且错误文本**必须含 `FromFeature` 与 `not supported`**（计划 T4 断言） | 无 feature 标签是**架构性缺失**，不是精度问题；返回近似=撒谎 |
| `EdgeConvexity` | **原生做不了**，但可推导 | **二选一，必须显式决策**：①15A 返 `Err("EdgeConvexity not supported: no face-edge adjacency in cadrum")`；②按 §3.3 实现，并对"单邻面边"返 `Err` | 若选②，必须在 kernel 文档写清：探针 ε、符号约定、缝边处理——否则跨件不一致 |
| `TopologyDomain::Vertices` | **无原生顶点** | 整个 `Vertices` 域返 `Err`，或**只在 `WithinSphere` 上**用"边端点去重集"近似并在文档标注 | `ffi.h` 里没有 `TopoDS_Vertex`（只有 Solid/Face/Edge/Wire，`ffi.h:17-20`），且 `ffi.cpp` 只用 `MakeVertex` 做临时投影（`ffi.cpp:965`），不导出 |
| `EdgeParallel` 的圆边 | 歧义 | 对该边返 `Err`（**不要**返 `false` 混进"不平行"） | 契约没有"不可判定"通道，用 `Err` 才能让调用方看见 |
| `NormalParallel` 于曲面 | 语义不成立 | 实现但**只对 `surface().kind == Plane` 生效**；曲面面返 `Err` 或按质心法向（需文档） | 曲面上"面平行于 dir"没有定义 |

### 3.3 三个"做不了/半做"项的具体实现配方（若要实现）

**(a) 边→面邻接（`AdjacentToFaces` 与 `EdgeConvexity` 的前置）**

```rust
// 只用公共 API，一次建索引 O(F·E)
fn edge_to_faces(solid: &Solid) -> HashMap<u64, Vec<u64>> {
    let mut m: HashMap<u64, Vec<u64>> = HashMap::new();
    for f in solid.iter_face() {
        let fid = f.id();
        for e in f.iter_edge() { m.entry(e.id()).or_default().push(fid); }
    }
    m   // 缝边的 vec 只有 1 个元素 → 不参与凸凹判定
}
```

**(b) `EdgeConvexity`（推荐用 `contains` 探针，而不是二面角符号）**

> **勘误 #4（WP-S13 已落正文）**：原配方用 `n = n1 + n2` 抬探针是**错的**——该方向对凸边和凹边**都指向空腔**，两种情况 `contains` 都是 `false`（符号不可分）。T4 实测改为 `d = normalize(n1 − n2)` **双探针**（审查者用 1439 个角度扫描独立验证）。下面已是修正后的配方。

```rust
// 1) 边中点：折线中点（不要用 Edge::center——不存在）
let pts = e.approximation_segments(Tessellation{deflection_linear: 0.05, relative_linear: false, ..Default::default()});
let mid = pts[pts.len()/2];
// 2) 两个相邻面的外法向（project 的第二个返回值），显式记作 n1 / n2
let n1 = faces[0].project(mid).1;
let n2 = faces[1].project(mid).1;
// 3) 双探针（勘误 #4）：d 沿两法向之差，±d 各抬一点
let d = (n1 - n2).normalize();               // eps = 0.01 * 局部尺寸，建议参数化
let inside_a = solid.contains(mid + d * eps);
let inside_b = solid.contains(mid - d * eps);
let convex   = !inside_a && !inside_b;       // 双双未命中 = 凸
let concave  =  inside_a &&  inside_b;       // 双双命中   = 凹
// inside_a != inside_b → Err（该边凸凹不可判定，不得猜）
```
- 优点：只用 `Face::project` + `Solid::contains`，无需二面角符号约定。
- 必须处理（勘误 #7，WP-S13 已落正文）：`faces.len() == 1`（STEP 桥引入的**缝边**）→ **`SmoothTangent`**，**不是 `Err`**（与解析后端 `brep.rs` 的 1 邻面分支一致）；逐字返 `Err` 会让任何含缝边的体上 `EdgeConvexity` 整查询失败；`faces.is_empty()` → `Err`；两法向**几乎相同**（`|n1 − n2| ≤ 1e-9` 或 `n1·n2 > 1 − 1e-9`，即两邻面共面/180° 平面）→ `SmoothTangent`。这是 OCCT 侧 `is_smooth` 的实测判据，不是"法向抵消"——单位外法向不会出现 `length < 0.5`。
- `eps` 量级必须由调用方给（与零件尺度相关），**这是 kernel 必须暴露的参数**，否则 1mm 件与 1000mm 件不可能共用。

**(c) `FromFeature` 的仿真（**不建议 15A 做**，但要知道路在哪）**

```rust
// 每个特征执行前，把输入体的面 id 集合存下来
let before: HashSet<u64> = solid.iter_face().map(|f| f.id()).collect();
let after = solid.boolean(...).build()?;          // 或 fillet/shell/...
// 之后：after.iter_history() 里 src ∈ before 的 → 来自这个特征
// 但 fillet/shell 的"新生成面"不在 history（Generated 被丢弃，ffi.h:126-128）
// → 只能回答"这个面来自哪个体"，不能回答"哪个特征"；且 scale/mirror/clone 会清 history
```
→ 即使做了也只是"来源体"级，**达不到 `feature_name: String` 的语义**。契约 D7 的 `Err` 是对的。

---

## 4. 扩展可行性

### 4.1 加一个 FFI 能力要动多少

| 文件 | 行数 | 作用 | 加一个函数的改动 |
|---|---|---|---|
| `src/ffi.h` | **436** | C++ 侧声明（`namespace cadrum`，只 include 4 个 `TopoDS_*` 头，注释见 `ffi.h:5-6`：故意保持轻量） | +1 段声明 |
| `src/ffi.cpp` | **2282** | C++ 侧实现（已 include 全部需要的 OCCT 头，`ffi.cpp:8-130`） | +1 个函数体 |
| `src/ffi.rs` | **236** | `#[cxx::bridge]` 声明（`ffi.rs:3-166`）+ `unsafe impl Send`（234-236） | +1 行声明 |
| `src/traits.rs` | **812** | 后端无关 trait 方法（带文档） | +1 个 `fn` + 文档 |
| `src/lib.rs` | **323** | inherent 方法**由 codegen 生成**（`lib.rs:45-47` 注释：改 traits.rs 后跑 `cargo run --example codegen`） | 跑 codegen 自动改 |
| `src/occt/{solid,face,edge}.rs` | 531/92/177 | 实现 trait 方法 | +1 个 `impl` 方法 |
| `src/wasi_stub.rs` | 157 | **仅 wasm** 的 WASI 空导入桩（`wasi_stub.rs:1-30`），与能力无关 | 不用动 |

**→ 加一个新能力 = 5–6 个文件、每文件 1 段、总计 ~15–60 行。** 关键利好：**需要的 OCCT 头已经全在 `ffi.cpp` 里了**——

| 想加的能力 | 需要的 OCCT 头 | 是否已 include | 需要的 C++ 行数（估） |
|---|---|---|---|
| 水密/合法性判定 | `BRepCheck_Analyzer` | ✅ `ffi.cpp:49` | ~6（`BRepCheck_Analyzer(shape).IsValid()`） |
| 壳个数 | `TopExp_Explorer` + `TopoDS_Shell` | ✅ `ffi.cpp:16-17`；`TopoDS.hxx` 已在 13 | ~10（`MapShapes(TopAbs_SHELL)` 计数） |
| 边→面邻接 | `TopExp::MapShapes`/`TopExp_Explorer` | ✅ `ffi.cpp:16,481,843` | ~25（返回 `Vec<(u64 edge, u64 face)>`） |
| `Edge::length` | `BRepGProp::LinearProperties` | ✅ `ffi.cpp:97`（BRepGProp） | ~6 |
| 顶点枚举 | `TopExp_Explorer(TopAbs_VERTEX)` + `BRep_Tool::Pnt` | ✅ `ffi.cpp:44,16` | ~10 |
| 面级 bbox | `BRepBndLib` + `Bnd_Box` | ✅ `ffi.cpp:95-96` | ~10 |
| 真水密（按面 `BRep_Tool::IsClosed`） | `BRep_Tool` | ✅ `ffi.cpp:44` | ~15 |
| **拔模** | `BRepOffsetAPI_MakeDraft` | ❌ **未 include** | ~80（新 include + 新 API + 参数编码） |
| **变半径圆角** | 已有 `BRepFilletAPI_MakeFillet` | ✅ `ffi.cpp:80` | ~30（把 `builder_fillet` 的 `double radius` 改成 `rust::Slice<double> radii`，`mk.Add(radii[i], e)`） |

### 4.2 `source` feature 是干什么的

- `Cargo.toml:49-52`：`source = ["dep:cmake", "dep:flate2"]`，默认关闭（`default = ["png"]`，第 46 行）。
- 行为（`build.rs:88-120, 303-345`）：
  1. 先找 `OCCT_ROOT`（`build.rs:35`）；找不到缓存 → 若 `feature="source"` 则**从 `https://github.com/Open-Cascade-SAS/OCCT/archive/refs/tags/V8_0_1.tar.gz` 下载源码**（`build.rs:314-321`）；
  2. 打 crate 自带的 3 个 patch（`patches/pr1.patch`/`pr2.patch`/`pr3.patch`，`build.rs:324`）——这些是**给 OCCT 自己打补丁**（如 fillet 崩溃修复，见 `tests/solid_fillet.rs:61-64` 提到 pr3）；
  3. CMake 静态构建（`build.rs:337-345`，`BUILD_LIBRARY_TYPE=Static`，关 FreeType/FreeImage/OpenVR）。
- **不是 venv/vendored OCCT**：crate 里**没有** OCCT 源码，只有 3 个 patch 文件；源码是构建期下载的。
- 需要 C++17 编译器 + CMake（`README.md:114-115`）→ **本机（无 cmake/cl/ninja）不可用**，计划里"不得启用 `source` feature"（`2026-12-03-phase15a-occt-kernel.md:22`）是**正确**的。
- 默认路径是下载预编译 OCCT 8.0.1 tarball（`build.rs:203-213`，`README.md:60-70` 列出支持的目标：linux-gnu x86_64/aarch64、windows-msvc/gnu x86_64、darwin x86_64/aarch64、wasm32）。

### 4.3 upstream / vendor

| 项 | 值 | 证据 |
|---|---|---|
| 仓库 | `https://github.com/lzpel/cadrum` | `Cargo.toml:43` |
| 许可 | MIT（**但链接 LGPL-2.1 的 OCCT，分发需履行 LGPL**） | `Cargo.toml:42`、`README.md:1205-1211` |
| crate 内 git 信息 | sha1 `ee88dd0267038d4fce58480e103d3c10d573404f` | `.cargo_vcs_info.json` |
| 是否 vendor OCCT | ❌ 否（只有 3 个 patch；预编译二进制从 GitHub Release 下） | `patches/`、`build.rs:203-213` |
| 是否有 issue/PR 流程可提 | ✅ 有（README 有 badge、CHANGELOG、CONTRIBUTING、CODE_OF_CONDUCT、AGENTS.md） | 文件清单 |
| 本地 patch 的工程代价 | 需 `[patch.crates-io] cadrum = { path = "vendor/cadrum" }` 或 fork；`examples/codegen.rs` 需重跑以重新生成 `lib.rs` 的 inherent 方法；升级 cadrum 时要重放 patch | `lib.rs:45-47` |

### 4.4 结论

**"能通过 PR/本地 patch 加" 还是 "必须换库/自己写 FFI"？→ 能 patch，而且很便宜；不需要换库，也不需要自己写 FFI。**

- **15A 范围内**：按契约执行，**不要 patch**。`is_watertight` 用 sew 代理 + 文档化两条失真（§2.1）；`FromFeature`/`EdgeConvexity` 返 `Err`（§3.2）。理由：15A 的验收是"导出往返一致"，sew 代理足以支撑；patch 会引入 vendor/CI 复杂度，收益不匹配。
- **15C/15D 若真要水密/壳数/面-边邻接**：优先**给上游提 PR**（4 个能力加起来 <80 行，且 OCCT 头已 include，`ffi.cpp:44,49,16-17`），同步在本地用 `[patch.crates-io]` 指向 vendored copy 先跑通；**不要**写第二套 FFI（cxx bridge + 静态 OCCT 链接 + `unsafe impl Send` + wasi stub 这一整套，重写成本是周级）。
- **拔模/变半径圆角**：即使 patch 也需要新 include / 改签名，属"中等"（~30–80 行），建议放到 15C 之后单独评估；15A/15B 用 `loft(ruled=true)` 与"多边不同半径链式调用"兜住。
- **绝对不要做的事**：启用 `source`（本机无工具链，且会重编 OCCT 10–30 分钟，`build.rs:99`）；试图用 `Solid::clone()` 保住 id；试图持久化 id。

---

## 5. 给 plan 的 3 条最硬建议

### 建议 1：`shell` 的"封闭盒 → Err"只在**几何塌陷**时成立，不能当类别断言

`ffi.cpp:1409-1436`：`open_faces` 为空时走 `BRepOffsetAPI_MakeOffsetShape` + `outer/inner` 双壳合成，**不是** `MakeThickSolid`，也不会因为"没有开口"而失败。
- 封闭盒 `100×80×50` 抽 `-2` → **`Ok`**，体积 64384（`probe.log` §3b）；`-0.5` 也 Ok（`tests/solid_shell.rs:26-32` 断言 271）。
- 封闭盒 `100×80×50` 抽 `-30` → **`Err`**，文本 `Shell failed: thickness=-30 incompatible with the geometry, or self-intersecting offset (0 open face(s)): result contains no solid`（`probe.log` §3b 实测；`occt/solid.rs:218` + `ffi.cpp:151`）——原因是 **50 mm 厚的板被两面各推 30 mm 而自交**，不是"封闭"。
- 开顶盒 `-40` → **`Ok` 且体积 == 原体积 400000**（`probe.log` §3）→ 这才是契约 D4 要拦的"静默 no-op"，必须由 `apply_shell` 的体积不变量拦住（计划 T3 Step 3 已写，正确）。

**执行者要改的**：把 `T3` 的测试名/注释从"封闭盒必 Err"改成"**几何塌陷必 Err**（`-30`），封闭盒小厚度必须 Ok（`-2`）"；否则要么误判 OCCT 行为，要么在 `-2` 上写反断言。

### 建议 2：`Error` 没有 `PartialEq`/`Clone`，错误文本是**三段拼接**的，断言只能"含片段"

- `Error` 只 `derive(Debug)`（`error.rs:2`），无 `PartialEq` → `assert_eq!(err, Error::Fillet(_))` **编译不过**；只能 `matches!(err, Error::Fillet(_))`。
- 全文是 `Display` 前缀 + Rust payload + OCCT `what()` 三级拼接，例：`Fillet failed: radius=50 does not fit the local geometry on 1 edge(s): BRepFilletAPI_MakeFillet did not complete`（`error.rs:70` + `occt/solid.rs:231` + `ffi.cpp:1477`；`probe.log` §2 实测一字不差）。
- **可安全断言的片段**：变体名（`"Fillet"`/`"Shell"`/`"Sew"`/`"Chamfer"`/`"Offset"`/`"NotOne"`）——来自 `Display` 前缀，跨 OCCT 版本稳定。
- **不可安全断言**：尾部的 OCCT 原文（`"BRepFilletAPI_MakeFillet did not complete"`）——升级 OCCT/cadrum 就可能变。若要断言，必须同时锁 `cadrum = "=0.9.2"`（计划已锁，正确）并在 log 注明。
- **顺手纠错**：`Error::Tesselation` 是**单 s**（`error.rs:11`），`Display` 是 `"Tesselation failed"`（`error.rs:61`）→ 任何 `contains("Tessellation")` 的断言**必失败**。

### 建议 3：id 是 `TopoShape*` 裸地址，`Face` 没有 `Clone`，`Edge` 的 `Clone` 是深拷贝 —— 句柄设计必须围绕这三条

- **地址**（`ffi.cpp:866-876`）：跨实例/跨 `clone`/`scale`/`mirror` 一律失效；旧体释放后地址可被复用 → **绝不允许把 id 存进跨特征、跨重建的持久结构**。允许的用法只有"同一个 `Solid` 实例内、单次操作内"（契约 D7 的"id 仅在当前 solid 实例内有效"是对的）。
- **`Face` 无 `Clone`**（`occt/face.rs:15-18`；三维形状类型里只有 `Solid`/`Edge` 有 `impl Clone`，另 `Boolean`/`Mesh` 也有，但都不解决"Face 不能脱离 Solid 存活"）→ `OcctKernel` 的句柄表**只能存 `Solid`**；`Face`/`Edge` 必须每次 `iter_face()/iter_edge()` 重新借出，且**在同一个表达式/作用域内用完**（`shell`/`fillet_edges`/`sew`/`offset` 都只接 `&Face`/`&Edge`）。
- **`Edge::clone()` 是深拷贝**（`occt/edge.rs:11-15` + `ffi.cpp:1320-1323`）→ `let e2 = e.clone(); solid.fillet_edges(r, [&e2])` 会喂一个 **foreign edge** 给 OCCT，报 `Fillet failed: … BRepFilletAPI_MakeFillet did not complete`（`ffi.h:122-124` 注释"edges not belonging to solid"）。**T3 取边只能用 `solid.iter_edge().find(...)` 返回的 `&Edge`，绝不能 `.cloned()` 或 `translate` 后再用。**
- 连带：`Solid::clone()` 同样深拷贝 → 若句柄表要"取出来算再放回去"（契约 D1 的 `remove → 执行 → insert`），**不要 clone 备份**，否则体积不变但 id 全变，后续 `iter_history`/selector 全失效。

---

## 附录 A：与仓库既有实测的对齐（`docs/evidence/plan_review/probe_behaviour.log`）

| probe 条目 | 与本报告的关系 | 结论 |
|---|---|---|
| §1 fillet r=6 体积 772.566612（rel 1.3e-13）、面 6→7 | 与 `tests/solid_fillet.rs:29-42` 解析式一致 | ✅ 圆角是真圆弧（不是折面） |
| §2 r=49 Ok / r=50 Err，错误文本 | 与 `occt/solid.rs:231` + `ffi.cpp:1477` 完全一致 | ✅ 计划 T3 的 r49/r60 正负对照成立 |
| §3 开顶盒 `-40` → Ok 且体积 400000 | 证实"静默 no-op"真实存在 | ✅ 必须由 kernel 不变量拦（建议 1） |
| §3b 封闭盒 `-30` → Err `"result contains no solid"`；`-2` → Ok 64384 | 证实"封闭盒必 Err"不成立 | ✅ 建议 1 的依据 |
| §4 x=100 圆柱减去 392146.018 | 392146.018 = 400000 − π·10²·50/2 → **该圆柱嵌入了 10 mm**，不是"相切失败" | ⚠️ 真外切（x=110）的体积保持仍是 **[需实测]** |
| §5 抽壳件 STEP 往返 rel=0 / 7.8e-15，`MANIFOLD_SOLID_BREP=true`、`FACETED_BREP=false` | 证明 `write_step` 写的是真 B-rep | ✅ 计划 T6 的往返门可行 |
| §6 `inertia()` = 世界原点（corner-origin 公式 rel 2e-16；且平移到 +1000 仍对） | 与 `ffi.cpp:685-709` 一致 | ✅ 契约 D5 成立 |
| §7 DNF `[1,-2,0]/[1,2,0]/[1,0,2,0]` → 700/300/1700 | 与 `ffi.h:88-99` + `ffi.cpp:559-576` 一致 | ✅ 计划 T2 的三运算编码正确 |
| §8 `clean()` 前后面数 7→7 | — | 布尔结果已无共面可合 |

## 附录 B：文档与实现不一致清单（会误导执行者）

| # | 文档说法 | 实际 | 证据 |
|---|---|---|---|
| B1 | `iter_history` "Empty for … builders (extrude/sweep/loft/bspline/**shell/fillet/chamfer**)" | shell/fillet/chamfer/offset/clean **都填** history | `occt/solid.rs:64-66` vs `220,233,244,323,345`；`tests/solid_iter_history.rs:50-140` |
| B2 | `contains`: "Whether point lies inside (**or on**) the solid" | 只判 `TopAbs_IN`，`ON` 返回 `false` | `traits.rs:565-566` vs `ffi.cpp:711-713` |
| B3 | `Surface.axis_z`: 注释说"不是外法向"，但很多调用方会当法向用 | 正确；外法向只能 `Face::project().1` | `common/surface.rs:5-8` |
| B4 | `README.md:60` 说预编译 **OCCT 8.0.1**；计划/契约写 **8.0.0** | 8.0.1 | `build.rs:7` vs `2026-12-03-phase15a-occt-kernel.md:11` |
| B5 | `Error` 变体拼写 `Tesselation`（少一个 s） | 断言 `"Tessellation"` 必失败 | `error.rs:11,61` |
| B6 | `Shell` 文档说"fails on self-intersecting offset"，未提"空 open_faces 是合法路径" | 空 open_faces 单独分支，成功造多壳 | `traits.rs:613-632` vs `ffi.cpp:1409-1436` |
| B7 | `Face::project`/`Edge::project` 返回裸元组 | OCCT 出错时 **panic**（`assert!`），不是 `Result` | `occt/face.rs:85`、`occt/edge.rs:71` |
| B8 | `Solid::rotate/scale/mirror` 返回裸 `Solid` | 失败时 **panic**（`unwrap_or_else`） | `occt/solid.rs:493,508,517` |
| B9 | 计划写"predicate 11 个" | 实际 **12 个**（9 叶 + 3 组合） | `aether-contracts/src/lib.rs:87-118` |

## 附录 C：`[需实测]` 清单（执行者开工前必须跑掉）

| # | 待测项 | 为什么要测 | 建议测法 |
|---|---|---|---|
| C1 | 真外切布尔（圆柱轴心 x=110，r=10）体积是否精确 400000 | 决定 T2 的容差 1e-9 是否可达 | 建 100×80×50 基体 + r10 圆柱，轴心 x=110，`[1,-2,0]`，量体积 |
| C2 | `a + a`（自我并集）与 `boolean(&[a],[1,0])` 差异 | DNF 重复参数行为未定义 | 两次 build，比体积与返回个数 |
| C3 | 单 solid + 非 `[1,0]` clause（如 `[1,-1,0]`） | CellsBuilder 假定 N≥2 | 构造后 build，看是否 `Err(Boolean)` |
| C4 | `contains(point_on_surface)` | 决定"点是否算在体内"的语义 | 盒表面上取点（如 x=0 面上），看返回值 |
| C5 | `half_space` 的 `volume()/bounding_box()/mesh()` | 可能 inf/panic | 逐个调用并 catch_unwind |
| C6 | `write_step(iter::empty(), w)` | 空输入是 Err 还是写空文件 | 调用并检查返回 |
| C7 | `offset(radius, iter::empty())` 的语义 | 源码显示会走 offset=0 的 MakeOffset，结果未定义 | 盒体空 faces 偏移，比体积与面数 |
| C8 | 链式两次 `fillet_edges` 不同半径是否成功 | 决定"多边不同半径"方案可行性 | 盒体先倒 e1 r=2，再在新体上倒 e2 r=5 |
| C9 | 两次独立构造同几何的 mesh 顶点数/顺序是否逐位相同 | 决定渲染缓存/回归基线能否用顶点数 | 同参数建两个盒，`Solid::mesh` 后比 `vertices` 逐元素 |
| C10 | 多壳实体（封闭盒 `-2`）的 `sew(iter_face())` 是否真的 Err | 确认 §2.1 假阴性 | 抽壳后 sew，看是否 `Error::Sew(.."more than one shell")` |
| C11 | `Face::project` 在退化面（锥顶/球极）是否 panic | 决定 selector 要不要包 `catch_unwind` | 圆锥面 project 到顶点附近 |
| C12 | `Solid::bounding_box()` 是否含公差膨胀 | 影响 bbox 精确断言 | 单位盒 bbox 与 [0,0,0]-[1,1,1] 逐分量比 |
