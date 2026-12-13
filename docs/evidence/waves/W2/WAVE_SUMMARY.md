# Wave 2 波次报告（WP-18.2 / WP-20.2）

> 基线 `master @ de24702` → 收口 `master @ 3678fdf`。两路并发、跨 crate 零交集（`aether-contracts`+`kernel`+`mcp`+`app` vs 纯 `aether-lang`）。

## 1. 交付与双闭环

| WP | 合并 commit | 独立审查 | 核销 | 判据实测 |
|---|---|---|---|---|
| WP-18.2 | `3678fdf` | 可信 `bc8254a` | `a1bca3f` + 门禁修复 `81809b1` | kernel 216 / app 218 / mcp 78 / occt-lib 15，全 0 failed |
| WP-20.2 | `89586a9` | 可信 `15810c0` | `834feaa` | `aether-lang` **92 passed** |

## 2. 本波真正改变了什么（不是"测试绿"，是能力与说法的变更）

1. **M17 七通道从"声称割裂"变成"真几何"**：OCCT 拥有的句柄在 `drawing_svg`(130124 B) / `hlr_svg`(120793 B) / `igs`(52974 B) / `measure --faces`(50.0 exact) 上**全部 exit 0**；IGES 记录 `126/128/144` 各 26 条，换 `60×40×20 R3` 四边件后变 `10/10/10`（数字随模型变，排除硬编码）。
2. **契约只增不改**：`aether-contracts` 累计 `+266 / −0`，6 个新方法全部带默认 `Err` 实现，既有签名零变更、既有调用方零改动。
3. **两个"假承诺"被改正**：
   - 公开契约文档原写 drafting 体积误差 "up to 1.2 %"，实测 12×R1 **1.20 %** / 12×R2 **8.74 %** → 现点名 `OPEN-TESS-01`、公布两点实测、声明 `backend_volume_mm3` 才是权威、20 % 是**临时失效护栏不是精度承诺**；
   - 面-面测距不再对曲面裁剪说 `exact`：平面 + 直线裁剪 → `exact=true, bound=0`；带圆弧裁剪 → `exact=false, bound=0.05 mm`（analytic 与 OCCT 两条路径均验）。
4. **`100×80` 谎言的真身被定位**：不是"草图空轮廓回退矩形"，而是 `extrude`/`revolve`/`sweep` 缺 `section` 实参时取默认 `width=100/depth=80`（基线实测 `80000.0 mm³`）。已改为显式 `Err`，并审计 130 文件 / 392 处调用、0 处依赖被删默认值。
5. **环域精度**：圆 + 同心孔挤出 `50265.482457436607` vs 解析 `50265.482457436694`（`rel 1.7e-15`）；审查装回弦化后实测 `rel 8.159e-4`，证明 `1e-9` 判据**有 6 个数量级判别力**。

## 3. 权威门禁

| 门禁 | 结果 |
|---|---|
| `tools/lead_gate/gates.sh W2`（三构建硬门） | **ALL_GATES=1**；default **1014** / analytic **794** / occt 套件 **601**，全 0 failed |
| 测试名零丢失（Lead 亲自 `comm`） | `MISSING_OCCT=0` / `MISSING_ANALYTIC_178=0` / `MISSING_OCCT_CRATE_63=0` |
| `tools/fsec_gate.sh --full` | **PASS**：`audit --strict` exit 0（P0=0）、fmt CLEAN、clippy CLEAN、**1014 passed / 0 failed** |
| `tools/docs_gate/{update,gen,check}` | PASS；台账 **977 → 1014**，occt `586→601`、analytic `763→794` |
| Gate-S（读数，非本波判据） | fast：cases 141→**255**、pass 67→**192**、lie 60→**26**、S 类 30→**4**、unknown 12→16 |

## 4. 门禁红过两次，都是真问题

1. **`TEST_ANALYTIC=101`（真回归）**：被授权的 `face_pair_measurement_is_refused_instead_of_approximated` 在 `--no-default-features` 下假设了 OCCT 精确 B-Rep。已按构建拆两分支：有 occt → 量出 `10.0`(1e-12) + `exact:true`；无 occt → **显式点名拒绝且 `distance_mm` 字段完全不存在**（`grep -c = 0`，非 null 非 0.0）。空工作区与非法面 id 两段**两构建都未 gate**，防止"用一构建的失败换另一构建的绿"。
2. **`GATE_S_EXIT=1`（非回归）**：lie 60→26、S 类 30→4、cases 141→255，仪器在改善。其"归零"是 **WP-18.5（Wave 7）** 的判据，W2 只做读数与基线对照。

## 5. 剩余风险与路由

- **`OPEN-TESS-01`（新立缺陷）**：`exact_tessellator` 对被裁剪球面（三圆角交汇 corner blend）三角化失真，12×R1 **1.2005 %**、12×R2 **8.7408 %**（单边 R2 为 0）。已立绊线用例（断言缺陷**存在**，修复日必然变红，强制把 20 % 护栏收回 `1e-6`）+ 两体积均公开。**待单开工作包修 tessellator。**
- **Gate-S 两条过时用例**：`WP-K5-M17-occt-owned-iges-refusal`、`WP-K5-M17-occt-owned-section-refusal` 断言"M17 必拒"，已被 WP-18.2 合法解除 → **路由 WP-18.5**（`tools/gate_s/**` 是其写域）。
- **`tools.rs` 的字符串启发式**：以 `contains("not implemented")` 决定是否前置 exact-B-Rep 语境；内核措辞变化时会漂移。非阻塞，已记入审查。
- **UI 未接线**：`context.faces.minDistance` 仍 `pending`（内核已有 `face_a/face_b`）→ 路由 WP-20.4 / WP-23.3。
- **斜交/圆弧的 `exact` 语义**：已收紧为"平面 + 直线裁剪"，其余一律 `exact=false` + 0.05 mm 上界。

## 6. 下一波

Wave 3：`WP-18.3`（TNP `PersistentId` 进 Trait + OCCT 空腔修复 + Decompiler `aag.rs` 真面积/二面角）、`WP-20.3`（双向 AST 重写器 v2 + DSL v2）、`WP-21.1`（HLR 原生弧/样条 + 阶梯剖/局部放大）。三路在 `aether-kernel`（模块级）/`aether-lang`（文件级）互斥。
