# WP-S6 证据 harness（可复跑）

这两个文件是 WP-S6 用于证明“夹具改动/生成器重生成 **几何零变化**”的临时 harness 源码（在原
WP 执行时运行后删除，审查指出证据应可复跑，故此处提交存档）。它们**不是**默认测试套件的一部分，
按下面的 recipe 复制进 `crates/aether-lang/tests/`、跑完再删除。

两个 harness 的比较方法（与原执行时一致）：

- 每个 snapshot 比较：`volume_before/after/delta`、`surface_area`、`center_of_mass`、`bbox_min/max`
  的 **f64 位模式（bit pattern）**、`is_watertight`、`faces/edges` 数量、主/ghost 网格的
  positions/normals/dist_to_intersection 位模式、indices、triangle_face_ids、edge_polylines；
  以及 `feature_name`/`op_kind`/`healing_warning`。**排除** wall-clock 字段 `execution_time_ms`。
- 旧文本在内存中做“与旧求值器等价”的处理：删除逐字相同的重复 `param` 声明（last-wins 等价）；
  声明修复 harness 另外关闭新 `@param` 边界校验（旧文本在新校验下必然 Err，无法直接求值）。

## 1. `fixture_geometry_proof.rs` — 批次 3 声明对齐（4 个夹具）

旧文件 = 基线 commit `0f8e5cc`。

```bash
OLD=G:/newcad/target/tmp/wp-s6-harness-old-decl && mkdir -p "$OLD"
for f in docs/challenge_exam/models/gbx45_shaft.aether \
         docs/evidence/independent_audit/models/htc180_asm_inj2.aether \
         docs/evidence/independent_audit/models/htc180_base_gw3.aether \
         docs/evidence/independent_audit/models/p_inter_asm_simple.aether; do
  git show 0f8e5cc:$f > "$OLD/$(basename "$f")"
done
cp docs/evidence/waves/WP-S6/harness/fixture_geometry_proof.rs \
   crates/aether-lang/tests/fixture_geometry_proof.rs
WP_S6_OLD_FIXTURES_DIR="$OLD" cargo test -j 1 -p aether-lang --test fixture_geometry_proof -- --nocapture
rm crates/aether-lang/tests/fixture_geometry_proof.rs
```

预期：4 x `RESULT: IDENTICAL (bit-for-bit)` + `STRICT DEFAULT-BUILD EVAL: Ok`，`1 passed`。
原始运行日志：`../raw/fixture_geometry_proof.txt`。

## 2. `composite_fixture_proof.rs` — 批次 4 生成器重生成（5 个复合夹具）

旧文件 = 重生成前一个 commit `434b54a`（gen_gbx/ build_asm 重生成发生在 `e41154c`）。

```bash
OLD=G:/newcad/target/tmp/wp-s6-harness-old-comp && mkdir -p "$OLD"
for f in docs/evidence/independent_audit/models/htc180_asm.aether \
         docs/evidence/independent_audit/models/htc180_asm_inj.aether \
         docs/evidence/independent_audit/models/htc180_asm_inj2.aether \
         docs/challenge_exam/models/asm_interference_nominal.aether \
         docs/challenge_exam/models/asm_interference_injected.aether; do
  git show 434b54a:$f > "$OLD/$(basename "$f")"
done
cp docs/evidence/waves/WP-S6/harness/composite_fixture_proof.rs \
   crates/aether-lang/tests/composite_fixture_proof.rs
WP_S6_OLD_FIXTURES_DIR="$OLD" cargo test -j 1 -p aether-lang --test composite_fixture_proof -- --nocapture
rm crates/aether-lang/tests/composite_fixture_proof.rs
```

预期：5 x `RESULT: IDENTICAL (strict regenerated evaluation Ok)`，`1 passed`。
原始运行日志：`../raw/composite_fixture_geometry_proof.txt`（snapshots 55/55/55/57/57）。

## 生成器自身可复跑

```bash
python docs/evidence/independent_audit/tools/build_asm.py --all
python docs/challenge_exam/tools/gen_gbx_asm.py --all
git status --short docs/evidence/independent_audit/models docs/challenge_exam/models   # 应为空（幂等）
python docs/challenge_exam/tools/gen_gbx_asm.py --variant nominal  --no-dedupe --out /tmp/legacy_nominal.aether
python docs/challenge_exam/tools/gen_gbx_asm.py --variant injected --no-dedupe --out /tmp/legacy_injected.aether
# --no-dedupe 输出与重生成前的 tracked 文件内容逐字节一致（见 ../raw/generator_reproducibility.txt）
```
