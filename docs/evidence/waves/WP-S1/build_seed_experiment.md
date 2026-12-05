# 构建播种实验（robocopy target/debug → 私有 target）结论

WP-S1 要求验证：把主树 `G:/newcad/target/debug` 的产物播种到私有 `CARGO_TARGET_DIR`
能否免掉依赖重编。

## 实测（本机，2026-12-05/06）

```bash
mkdir -p /g/newcad/target/wt/WP-S1
MSYS2_ARG_CONV_EXCL='*' robocopy 'G:\newcad\target\debug' 'G:\newcad\target\wt\WP-S1\debug' \
  /E /MT:16 /NFL /NDL /NJH /NJS /NP
# robocopy_exit=1（0–7 = 成功） elapsed_sec=36

cd /g/newcad/.worktrees/WP-S1
CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S1 cargo test -j 1 -p aether-app --no-run
# cargo_exit=0 elapsed_sec=145
# compiling_lines=9
```

9 条 `Compiling` 全部是 workspace 内 crate（绝对路径都指向
`G:\newcad\.worktrees\WP-S1\crates\...`）：

```
aether-contracts, aether-math, aether-kernel, aether-render, aether-assembly,
aether-decompiler, aether-lang, aether-mcp, aether-app
```

第三方依赖全部复用：`Compiling nalgebra` = 0 次、`Compiling serde` = 0 次。

## 结论

1. **播种有效，但不是"全量复用"**：robocopy 36 s 省掉的是第三方依赖图（nalgebra / serde /
   parry / rayon 等，重量级）的重编；workspace 内的 9 个 crate **仍然全部重编**，因为 cargo
   的 fingerprint 里带包/源文件绝对路径，主树 `G:/newcad/crates/...` 与 worktree
   `G:/newcad/.worktrees/WP-S1/crates/...` 不同 → 全部失效。
2. `cargo test -p aether-app --no-run`（含 11 个集成测试目标）在播种后 145 s 完成；
   后续增量（只改 aether-app + 一个测试文件）12 s 完成。
3. 因此**保留播种**（删除它只会更慢），后续 30+ 包建议：
   - 每个 worktree 首次构建仍需重编 9 个 workspace crate（约 2–3 分钟量级），但不必重编第三方依赖；
   - 若同机并行多个 WP，注意 I/O 与 cargo 锁竞争（本机规则：同机最多 2 个 cargo 构建）；
   - 想进一步省，只能让多个 WP 共用同一个工作树/target（串行换分支），但那不满足 worktree 隔离。
