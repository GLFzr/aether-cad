# deep_test · 独立深度测试证据包

独立第三方（无仓库历史记忆）对 `G:\newcad` 的全量广度测试产物。**未修改任何产品代码**；全部结论只来自产品 HTTP 接口的实测输出。

## 目录

| 路径 | 内容 |
|---|---|
| `DEEP_TEST_MATRIX.md` | **主交付物**：§0 总览、§1–§16 逐场景（模型/命令/两种构建原始数字/判定/失败模式）、§17 交叉维度（两构建差异 / 24 条静默错误 / 错误诚实度 / 文档自述 vs 实测）、§18 边界总结 |
| `DEEP_TEST_SUMMARY.md` | 1 页摘要（能做什么/不能做什么/最严重 5 个问题/边界一句话） |
| `matrix.json` | 机器可读结果：66 条 build×model 记录 + 独立期望体积/相对误差 + 鲁棒性/性能/参数扫描/分析/MCP 明细 |
| `models/` | 74 个 `.aether`：33 个场景矩阵件 + 41 个边界探针（如圆边倒角、实心回转、相切布尔、多体并、pattern 夹取） |
| `tools/` | 可复跑脚本（HTTP 驱动、模型生成器、期望值核算、各阶段 runner） |
| `raw/` | 各阶段原始 JSON（matrix_raw / robustness / perf / sweep / analysis / mcp_detail / focus / unicode） |
| `samples/` | 关键导出件样本（s01/s02b/s06occt STEP、空件 STEP、loft IGES、HLR DXF、STL、四视图 PNG） |

## 复跑

见 `DEEP_TEST_MATRIX.md` 附录 B。环境与二进制：

```
G:/newcad/target/audit-a/aether-app-analytic.exe   # [默认] 解析内核
G:/newcad/target/audit-a/aether-app-occt.exe       # [occt] OpenCASCADE
```

驱动仅使用 `--serve <port>` 的产品端点：`POST /api/evaluate`、`POST /api/export/{stp,igs,stl,dxf,hlr_svg,hlr_dxf}`、`POST /api/mcp`。

## 判读注意

- 体积类"精确"指与独立闭式解/解析积分相对误差 ≤1e-8；`S6b`、`S4`、`S16b/f/g` 使用解析积分或 40 M 采样蒙特卡洛（σ≈0.003%）。
- 表中 `[occt]` 列若显示为上一件数值，说明该行 occt 求值已报错、导出通道按"旧快照"返回——这是被测缺陷本身（见正文 §15/§17），不是记录错误。
- 本文所有"失败"均给出原始错误字符串；所有"成功"均给出至少一条独立不变量核对。
