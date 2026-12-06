# Phase 16 第一轮工作报告（多智能体执行，冻结于 2026-12-06 18:10）

> 依据：`docs/PHASE16_HANDOVER.md`（作战手册）、`docs/NEXT_ROUND_PLAN_V3.md`（46 个 WP）、
> `docs/evidence/plan_audit/register.json`（63 条开放缺陷）、`docs/evidence/plan_audit/GATE_S_SPEC.md`（验收仪器规格）。
> 本文是**当前轮次全部工作的权威总结**：完成了什么、剩什么、证据在哪、如何接手。
> 当前状态：master `5841352`，工作树干净（本文件提交后），无运行中的子代理。

---

## 0. 一句话结论

46 个 WP 中 **37 个已实现 + 独立审查 + 合入 master（80%）**，另有 **4 个分支已实现未合并**（D6/I2/I7/K8），
**5 项未完成/未开始**（K9/I8/I9/X1/X2）。Gate-S 的 **S 类 LIE 已从 48（修复前）降到 0（产品默认构建口径，v3 基线）**，
解析模式残余 9 条；"全口径清零 + 最终结算报告"需在 X1/X2 完成。

**本轮最大的价值不是"写了多少代码"，而是把"错了还说成功"从 24+ 条实测扩到系统性测量**：
Gate-S 仪器建成并返工 3 次（抓出仪器自身作弊）、发现并修复了 STEP 语法错误导致下游崩溃、第三方 STEP 静默错体、
自愈 no-op 谎等**不进入普通测试视野的 LIE**；同时把"两构建"口径纠正为三构建（产品默认 OCCT / 纯解析 / occt crate）。

---

## 1. 起点与终点

| 项 | 起点 | 现在 |
|---|---|---|
| HEAD | `0f8e5cc` | `5841352`（+317 commits） |
| 分支 | master | master + 4 个未合并 WP 分支（D6/I2/I7/K8） |
| 测试 | 默认 241 / occt 188（178 个名字基准） | 最近实测 568（产品默认=OCCT）/ 327（occt crate）/ 564（纯解析）；静态 `#[test]` 622 |
| Gate-S | 不存在 | v3 冻结（tag `gate-s/baseline-v3`），157 结果，产品默认 S-LIE=0 |
| 缺陷表 | 63 open（S16/A11/M27/R5/D4） | register.json 未改（X2 负责逐条结项）；v3 分析构建口径下 18 pass / 4 refused / 12 unknown / 21 lie（register 级最坏判定） |

测试名台账（`docs/evidence/waves/W0/test_names_{default,occt}.txt`）的 241/188 个名字在每次合并门禁中核对，**至今零丢失**。

---

## 2. 已完成的 37 个 WP（均已合入 master）

### W0 基础设施（4/4）
| WP | 交付 | 审查 |
|---|---|---|
| WP0.1 | 契约 v3（D7.7/D10/D17）+ 可执行契约测试 11 条 | rev-01 有条件可信→修 |
| WP0.2 | **Gate-S 仪器**（run/driver/model/coverage/proven_red）+ 165→180 用例 + v1/v2/v3 基线 + `gate-s/baseline-v3` tag | rev-02 抓出作弊→gate-fix 返工→rev-02b 复审可信 |
| WP0.3 | 真 AP242：bundle 实测 schema + vendor cadrum 一行 ffi 补丁，两构建写 AP242、往返 1e-16 | rev-03 可信 |
| WP0.4 | README 能力范围声明 + CAPABILITY_SCOPE 8 条解禁台账 | **缺独立 REVIEW**（Lead 自查） |

### W1/W2 信任线（13/13）
| WP | 关键结果 | 审查 |
|---|---|---|
| WP-S1 状态码诚实 | 导出空载荷→501、求值失败 422+清 stale、旧快照 404；MCP 惯例未动 | 可信 |
| WP-S2 表示诚实 | 库层 D17 五字段（degraded/reason/accuracy）、凹边 no-op→Err、截断→Err、faceted 标记 | 有条件可信→修 |
| WP-S3 凸性标签 | 166 边修前 79 错→修后 0 错；盒+孔=14 凸边口径；2 件 fixture 重采（D-011） | 有条件可信 |
| WP-S4 几何不变量 | 资格化体积带 + R40 结构证据（bbox 剥离检测）；4 轮迭代，最终 **可信** | 可信（rev-s4b 终审） |
| WP-S5 拔模 √2 | 1.5°/2° 精确（±1.4e-14°），体积闭式 rel 0 | 有条件可信 |
| WP-S6 参数校验 | 9 判据（pattern 夹取/负尺寸/thread/单位/重名/@param 界/rollback/occt 负 extent）；夹具去重几何不变 | 有条件可信→修 |
| WP-S7 空件/零间隙/退化 | 空/零体积→Err，0 字节导出消失；**校验错误不再被 OCCT 回退掩盖** | 有条件可信→修 |
| WP-S8 交付一致性 | 三通道体积一致（STL 散度/STEP 重解析 vs 报告，2e-7@1e-5 弦高）；A08 根因=PCURVE 归一化；可配置弦高 | 有条件可信 |
| WP-S9 审计/DFM 诚实 | R40 −52% 报 ERROR（几何证据，非 bbox 假阳性）；counterbore dV 自洽；工具体豁免 | 三轮审查→**可信** |
| WP-S10 反编译诚实 | lossy 真实重算、重名拒绝、确定性、MCP 接线；两后端 per-backend pin | 有条件可信→4 轮修 |
| WP-S11 多连通体 | 2 体→2 `MANIFOLD_SOLID_BREP`/2 shell；单件逐字节不变 | 可信（有条件） |
| WP-S12 STEP/IGES 元数据 | FILE_NAME/PRODUCT=part_name（两 writer）；IGES 实体写出（190/192） | 可信→修 |
| WP-S13 文档数字门禁 | docs_gate（数字块自动生成 + 7 条 §12b 勘误落正文 + CRLF 安全 + CI/Lead 门禁接入） | 有条件可信→修 |

### W3+ 内核/交付/工业化（20/20 中已合 29 个中的 20）
| WP | 关键结果 |
|---|---|
| WP-K1 选择器 | D7.7 v3（非直线→Ok(false)/零长度→Err）；两后端 14 凸边一致 |
| WP-K2 DSL 局部选择 | within_sphere/within_box/normal_parallel + AxisExtreme 极值集（A10 另一半）；契约 v3.3 |
| WP-K3 生命周期/预算 | 桥句柄真释放（回退即红）、请求预算+部分结果；默认不回归 |
| WP-K4 圆角预检 | 逐边 max-safe + 边号 + 建议半径；部分可行 degraded；产品接线缺口记 K5 |
| WP-K5 **OCCT 默认化+6 通道** | 产品默认=OCCT；六通道全通；D17 接线；契约 v3.4；**自愈 no-op 谎修复**；OCCT 进程串行化（flake 10/10） |
| WP-K6 变换 | translate/rotate/scale 两后端；契约 v3.2；AutoKernel 路由 |
| WP-K7 曲面图元 | 球/锥/环两后端；产品默认 OCCT-first 真 MANIFOLD；尖锥质心/球精度修复；契约 v3.5/3.5.1 |
| WP-K10 抽壳解析 B-Rep | BREP_WITH_VOIDS + 真实 STEP 重解析 witness；**ORIENTED_CLOSED_SHELL 缺 `*` → OCCT 读回崩溃**的 P0 修复 |
| WP-K11 N 元布尔+性能 | 48 孔 80.1→0.52s、29 步 14.1→1.35s、响应 22→0.5MB；M20 partial（disc 32 孔 6.62s 未达标，已建 FAIL 用例暴露） |
| WP-D1 质量/惯量 | mass 3.14kg rel 0、世界原点惯量 rel 3.5e-10；解析后端诚实 None |
| WP-D2 装配入口+BOM | part()/mate() + BOM（质量/材料）+ 3 件 3 solid；**单件路径拒绝装配 DSL**（防静默丢声明） |
| WP-D3 干涉窄相 | BVH 三角对 + 包含判定 + 实体最小距离；1mm/50mm 检出、0.5mm 不检出 |
| WP-D4 2D 图纸闭环 | 尺寸驱动 + DXF R2000 子集（DIMENSION/TEXT）+ HLR 孔圆/椭圆 + 剖视；第三角摆位修正 |
| WP-D5 STEP 导入+基准 | OCCT 权威读入；NIST 5 件 vs CATIA V5 参考（≤6.2e-7）；**analytic-first 静默错体 +19.8% + panic** 的修复 |
| WP-I1 TNP | PersistentId + 身份校验重绑（宁可丢失不错绑）；同基数 100% 存活、全语料 55.21% |
| WP-I3 装配树/DOF/机构 | LM 求解器、DOF 诊断、曲柄摇杆、嵌套树 world/local 修复；M16 crate 层 |
| WP-I4 ubuntu CI | WSL2 Ubuntu 实跑 262/262；平台分档 fixture（容差 1e-7 未放宽）；ci.yml 台账化 |
| WP-I5 前端交付 | 预构建 UI 内嵌进单 exe，离线可用（sha256 完整性清单 + 篡改必红） |
| WP-I6 标准件库 | 63 件参数化标准件 + 5 件装配 BOM；M25 partial 记账 |
| WP-I10 设计表 | 5 配置扫描 + 逐行错误 + 非盒 oracle（224292.0367 = 240000−π100·50） |

**证据**：每个 WP 在 `docs/evidence/waves/<WP>/` 下有 REPORT.md（五段 + fixed/resolved/not_covered）、
proven_red.json、Gate-S 用例草案与 case_change_record；**7 个已合并 WP 缺独立 REVIEW.md**（0.1/0.4/S8/S11/K2/K4/K6）。

---

## 3. 未合并分支（已实现，工作未丢）

| WP | 分支 tip | 内容 | 状态 |
|---|---|---|---|
| **WP-D6** DXF/IGES 导入 | `b632219`（5 commits，+9542 行） | 2D DXF/IGES 读取器 + `/api/import/dxf|igs` + MCP 工具；REPORT/proven-red/Gate-S 草案齐 | 实现与证据完整，待 merge master→门禁→审查→合并 |
| **WP-I2** 公差/GD&T/PMI | `974baa4`（7 commits，+7153 行） | 公差参与 DFM/最坏间隙；AP242 PMI；图纸公差文本；检验表 | 实现与证据完整，待同上流程 |
| **WP-I7** 钣金 | `b3042da`（4 commits，+2330 行） | 真折弯 B-Rep（圆柱面）+ K 因子展开 + 下厂 DXF（BEND LINE/DIMENSION） | 实现与证据基本完整（失败于中断前最后一轮验证） |
| **WP-K8** NURBS 控制网 | `9331d0b`（2 commits，+2306 行） | 控制网→Geom_BSplineSurface、契约 v3.6；**缺 REPORT/审查** | 实现与契约在，证据待补 |

> 恢复工作第一步：对以上 4 个分支各自 `git merge master` → 跑门禁 → 派无记忆审查 → 合并。

---

## 4. 未完成/未开始（5 项）

| WP | 状态 | 说明 |
|---|---|---|
| **WP-K9** 全局容差体系 | 未开始（无提交） | 每实体/边容差、传播、缝合/修复 |
| **WP-I8** 齿轮/螺纹/螺旋 | 未开始（无提交） | 渐开线齿轮/螺旋牙型真几何 |
| **WP-I9** B-Rep 网格 FEA | 从未派单 | 若判定不可行，需出"带证据的不可行结论 + 替代方案"（HANDOVER 允许） |
| **WP-X1** Gate-S 全量结算 | 未开始 | `--full` 两真实构建（analytic + default OCCT）→ `report_final.json`；必须扩产品默认构建的用例覆盖 |
| **WP-X2** 能力声明重写 | 未开始 | README + CAPABILITY_SCOPE 8 条台账逐条状态 + `docs/PHASE16_REPORT.md`（三数 + 两组 lie） |

另有收尾缺口：7 个已合并 WP 补独立 REVIEW；`docs/PHASE16_REPORT.md` 未写。

---

## 5. 质量数据（可复核）

### 5.1 Gate-S 三代基线
| 基线 | 时点 | 结果 | S 类 LIE | 口径 |
|---|---|---|---|---|
| v1（修复前，0f8e5cc 冻结二进制） | 00:30 | 138 结果：pass 49 / refused 4 / lie **81** / unknown 11 | 48 | 旧"default/occt"两构建（default 实为解析） |
| v2（W1 基线） | 02:01 | 141：pass 67 / refused 2 / lie 60 / unknown 12 | 30 | 同上；M 类 refused 单列不计 resolved |
| **v3（三分构建）** | 12:24 | 157：**pass 114 / refused 8 / lie 25 / unknown 10** | **9（全在解析构建）；产品默认=0，occt=0** | tag `gate-s/baseline-v3`；fixed 0.726 / strict 0.535 / resolved 0.777 |

- 详细：`docs/evidence/gate_s/{report_baseline,report_baseline_v2,report_baseline_v3}.json`、`FREEZE_v3.md`、`case_change_records/0001..0010`。
- **v3 之后又合并了 12+ 个 WP**（S4 终版、K10、D4、K11、K5 follow-up、I1、I3、I6、K7 终版、D5 等），当前 master **未重测** → X1 必做。

### 5.2 v3 的 register 级分布（analytic 构建，62/63 条被覆盖）
- pass 18 · refused 4 · unknown 12 · **lie 21**（register 级最坏判定；同一 register 跨用例/构建取最坏）。
- **产品默认构建只覆盖 7 个 register** —— build 重映射把 123 条 case 放到了 analytic，这是 X1 必须修的覆盖缺口。
- 9 条解析 S-LIE 映射：S2（B-C-fillet / C-LEAD-1 / S16-truncate）、S4（S01-r20 / fillet_too_big）、S7（huge_dim / comments_only）、S11（unused_solid_dropped / two-let）（这是**已知残余**，不得声称清零）。

### 5.3 门禁体系（三分构建，`tools/lead_gate/gates.sh`）
1) **default(occt)**：`cargo test --workspace`（产品默认）→ 对照 W0 occt 台账 188 名零丢失；
2) **analytic**：`cargo test --workspace --no-default-features`（独立 `target/analytic`）→ 对照 241 名零丢失；
3) **occt crate 套件**：`-p aether-app -p aether-kernel -p aether-kernel-occt --features occt`。
全部 `RUST_TEST_THREADS=1`（OCCT 并发 flake 0xc0000005 的处置）。

---

## 6. 本轮抓出并修复的"真 LIE"（最有价值清单）

1. 导出空载荷 200+0B（S1）；
2. 求值失败仍 200 + 旧快照可导出（S1）；
3. R40 非法圆角 −52.2% 静默成功、R20 −88%（S4）；
4. 空实体/零间隙求交导出 1,801 B "合法" STEP（S7）；
5. 假特征静默 no-op（S2）；
6. 多体只导最后一个（S11）；
7. **`ORIENTED_CLOSED_SHELL` 缺派生属性 `*` → 本项目自己的 OCCT 导入器读回 `STATUS_ACCESS_VIOLATION`**（K10，P0）；
8. **analytic-first 读第三方 STEP 静默错体 +19.8% 且会 panic**（D5）；
9. **自愈循环报 "Applied 1 patch" 但几何没变**（K5 H1）；
10. 非 occt 构建第三方 STEP 导入静默错体（D5 C1，已修为显式拒绝）；
11. 凸性标签在布尔后 6/12 错（S3）、拔模角系统差 √2（S5）、模式夹取/负尺寸/thread 静默降级（S6）；
12. 反编译重建 +48.96% 无 lossy 标记（S10）。

**Gate-S 仪器自身的作弊**（冻结后删 3 条 LIE 用例、status 断言不解析 `4xx|5xx`、M 类 refused 计入 resolved）
被独立审查抓出并返工（v3 重冻结）——这是审查机制存在的直接证据。

---

## 7. 已知深度缺口（必须写进 X2 报告，不得隐藏）

1. **解析模式 9 条 S-LIE**（product 默认 0，但库模式仍诚实记为 lie）。
2. **R02/R03 预算端到端未接线**（K3 库层完成；evaluator/server 未调用，register 不可关闭）。
3. **M16 产品接线缺失**（I3 crate 层完成；MCP/app 仍走旧写死 kinematics → I3b 待开）。
4. **M17 OCCT-owned 句柄六通道仍 501**（契约 D9/D10 单向桥事实，v3.4 附录已写明）。
5. **M20 partial**：disc 32 孔 6.62s>2s；48 孔 circular 因 S07 校验不可表达（已建 FAIL 用例暴露）。
6. **M25 partial**：轴承包络/无焊缝分析。
7. **K4 max-safe 估算器是 bbox 代理**（非真滚动球证明，保守方向可接受，已披露）。
8. **S09 部分产品接线**（warning 通道由 K5 接入，但 register 仍 open）。
9. **7 个已合并 WP 缺独立 REVIEW.md**（0.1/0.4/S8/S11/K2/K4/K6）。
10. 平台在 24h 内发生 **4 次全局中断**，导致 6+ 个代理反复重启；工作未丢失（小步提交策略），但进度受影响。

---

## 8. 下一步接手步骤（按序）

1. **合并 4 个在途分支**：D6/I2/I7/K8 各自 `git merge master` → 门禁（`bash tools/lead_gate/gates.sh <wave>`）→ 派审查 → 合并；K8 补 REPORT/proven-red。
2. **补 7 个 REVIEW.md**（可用原审查代理上下文或新派）。
3. **派 K9、I8、I9**（I9 若不可行 → 带证据不可行结论 + 替代方案写进报告）。
4. **X1**：在无并发代理时 `python tools/gate_s/run.py --full`（三分构建）→ `report_final.json`；同时修"产品默认构建覆盖仅 7 register"的缺口。
5. **X2**：重写 README/CAPABILITY_SCOPE（8 条解禁台账逐条状态）+ `docs/PHASE16_REPORT.md`（fixed/resolved/not_covered 三数、两组 lie、测试数、缺口清单）。
6. **最终验收**（HANDOVER §6.3 六条）逐项签字；任何"不可行"必须以证据结论 + 替代方案入册。

---

## 9. 环境手册（避免重复踩坑）

- **三分构建**：默认=OCCT（`cargo build -p aether-app`）、解析=`--no-default-features`（独立 `target/analytic`）、occt crate=`--features occt`。
- **Gate-S 必须先重建二进制**（`target/debug` 与 `target/analytic/debug`），否则测旧二进制（本轮踩过）。
- 并发：`cargo -j 1`；测试 `RUST_TEST_THREADS=1`；同机并发构建 ≤3。
- worktree 私有 `CARGO_TARGET_DIR`；构建加速：`robocopy target/debug → <wt>/debug`（38s，省 8-10 分钟）。
- 磁盘：worktree target 每个 ~10-20GB，合并后立即删；本轮清理三次（最低剩 68GB，现 362GB）。
- 中断恢复：每完成一个判据就 commit；重启代理用"从断点继续 + 具体文件路径"的短提示词。
- 文档数字：`docs/evidence/docs_gate/test_counts.json` 是唯一数据源，每波门禁后由 Lead 更新并 `gen.py` 重新生成。

---

## 10. §6.3 验收判据当前状态

| # | 判据 | 状态 |
|---|---|---|
| 1 | 46 WP 均有 REPORT + REVIEW 且审查可信 | **37/46 已合并**（其中 30 有 REVIEW，7 缺）；4 个分支有实现未合；5 项未做 |
| 2 | 档 1 判据全绿 + `lie_count==0` | 产品默认构建 S-LIE=**0**（v3）；档 1 全量最终重测待 X1；解析模式 9 条如实披露 |
| 3 | 档 2/档 3 全部执行或不可行结论 | 档 2：I1/I3/I4/I5/I6/I10 已合，I2 未合；档 3：K7/K8 部分（K8 未合），K9/I8/I9 未做 |
| 4 | CAPABILITY_SCOPE 台账每条有状态 | 8 条解禁行已建（WP0.4），逐条状态更新待 X2 |
| 5 | report_final 与报告一致 | **未做**（X1/X2） |
| 6 | 默认+occt 测试全绿且 178/241/188 名不丢 | **是**（每次合并门禁核对，零丢失） |

---

*本报告由 Phase 16 Lead 在 `5841352` 上生成。所有数字均可在 `docs/evidence/` 下复核；未复核项已明确标注。*
