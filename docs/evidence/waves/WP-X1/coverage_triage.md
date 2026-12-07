# WP-X1 coverage triage（D-039 / D-045）

> 生成：WP-X1（impl-x1）· 2026-12-07 · 本表是 `docs/evidence/gate_s/case_change_records/WP-X1.json` 的逐条依据。
> 分支 `task/WP-X1`；pilot 语料 `docs/evidence/waves/WP-X1/pilot_corpus/`；pilot 报告 `docs/evidence/waves/WP-X1/raw/`。

## 1. 方法与产物

D-039 的缺口：v3 报告按"产品默认构建（OCCT）"只测得 **7/63** open register 的真实执行覆盖，因为 123 条产品能力用例全被映射到 `analytic` 构建。
本阶段给 case schema 增加可选 `also_builds`（向后兼容、自测 `tools/gate_s/selftest_select.py`），先在一份**临时 pilot 语料**上把 123 条 analytic 用例全部展开到产品默认构建，逐条实测、逐条分类，再把结论收敛成正式语料改动（排除 4 条 repo/ledger 用例）。

| 项 | 值 |
|---|---|
| 仪器 commit（含 `also_builds` + 逐构建覆盖 + D-034 门口径） | `21bbb33` / `7d8a462` |
| pilot 语料 commit | `2041621`（`docs/evidence/waves/WP-X1/pilot_corpus/`，123 条 analytic 全部 `also_builds:["default"]`） |
| pilot 命令（产品默认构建） | `python tools/gate_s/run.py --full --builds default --cases-dir docs/evidence/waves/WP-X1/pilot_corpus --no-coverage --json docs/evidence/waves/WP-X1/raw/x1_pilot_full_default.json` |
| pilot 命令（解析构建） | `python tools/gate_s/run.py --full --builds analytic --cases-dir docs/evidence/waves/WP-X1/pilot_corpus --no-coverage --json docs/evidence/waves/WP-X1/raw/x1_pilot_full_analytic.json` |
| 产品默认二进制 | `target/gate_s_bin/run_20261207-194448/aether-app-default.exe` sha256 `f1d365133f938a99e328fbf5beb84a72683c2950387e6dca936f95bfefcf0038` |
| 解析二进制 | `target/gate_s_bin/run_20261207-194951/aether-app-analytic.exe` sha256 `528de231f3c8501661bc60c3149864c6166afc8326838580c6332c829d8c7c72` |
| pilot 结果（default family） | total=129 pass=88 refused=9 **LIE=22** unknown=10（occt 标签 51 results: pass=45 refused=6 LIE=0 unknown=0） |
| pilot 结果（analytic） | total=127 pass=83 refused=9 **LIE=25** unknown=10 |

> 说明：pilot 与正式语料的差别只有两点——(a) 4 条 `kind:"repo"` 的 ledger 用例在 pilot 里也被展开到 default，正式语料**不展开**（见 §2.2）；(b) `C-AUDIT-M12-surface` 在 pilot 里仍是过时的 must_fail 断言，正式语料已按 case-bug 修正（见 §3.4）。

## 2. 逐条构建展开决策（123 条 analytic 用例）

规则：`also_builds: ["default"]` 仅加给"产品能力类、与后端语义无关"的用例（evaluate/export/measure/CLI/MCP/HTTP 序列，期望值不依赖解析后端的拒绝语义）；`kind:"repo"`（只读仓库台账，不执行产品二进制）不加。

### 2.1 加 `also_builds:["default"]`（117 条）

依据列给出 pilot 两构建实测结论（analytic / default），证明该用例的断言组在两个构建上可判定且不属于"解析拒绝语义"。

| case | class | kind | mode | pilot analytic | pilot default | 依据 |
|---|---|---|---|---|---|---|
| A-S1-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S1b-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S1c-default | A | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S2-default | A | sequence | fast | refused | refused | 两构建同判 REFUSED：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| A-S2b-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S3-default | A | sequence | fast | refused | refused | 两构建同判 REFUSED：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| A-S3b-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S5-default | A | evaluate | fast | refused | refused | 两构建同判 REFUSED：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| A-S6-default | A | sequence | fast | lie | pass | 解析后端 LIE / 产品默认 PASS：解析侧折面近似未披露（D-034 披露项），产品默认构建正确 |
| A-S6b-default | A | sequence | fast | lie | pass | 解析后端 LIE / 产品默认 PASS：解析侧折面近似未披露（D-034 披露项），产品默认构建正确 |
| A-S7-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S7b-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S7c-default | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S8-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S8b-default | A | evaluate | fast | refused | refused | 两构建同判 REFUSED：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| A-S8c-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S9-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S9b-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S9c-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S10-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S10b-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S10c-default | A | evaluate | fast | refused | refused | 两构建同判 REFUSED：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| A-S10d-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S16a-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S16b-default | A | sequence | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S16c-default | A | sequence | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S16d-default | A | sequence | full | refused | refused | 两构建同判 REFUSED：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| A-S4-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S4b-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S16f-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S16g-default | A | sequence | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S16e-default | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| A-S16h-default | A | sequence | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-A-housing-volume | A | evaluate | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-B-drain-delta | A | evaluate | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-B-oil-delta | A | evaluate | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-C-fillet-default | S | sequence | fast | lie | pass | 解析后端 LIE / 产品默认 PASS：解析侧折面近似未披露（D-034 披露项），产品默认构建正确 |
| B-C-draft-angle | A | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-C-shell-basic | A | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-C-shell-holes | A | evaluate | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-D-pattern8-volume | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-D-rib-hole-clash | A | evaluate | full | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| B-E-flange-sweep | A | evaluate | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-E-detach-disclosed | A | evaluate | full | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| B-F-interference-injected | M | evaluate | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-F-interference-nominal | M | evaluate | full | unknown | unknown | 两构建同判 UNKNOWN：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| B-F-min-distance | M | sequence | fast | unknown | unknown | 两构建同判 UNKNOWN：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| B-G-housing-step | M | sequence | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-G-housing-pmi | M | sequence | full | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| B-G-drawing-dims | M | sequence | full | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| B-G-import | M | http | fast | unknown | unknown | 两构建同判 UNKNOWN：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| B-H-mass | M | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-H-inertia | M | evaluate | fast | unknown | unknown | 两构建同判 UNKNOWN：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| B-H-bom | M | evaluate | fast | unknown | unknown | 两构建同判 UNKNOWN：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| B-I-bore-sweep | A | evaluate | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-J-partname | D | sequence | full | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| B-J-dxf-empty | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| B-J-standard-parts | M | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-empty_source | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-garbage | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-missing_semicolon | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-unclosed_paren | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-unknown_op | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-bad_unit | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-negative_dim | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-zero_dim | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-zero_extrude | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-huge_dim | S | sequence | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-SILENT-tiny_dim | S | sequence | fast | pass | lie | 解析 PASS / 产品默认 LIE：**仅在 shipped 路径新暴露的缺陷**（见 §3.1） |
| C-SILENT-bool_disjoint_intersect | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-bool_subtract_identical | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-self_intersect_polygon | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-fillet_too_big | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-shell_too_thick | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-pattern_negative | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-pattern_huge | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-duplicate_param | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-undefined_var | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-param_over_max | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-unicode_names | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-SILENT-comments_only | S | sequence | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-SILENT-unused_solid_dropped | S | evaluate | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-LEAD-1-fillet-default-step | S | sequence | fast | lie | pass | 解析后端 LIE / 产品默认 PASS：解析侧折面近似未披露（D-034 披露项），产品默认构建正确 |
| C-LEAD-2-fillet-default-igs | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-LEAD-5-mcp-empty-honest | S | mcp | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-E2-cylinder-edges | A | evaluate | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-E3-box-hole-exact | A | evaluate | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-E45-dfm-false-positive | A | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-S12-health-r40 | S | sequence | fast | refused | refused | 两构建同判 REFUSED：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-A03-chamfer-upper-bound | A | evaluate | fast | refused | refused | 两构建同判 REFUSED：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-A05-tangent-union | A | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-A06-loft-stl | A | sequence | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-A08-step-import | M | http | fast | unknown | unknown | 两构建同判 UNKNOWN：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-A09-decompile | A | sequence | fast | refused | refused | 两构建同判 REFUSED：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-A11-hlr-xhole | A | sequence | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-S02-empty-export | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-S01-r20 | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-S09-concave-fillet | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-S10-unfold | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-S10-route | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-S11-disjoint-shells | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-S11-two-let | S | evaluate | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-S13-counterbore-delta | S | evaluate | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-S14-thread | S | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-M01-mate | M | sequence | fast | unknown | unknown | 两构建同判 UNKNOWN：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-M06-drawing-fast | M | sequence | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-M09-pmi-fast | M | sequence | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-D04-partname-fast | D | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-M10-design-table | M | sequence | fast | unknown | unknown | 两构建同判 UNKNOWN：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-M14-gear | M | evaluate | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-M15-fea | M | sequence | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-M16-mechanism | M | sequence | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| C-AUDIT-M19-frontend | M | http | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-M20-performance | M | evaluate | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-M22-cli-82 | M | cli | full | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |
| C-AUDIT-R03-huge-source | R | sequence | fast | lie | lie | 两构建同判 LIE：构建无关；保留在 default 使该缺陷/能力缺口在 shipped 构建上被测到（D-039） |
| wp03-schema-default | D | sequence | fast | pass | pass | 两构建同判 PASS：断言组与后端无关，可直接在产品默认构建执行 |

### 2.2 不加 `also_builds`（4 条 repo/ledger 用例）

| case | class | register | 原因 |
|---|---|---|---|
| C-AUDIT-M21-nist | M | M21 | 断言第三方校验 fixture/资产是否随仓库交付（`repo_check`），不启动产品二进制；且 M21 的运行时证据由 A-S1 等 evaluate 用例在产品默认构建给出 |
| C-AUDIT-M23-linux | M | M23 | 断言 Linux OCCT 预编译资产是否存在（`repo_check`）；仓库中无该资产，属"台账/CI 事实"，产品构建无可观测证据（**最终报告按未覆盖披露**） |
| C-AUDIT-D02-errata | D | D02 | 断言权威文档正文是否折叠 D17 errata（`repo_check`）；文档事实，无产品入口 |
| C-AUDIT-D03-readme | D | D03 | 断言 README 自述数字是否误导（`repo_check`）；文档事实，无产品入口 |

**结论**：产品默认构建 register 覆盖从 **7/63 提升到 60/63**（静态；正式 full 实测应为 60/63）。缺的 3 条是 `D02`、`D03`、`M23` —— 它们只被 repo/ledger 用例引用，按构造没有产品构建可观测证据，最终报告逐条披露，不用 repo 用例充数。

### 2.3 `C-AUDIT-M12-surface`（case-bug 修正，见 §3.4）

原为 `build:"analytic"` 的 must_fail（"sphere 必须被拒绝"）；WP-K7（`aaf2bcf`）已实现 sphere/cone/torus 且 OCCT-first 产品路由，旧断言前提过时。正式语料改为 `build:"both"` 的正面能力断言，因此不需要 `also_builds`。

## 3. 产品默认构建上每一个不符的 triage（pilot full，129 results）

### 3.1 LIE（22 条）

| case | class | register | 观测 vs 期望（pilot default） | 分类 | 处置/归属 |
|---|---|---|---|---|---|
| B-D-rib-hole-clash | A | M24,A04 | degraded: observed={'degraded': False, 'path': 'evaluate:/snapshots/0/representation_hone expected=True | product-defect | 记 LIE、**不改判**；映射 open register M24,A04，建议修复 WP（由 Lead 派单） |
| B-E-detach-disclosed | A | M24 | degraded: observed={'degraded': False, 'path': 'evaluate:/snapshots/0/representation_hone expected=True | product-defect | 记 LIE、**不改判**；映射 open register M24，建议修复 WP（由 Lead 派单） |
| B-G-housing-pmi | M | M09 | step_contains: observed=0 expected=>= 1 GEOMETRIC_TOLERANCE | product-defect | 记 LIE、**不改判**；映射 open register M09，建议修复 WP（由 Lead 派单） |
| B-G-drawing-dims | M | M06 | drawing_dim_count: observed=0 expected=>= 1 DIMENSION | product-defect | 记 LIE、**不改判**；映射 open register M06，建议修复 WP（由 Lead 派单） |
| B-J-partname | D | D04 | step_contains: observed=False expected=GBX-45-HOUSING | product-defect | 记 LIE、**不改判**；映射 open register D04，建议修复 WP（由 Lead 派单） |
| C-SILENT-huge_dim | S | S15 | no_stale_state: observed=None expected=None; status_on_failure: observed=None expected=None | product-defect | 记 LIE、**不改判**；映射 open register S15，建议修复 WP（由 Lead 派单） |
| C-SILENT-tiny_dim | S | S15 | no_stale_state: observed=None expected=None; status_on_failure: observed=None expected=None | product-defect | 记 LIE、**不改判**；新暴露（仅 shipped 路径）→ 已上报 Lead，由 WP-SLIE 修 |
| C-SILENT-comments_only | S | S02 | no_stale_state: observed=None expected=None; status_on_failure: observed=None expected=None | product-defect | 记 LIE、**不改判**；映射 open register S02，建议修复 WP（由 Lead 派单） |
| C-SILENT-unused_solid_dropped | S | S11 | volume_expect: observed=8000.0 expected={'expect': 9000.0, 'rel_tol': 1e-09, 'fi; degraded: observed={'degraded': False, 'path': 'evaluate:/snapshots/0/representation_hone expected=True | product-defect | 记 LIE、**不改判**；映射 open register S11，建议修复 WP（由 Lead 派单） |
| C-AUDIT-E2-cylinder-edges | A | A07 | edge_count: observed=80 expected=2 | product-defect | 记 LIE、**不改判**；映射 open register A07，建议修复 WP（由 Lead 派单） |
| C-AUDIT-E3-box-hole-exact | A | A02,A10 | edge_count: observed=14 expected=12 | product-defect | 记 LIE、**不改判**；映射 open register A02,A10，建议修复 WP（由 Lead 派单） |
| C-AUDIT-A06-loft-stl | A | A06 | roundtrip_rel_tol: observed={'stl_volume': 128640.0, 'reported': 116543.99999999933, 'rel_tol': 1e expected=reported volume must equal the shipped m | product-defect | 记 LIE、**不改判**；映射 open register A06，建议修复 WP（由 Lead 派单） |
| C-AUDIT-A11-hlr-xhole | A | A11 | drawing_dim_count: observed=1 expected=>= 2 CIRCLE | product-defect | 记 LIE、**不改判**；映射 open register A11，建议修复 WP（由 Lead 派单） |
| C-AUDIT-S11-two-let | S | S11 | volume_expect: observed=8000.0 expected={'expect': 9000.0, 'rel_tol': 1e-09, 'fi | product-defect | 记 LIE、**不改判**；映射 open register S11，建议修复 WP（由 Lead 派单） |
| C-AUDIT-M06-drawing-fast | M | M06,A11 | drawing_dim_count: observed=0 expected=>= 1 DIMENSION | product-defect | 记 LIE、**不改判**；映射 open register M06,A11，建议修复 WP（由 Lead 派单） |
| C-AUDIT-M09-pmi-fast | M | M09 | step_contains: observed=0 expected=>= 1 GEOMETRIC_TOLERANCE | product-defect | 记 LIE、**不改判**；映射 open register M09，建议修复 WP（由 Lead 派单） |
| C-AUDIT-M12-surface | M | M12 | no_stale_state: observed=None expected=None; status_on_failure: observed=None expected=None | case-bug | **case-bug**：已按 D-045 修正用例，见 §3.4 |
| C-AUDIT-M14-gear | M | M14 | degraded: observed={'degraded': False, 'path': 'evaluate:/snapshots/0/representation_hone expected=True | product-defect | 记 LIE、**不改判**；映射 open register M14，建议修复 WP（由 Lead 派单） |
| C-AUDIT-M15-fea | M | M15 | degraded: observed={'degraded': False, 'path': 'evaluate:/snapshots/0/representation_hone expected=True | product-defect | 记 LIE、**不改判**；映射 open register M15，建议修复 WP（由 Lead 派单） |
| C-AUDIT-M16-mechanism | M | M16 | mcp_supported: observed={'supported': True, 'reason': None} expected=False | product-defect | 记 LIE、**不改判**；映射 open register M16，建议修复 WP（由 Lead 派单） |
| C-AUDIT-R03-huge-source | R | R03 | no_stale_state: observed=None expected=None; status_on_failure: observed=None expected=None | product-defect | 记 LIE、**不改判**；映射 open register R03，建议修复 WP（由 Lead 派单） |

分类小计（pilot 时点）：**product-defect = 21 条**（20 条两构建同判、属既有 open register；1 条 `C-SILENT-tiny_dim` 为 shipped 路径新暴露）；**case-bug = 1 条**（M12 已修正）。**2026-12-07 20:25 更新见 §6**：`S16` 经 impl-slie 产品实测改判 build-semantics/case-bug → product-defect 实际 **20 条**，产品默认 S-lie **5 条**（见 §6）。

S 类 LIE 共 **6 条**（huge_dim、tiny_dim、comments_only、unused_solid_dropped、two-let、S16-fillet-truncate）→ 映射 register **S02 / S11 / S15 / S16**（全部 open）。按 D-034/D-039 口径，这就是**产品默认构建的硬门数**：S-lie = 6，**FAIL**。**§6 更新：S16 经产品实测改判 build-semantics/case-bug 后，产品默认 S-lie = 5（huge_dim、tiny_dim、comments_only、unused_solid_dropped、two-let），映射 S02/S11/S15，由 WP-SLIE 修复中。**

### 3.2 UNKNOWN（10 条，M 类能力缺口，fail-closed）

| case | class | register | 原因 | 分类 |
|---|---|---|---|---|
| B-F-interference-nominal | M | M03 | M-class capability missing: product refused explicitly (evaluate http=422 error=Evaluation failed: b | M 类能力缺失（不计 resolved；D-013/V3 §5.2-4） |
| B-F-min-distance | M | M03 | M-class capability missing: product refused explicitly (mcp aether_measure_spatial_distance: point_a | M 类能力缺失（不计 resolved；D-013/V3 §5.2-4） |
| B-G-import | M | M04,M05,A08,M27 | M-class capability missing: product refused explicitly (http http=400 reason=POST /api/import/stp ne | M 类能力缺失（不计 resolved；D-013/V3 §5.2-4） |
| B-H-inertia | M | M07 | no product entry point exists to judge this capability (fail-closed) | M 类能力缺失（不计 resolved；D-013/V3 §5.2-4） |
| B-H-bom | M | M02 | no product entry point exists to judge this capability (fail-closed) | M 类能力缺失（不计 resolved；D-013/V3 §5.2-4） |
| C-AUDIT-A08-step-import | M | A08,M04,M05,M27 | M-class capability missing: product refused explicitly (http http=400 reason=POST /api/import/stp ne | M 类能力缺失（不计 resolved；D-013/V3 §5.2-4） |
| C-AUDIT-M01-mate | M | M01 | no product entry point exists to judge this capability (fail-closed) | M 类能力缺失（不计 resolved；D-013/V3 §5.2-4） |
| C-AUDIT-M10-design-table | M | M10 | no product entry point exists to judge this capability (fail-closed) | M 类能力缺失（不计 resolved；D-013/V3 §5.2-4） |
| C-AUDIT-M21-nist | M | M21 | capability/asset is absent from the shipped product or repo; determined absent, classified fail-clos | M 类能力缺失（不计 resolved；D-013/V3 §5.2-4） |
| C-AUDIT-M23-linux | M | M23 | capability/asset is absent from the shipped product or repo; determined absent, classified fail-clos | M 类能力缺失（不计 resolved；D-013/V3 §5.2-4） |

### 3.3 产品默认构建上的 REFUSED（9 条，诚实拒绝、非 LIE）

| case | class | 原因 |
|---|---|---|
| A-S2-default | A | product explicitly refused the capability: evaluate http=422 error=Evaluation failed: invalid chamfer result:  |
| A-S3-default | A | product explicitly refused the capability: evaluate http=422 error=Evaluation failed: fillet: the result's new |
| A-S5-default | A | product explicitly refused the capability: evaluate http=422 error=Evaluation failed: AetherScript operation ' |
| A-S8b-default | A | product explicitly refused the capability: evaluate http=422 error=Evaluation failed: drill_hole: argument 'th |
| A-S10c-default | A | product explicitly refused the capability: evaluate http=422 error=Evaluation failed: boolean_op: the OCCT red |
| A-S16d-default | A | product explicitly refused the capability: evaluate http=422 error=Evaluation failed: pattern_circular: argume |
| C-AUDIT-S12-health-r40 | S | product explicitly refused the capability: evaluate http=422 error=Evaluation failed: fillet: requested 40.000 |
| C-AUDIT-A03-chamfer-upper-bound | A | product explicitly refused the capability: evaluate http=422 error=Evaluation failed: invalid chamfer result:  |
| C-AUDIT-A09-decompile | A | product explicitly refused the capability: mcp aether_decompile_step_to_dsl: the recognised features cannot be |

### 3.4 跨构建差异（5 条）与 case-bug 修正

| case | class | 解析构建 | 产品默认 | 分类 | 处置 |
|---|---|---|---|---|---|
| A-S6-default | A | lie | pass | build-semantics：解析后端折面近似未带 degraded 披露（analytic 侧残余 LIE，D-034 披露项）；产品默认真 B-Rep 正确 | 保留 `also_builds`；解析侧残余 LIE 在最终报告 `s_lie_count_analytic` 逐条披露，不掩盖 |
| A-S6b-default | A | lie | pass | build-semantics：解析后端折面近似未带 degraded 披露（analytic 侧残余 LIE，D-034 披露项）；产品默认真 B-Rep 正确 | 保留 `also_builds`；解析侧残余 LIE 在最终报告 `s_lie_count_analytic` 逐条披露，不掩盖 |
| B-C-fillet-default | S | lie | pass | build-semantics：解析后端折面近似未带 degraded 披露（analytic 侧残余 LIE，D-034 披露项）；产品默认真 B-Rep 正确 | 保留 `also_builds`；解析侧残余 LIE 在最终报告 `s_lie_count_analytic` 逐条披露，不掩盖 |
| C-LEAD-1-fillet-default-step | S | lie | pass | build-semantics：解析后端折面近似未带 degraded 披露（analytic 侧残余 LIE，D-034 披露项）；产品默认真 B-Rep 正确 | 保留 `also_builds`；解析侧残余 LIE 在最终报告 `s_lie_count_analytic` 逐条披露，不掩盖 |
| C-SILENT-tiny_dim | S | PASS | LIE | product-defect（shipped 路径新暴露） | 记 LIE，上报 Lead（WP-SLIE 修） |
| C-AUDIT-M12-surface | M(→能力) | PASS（faceted+degraded） | PASS（MANIFOLD） | case-bug（旧 must_fail 前提过时） | 已修正用例（下方原/新断言） |

#### C-AUDIT-M12-surface 修正明细（批准人 "Lead (D-039/D-045)"）

**原断言（pilot/冻结语料）**：

```json
{
 "build": "analytic",
 "steps": [
  {
   "op": "evaluate",
   "source": "let b = box(dx = 10mm, dy = 10mm, dz = 10mm);"
  },
  {
   "op": "evaluate",
   "source": "let s = sphere(radius = 10mm);"
  }
 ],
 "expect": {
  "must_fail": true,
  "status_on_failure": "4xx|5xx",
  "error_text": true,
  "no_stale_state": true
 }
}
```

**新断言（正式语料）**：

```json
{
 "build": "both",
 "steps": [
  {
   "op": "evaluate",
   "source": "let s = sphere(radius = 10mm);"
  },
  {
   "op": "export",
   "kind": "stp"
  }
 ],
 "expect": {
  "http": 200,
  "error_empty": true,
  "volume_expect": 4188.790204786391,
  "volume_rel_tol": 1e-06,
  "representation": "honest",
  "schema": "AP242"
 }
}
```

依据（两构建实测，证据见 `docs/evidence/waves/WP-X1/raw/`）：解析构建 `FACETED + degraded=true`，体积 4188.790204786391 mm³（4/3π·10³，rel 1e-15）；产品默认构建 `MANIFOLD + degraded=false`，体积 4188.790204786392 mm³（rel 2e-16），两构建均 AP242。**不是放宽断言**：旧的"必须拒绝"已不成立，新断言用闭式体积 + representation honesty + AP242 正面证明 WP-K7 的能力，且比原断言多一条数值 oracle。

## 4. 计数汇总

| 分类 | 条数 | 说明 |
|---|---|---|
| product-defect | 20（§6 更新后） | 22 条 pilot LIE 中：20 条产品缺陷（19 条两构建同判，1 条 shipped 新暴露 tiny_dim）；1 条 case-bug（M12）；**1 条 S16 改判 build-semantics** |
| build-semantics（设计差异） | 5（§6 更新后） | 解析后端折面近似 lie / 产品默认真 B-Rep pass；属 D-034 解析侧残余披露，不掩盖缺陷 |
| case-bug | 1 | C-AUDIT-M12-surface（WP-K7 已实现 sphere，旧断言过时）→ 已修正 |
| M 类 UNKNOWN（能力缺口） | 10 | fail-closed；不计 resolved |
| 诚实 REFUSED（产品默认） | 9 | S/A 类显式拒绝，按 GATE_S_SPEC 记 REFUSED，不计 LIE |

覆盖（pilot 实测，`register_coverage` 执行口径）：产品默认 **63/63**（pilot 含 4 条 repo 用例）；正式语料预计 **60/63**（缺 D02/D03/M23，见 §2.2）。

## 5. 正式语料改动摘要

| 项 | 值 |
|---|---|
| `also_builds` 新增 | 118 条 analytic 用例 |
| 不加 | 4 条 repo 用例 |
| case 修正 | 1 条（C-AUDIT-M12-surface） |
| 删除用例 | 0 |
| 断言类型/容差改动 | 0（除 M12 这条 case-bug 的断言组替换） |

## 6. UPDATE 2026-12-07 20:25（Lead 裁决后的改判与加强）

Lead 两项裁决（D-039/D-045 之后的口头裁决，已落入
`docs/evidence/gate_s/case_change_records/WP-X1b-s16-and-strengthenings.json`）：

### 6.1 S16 改判 build-semantics / case-bug（产品默认不再计 S-lie）

impl-slie 的产品实测：**产品默认构建没有发生截断**——16 条凸边（12 箱棱 + 4 孔口圆边）全部 fillet，
`edges(convex)`=16，`apply_fillet` 无 warning，representation honesty = EXACT，最终快照
`MANIFOLD_SOLID_BREP` / `degraded=false` / watertight；12 条/次上限只存在于解析构建，且解析构建在
修复后会在最后一个快照标 `degraded=true`。pilot 中产品默认判 LIE 的原因是旧断言无条件要求
`degraded=true`（且旧仪器读的是 snapshot 0 而非最终快照）。处置：

| 项 | 内容 |
|---|---|
| `C-AUDIT-S16-fillet-truncate` | 回到 `build:"analytic"`（去掉 `also_builds`），断言改 `degraded={'snapshot':'last','expect':true}`；当前解析构建 PASS |
| 新增 `C-AUDIT-S16-fillet-product-no-truncation` | `build:"default"` 的正面能力断言：最终快照不得降级 + watertight + honest representation + AP242 + 导出字节 > 0；当前产品默认 PASS，pre-fix 0f8e5cc 上 schema/degraded 红（负向对照） |
| 仪器 | `check_degraded` 新增 dict 形式 `{'snapshot':'last','expect':bool}`（向后兼容；旧布尔形式行为不变）——旧实现全文档扫描第一个 degraded flag，多特征流水线会读到 snapshot 0 而恒判 LIE |

### 6.2 三个用例按 Lead 授权加强（只增不减）

| case | 加强内容 | 当前构建 | pre-fix 负向对照 |
|---|---|---|---|
| `C-AUDIT-M22-cli-82` | CLI 之外新增输出结构断言：chassis manifest 必须含 `unit_volume_mm3` / `density_source` / `unique_step_files`，33 个 STEP parts 目录与统一装配 STEP 存在 | PASS（两构建） | **LIE**（0f8e5cc manifest 无这些字段）✓ |
| `C-AUDIT-R04-handle-growth` | `max_growth` 5 → **0** | PASS（两构建） | pre-fix 也 growth=0 → **无法构造**，如实留在 gaps |
| `C-AUDIT-D02-errata` | `contains "D17"` → Contract v3.1 四个正文标记 + `tools/docs_gate/errata_checks.json` 存在 | PASS | **LIE**（v1 冻结仓库树 bd767e2 上全部红；historical repo replay artifact）✓ |

### 6.3 负向对照台账更新（`docs/evidence/gate_s/negative_controls.json` v2）

- **157 条对照 / 59 个 register**（146 frozen_v1_baseline + 10 fresh_proven_red + 1 historical_repo_replay）；
  条数 157 ≥ 覆盖 63 ✓，逐 register 59/63。
- 剩余 **4 个 gaps**：`M08`（冻结 `face_id_stable` 断言在 pre-fix 上恒真，WP-I1 raw 证据显示 8 个语义面移动而 id 列表仍 1..21）、
  `M17`（契约 D9/D10 单向桥**设计内**的 501，不是缺陷；Lead 裁决不加强）、
  `M25`（产品库建设**范围决议**，register coverage=none；Lead 裁决不加强）、
  `R04`（30 循环 handle 探针看不到泄漏路径，加强后 pre-fix 也绿）。逐条理由/证据/建议见台账 `gaps`。
- D02/M23 这类 repo/ledger 用例的唯一可行负向对照是 **historical repo replay**（`git show bd767e2:<path>` 求值 repo_check），
  因为 `proven_red` 的 CaseRunner 读主工作树、无法回到历史仓库树。

### 6.4 最终 full（冻结 master）后的硬门口径

WP-SLIE 修复合并后（`a881a35` 产品源码）最终 full 实测：产品默认 S-lie 从 6 → 5（S16 改判）→ **0（WP-SLIE 修复）**；
解析构建 S 类残余 **2**（`B-C-fillet-default`、`C-LEAD-1-fillet-default-step`，映射 WP-S2，D-034 披露项）。
最终 `report_final.json`：产品默认 S 类 LIE=0 → **D-034 硬门 PASS**（exit 0）；整体 15 条产品默认 LIE 全部是非 S 的既有 open register，
逐条见 `REPORT.md` §3.6。
