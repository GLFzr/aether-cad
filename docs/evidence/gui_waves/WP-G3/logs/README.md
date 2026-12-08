# WP-G3 · 门禁与证据日志

复跑环境（Windows / MSYS bash）：

```bash
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"
cd /g/newcad
```

## 日志文件

| 文件 | 命令 | 结果（2026-12-08 23:43） |
|---|---|---|
| `tsc.log` | `node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit` | 全仓 4 条错误（均在 WP-G4 的 `TimelineDrawer.test.tsx`）；文件末尾 "WP-G3 paths only" 一节为 `(none)` |
| `vitest-wp-g3.log` | `node "$PNPM" --dir apps/workbench-ui exec vitest run src/features/viewport --reporter=verbose` | **15 files / 101 tests passed，exit 0** |
| `vitest-full.log` | `node "$PNPM" --dir apps/workbench-ui exec vitest run` | 51 passed / 2 failed files；421 passed / 428 tests。失败在 `src/styles/token-contract.test.ts`（G0）与 `src/commands/registry.test.ts`（G2），**均非 WP-G3 写域** |
| `inventory.txt` | `find … \| wc -l` | WP-G3 写域文件清单与行数 |

> 其它 WP 正在并行修改共享文件（`design/tokens.ts`、`components/primitives/**`、`styles/tokens.css`、`commands/**`）。上表是本 WP 交付时刻的快照；最终全绿以 Lead W4 合并后复跑为准。
