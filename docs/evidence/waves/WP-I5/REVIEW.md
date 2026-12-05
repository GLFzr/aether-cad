# WP-I5 独立审查报告（REVIEW.md）

- 审查对象：`task/WP-I5` 分支 @ `9f4e1eb`，worktree `G:/newcad/.worktrees/WP-I5`
- 声明基线：`master@7d0ed2d`；已确认 `7d0ed2d` 是 HEAD 的祖先（merge commit `da584a0` 的 parents =
  `85590f5 + 7d0ed2d`），"已 merge master@7d0ed2d" 属实。
- 审查时间：2026-12-06 02:52–03:12（+08:00）。**审计期间 Lead 仍在并发合并其它 WP，`master` 从
  `7d0ed2d` 前进到 `30b9899`、再前进到 `0b5bcb2`**；本报告所有 diff/基线结论按声明的 `7d0ed2d` 计算。
- 审查方式：无项目历史记忆；只读代码 + 复跑判据 + 破坏性验证。**审查过程未修改产品代码/资产/测试、
  未提交**：破坏性实验全部用 `git checkout --`/目录搬移复原，审查结束 `git status --short` 为空，无新增
  未跟踪文件；仅新增本文件。
- 声称判据：`packaged_app_runs_offline`（无需 Node/Vite/网络即可启动并在浏览器打开 UI；交付形态 =
  预构建 UI 内嵌进单文件 `aether-app.exe`）。

---

## ① 判定

**可信（阻塞项 0 条）。** 判据 `packaged_app_runs_offline` 成立，且被本审查独立复现，不是"作者自说自话"：

1. 判据测试 `cargo test -j 1 -p aether-app --test wp_i5_offline_ui` **4/4 通过**；`--lib` 17/17 通过。
2. 自己用空环境独立启动真实二进制（`env -i SystemRoot='C:\Windows' PATH='' ... --serve 18787 --ui`）：
   `GET /` → 200 `text/html`，body 为真实 UI（真标题 + `id="root"`，552 B）；`/assets/*` 两个资产 200 且
   **与本 worktree 的 `apps/workbench-ui/dist` 逐字节 `cmp` 相同**；`/api/health` 仍 200；未知路由 404；
   各类路径穿越（`/../`、`%2e%2e`、`..%5c`）全部 404；进程结束后端口关闭。
3. 独立用 headless Edge 在 7878 端口渲染，得到 PNG 与作者证据 `wp_i5_ui_7878.png`
   **sha256 完全相同**（`74524221d543…`）：截图证据真实、可复现，UI 在内核在线时确实渲染成功。
4. 破坏性验证：dist 缺失 → 3/4 红且有显式 `cargo:warning`；关闭 `/` 路由 → 判据红；改坏 index.html
   标题字节 → 判据红。资产生成**不是**占位假绿。

**但**有 3 条非阻塞问题必须在 Lead 知悉（详见 §4）：
- **P2（测试弱点，最严重）**：判据测试里的"字节一致"断言实际只比较**长度**、且是自指比较
  （HTTP body 与内嵌常量同源，恒真）。我实测把 JS **内容**改坏（长度不变）后 **4/4 仍全绿**。
  "真实 UI 字节"目前只靠作者一次性手工 sha256 比对背书，没有回归保护。
- **P1（证据/可复现性）**：仓库对 `apps/workbench-ui/dist/**` 没有固定 EOL，`core.autocrlf=true` 的标准
  Windows 检出会把资产变成 CRLF；`build.rs` 用 `include_bytes!` 读工作区文件，因此实际打进二进制的字节
  与提交 blob/报告里的 sha256、`Content-Length: 539` **不一致**（本机实际是 552/741908/13827，sha 也变）。
  功能不受影响（浏览器渲染与作者截图逐位相同），但报告 §2.3 的"字节一致"证据在标准 Windows 检出上
  **不可复现**。
- **P3（用户文档陷阱）**：启动器/README 建议端口占用时改用 `7879`，但 UI 的 API base 是 Vite 构建期
  烘焙的 `127.0.0.1:7878`，换端口会得到"UI 能开、内核连不上"的工作台（作者自己的 7891 截图即证据）。

结论：**判据可信、可以合并**；建议合并前顺手处理 P1（一行 `.gitattributes`）与 P2（或至少在 REPORT 中
把"字节一致"改为"作者手工核验一次"），P3 改文案即可。

---

## ② 判据复跑表

| # | 检查项 | 命令 / 方法 | 实测（摘要） | 结论 |
|---|---|---|---|---|
| 1 | 判据测试 | `CARGO_TARGET_DIR=G:/newcad/target/wt/WP-I5 cargo test -j 1 -p aether-app --test wp_i5_offline_ui --offline` | `running 4 tests … 4 passed; 0 failed; 0 ignored … 0.58s`（`packaged_app_runs_offline` / `ui_is_served_from_embedded_bytes_only` / `packaged_ui_has_no_external_cdn_dependency` / `ui_handler_stays_out_of_the_api_namespace`） | 通过 |
| 2 | 库单元测试（含 ui 模块 4 条） | `cargo test -j 1 -p aether-app --lib --offline` | `running 17 tests … 17 passed; 0 failed`（其中 `ui::tests::*` 4 条） | 通过 |
| 3 | 编译期内嵌 | 检查 `OUT_DIR/workbench_ui_assets.rs` + 二进制字符串 | `UI_BUNDLE_PRESENT: bool = true`；生成表 3 条 `include_bytes!("…/apps/workbench-ui/dist/…")`；二进制内存在真 UI 标题与 JS 字符串，**不存在**占位页正文（"not embedded in this build" 命中 0） | 真嵌入 |
| 4 | 空环境启动 | `env -i SystemRoot='C:\Windows' PATH='' target/debug/aether-app.exe --serve 18787 --ui`（我自己选的空闲端口） | 启动日志：`AETHER-CAD Workbench UI: http://127.0.0.1:18787/ (embedded in this binary, 3 assets …)`；`offline: no Node/Vite/npm/network …`；`listening on http://127.0.0.1:18787`；非 7878 端口有明确告警 | 通过 |
| 5 | `GET /` | `curl -sS -D- http://127.0.0.1:18787/` | `HTTP/1.1 200 OK`，`Content-Type: text/html; charset=utf-8`，`Content-Length: 552`；body 含 `AETHER-CAD Industrial Workbench …`、`<div id="root"></div>` | 真 UI |
| 6 | `/assets/*` 字节 | `curl -o js.bin … /assets/index-B52g5LG4.js`、CSS 同理；与 worktree dist `sha256sum`/`cmp` | JS `200 size=741908 type=text/javascript`，CSS `200 size=13827 type=text/css`；`cmp` 两者与 `apps/workbench-ui/dist/…` **完全一致**（sha256 `855e21…` / `2c012a…`，root `076f51…`） | 通过 |
| 7 | `/api/**` 不被 UI 吞 | `curl /api/health`、`/definitely-not-a-route`；测试内断言 `ui::serve("/api/health")==None` | health `200 {"kernel":"AETHER-KERNEL-L6","status":"ok"}`；未知路由 `404` | 通过 |
| 8 | 安全（路径穿越/任意读） | `curl --path-as-is /../Cargo.toml`、`/%2e%2e/Cargo.toml`、`/assets/../index.html`、`/assets/..%5c..%5cCargo.toml` | 全部 `404`。实现为**精确白名单查表**，运行时零文件系统读取；`..`/`\`/`//`/NUL 显式拒绝（`crates/aether-app/src/ui.rs:65-67,82-84,95`） | 无缺陷 |
| 9 | 浏览器真实渲染 | 我重新启动 7878（空环境）→ headless Edge `--screenshot` | 生成的 PNG 与 `docs/evidence/waves/WP-I5/wp_i5_ui_7878.png` **逐字节相同**（sha256 `74524221d5436008687197909d5094b5757c5a200ec5ad107462aca86e710b15`）；界面含绿色 `LIVE KERNEL 127.0.0.1:7878`、3D 视口、AST 面板、4D Replay | 可复现 |
| 10 | 外链/CDN 审计 | `grep -o -E 'https?://…' dist/*` | 仅 `http://www.w3.org/…`（XML/SVG 命名空间）、`https://react.dev/errors/`（React 报错文档链接，不自动请求）、`http://127.0.0.1:7878`（本机内核）。无任何 CDN 域；CSS 无 `url(http…)` | 无外网依赖 |
| 11 | 无 Node 前提 | `command -v node npm pnpm`（Linux/Git-Bash 侧）+ `powershell Get-Command node`（Windows 侧） | 三者均 NOT FOUND，Windows 侧同样为空。另核验 `Cargo.lock` 243 包、`tauri/wry/webview2-com/tao` = 0；本地 cargo registry 同类 crate = 0；WebView2 运行时 `158.0.4370.45` 已装；Edge/Chrome 路径存在 | 证据属实 |
| 12 | 改动面/越界 | `git diff --name-status 7d0ed2d...HEAD` | 30 个文件：`apps/desktop-shell/**`（新）、`apps/workbench-ui/{README.md,dist/**}`（新）、`crates/aether-app/{build.rs,src/ui.rs,tests/wp_i5_offline_ui.rs}`（新）、`crates/aether-app/src/{lib,main,server}.rs`（接线 +2/+90/+7 行）、`docs/evidence/waves/WP-I5/**`（新）。**其它产品 crate 0 改动；既有测试文件 0 改动**；契约/Gate-S 0 改动 | 合规 |
| 13 | fmt | `cargo fmt --all -- --check` | exit 0 | 通过 |
| 14 | 作者 workspace 日志算术核验 | 解析 `evidence/workspace_tests.txt` | `test result: ok` 套件 = 65，`passed` 合计 = 319；`FAILED` 套件 = 1（`aether-decompiler::wp_s10_determinism`，`0 passed; 1 failed`）——与 REPORT 完全一致 | 一致 |
| 15 | 冻结测试名复核 | `python docs/evidence/waves/WP-I5/verify_frozen_test_names.py evidence/workspace_test_list.txt` | `frozen 241 / listed 319 / missing 0 → RESULT: PASS` | 一致 |
| 16 | dist 与 src 版本一致 | 时间线 + 内容抽查 | `apps/workbench-ui/src` 自 `1b1eed2`（2026-12-02 18:33）后无提交；bundle 构建于 2026-12-02 23:23；bundle 含最新提交才有的字符串（`Syncing`、`Anchor sync failed`、`/api/anchors`）。`git diff 7d0ed2d...HEAD -- apps/workbench-ui/src` 为空。→ **当前 dist 与 src 版本一致**；但无自动校验和绑定（见 P4） | 一致（人工判定） |
| 17 | 报告的既有失败隔离说法 | 依赖面 + 改动面推理 | `aether-decompiler` 只依赖 `aether-contracts/aether-kernel/nalgebra/serde`，均未被本分支修改 → 该失败必为 master 既有。另：审计期间 master 前进到 `30b9899` 时该失败已被 **WP-S10 round 4**（"refuse to emit DSL for duplicate params"）修复，合并后预计消失 | 成立 |
| 18 | 报告 sha256 的真相 | `git cat-file blob HEAD:dist/... | sha256sum` vs worktree | blob(LF)：index `bd1967…`(539 B)/JS `62b87f…`(737977 B)/CSS `74982d…`(13826 B)，**与 REPORT/证据完全吻合**；worktree(CRLF)：`076f51…`(552 B)/`855e21…`(741908 B)/`2c012a…`(13827 B)。见 P1 | 证据只对 LF 检出成立 |

---

## ③ 破坏性验证记录

所有实验后均已复原；每次复原后用同一命令确认转绿。最终状态：`git status --short` 为空、`cargo fmt --check`
exit 0、判据 4/4 绿。

| 编号 | 破坏方式 | 复跑结果 | 结论 |
|---|---|---|---|
| **D1** | 把 `apps/workbench-ui/dist` 整体移走（模拟"内嵌资产生成缺失/为空"） | `cargo test` **exit 101**；构建成功（8.93s）并打印显式告警：`warning: aether-app@0.1.0: WP-I5: apps/workbench-ui/dist was not found — this binary serves the 'UI bundle not embedded' placeholder page…`；测试 **1 passed / 3 failed**：`packaged_app_runs_offline` panic @ `tests/wp_i5_offline_ui.rs:165`（"the binary was built without apps/workbench-ui/dist"）、`ui_is_served_from_embedded_bytes_only` @ `:253`、`packaged_ui_has_no_external_cdn_dependency` @ `:267` | **红，且是显式可见的失败**（不是占位假绿）——符合声明 |
| **D2** | 临时删掉 `crates/aether-app/src/ui.rs:24` `INDEX_ALIASES` 里的 `"/"`（关闭 `/` 路由；走 API 分支 → 404） | `cargo test` **exit 101**；`packaged_app_runs_offline` FAILED @ `tests/wp_i5_offline_ui.rs:172`（`assertion left == right failed: GET / must return 200`），`ui_handler_stays_out_of_the_api_namespace` FAILED @ `:287`；2 passed | **红**——判据确实依赖 `/` 真返回 UI |
| **D3a** | 把 `dist/assets/index-B52g5LG4.js` 中一个字符串字节改坏（`"Cannot reach AETHER kernel"` → `"…BETHER…"`，offset 232110，**文件长度不变**） | `cargo test` **exit 0，4/4 全绿** | **未变红 → 发现 P2**：`wp_i5_offline_ui.rs:219-225` 的"字节一致"只是长度断言且自指（HTTP body 由同一 `UI_ASSETS` 拷贝而来，理论上恒真），无法发现资产内容被替换/损坏 |
| **D3b** | 把 `dist/index.html` 标题中 1 字节改坏（`AETHER-CAD…` → `XETHER-CAD…`，offset 177，长度不变） | `cargo test` **exit 101**；`packaged_app_runs_offline` FAILED @ `tests/wp_i5_offline_ui.rs:179`（"GET / must return the real Workbench title"），`3 passed; 1 failed` | **红**——标题/root 断言是有效的真实内容校验（与 D3a 对比说明：只有 index.html 的语义断言能兜底） |
| 复原 | `git checkout -- <file>` / 目录搬回；最终全量复跑 | `4 passed`；`git status --short` 空；`cargo fmt --all -- --check` exit 0 | 复原干净 |

补充说明（非产品缺陷，仅记录实验现象）：D1 之后若用 `mv` 把 `dist` 搬回，目录 mtime 不变，cargo 的
`rerun-if-changed` 不认为变化，会继续复用"占位构建"产物（我的第一次 D3a 基线因此意外是红的）；用
`git checkout` 恢复文件（mtime 变化）后即正常重编。常规 `git checkout/fetch` 会改 mtime，无实际影响。

---

## ④ 问题清单（按严重度；未阻塞判据）

### P1【中】`apps/workbench-ui/dist/**` 未固定 EOL，报告里的 sha256 / `Content-Length` 在标准 Windows 检出上不可复现

- 证据：根 `.gitattributes` 只有 `*.md`、`tools/docs_gate/*` 的 LF 规则（`.gitattributes:1-7`），没有 dist
  规则；本机 `core.autocrlf=true`，检出后 dist 为 CRLF。`build.rs:107,113,161-168` 用 `include_bytes!` 直接
  读工作区文件，于是实际嵌入/服务的是 **CRLF 变体**：
  - 提交 blob：index 539 B（sha `bd1967…`）、JS 737977 B（`62b87f…`）、CSS 13826 B（`74982d…`）；
  - 本机 embedding/served：index 552 B（`076f51…`）、JS 741908 B（`855e21…`）、CSS 13827 B（`2c012a…`）。
  报告 §2.2/§2.3（`REPORT.md:79-106`）与 `evidence/curl_root_7891.headers.txt:3`（`Content-Length: 539`）
  记录的是 blob/LF 形态；证据 `.html` 文件本身检出后也变成 552 B，和 headers 里的 539 表面矛盾。
- 影响：证据不可复现、跨机器构建字节不同；`index-B52g5LG4.js` 这类 **content-hash 文件名在 CRLF 构建下
  与内容不再对应**（缓存/完整性语义失真）。功能无影响（我独立 headless 渲染得到的 PNG 与作者截图
  **逐位相同**，证明 UI 行为一致）。
- 建议：根 `.gitattributes` 增加 `apps/workbench-ui/dist/** -text`（或 `eol=lf`）；REPORT 的 sha/长度改用
  "按工作区字节"或明确注明"blob(LF)"。

### P2【中】判据测试的"字节一致"断言形同虚设（D3a 实证）

- `crates/aether-app/tests/wp_i5_offline_ui.rs:219-225`：
  `assert_eq!(asset.body.len(), embedded.bytes.len(), "…served byte-for-byte…")`。HTTP body 来自
  `crates/aether-app/src/ui.rs:99-101` 对同一 `UI_ASSETS` 的 `to_vec()`，两边同源 → **只可能因 serve 实现
  错误而不同，永远抓不到"资产内容被改坏/篡改"**。D3a（改坏 JS 内容、长度不变）4/4 绿。
- 影响：REPORT §2.1 第 4 条只声称"字节数一致"（字面没错），但 §2.3 的"逐字节一致"是手动 sha256 一次性
  核验；没有自动化回归。未来重新生成 dist 或误替换资产不会被判据发现（除非 `index.html` 的标题/root 被破坏）。
- 建议：build.rs 构建期计算 bundle 聚合 sha256 并让测试断言该常量；或加一条"读取 `apps/workbench-ui/dist`
  磁盘文件并与 HTTP/内嵌字节比对"的测试；至少把 index.html 全文与磁盘比对。

### P3【中低】非默认端口的"已知边界"与用户文档/启动器建议冲突，会得到内核连不上的工作台

- `apps/desktop-shell/README.md:20`："or run `aether-workbench.bat 7879` for another port"；
  `apps/desktop-shell/aether-workbench.bat:43-44`：端口占用时提示 `aether-workbench.bat 7879`。
  但 `apps/workbench-ui/src/config/runtime.ts:10,18` 的 API base 在 Vite 构建期烘焙为
  `http://127.0.0.1:7878`，换端口后 UI 能打开但内核连不上——作者自己的 `wp_i5_ui.png`（7891 端口）就是
  "Cannot reach AETHER kernel at http://127.0.0.1:7878/…"的红条截图。REPORT §3 #4 已承认边界并写
  "prefer 7878"，但面向用户的启动器/README 仍在建议 7879。
- 建议：把端口占用提示改成"换端口会导致 UI 连不上内核，请先释放 7878"；或后续实现运行时 API base
  注入（需前端改动 + Node 重建 dist）。

### P4【低】`dist` 入库与 `.gitignore` 的矛盾带来维护风险

- `.gitignore:10` 仍忽略 `/apps/workbench-ui/dist/`，靠 `git add -f` 跟踪（REPORT §1 #1 自述）。
  重新构建产生新的 hash 文件名时，新资产默认不被跟踪；fresh clone 上 `index.html` 引用的资产缺失 →
  判据会红（不是静默假绿，这点是好的），但 CI/审查容易踩。另外 dist 与 src 之间没有自动校验和绑定
  （只有一次性 `evidence/prebuilt_bundle_provenance.txt`），未来 src 改了而 dist 未重建不会触发门禁。
- 我的人工核对：当前 dist 与 src 版本一致（src 在 `1b1eed2` 后无提交；bundle 含最新提交字符串）。
- 建议：取消 dist 忽略（或加 `!apps/workbench-ui/dist/**`）；在 build.rs/门禁里加"dist 早于 src 最后
  修改时间则告警/红"。

### P5【低】`HEAD /` 的 Content-Length 语义不对

- `crates/aether-app/src/ui.rs:97-101` 对 HEAD 返回空 body，`crates/aether-app/src/server.rs:516-520` 统一写
  `Content-Length: {resp_body.len()}` → `HEAD /` 实测 `200`、`Content-Length: 0`，而 `GET /` 是 552。
  HTTP 语义要求 HEAD 的头部与 GET 一致（不带 body）。不影响浏览器主流程。
- 建议：HEAD 分支返回真实长度（可在 `serve` 里返回 `(status, mime, body, is_head)` 或让 server 对 HEAD
  写 `GET` 同长度）。

### P6【低】流程/交付物缺口（"四件套"字面缺 2 项）

- 无 `docs/evidence/waves/WP-I5/proven_red.json`；REPORT 的 §3 是 not_covered，未按
  `docs/NEXT_ROUND_PLAN_V3.md` §3 模板给"proven-red（commit sha / 用例名 / 修复前输出摘要）"。
  `tools/gate_s/cases/` 也没有 WP-I5 用例（该目录是全局 3 个文件，可能不适用于此类前端 WP）。
- 说明：对"新功能从无到有"型 WP，proven-red 的合理素材是"改前 `GET /` = 404"；REPORT §5 仅在文字里
  提到，未记录修复前 commit 的原始输出。属流程瑕疵，不涉及判据真假；请 Lead 按惯例裁决是否要求补。
- 相关位置：`docs/NEXT_ROUND_PLAN_V3.md:69-77`（四件套）、`:176-184`（§5.1/§5.2）、
  `docs/evidence/waves/WP-I5/REPORT.md:152-165`（§3 实际写的是 not_covered）、
  `docs/evidence/waves/WP-I5/REPORT.md:194-207`（§5 只在文字里提到"改前 GET / 404"）。

### P7【极低】注释与生成顺序相反

- `crates/aether-app/src/ui.rs:39-40` 注释称 "`index.html` first for the real bundle because `assets/` sorts
  after it"；实际生成表顺序是 `assets/index-B52g5LG4.js` → `assets/index-BQiYSRel.css` → `index.html`
  （`assets` < `index.html`）。仅注释错误。

### P8【低】少量证据文件瑕疵（结论本身已由我独立证实）

- `docs/evidence/waves/WP-I5/evidence/no_node_toolchain.txt:14-17` 的"Windows 侧无 node"探针实际输出是
  `pwsh: command not found`（探针自身失败，不构成证据）。我已独立确认本机 node/npm/pnpm 均不存在、
  Windows `Get-Command node` 为空——**结论为真，但该行证据无效**。
- `REPORT.md:79-80` 把 `curl_root_7891.headers.txt`（7891 的 headers）与 `curl_root_7878.html`（7878 的 body）
  混引；两个 html 实际相同、内容无矛盾，属命名/引用糙。
- `evidence/prebuilt_bundle_provenance.txt:17-23` 的文件大小/时间戳是 LF 检出时期的，重述时未注明检出形态
  （与 P1 同源）。
- `REPORT.md:179-192` §4 的改动清单数字过时/手抄不准：`src/main.rs | 54 +++++++++-`、`src/server.rs | 8 +++`
  与最终 diff 实际 `+90` / `+7` 不符（`git diff --numstat 7d0ed2d...HEAD` 实测；其余 build.rs 182、
  ui.rs 158、tests 290 与报告一致）。不影响"改动面在 scope 内"的结论。

### P9【低】（作者已自认）release 产物未验证

- REPORT §3 #5 自认证据全部基于 debug 二进制（`target/.../debug/aether-app.exe`，7 748 608 B），
  `cargo build -p aether-app --release` 只是文档命令。release 仅需 Rust、离线可做；建议合并前至少构建
  release 并对 release 目标跑一次 `wp_i5_offline_ui`，否则"交付形态 = 单文件 exe"的最外层产物未实测。
  同理 `--open` 没有自动化或人工复跑记录（我只做了静态安全审查）。
- 位置：`docs/evidence/waves/WP-I5/REPORT.md:160`、`apps/desktop-shell/README.md:26-31`。

### P10【信息】作者 6 项 not_covered 的"真不可行 vs 偷懒"复核

| 未做项 | 我的复核 | 评价 |
|---|---|---|
| Tauri v2 原生壳 | 独立核验：`Cargo.lock` 243 包中 `tauri/wry/webview2-com/tao` = 0；本地 registry 同类 = 0；WebView2 运行时 `158.0.4370.45` 已装；写 scope 不含根 `Cargo.toml`/`Cargo.lock`。要引入需大依赖树 + 联网拉 crate，且改 workspace 锁文件超 scope | **真约束，非偷懒**（独立 crate 路线理论可行，但明确超出本 WP 允许写入范围；解锁路径已写入 README） |
| Electron 壳 | 本机 node/npm/pnpm 均不存在，无法安装/下载 Electron 运行时而与"离线"目标相反 | **真不可行** |
| PWA manifest | 需要 `pnpm build` 重建 dist，无 Node | **真不可行** |
| 非 7878 端口 API base 注入 | Vite 构建期烘焙（已读 `runtime.ts:10,18`），无 Node 无法改 bundle；替代（默认 7878 + 明确告警）已做，但文档有 P3 问题 | **技术约束成立**，文档需修 |
| release exe | 仅 Rust 可做，属"时间预算"性的省略，有自认 | **可接受但建议补**（见 P9） |
| UI vitest/Playwright | 需 Node；且本 WP 未改任何 UI 源码（相对 base 零改动），未跑可接受 | **成立** |

---

## ⑤ 未验证处（明确"未验证"，不猜测）

1. **clippy**：REPORT 称 `cargo clippy -j 1 -p aether-app --all-targets -- -D warnings` exit 0，我**未复跑**
   （审计期间同机有多个其它 agent 的 cargo 构建在跑，避免再叠加一次全量 clippy 重编译），也没有 clippy 证据文件。
2. **aether-app 全部集成测试（12 个 test target）未复跑**；我只复跑了 `--lib`（17 pass）与
   `wp_i5_offline_ui`（4 pass）。报告声称全绿，未独立验证。
3. **`--features occt` 变体**下未跑 `wp_i5_offline_ui`（项目纪律通常要求默认/occt 两后端；本 WP 改动在
   HTTP/UI 层，与内核 feature 无关，但未实测）。
4. **全量 workspace 测试未复跑**；改为对作者日志做算术核验（65 ok / 319 passed / 1 failed 套件，与报告一致），
   并用"依赖面未变"推理证明该失败为 master 既有。审计期间 master 已把该失败修掉（WP-S10 round 4），
   但**合并到当前 master 后的整树测试我未跑**（属 Lead 合并门禁）。
5. **`--open` 未实跑**（会真的弹出 Edge/Chrome 窗口）：只做静态安全审查——URL 由 `u16` 端口拼成
   `http://127.0.0.1:<port>/`，无任何用户可控字符串进入命令行，候选浏览器路径硬编码，无外网 URL、
   无路径注入、无任意文件读。另有一个低级别小风险（未实测）：监听就绪探测若在服务端 bind 失败前
   命中"别的本地进程已占用该端口"，会先把浏览器打开到那个进程；随后服务器 `exit(1)`。
6. **未在真正断网（防火墙/无网卡/断 DNS）环境运行**：离线证据 = 无 Node + `env_clear`+`PATH=""` + 静态
   外链审计（无 CDN）+ 仅 loopback；测试本身不阻断网络栈，也不执行/检查 JS 运行时的网络请求。
7. **dist 是否由当前 src 经 Vite 构建的密码学证明未取得**（无 Node，无法重算 content hash）；只做了时间线
   + 最新源码字符串存在性核对。
8. **Gate-S**：无 WP-I5 用例，未评估 Gate-S 覆盖；`cases/` 目录为全局三文件，是否适用本 WP 未裁决。
9. **合并层面**：`master` 在审计期间从 `7d0ed2d` 前进到 `0b5bcb2`。我核对了 `7d0ed2d..master` 未改
   `crates/aether-app/src/{lib,main,server}.rs` 与 `Cargo.toml`（只新增测试/夹具），与本分支改动文件不重叠，
   **冲突风险低，但合并后的冲突解决与整树门禁未验证**（Lead 职责）。
10. **`git cat-file`/worktree 的 CRLF 差异**导致我复跑得到的 sha/长度与 REPORT 不同（见 P1）；REPORT 的
    LF 形态 sha 本身我已逐字节核对正确，但"作者最终在 rebase/merge 后重跑时嵌入的确切字节"无法从证据反推。

---

## 审查环境与复原声明

- 工作树：`G:/newcad/.worktrees/WP-I5`；HEAD `9f4e1eb`；审查开始/结束 `git status --short` 均为空。
- 构建目录沿用作者私有 `G:/newcad/target/wt/WP-I5`（未新建目标目录）；全部 cargo 命令 `-j 1 --offline`。
- 破坏性实验涉及的 3 个文件/目录（`dist/index.html`、`dist/assets/index-B52g5LG4.js`、
  `crates/aether-app/src/ui.rs`、`apps/workbench-ui/dist` 目录）均已用 `git checkout --` / 目录搬移复原；
  最终判据 4/4 绿、`cargo fmt --all -- --check` exit 0、二进制内为真 UI（无占位页）。
- 本审查**未提交任何 commit、未修改任何产品代码/资产/测试**，只新增本 `REVIEW.md`。
