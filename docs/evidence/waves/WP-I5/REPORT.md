# WP-I5 — 前端交付 / 桌面壳（M19，档 3）执行报告

- 分支：`task/WP-I5`（worktree `G:\newcad\.worktrees\WP-I5`）。历史：开发期基线 `dca095a` → 完成后 rebase 到 `master@1db3c0a` 并在新基线重跑全部门禁 → 再 merge `master@7d0ed2d`（WP-S13 文档门禁，代码零重叠；合并后复核 acceptance 4/4 与 `tools/docs_gate/check.py` 均 PASS）
- 判据：`packaged_app_runs_offline` —— 不需要 Node/Vite/网络即可启动程序并在浏览器打开 Workbench UI
- 结论：**绿灯**（内部集成测试 4/4 通过；HTTP 级 `GET /` 200 + 真实 UI；`env -i PATH=''` 下启动并渲染成功）

三数（统计口径见 §5）：**fixed = 3 · resolved = 5 · not_covered = 6**

---

## 1. 交付形态（做了什么 / fixed）

**交付形态 = 预构建静态资源内嵌的单文件可执行程序 + 浏览器 app 模式桌面壳（双击 bat 启动）。**
不是安装包，也不是 Tauri/Electron 原生壳（理由与证据见 §3）。

| # | 交付物 | 位置 | 说明 |
|---|---|---|---|
| 1 | UI 预构建资源入库 | `apps/workbench-ui/dist/`（3 文件，737 977 B JS + 13 826 B CSS + 539 B HTML） | `dist/` 原本被 `.gitignore` 忽略；因为交付机**没有 Node**（证据 `evidence/no_node_toolchain.txt`），按"静态资源预构建"路线 `git add -f` 入库，作为唯一 UI 产物 |
| 2 | 编译期内嵌 | `crates/aether-app/build.rs`（新增） | 递归遍历 `apps/workbench-ui/dist/**`，生成 `include_bytes!` 资产表（`UI_ASSETS` / `UI_BUNDLE_PRESENT`），附扩展名→MIME 映射；`dist` 缺失时嵌入显式占位页并让判据测试变红（绝不静默假绿） |
| 3 | 内嵌 UI 托管 | `crates/aether-app/src/ui.rs`（新增） | `GET/HEAD` 的 `/`、`/index.html`、`/ui`、`/ui/` → `index.html`；`/assets/*` → 精确字节与 MIME；`/api/**` 永不拦截；拒绝 `..`、反斜杠、`//` |
| 4 | HTTP 接线 | `crates/aether-app/src/server.rs`（+5 行） | `dispatch_http` 在 `OPTIONS` 之后、API 路由之前调用 `ui::serve`，保留既有 404/JSON 语义 |
| 5 | CLI | `crates/aether-app/src/main.rs` | `--serve <port>` 默认即托管 UI；新增 `--ui`（显式意图，默认行为不变）；新增 `--open`（监听就绪后用 Edge/Chrome `--app=` 开无地址栏窗口，无 Chromium 时退回默认浏览器）；非 7878 端口打印 API base 烘焙提示 |
| 6 | 双击桌面壳 | `apps/desktop-shell/aether-workbench.bat` + `README.md`（新增） | 双击即 `aether-app --serve 7878 --ui --open`；找不到 exe 时提示 `cargo build -p aether-app --release` |
| 7 | 前端说明 | `apps/workbench-ui/README.md`（新增） | 交付形态、重构建方式（需 Node）、`VITE_BACKEND_URL` 语义 |

**判据测试**：`crates/aether-app/tests/wp_i5_offline_ui.rs`（新增，4 条，其中验收条名为
`packaged_app_runs_offline`）。既有测试与断言**零改动**（`git status` 只显示新增文件与 3 个源文件的小幅接线）。

---

## 2. 验收证据（命令 + 输出）

### 2.1 判据测试：`packaged_app_runs_offline`

```bash
cd /g/newcad/.worktrees/WP-I5
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-I5
cargo test -j 1 -p aether-app --test wp_i5_offline_ui
```

原始输出：`evidence/acceptance_packaged_app_runs_offline.txt`

```
running 4 tests
test ui_handler_stays_out_of_the_api_namespace ... ok
test ui_is_served_from_embedded_bytes_only ... ok
test packaged_ui_has_no_external_cdn_dependency ... ok
test packaged_app_runs_offline ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.59s
```

该测试**不依赖 node**，且是"真离线"证明：它用 `Command::env_clear()` + `PATH=""` 启动真实打包
二进制（`env!("CARGO_BIN_EXE_aether-app")`），工作目录指向一个**不含 `apps/workbench-ui/dist`** 的临时目录，
再用裸 TCP socket 发 `GET /`，断言：

1. `200` + `text/html; charset=utf-8`；
2. body 含真实 UI 标题 `AETHER-CAD Industrial Workbench` 与 `id="root"`，且不含占位页文案；
3. `index.html` 不含任何 `http://`/`https://` 绝对 URL（无 CDN/外链）；
4. `index.html` 引用的每个 `/assets/*` 都能 200 且字节数与内嵌表一致（JS 为 `text/javascript`）；
5. 同时段 `GET /api/health` 仍 200（无回归），未知路由仍 404（UI 不吞 API 命名空间）。

### 2.2 无 Node、无环境变量启动 + `GET /`

```bash
EXE=G:/newcad/target/wt/WP-I5/debug/aether-app.exe
env -i SystemRoot='C:\Windows' PATH='' "$EXE" --serve 7878 --ui
curl -sS -D- http://127.0.0.1:7878/ -o /tmp/root.html
```

服务端日志（`evidence/server_start_offline_7878.txt`）：

```
AETHER-CAD Workbench UI: http://127.0.0.1:7878/ (embedded in this binary, 3 assets; UTF-8 HTML + content-hashed JS/CSS, --ui)
offline: no Node/Vite/npm/network is required or contacted by this server
AETHER-CAD Live Kernel Server listening on http://127.0.0.1:7878
```

HTTP 响应（`evidence/curl_root_7891.headers.txt` / `curl_root_7878.html`）：

```
HTTP/1.1 200 OK
Content-Type: text/html; charset=utf-8
Content-Length: 539
Vary: Origin
Connection: close
```

```html
<!doctype html>
<html lang="en" class="dark">
  <head>…<title>AETHER-CAD Industrial Workbench (STEP AP242 / 4D Constructive Sense)</title>
    <script type="module" crossorigin src="/assets/index-B52g5LG4.js"></script>
    <link rel="stylesheet" crossorigin href="/assets/index-BQiYSRel.css"></head>
  <body …><div id="root"></div></body>
</html>
```

资源字节一致性（`evidence/prebuilt_bundle_provenance.txt`，`sha256sum` 对比 dist 与 HTTP 响应体）：

```
62b87f1c00e7490fcef2e2500ba1c98d1d4248762cc827a689dca6fe99fea6af  /tmp/wp_i5_ui.js
62b87f1c00e7490fcef2e2500ba1c98d1d4248762cc827a689dca6fe99fea6af  apps/workbench-ui/dist/assets/index-B52g5LG4.js
http_code=200 size=737977 type=text/javascript; charset=utf-8   # GET /assets/index-B52g5LG4.js
http_code=200 size=13826  type=text/css; charset=utf-8          # GET /assets/index-BQiYSRel.css
```

### 2.3 浏览器实际渲染（headless Edge，端口 7878，服务端仍是空环境启动）

`wp_i5_ui_7878.png` —— 顶部状态条为绿色 `LIVE KERNEL 127.0.0.1:7878`，左侧 AETHERSCRIPT AST
编辑器、中间 3D 视口（网格 + 坐标轴）、右侧参数/锚点面板、底部 4D Replay 时间轴全部渲染，无"无法连接内核"横幅。
对照 `wp_i5_ui.png` 是同一二进制在 7891 端口（UI 正常加载，但 UI 内编译期烘焙的 API base 仍指向
7878，故出现连接提示）——这也正是 §3 第 4 条"端口烘焙"已知边界的直观证据。

### 2.4 既有测试 / 门禁回归（未改既有 241 条默认测试）

| 门 | 命令 | 结果 |
|---|---|---|
| fmt | `cargo fmt --all -- --check` | exit 0 |
| clippy | `cargo clippy -j 1 -p aether-app --all-targets -- -D warnings` | exit 0（0 error） |
| aether-app 全量测试 | `cargo test -j 1 -p aether-app --no-fail-fast` | exit 0（lib 17 + 全部集成目标全绿，含新增 4 条） |
| 默认 workspace 套件（最终基线 1db3c0a） | `cargo test -j 1 --workspace --no-fail-fast` | **65 suite / 319 passed / 0 failed**，另有 **1 个与 WP-I5 无关的既有失败**（`aether-decompiler::wp_s10_determinism`，见下）；日志 `evidence/workspace_tests.txt`，汇总 `evidence/workspace_tests_summary.txt` |
| 既有失败隔离证明 | `git diff --stat master...task/WP-I5 -- crates/aether-decompiler crates/aether-lang` | 输出为空 = 该 crate 与 master 逐字节一致，失败属 master 既有问题（WP-S2×WP-S10 交互），不在 WP-I5 改动面内；详见 `evidence/preexisting_master_failure.txt` |
| 冻结测试名台账 | `docs/evidence/waves/W0/test_names_default.txt`（241 条）逐条存在 | **frozen 241 / listed 319 / missing 0 → PASS**；`evidence/frozen_test_names_check.txt`（校验脚本 `verify_frozen_test_names.py`，`--list` 原始输出 `evidence/workspace_test_list.txt`） |
| 开发期基线对照 | 同一命令在 rebase 前的 dca095a 上运行 | 59 suite / 294 passed / 0 failed 全绿（说明失败是 master 新提交引入，而非本 WP） |
| 文档门禁（合并后复核） | `python tools/docs_gate/check.py` | PASS（exit 0）；本 WP 不写 `README.md`/`CAPABILITY_SCOPE.md` 的 AUTO 数字块，不会影响该门禁 |

补充说明：`cargo test --workspace -- --list` 在最终基线上得到 319 条测试名，是"241 条基线 + 后续各 WP
已合入的测试 + 本 WP 新增 4 条"；本 WP 只新增测试文件，不修改任何既有测试源文件（见 §4 改动清单）。
另：rebase 时 master 已推进到 1db3c0a；此后 master 又前进了 docs-gate 相关提交（7d0ed2d，仅文档/门禁脚本，
与本 WP 改动面不相交），故最终验证固定记录在 1db3c0a 上。

### 2.5 证据文件索引（`docs/evidence/waves/WP-I5/`）

| 文件 | 内容 |
|---|---|
| `wp_i5_ui_7878.png` | headless Edge 在离线服务（7878）上渲染的真实 UI（内核连接为绿） |
| `wp_i5_ui.png` | 对照：同一二进制在 7891 端口，UI 加载正常但 API base 仍指 7878（边界证据） |
| `evidence/acceptance_packaged_app_runs_offline.txt` | 判据测试原始输出（4 passed） |
| `evidence/server_start_offline_7878.txt` | `env -i PATH=''` 启动日志（"embedded … 3 assets"） |
| `evidence/curl_root_7891.headers.txt` / `curl_root_*.html` | `GET /` 的 200 响应头与 body |
| `evidence/prebuilt_bundle_provenance.txt` | dist 预构建来源、文件时间戳、sha256、外链审计 |
| `evidence/no_node_toolchain.txt` | 本机无 node/npm/pnpm 的探针输出（Windows 侧同样无 node） |
| `evidence/desktop_shell_probe.txt` | Tauri/Electron/浏览器 app-mode 的可行性证据 |
| `evidence/workspace_tests.txt` / `workspace_tests_summary.txt` | workspace 默认套件原始日志与汇总（59 suite / 294 passed / 0 failed） |
| `evidence/workspace_test_list.txt` / `frozen_test_names_check.txt` | `--list` 原始输出与冻结 241 测试名核对结果 |
| `evidence/preexisting_master_failure.txt` | master 既有失败（aether-decompiler）不在 WP-I5 改动面内的隔离证明 |
| `verify_frozen_test_names.py` | 冻结测试名核对脚本（可重跑） |

---

## 3. 未做项与带证据的结论（not_covered）

| # | 未做项 | 结论 | 证据 |
|---|---|---|---|
| 1 | **Tauri v2 原生壳**（`aether-workbench.exe`，无浏览器） | **推迟，非不可行**：技术上可编译（WebView2 运行时 158.0.4370.45 已安装），但需要把 `tauri`/`tauri-build`/`wry`/`webview2-com…` 加入 **workspace 根 `Cargo.toml` + `Cargo.lock`**，超出本 WP 允许写入范围（`apps/**` + `crates/aether-app/**` 的 UI 托管接线）；且会给他人的构建引入一个大型依赖树。解锁路径已写入 `apps/desktop-shell/README.md`（独立 crate `apps/desktop-tauri/`，`frontendDist` 指向 `../workbench-ui/dist`，由管 `Cargo.lock` 的 WP 执行） | 本机 cargo registry 中 `tauri*`/`wry*`/`webview2-com*` crate 数 = **0**；`Cargo.lock` 共 243 包无 GUI 壳；`evidence/desktop_shell_probe.txt` |
| 2 | **Electron 壳** | **拒绝**：需要 Node/npm 下载约 100 MB Electron 运行时，本机无 Node（`node/npm/pnpm` 全部 command not found），与"打包程序离线运行"目标相反 | `evidence/no_node_toolchain.txt`、`evidence/desktop_shell_probe.txt` |
| 3 | **PWA manifest / 可安装性** | **未做**：需要重建 `dist`（无 Node），既有 `index.html` 无 manifest 链接。当前以"浏览器 `--app=` 无地址栏窗口"替代桌面应用观感 | `evidence/no_node_toolchain.txt`；`dist/index.html` 中无 `manifest` 字样 |
| 4 | **非 7878 端口的 API base 自动注入** | **未做，已知边界**：`src/config/runtime.ts` 用 `import.meta.env.VITE_BACKEND_URL` 在 Vite 构建期烘焙（默认 `http://127.0.0.1:7878`），二进制无法在无 Node 的情况下改写。替代：`--serve 7878` 为默认与启动器默认值；其它端口启动时打印明确告警；重构建方法写入两个 README | `evidence/curl_root_7891...`（7891 下 UI 加载但连 7878）、`src/config/runtime.ts:10,18` |
| 5 | **release profile exe 产物** | **未产出**：证据均用 `debug` 二进制（同一代码路径）；`cargo build -p aether-app --release` 是文档交付命令，单机 `-j 1` 全量 release 编译时间不在本 WP 预算内 | `target/wt/WP-I5/debug/aether-app.exe`（7 643 648 B）；§2 所有命令 |
| 6 | **UI 视觉/交互回归（vitest / Playwright）** | **未跑**：需要 Node（`pnpm test`）；由前端 WP/有 Node 的环境执行。本次以 headless Edge 截图 + 资源字节一致性作为替代证据 | `wp_i5_ui_7878.png`；`apps/workbench-ui/package.json` 的 `test` 脚本 |

附加已知约束（非缺陷、已文档化）：`apps/workbench-ui/dist` 为入库的预构建产物，前端任何改动都必须由有
Node 的环境重新 `pnpm build` 并重建 `aether-app`；`build.rs` 一旦检测不到 `dist/index.html` 会在运行时
提供显式占位页，判据测试随即失败（失败模式是"红"而不是"假绿"）。

---

## 4. 红线合规

| 红线 | 状态 | 证据 |
|---|---|---|
| 不改既有 241/188 测试、不放宽断言 | ✅ 既有测试文件 0 改动；仅新增 `crates/aether-app/tests/wp_i5_offline_ui.rs` | `git status --short` 只有新增文件 + 3 个源文件接线；冻结测试名逐条核对见 §2.4 |
| 只改 `apps/**`、`crates/aether-app/**`（UI 托管接线）、新测试、`docs/evidence/waves/WP-I5/**` | ✅ 改动集合见下 | `git diff --stat master...task/WP-I5` |
| 不碰契约、`tools/gate_s/**` | ✅ 0 改动 | 同上 |
| 不提交 master，只提交 `task/WP-I5` | ✅ | 分支 `task/WP-I5`，master worktree 未动 |
| 不把"需要 node 才能跑"包装成"离线可用"；不用外网 CDN | ✅ 判据测试在 `PATH=""` 下跑真实二进制；内嵌资源对 CDN 域名的断言为 0 命中；index.html 无任何绝对 URL | `packaged_app_runs_offline`、`packaged_ui_has_no_external_cdn_dependency` |

改动清单（`git diff --stat master...task/WP-I5 -- . ':(exclude)apps/workbench-ui/dist'`）：

```
 crates/aether-app/src/lib.rs    |   2 +
 crates/aether-app/src/main.rs   |  54 +++++++++-
 crates/aether-app/src/server.rs |   8 +++
 + crates/aether-app/build.rs                 (new, 内嵌资产表生成)
 + crates/aether-app/src/ui.rs                (new, UI 托管)
 + crates/aether-app/tests/wp_i5_offline_ui.rs(new, 4 条判据测试)
 + apps/desktop-shell/{aether-workbench.bat,README.md} (new)
 + apps/workbench-ui/README.md                (new)
 + apps/workbench-ui/dist/**                  (预构建产物，git add -f 入库)
 + docs/evidence/waves/WP-I5/**               (new)
```

## 5. 三数口径与取值

- **fixed = 3**：本 WP 直接修复/补上的交付缺口
  1. `aether-app --serve` 的 `GET /` 原先 404（无 UI 根路径）→ 现在返回内嵌 UI；
  2. UI 原先只能靠 Vite dev server（需 Node/网络）打开 → 现在整包编译进二进制，离线可开；
  3. 终端用户原先无启动入口 → 现在 `--open` + 双击 `apps/desktop-shell/aether-workbench.bat`。
- **resolved = 5**：判据/证据链闭环项
  1. `packaged_app_runs_offline` 绿（空 PATH + 无 dist 工作目录 + 真实 TCP）；
  2. `GET /` 200 且含真实标题与 `id="root"`；
  3. `env -i PATH=''` 启动 + curl 成功（无 node 可执行）；
  4. headless Edge 在离线环境下真实渲染 UI 且内核连接为绿；
  5. fmt / clippy / aether-app 全量（含新增 4 条）绿；workspace 默认套件在最终基线上 65 suite·319 passed·0 failed（另有 1 个 master 既有失败已隔离证明与 WP-I5 无关）；冻结 241 测试名逐条存在（missing 0）。
- **not_covered = 6**：§3 表内 6 条（Tauri 壳、Electron 壳、PWA manifest、非 7878 端口 API base 注入、
  release exe 产物、UI vitest/Playwright 回归），每条均给了原因与可执行的解锁路径。
