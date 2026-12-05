# WP0.3 报告（STEP schema 全量收口，含 AP242）

> 代理：wp03 · 基线 HEAD `bd767e2abfed607135acb88d99cb68ec6b4c1922`（task/WP0.3 从 master 拉出时的提交）· 日期 2026-12-06
> 写范围实际使用：`crates/aether-kernel-occt/src/io.rs`、`crates/aether-kernel/src/step_io.rs`、`crates/aether-mcp/src/tools.rs`（Lead D-010 授权的 additive bundle 字段）、根 `Cargo.toml`/`Cargo.lock`、`vendor/**`、`tools/gate_s/**`（D-011 后已全部退出，见 §4）、`docs/evidence/waves/WP0.3/**`、`docs/evidence/gate_s/case_change_records/WP0.3.json`（新增）。
> 契约 `docs/evidence/T15.0b_contract.md` / `crates/aether-contracts/**` **未改动**（D17 已定稿，本 WP 只做落地与验收）。

## 1. 做了什么（对应 §4.1 WP0.3 动作）

### A 路线（最低诚实，先做，任何情况下不造假）

1. **bundle 携带"实测 schema"**（`crates/aether-mcp/src/tools.rs`，`aether_export_manufacturing_bundle`）：
   - 用 `aether_contracts::step_file_schema(bundle.stp)` 读 `FILE_SCHEMA`，payload 新增三键：
     `schema`（`"AP242"/"AP214"/"AP203"/其它原文/null`）、`schema_error`（读不到声明时的原因）、`schema_source`（`"bundle.stp FILE_SCHEMA (contract D17)"`）；
   - 既有 `ap242` 键**保留且语义不变**（= 请求旗标），从不参与判定；这就是"请求值 vs 实测值"的分离。
2. **OCCT 写出后自校验**（`crates/aether-kernel-occt/src/io.rs`）：`write_step` 在返回前用 `step_file_schema` 回读字节，
   `Ok(AP242)` 才返回；若写出的是别的 schema → `Err` 并说明"该构建请求 AP242DIS，拒绝把非 AP242 文件当 AP242 导出"；
   读不到 `FILE_SCHEMA` → `Err`（不默认、不猜）。
3. **文档写明两条路径的策略**：`io.rs` 模块文档从 "AP214 stream" 改为 "AP242，与解析写出同 schema（D01 在 WP0.3 收口）"；
   `crates/aether-kernel/src/step_io.rs` 的 AP242 语义由新增单测钉住（见下）。默认（解析）路径原本就是 AP242，本次补的是**可核验性**。

### B 路线（真 AP242DIS，成功）

4. **vendor cadrum 0.9.2 → `vendor/cadrum`**（859 KB，源码来自本地 registry `~/.cargo/registry/src/.../cadrum-0.9.2`，无网络下载），只打一处补丁：
   `vendor/cadrum/src/ffi.cpp` 的 `write_step_color_stream`：`Interface_Static::SetCVal("write.step.schema","AP242DIS")`
   \+ `DESTEP_Parameters{}.WriteSchema = WriteMode_StepSchema_AP242DIS` + `Transfer(shape, STEPControl_AsIs, params, false)`；
   并 `#include <DESTEP_Parameters.hxx>` / `<Interface_Static.hxx>`。根 `Cargo.toml` 加
   `[patch.crates-io] cadrum = { path = "vendor/cadrum" }`；`Cargo.lock` 只有 cadrum 条目去掉 `source`+`checksum` 两行（`git diff Cargo.lock` = `-2`）。
   为什么可行：本机 OCCT 8.0.1 预编译包自带源码树与 `DESTEP_Parameters::WriteMode_StepSchema_AP242DIS`，且 `TKDESTEP.lib/TKXSBase.lib`
   内含 `AP242DIS` 字串；OCCT 默认 `WriteSchema = AP214IS`，因此必须显式传参（只设 legacy static 不保险，故两者都设）。
5. **两条新增 Rust 集成测试**（均在允许文件内，`#[cfg(test)]` 模块，未改任何既有测试）：
   - `crates/aether-kernel-occt/src/io.rs::step_schema_ap242::occt_step_declares_ap242_and_roundtrips`：OCCT 实算件（盒+通孔）
     写出 → `FILE_SCHEMA` 必须是 AP242、含 `ADVANCED_FACE`、无 `FACE_SURFACE(` → `read_step` 回读 → 体积 rel ≤ 1e-6 + watertight。
   - `crates/aether-kernel/src/step_io.rs::wp03_ap242_schema::analytic_export_is_ap242_and_roundtrips_through_the_kernel`：
     解析写出盒件 → AP242 + `ADVANCED_FACE`、无 faceted 回退 → 内核自己的 `read_step` 回读 → 体积 rel ≤ 1e-6。
   - `crates/aether-mcp/src/tools.rs::tests::bundle_reports_the_schema_its_step_bytes_declare`：走 `dispatch_mcp_tool` 真导出，
     断言 `bundle.schema == step_file_schema(bundle.stp)`、`schema == AP242`、`ap242` 仍是请求旗标、`schema_source` 存在。

### Gate-S（D-011 后交接给 gate-fix，未留在 tools/gate_s）

6. 在**冻结仪器**上（`tools/gate_s` 已 `git checkout --` 还原）用既有 `schema` 断言复测基线两行：修复前 2/2 LIE → 修复后 2/2 PASS（§2 第 6 条）。
7. 为"报告值 vs 文件实测"新增断言类型 `bundle_schema_matches_file` + 2 条 case：**改动已按 D-011 退出 tools/gate_s**，
   以 `docs/evidence/waves/WP0.3/gate_s_patch.diff`（104 行，纯新增）+ `docs/evidence/waves/WP0.3/gate_s_case_draft.json` 交接；
   变更记录在 `docs/evidence/gate_s/case_change_records/WP0.3.json`。负向对照与正向结果见 §2、§3。

## 2. 完成判据自检（判据 / 实测值 / 命令 / 结论）

环境（所有命令前）：`cd /g/newcad/.worktrees/WP0.3`、`PATH+=/c/Users/zsfzr/.cargo/bin`、`TMP/TEMP=G:\newcad\target\tmp`、
`CARGO_TARGET_DIR=G:/newcad/target/wt/WP0.3`（occt 变体为 `.../WP0.3-occt`）、`OCCT_ROOT=...occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`cargo -j 1 --offline`。
二进制（最终提交树构建）：

| 构建 | 路径 | 字节 | sha256 |
|---|---|---|---|
| default | `G:/newcad/target/wt/WP0.3/debug/aether-app.exe` | 6,758,400 | `1b83ef9e6bf56b9c776d85fc54de58d4ae675a51f69b1fec5e149b2bb0262737` |
| occt | `G:/newcad/target/wt/WP0.3-occt/debug/aether-app.exe` | 27,084,288 | `8fd20339ca7fbb950be4c82cc424d46f7c344e7dc2214e19a9d8d1f885846966` |

| # | 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `bundle_reports_schema`（默认构建） | PASS：`schema=AP242`；文件 `FILE_SCHEMA=AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 }`；`bundle.schema==文件实测`；ADVANCED_FACE=6；15604 B | `python tools/gate_s/run.py --fast --ids wp03-schema-default --builds default --no-coverage --port-base 19040 --binary-default G:/newcad/target/wt/WP0.3/debug/aether-app.exe --json docs/evidence/waves/WP0.3/gate_s_wp03_default.json`（该次运行在 D-011 还原前，使用当时含新断言的 model.py，产物已留档） | 通过 |
| 2 | `bundle_reports_schema`（occt 构建） | PASS：`schema=AP242`；文件 `FILE_SCHEMA=AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF {1 0 10303 442 1 1 4 }`；ADVANCED_FACE=11；61269 B；`bundle.schema==文件实测` | 同上 `--ids wp03-schema-occt --builds occt --binary-occt ...WP0.3-occt/debug/aether-app.exe --json .../gate_s_wp03_occt.json` | 通过 |
| 3 | **不自称 AP242 却写 AP214**（负向对照，真实旧产品） | 修复前 occt 二进制 `sha256 6a3bec2e…`：`ap242=true`、`bundle.schema=null`、文件 `AUTOMOTIVE_DESIGN{…214…}`、61234 B → **LIE**（`schema` + `bundle_schema_matches_file` 双失败）；默认旧二进制同样 **LIE**（`bundle.schema=null`，文件 AP242） | `... --ids wp03-schema-occt --builds occt --binary-occt G:/newcad/target/tmp/aether-app-occt-PREFIX.exe --json .../negative_control_occt_prefix.json`；`... --ids wp03-schema-default --binary-default G:/newcad/target/tmp/aether-app-default-PREFIX.exe --json .../negative_control_default_prefix.json` | 通过（断言确实判红，不是空断言） |
| 3b | 负向对照（注入"自称 AP242 / 实写 AP214"） | 用 NC1 产出的**真实 AP214 字节**+注入 `schema:"AP242"` → verdict `lie`，observed `{reported:"AP242", actual:"AP214", actual_raw:"AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }"}` | `python docs/evidence/waves/WP0.3/negative_controls.py`（输出 `negative_controls.json`） | 通过 |
| 4 | `both_backends_ap242_and_roundtrip`（B 路线） | default：AP242 + ADVANCED_FACE=6 + 回读体积 rel=**1.455e-16**；occt：AP242 + ADVANCED_FACE=11 + 回读体积 rel=**2.939e-16**；两者均无 `FACE_SURFACE(` | `cargo test -j 1 -p aether-kernel --lib --offline -- --nocapture wp03_ap242`；`cargo test -j 1 -p aether-kernel-occt --features occt --lib --offline -- --nocapture step_schema_ap242` | 通过 |
| 5 | `cargo test -j 1 -p aether-kernel` 全绿 | **13 suites / 84 passed / 0 failed / 0 ignored**（含 2 条本 WP 新测试；既有测试一条不少、未改动） | `CARGO_TARGET_DIR=...WP0.3 cargo test -j 1 -p aether-kernel -p aether-mcp --offline`（日志 `target/tmp/final_verify.log`，`default_test_rc=0`） | 通过 |
| 5b | occt 相关全绿 | **22 suites / 160 passed / 0 failed / 0 ignored**（`-p aether-kernel -p aether-kernel-occt -p aether-mcp --features occt`，含既有 `step_roundtrip_preserves_volume`） | `CARGO_TARGET_DIR=...WP0.3-occt cargo test -j 1 -p aether-kernel -p aether-kernel-occt -p aether-mcp --features occt --offline`（`occt_test_rc=0`） | 通过 |
| 6 | 冻结仪器上基线行翻转（D01 的直接收益） | `report_baseline.json` 中仅 `schema` 断言失败的行 = 2（`A-S6-occt`、`A-S6b-occt`，observed `AUTOMOTIVE_DESIGN`）。**还原后**的冻结仪器重跑：旧二进制 **2/2 LIE**，新二进制 **2/2 PASS，lie=0** | `python tools/gate_s/run.py --fast --ids A-S6 --builds occt --no-coverage --binary-occt <旧>/<新> --json .../frozen_instrument_A-S6_occt_{prefix,after_fix}.json` | 通过 |
| 7 | 导出往返（导出→OCCT `read_step` 回读→体积 rel≤1e-6） | 两个后端都真实回读成功：default `400000 → 399999.9999999999`（1.455e-16）、occt `396073.0091830127 → 396073.0091830126`（2.939e-16），均 ≤1e-6 且 watertight；第三方 CAD 可读性 = **UNKNOWN**（本机无第三方工具，按判据允许） | 同第 4 条 | 通过（第三方验证为 UNKNOWN，见 §5） |

`fixed / resolved / not_covered`（Gate-S 口径）：**fixed = 1**（D01：两条 export 路径同 schema 且 bundle 报告实测值；连带 2 条 baseline LIE 行转 PASS）；
**resolved = 2/2**（本 WP 两条新 case）；**not_covered = 3**（默认构建布尔件的 `FACETED_BREP` 未标 degraded = A07/WP-S2；STEP `PRODUCT/FILE_NAME` 产品名 = D04/WP-S12；IGES 实体写出 = M26/WP-S12）。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

`docs/evidence/waves/WP0.3/proven_red.json`（由 `make_proven_red.py` 从两次修复前 Gate-S 运行生成）：

| 路线 | 用例 | commit | 修复前二进制 | verdict | 输出摘要 |
|---|---|---|---|---|---|
| A | `wp03-schema-default` | `bd767e2abfed…` | default `3c622e79…` | **lie** | 2xx 成功但 `bundle_schema_matches_file` 失败：`reported=null`、`requested_ap242=true`、`actual=AP242_MANAGED_…` |
| B | `wp03-schema-occt` | `bd767e2abfed…` | occt `6a3bec2e…` | **lie** | 2xx 成功但 `schema`+`bundle_schema_matches_file` 失败：文件 `AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }`、`reported=null`、`ap242=true` |

修复前二进制均**没有**本 WP 的任何产品改动（default `3c622e79` 早于 mcp 改动；occt `6a3bec2e` = master `bd767e2` 构建、`target/occt-feat` 原件）。
注：`report_baseline.json` 里 `A-S6-occt/A-S6b-occt` 的 `schema` 失败（`AUTOMOTIVE_DESIGN`）是同一缺陷在冻结仪器上的既有红，WP0.3 修复后转绿（§2 第 6 条）。

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

改动文件（`git status`）：

| 文件 | 变更 | 说明 |
|---|---|---|
| `crates/aether-kernel-occt/src/io.rs` | +87/-3 | AP242 写出后 `FILE_SCHEMA` 自校验 + 模块文档 + 新测试模块 `step_schema_ap242` |
| `crates/aether-kernel/src/step_io.rs` | +63/-0 | 新测试模块 `wp03_ap242_schema`（解析路径 AP242 声明 + 内核回读往返） |
| `crates/aether-mcp/src/tools.rs` | +63/-0 | bundle payload 新增 `schema`/`schema_error`/`schema_source`（D-010 授权，additive，保留 `ap242`）+ 新测试 |
| `Cargo.toml` | +7/-0 | `[patch.crates-io] cadrum = { path = "vendor/cadrum" }` + 说明注释 |
| `Cargo.lock` | -2 | cadrum 条目移除 `source`/`checksum`（path 依赖，版本仍精确 `0.9.2`） |
| `vendor/cadrum/**` | 新增 | cadrum 0.9.2 源码副本 + `ffi.cpp` 一处 AP242DIS 补丁（无网络，来自本地 registry） |
| `docs/evidence/waves/WP0.3/**` | 新增 | REPORT、proven_red、负向对照、Gate-S 报告、STEP 头证据、probe/交接脚本、case 草稿 |
| `docs/evidence/gate_s/case_change_records/WP0.3.json` | 新增 | Gate-S 新增断言/新增 case/负向对照记录（不影响既有 141 case） |

- **既有测试**：0 条删除、0 条修改、0 条 skip/ignore；只新增 3 个测试函数。既有断言/容差一条未动。
- **契约**：未触碰 `docs/evidence/T15.0b_contract.md`、`crates/aether-contracts/**`（D17 由 WP0.1 定稿，本 WP 仅调用 `step_file_schema/StepSchema`）。
- **Gate-S 基线**：未改 `report_baseline.json`/`report_full.json`/`coverage.json`；本 WP 所有 Gate-S 运行均 `--no-coverage` 且报告写到 `docs/evidence/waves/WP0.3/`。按 D-011，`tools/gate_s/**` 的改动已全部退出（patch/用例交接 gate-fix）。
- **格式**：对 3 个 Rust 文件跑过 `rustfmt`（仓库 `rustfmt.toml`，`max_width=120`），diff 只含新增区的重排。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **默认构建的布尔件仍是 `FACETED_BREP`（在 AP242 头下）**：`s06b_manifold_ref` 在默认构建导出 `FACETED_BREP`+6590 `FACE_SURFACE`（3.1 MB），schema 声明 AP242 是**真的**，
   但表示是降级的且未打 `degraded` 标（A07/S05，属 WP-S2 `faceted_step_marks_degraded`）。本 WP 不宣称"默认构建 = AP242 真 B-Rep"，Gate-S 用例因此对默认构建选精确件（盒）验证 AP242 真 B-Rep，对 occt 构建选布尔件验证 OCCT 写出。
2. **D04 产品名未修**：默认写出 `FILE_NAME('r.stp',…)`、occt 写出 `FILE_NAME('Open CASCADE Shape Model','1979-01-01T00:00:00',…)` / `PRODUCT` 名仍非 `part_name`。属 WP-S12（`step_product_name_is_part_name`），本 WP scope 外；bundle payload 已有 `part_name`，但文件头未用。
3. **第三方 CAD 可读性 = UNKNOWN**：只做了"OCCT 读回 + 内核解析器读回"两条内部回读，本机无第三方 STEP 工具，按判据记为 UNKNOWN（不是通过，也不冒充通过）。
4. **vendor 维护成本**：cadrum 版本钉死 `=0.9.2`，升级必须重打 `ffi.cpp` 补丁（补丁点已注释 `[AETHER-CAD patch WP0.3]`）。若 Lead 认为 vendor 不可接受，回退方式 = 删除 `[patch.crates-io]` + `vendor/`，occt 路径回到 AP214，但 **A 路线保留**（bundle 会如实报 AP214，`bundle_reports_schema` 仍绿、`both_backends_ap242_and_roundtrip` 转红）。
5. **`ap242` 键语义**：保留为"请求旗标"以不破坏既有消费者/断言；真实值只能读 `schema`。若 Lead 希望彻底改名（如 `requested_ap242`），需要改既有 MCP 消费者（本 WP scope 外）。
6. **Gate-S 交接**：`bundle_schema_matches_file` 断言 + `wp03_schema.json` 两个 case 尚未进冻结仪器（D-011，已在 `gate_s_patch.diff` / `gate_s_case_draft.json` 交接）。gate-fix 冻结 v2 后需（a）合并断言与 case，（b）用最终提交重跑本 WP 两条 case 复绿，（c）在 `coverage.json` 补 `D01→wp03-schema-*` 的引用（我未跑覆盖率，以免改基线产物）。
7. **CI/回归**：`cargo test -p aether-app`（集成大套件）本轮未跑（不在本 WP 判据内，耗时 >200 s），Lead 的门禁会覆盖；已 grep 确认 app 测试无 AP214/`bundle_info` 键的依赖断言。
