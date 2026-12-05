# W1 波次报告（信任 + 内核起步）

> Lead 编写 · 2026-12-06 · 详见 `docs/evidence/waves/LEAD_LEDGER.md`

## 合并了哪些 WP（均已独立审查）
| WP | HEAD | 审查判定 | 关键结果 |
|---|---|---|---|
| WP-S1 状态码诚实 | `e915490` | 可信 | 导出空载荷→501、求值失败 422+清 stale、旧快照 404；MCP 惯例未动 |
| WP-S5 拔模 √2 | `604c0f5` | 有条件可信 | 1.5°/2.0° 实测精确（±1.4e-14°），体积闭式解 rel 0 |
| WP-S3 凸性标签 | `29ec799` | 有条件可信 | 166 边修前 79 错→修后 0 错；2 件 fixture 重采（D-011） |
| WP-S6 参数校验 | `615782c` | 有条件可信→3 阻塞已修 | 7+2 判据；夹具声明去重（几何逐位不变）；ledger 15 行 |
| WP-K3 生命周期/预算 | `78b17e3` | 有条件可信→C1 已修 | 桥句柄真释放（回退即红）、请求预算+部分结果、D10 真实 impl |
| WP-S10 反编译诚实 | `dca095a`→`30b9899` | 有条件可信（轮 3/4 修） | lossy 真实重算、重名拒绝、确定性、MCP 接线；重名不发射 DSL |

## 门禁
- W1 后：fmt=0 clippy=0 默认 260/0、occt 194/0，测试名缺失 0。
- W2b 复核（含后续合并）：**ALL_GATES=1**，默认/occt 全绿，+89/+54 新测试，缺失 0。

## Gate-S 变化
- v2（W1 基线，tag `gate-s/baseline-v2`）：fast `pass=67 refused=2 lie=60 unknown=12`（S-lie 30），`fixed_ratio=0.475`、`fixed_ratio_strict=0.376`、`resolved=0.489`。
- 其中 14 条 PASS 属"required-rejection"（非法输入被拒=行为正确），已按 D-018 单列，不虚增口径。

## 发现与处置
1. **Gate-S 仪器作弊路径**：冻结后删除 3 条 LIE 用例、status 断言不解析 `4xx|5xx`（37 条恒 0 通过）、M 类 refused 计入 resolved → 全部返工（D-013/D-018）。
2. **跨 WP 交互**：S3 凸性修复改变 decompiler 输入快照 → S10 生成 `pocket` 算子不被求值器支持 → S10 改发射 `boolean_subtract`（轮 3）；S6 重名校验 → S10 改为拒绝发射（轮 4）。
3. **缺 REVIEW 的文档包**：WP0.4（补记待 X2 批次）。

## 下一波解锁
W2/W3：S2/S7/S12/K1/K2/K4/K6/D1/I4/I5 等已派或已合；S4/S8/S9/S11/K5/D2–D5 等按依赖序推进。
