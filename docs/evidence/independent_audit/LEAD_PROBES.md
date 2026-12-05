# Lead 独立探针证据（用于能力边界评估）

> 目的：在做最终评估前，由 Lead **亲自**端到端测几条决定性事实，避免只依赖两个无记忆子代理的报告。
> 全部走**产品真实入口**（`aether-app --serve` 的 HTTP API），不碰私有内核调用。
> 脚本：同目录 `probe.py`（单模型双构建对照）、`matrix.py`（STEP 字节/面片判定）、`matrix2.py`（含体积）。
> 环境：Windows · Rust 1.99.0 · `CARGO_TARGET_DIR=G:/newcad/target/t11-final` · `master @ 59d44fa`。

---

## 1. 最关键的一条：同一个模型，两种构建，交付物完全不同

模型（`docs/challenge_exam/models/probe_fillet.aether`）：

```aether
let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> fillet(target = edges(convex), radius = 6.0mm);
```

结果（`/api/evaluate` → `/api/export/...`）：

| 端点 | 默认构建（`cargo run -p aether-app`） | `--features occt` |
|---|---|---|
| `POST /api/export/stp` | 200，**229,297 B**，`FACETED_BREP` = **真** | 200，**63,991 B**，`MANIFOLD_SOLID_BREP` = **真** |
| `POST /api/export/igs` | **200 但 0 字节**（静默空载荷） | **501** + 明确原因（"IGES export requires the analytic B-Rep; the OCCT-mode workspace kernel…"） |
| `POST /api/export/hlr_svg` | 200，86,040 B | **501** + 明确原因 |

**含义**：默认构建对"带圆角的零件"导出的是**三角面片体**，不是解析 B-Rep；下游 CAD 拿到的是面片。
要拿到真 B-Rep 圆角，必须用 `--features occt`，代价是 IGES 与 HLR 图纸通道被**显式禁用**。
两套能力**不重叠**，目前没有一个构建能同时给出「真 B-Rep 圆角 + IGES/HLR」。

**附带发现（默认构建）**：`/api/export/igs` 返回 **HTTP 200 + 空 body** —— 这是**静默失败**，
调用方不看字节数会以为导出成功。`--features occt` 的 501 反而是更诚实的行为。

---

## 2. 按特征逐个测：默认构建在哪一步丢掉 B-Rep

`/api/evaluate` 拿最后一个 snapshot 的 `volume_after_mm3` / `surface_area_mm2`，再 `/api/export/stp` 判面片类型。
（`healing_warning` 全部为 false；体积/面积单位 mm³ / mm²。）

| 模型 | 默认 体积 | 默认 面积 | 默认 B-Rep | occt 体积 | occt 面积 | occt B-Rep | 体积差 |
|---|---|---|---|---|---|---|---|
| `box |> fillet(edges(convex), r6)` | 390,953.735 | 31,418.69 | **FACETED** | 393,181.662 | 31,590.02 | **MANIFOLD** | **−2,227.93（−0.567%）** |
| `box |> chamfer(edges(convex), 2)` | 398,208.000 | 32,916.33 | MANIFOLD | 398,202.667 | 32,910.10 | MANIFOLD | −5.33（−0.0013%） |
| `box |> shell(open=+Z, t=3)` | 73,068.000 | 49,792.00 | MANIFOLD | 73,068.000 | 49,792.00 | MANIFOLD | **0（完全一致）** |
| `cylinder D100×40 |> fillet(edges(convex), r3)` | 312,672.928 | 28,170.91 | **FACETED** | 312,672.928 | 28,170.91 | **FACETED** | **0（字节也完全相同 → 回退）** |
| `extrude(draft=1.5°)` | 314,696.579 | 30,019.5 | MANIFOLD | 314,696.579 | 30,019.5 | MANIFOLD | 0（draft 按设计只走解析） |
| `box + 通孔 + fillet(edges(convex), r3)` | 376,082.965 | 36,094.29 | **FACETED** | 375,332.274 | 35,484.18 | **MANIFOLD** | −750.69（−0.20%） |
| `box + shell + fillet(r1)` | 72,762.957 | 49,307.09 | **FACETED** | 72,799.416 | 49,252.35 | **MANIFOLD** | +36.46 |
| `cylinder + 通孔（无 fillet）` | 54,286.721 | 9,925.62 | MANIFOLD | 54,286.721 | 9,925.62 | MANIFOLD | 0 |

**读法（三条结论）**：

1. **圆角是唯一一个"默认构建必然降级"的特征**：只要模型里有 fillet，默认构建的 STEP 就是面片体；
   而且体积不是差一点点——12 条棱一次圆角，差 **2,228 mm³ / 0.57%**（对重量估算/配平不可接受）。
2. **`--features occt` 确实把圆角变成真 B-Rep**，包括**带通孔**的件（`hole_then_fillet` → MANIFOLD）——
   这说明 Phase 15A 收尾修的"缝边语义"（勘误 #7）**真的生效了**。
3. **但圆柱边缘的圆角仍然回退**：`cylinder |> fillet` 在两种构建下体积、面积、STEP 字节**完全相同**且都是 FACETED，
   即 OCCT 路径失败后回退到解析后端（有 fallback 记录，不是静默）。这是当前最清晰的一条剩余边界。
4. `chamfer` / `shell` / 无圆角件在两个构建下都保持解析 B-Rep；`shell` 体积完全一致。

---

## 3. 结构性事实：`--features occt` 对 82 件装配（世界 2）零影响

```bash
# 默认构建已产出 exports/t11c_chassis（33 件零件 STEP）
cargo run -j 1 -q -p aether-app --features occt -- --build-chassis exports/occtchk
# 逐字节比对
identical=33  different=0
```

原因（代码事实，不是推断）：三个装配构建器 `chassis.rs` / `turbofan_engine.rs` / `porsche911.rs`
直接调用 kernel 的**自由函数**并返回 `BRepSolid`，**不经过 `GeometryKernelTrait`**；
`AutoKernel` 在 `crates/aether-app/src` 里只出现在 `server.rs`（世界 1 的 HTTP 路径）。

**含义**：`cargo run -- --build-chassis|turbofan|porsche911` 这条最"像产品"的 CLI 路径
**完全享受不到 Phase 15A 的任何改进**；它仍然是原来那套解析内核 + 面片降级。

---

## 4. 另外两条旁证

| 项 | 实测 |
|---|---|
| MCP 工具面 | `tools/list` = **24 个工具**（建模/选择器/剖面/连续性/曲率/DFM/FEA/SDF 拓扑优化/装配运动/标准件/decompile/制造包/动画/git 快照/自愈） |
| 默认构建 82 件的 FACETED 分布 | 7/82：`15_Steering_Rack_Housing`、`33_M12_Suspension_Bolt`、`02_Fan_Hub_Disk_Slotted`、`13_Combustor_Liner_Perforated`、`26_M16_Hex_Bolt_Threaded`、`15_Aero_Side_Mirror`、**`21_Brake_Caliper_6Piston`**（这件正是带 fillet 的） |

---

## 5. 复现命令

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target/t11-final
python docs/evidence/independent_audit/probe.py     # 单模型双构建（STEP/IGS/HLR）
python docs/evidence/independent_audit/matrix2.py   # 8 个模型 × 2 构建（体积/面积/面片）
cargo run -j 1 -q -p aether-app --features occt -- --build-chassis exports/occtchk
```
