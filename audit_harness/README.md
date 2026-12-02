# 审计探针（auditor-written，非项目代码）

这些文件是**独立审计员**写的探针，不是 AETHER-CAD 的产品测试。它们只调用 crate 的
`pub` API，按外部集成者的方式使用内核 / DSL / STEP / 装配 API，把结果以
`AUDIT_PROBE {json}` 单行输出，便于脚本汇总。

## 如何复现

```bash
cd G:/newcad/.worktrees/audit
export PATH="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\.worktrees\audit\tmp' TEMP='G:\newcad\.worktrees\audit\tmp'
export RUST_MIN_STACK=33554432
# 本机 commit charge 只有 ~1.3 GB，默认 dev profile 的 debug info 会让 rustc/link 失败，
# 因此审计时关闭 debug info（这是环境限制，不是代码缺陷；项目自己的 CI 用默认 profile）：
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0

cp audit_harness/audit_probe*.rs crates/aether-app/tests/
cargo test -j 1 -p aether-app --test audit_probe  --no-run
cargo test -j 1 -p aether-app --test audit_probe2 --no-run
# ... probe3..9
./target/debug/deps/audit_probe-*.exe  --nocapture --test-threads=1 | tee tmp/probe_out.log
./target/debug/deps/audit_probe2-*.exe --nocapture --test-threads=1 | tee tmp/probe2_out.log
# ... 其余同理
```

`analyze_step.py` 用来统计 `--build-*` 导出的 82 个 STEP 零件的实体类型
（MANIFOLD_SOLID_BREP / FACETED_BREP / 解析曲面 / PCURVE / POLY_LOOP）：

```bash
./target/debug/aether-app.exe --build-chassis  tmp/exports/chassis
./target/debug/aether-app.exe --build-turbofan tmp/exports/turbofan
./target/debug/aether-app.exe --build-porsche911 tmp/exports/porsche911
python audit_harness/analyze_step.py
```

## 探针清单

| 文件 | 覆盖 |
|---|---|
| `audit_probe.rs`  (A1–A19) | 体积精度、容差随尺度、垂直/水平孔、相贯圆柱、圆角/倒角、抽壳 + STEP、STEP 往返、确定性、相切布尔、零壁厚、自交轮廓、旋转/扫掠/放样、镜像 |
| `audit_probe2.rs` (B1–B10) | 布尔规模曲线、同轴环、水平孔 STEP、三视图 DXF/SVG、消隐、DSL 求值与语法边界、DSL `export_stp`、MCP 24 工具、MCP 制造包、IGES |
| `audit_probe3.rs` (C1–C10) | 圆角/倒角/抽壳的导出完整性、多特征叠加导出、平移导出、PMI、DSL 参数重建与增量缓存、非法实体导出、NURBS 可达性 |
| `audit_probe4.rs` (D1–D7) | 矩形型腔隔离、世界位姿导出、不相交并集、斜置刀具、曲面边圆角、DSL 圆周阵列、缺省图元 |
| `audit_probe5.rs` (E1–E5) | 位姿导出的 CARTESIAN_POINT 级证明、型腔是否穿过孔、锪孔、螺纹可达性 |
| `audit_probe6.rs` (F1–F3) | 几何是否错 vs 只是体积数字错（网格体积 vs 解析体积） |
| `audit_probe7.rs` (G1) | 被型腔裁剪的圆柱面：进程内 vs STEP 重解析后的 loop 结构 |
| `audit_probe8.rs` (H1–H6) | 干涉检测、旋转件误报、3 件配合链、冲突配合、200 件规模、曲柄滑块 |
| `audit_probe9.rs` (I1) | 干涉检测隔离矩阵（1 mm 平板重叠 / 50 mm 深重叠 / 角部重叠 / 间隙） |
| `audit_probe10.rs` (J1) | DSL `|> shell(...)` → 求值 → STEP 导出 → 重解析（抽壳导出缺陷的用户可达性） |

## 注意

这些探针里有几个"预期值"是我（审计员）手算的，算错过的两处已在审计报告中更正并说明：
* 锪孔（E4）最初按"两个圆柱体积相加"算，重复计算了重叠部分，更正后内核结果精确；
* 抽壳（A10）最初把"底板+四壁"算成 35200 mm³，更正后 49792 mm³ 与内核一致。
报告里只采用更正后的数字。
