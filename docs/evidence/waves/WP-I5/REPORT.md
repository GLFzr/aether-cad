# WP-I5 — 前端交付 / 桌面壳（M19，档 3）执行报告

- 分支：`task/WP-I5`（worktree `G:\newcad\.worktrees\WP-I5`）。历史：开发基线 `dca095a` → rebase `master@1db3c0a` → merge `master@7d0ed2d`（WP-S13 文档门禁）→ 审查整改（P1/P2/P3/P5/P7/P8）→ merge 最新 `master@73a61e8`（WP-S7 / WP-S10 round 5 等，代码零冲突）并在合并树上重跑全部门禁
- 判据：`packaged_app_runs_offline` —— 不需要 Node/Vite/网络即可启动程序并在浏览器打开 Workbench UI
- 结论：**绿灯**（独立审查结论"可信，0 阻塞"；审查整改后集成测试 **8/8** 通过；HTTP 级 `GET /` 200 + 标准检出字节；`env -i PATH=''` 下启动并渲染成功；破坏性复现 D3a 由"全绿"变为"构建失败"）
- 修订：本版为 **审查整改版**（P1 EOL 固定、P2 完整性指纹+负控、P3 端口文案、P5 HEAD 语义、§4 行数订正），整改明细见 §6

三数（统计口径见 §5）：**fixed = 3 · resolved = 6 · not_covered = 6**

---

## 1. 交付形态（做了什么 / fixed）

**交付形态 = 预构建静态资源内嵌的单文件可执行程序 + 浏览器 app 模式桌面壳（双击 bat 启动）。**
不是安装包，也不是 Tauri/Electron 原生壳（理由与证据见 §3）。

| # | 交付物 | 位置 | 说明 |
|---|---|---|---|
| 1 | UI 预构建资源入库 | `apps/workbench-ui/dist/`（3 文件，737 977 B JS + 13 826 B CSS + 539 B HTML） | `dist/` 原本被 `.gitignore` 忽略；因为交付机**没有 Node**（证据 `evidence/no_node_toolchain.txt`），按"静态资源预构建"路线 `git add -f` 入库，作为唯一 UI 产物。**EOL 已固定**：`.gitattributes` 增加 `apps/workbench-ui/dist/** -text`，使 blob/检出/内嵌/HTTP 字节在任意 Windows 检出下一致（P1） |
| 2 | 编译期内嵌 + 完整性指纹 | `crates/aether-app/build.rs`（新增） | 递归遍历 `apps/workbench-ui/dist/**`，生成 `include_bytes!` 资产表（`UI_ASSETS` / `UI_BUNDLE_PRESENT` / `UI_BUNDLE_SHA256`），每条含 `(path, mime, len, sha256_hex, bytes)`；用共享的 `src/sha256.rs`（零依赖）计算指纹，并在构建期对照**已提交的** `apps/workbench-ui/prebuilt.integrity.sha256` 校验，字节被改而不更新清单会**直接构建失败**（P2）；`dist` 缺失时嵌入显式占位页并让判据测试变红（绝不静默假绿） |
| 3 | 内嵌 UI 托管 | `crates/aether-app/src/ui.rs`（新增） | `GET/HEAD` 的 `/`、`/index.html`、`/ui`、`/ui/` → `index.html`；`/assets/*` → 精确字节与 MIME；`/api/**` 永不拦截；拒绝 `..`、反斜杠、`//`；新增 `verify_asset_integrity` / `verify_embedded_assets`（长度+SHA-256 双校验，P2） |
| 4 | HTTP 接线 | `crates/aether-app/src/server.rs`（+15/−4） | `dispatch_http` 在 `OPTIONS` 之后、API 路由之前调用 `ui::serve`，保留既有 404/JSON 语义；`HEAD` 现在返回与 `GET` 一致的 `Content-Length` 且不写 body（P5） |
| 5 | CLI | `crates/aether-app/src/main.rs` | `--serve <port>` 默认即托管 UI；新增 `--ui`（显式意图，默认行为不变）；新增 `--open`（监听就绪后用 Edge/Chrome `--app=` 开无地址栏窗口，无 Chromium 时退回默认浏览器）；非 7878 端口打印"**必须**是 7878"的烘焙提示（P3） |
| 6 | 双击桌面壳 | `apps/desktop-shell/aether-workbench.bat` + `README.md`（新增） | 双击即 `aether-app --serve 7878 --ui --open`；找不到 exe 时提示 release 构建命令；端口占用提示改为"先释放 7878（换端口会导致 UI 连不上内核）"（P3） |
| 7 | 前端说明 / 完整性工具 | `apps/workbench-ui/README.md` + `prebuilt.integrity.sha256` + `prebuilt-integrity.sh`（新增） | 交付形态、重构建方式（需 Node）、`VITE_BACKEND_URL` 语义、端口必须是 7878；`prebuilt-integrity.sh` 可离线校验（默认）或重建（`--write`，仅限有意重建后）清单 |

**判据测试**：`crates/aether-app/tests/wp_i5_offline_ui.rs`（新增，**8 条**，其中验收条名为
`packaged_app_runs_offline`）。既有测试与断言**零改动**（既有测试文件 0 改动；产品代码仅 3 个源文件接线）。

---

## 2. 验收证据（命令 + 输出）

### 2.1 判据测试：`packaged_app_runs_offline`

```bash
cd /g/newcad/.worktrees/WP-I5
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-I5
cargo test -j 1 -p aether-app --test wp_i5_offline_ui
```

原始输出：`evidence/acceptance_packaged_app_runs_offline.txt`（8 条测试全绿）

```
running 8 tests
test ui_handler_stays_out_of_the_api_namespace ... ok
test integrity_manifest_check_goes_red_on_tampered_entries ... ok
test packaged_ui_has_no_external_cdn_dependency ... ok
test ui_is_served_from_embedded_bytes_only ... ok
test committed_prebuilt_integrity_manifest_binds_the_embedded_bundle ... ok
test committed_dist_assets_match_the_build_time_fingerprints ... ok
test asset_integrity_check_goes_red_on_a_corrupted_byte ... ok
test packaged_app_runs_offline ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.60s
```

该测试**不依赖 node**，且是"真离线"证明：它用 `Command::env_clear()` + `PATH=""` 启动真实打包
二进制（`env!("CARGO_BIN_EXE_aether-app")`），工作目录指向一个**不含 `apps/workbench-ui/dist`** 的临时目录，
再用裸 TCP socket 发 `GET /`，断言：

1. `200` + `text/html; charset=utf-8`；
2. body 含真实 UI 标题 `AETHER-CAD Industrial Workbench` 与 `id="root"`，且不含占位页文案；
3. **字节级完整性（P2 整改后）**：`GET /` 与每个 `/assets/*` 的响应体长度 == 构建期 `len`、SHA-256 == 构建期
   `sha256_hex`、字节 == 编译器内嵌的 `asset.bytes`、且字节 == 提交在仓库里的 `apps/workbench-ui/dist/<path>`
   文件（companion helper `assert_served_asset_is_byte_exact`，不再只比长度）；
4. `HEAD /` 的 `Content-Length` == `GET /` 的 body 长度且自身不带 body（P5）；
5. `index.html` 不含任何 `http://`/`https://` 绝对 URL（无 CDN/外链），JS 资产 200 且 `text/javascript`；
6. 同时段 `GET /api/health` 仍 200（无回归），未知路由仍 404（UI 不吞 API 命名空间）。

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

HTTP 响应（`evidence/curl_root_7878.headers.txt` + `curl_root_7878.html`，同一请求的头与 body）：

```
HTTP/1.1 200 OK
Content-Type: text/html; charset=utf-8
Content-Length: 539
Vary: Origin
Connection: close
```

（这是**标准检出**下的真实字节：`.gitattributes` 的 `apps/workbench-ui/dist/** -text` 保证 blob/检出/
内嵌/HTTP 四者都是 539 B，不再是 CRLF 变体 552 B —— P1。）

```html
<!doctype html>
<html lang="en" class="dark">
  <head>…<title>AETHER-CAD Industrial Workbench (STEP AP242 / 4D Constructive Sense)</title>
    <script type="module" crossorigin src="/assets/index-B52g5LG4.js"></script>
    <link rel="stylesheet" crossorigin href="/assets/index-BQiYSRel.css"></head>
  <body …><div id="root"></div></body>
</html>
```

资源字节一致性（`evidence/http_offline_7878.txt` / `evidence/bundle_fingerprints.txt`，标准检出）：

```
62b87f1c00e7490fcef2e2500ba1c98d1d4248762cc827a689dca6fe99fea6af  HTTP GET /assets/index-B52g5LG4.js
62b87f1c00e7490fcef2e2500ba1c98d1d4248762cc827a689dca6fe99fea6af  apps/workbench-ui/dist/assets/index-B52g5LG4.js
74982d1b41cdbb2d1b75154d5af3a702f2c6369853af2b9b84ab73c641f160fa  HTTP GET /assets/index-BQiYSRel.css  == dist
bd1967282be6b231d124993f6ff7abdf894fb6da665ab9420d52c7060058d4b3  HTTP GET /  == dist/index.html
GET /              -> 200 539B    text/html; charset=utf-8   Content-Length: 539 (HEAD 同为 539, 无 body)
GET /assets/index-B52g5LG4.js -> 200 737977B text/javascript; charset=utf-8
GET /assets/index-BQiYSRel.css -> 200 13826B text/css; charset=utf-8
```

### 2.3 浏览器实际渲染（headless Edge，端口 7878，服务端仍是空环境启动）

`wp_i5_ui_7878.png` —— 顶部状态条为绿色 `LIVE KERNEL 127.0.0.1:7878`，左侧 AETHERSCRIPT AST
编辑器、中间 3D 视口（网格 + 坐标轴）、右侧参数/锚点面板、底部 4D Replay 时间轴全部渲染，无"无法连接内核"横幅。
对照 `wp_i5_ui.png` 是同一二进制在 7891 端口（UI 正常加载，但 UI 内编译期烘焙的 API base 仍指向
7878，故出现连接提示）——这既是 §3 第 4 条"端口烘焙"已知边界的直观证据，也是 P3 要求"端口必须是 7878"
的依据。

### 2.4 完整性指纹、清单与负控（P2 整改）

审查 D3a 实测：把 `dist/assets/index-B52g5LG4.js` 的一个字节改坏（**长度不变**）后，旧判据仍 **4/4 全绿**——
因为旧断言只把 HTTP body 长度与同源内嵌常量长度相比，永远抓不到"资产内容被替换/损坏"。整改后有三层证据：

1. **构建期指纹表**：`build.rs` 为每个资产生成 `(path, mime, len, sha256_hex, bytes)`，SHA-256 由共享的
   零依赖 `crates/aether-app/src/sha256.rs`（FIPS 180-4，NIST 测试向量）计算；另有聚合指纹
   `UI_BUNDLE_SHA256 = 5abd9748018a6eb433487120daf9ba5c96a54a713cdb9401c1ccb0e6b98a780b`
   （对有序 `(path,len,sha256)` 行取 SHA-256）。
2. **提交的独立清单**：`apps/workbench-ui/prebuilt.integrity.sha256`（3 行 sha256sum 记录）**不是构建产物**。
   `build.rs` 在构建期对照它校验，测试再对照它 + 磁盘 dist + HTTP body 三方核对；配套离线脚本
   `apps/workbench-ui/prebuilt-integrity.sh`（默认校验，`--write` 仅在有意重建后重新生成）。
3. **负控（可注入的坏资产）**：
   - `asset_integrity_check_goes_red_on_a_corrupted_byte`：对每个资产取中间字节 `^= 0x01`（长度不变），断言
     `verify_asset_integrity` 返回含 `sha256` 的错误，且验收测试用的同一个 helper 在 `catch_unwind` 下 panic；
     未损坏的 bundle 用同一 helper 仍通过。
   - `integrity_manifest_check_goes_red_on_tampered_entries`：篡改清单中一条 sha（长度不变）或删一条，均被
     `manifest_problems` 报出。

**破坏性复现（D3a 重放，证据 `evidence/d3a_corruption_replay.txt`）：**

```
# 改坏 JS 中间 1 字节，长度保持 737977
before sha256: 62b87f1c00e7490fcef2e2500ba1c98d1d4248762cc827a689dca6fe99fea6af
after  sha256: 035efcc3217e0176be3cc23125564c54f6c70ae36e9a2d2d208e066dc6140619
$ cargo test -j 1 -p aether-app --test wp_i5_offline_ui
error: failed to run custom build command for `aether-app v0.1.0`
  WP-I5: prebuilt Workbench UI integrity manifest mismatch ...
    asset 'assets/index-B52g5LG4.js' sha256 is 035efcc3...0619 on disk but 62b87f1c...a6af in the manifest
exit code: 101   <-- 红（整改前：4/4 全绿）
```

`git checkout -- apps/workbench-ui/dist` 复原（`.gitattributes -text` 保证取回规范 LF 字节）后，同一命令恢复
**8 passed / 0 failed**。

### 2.5 既有测试 / 门禁回归（未改既有 241 条默认测试）

| 门 | 命令 | 结果（整改后最终树，含最新 master 合并） |
|---|---|---|
| fmt | `cargo fmt --all -- --check` | exit 0 |
| clippy | `cargo clippy -j 1 -p aether-app --all-targets -- -D warnings` | exit 0（0 error） |
| aether-app 库单测 | `cargo test -j 1 -p aether-app --lib` | **23 passed / 0 failed**（含 ui 7 条 + sha256 3 条） |
| 判据测试 | `cargo test -j 1 -p aether-app --test wp_i5_offline_ui` | **8 passed / 0 failed** |
| 默认 workspace 套件（最终合并树） | `cargo test -j 1 --workspace --no-fail-fast` | **74 suite / 362 passed / 0 failed**（全部 `test result: ok`；此前基线里那个 `aether-decompiler` 既有失败已被 master 的 WP-S10 round 4 修掉）；日志 `evidence/workspace_tests.txt`，汇总 `evidence/workspace_tests_summary.txt` |
| 冻结测试名台账 | `docs/evidence/waves/W0/test_names_default.txt`（241 条）逐条存在 | **frozen 241 / listed 361（362 条名字，1 个跨 target 重名）/ missing 0 → PASS**；`evidence/frozen_test_names_check.txt`（`verify_frozen_test_names.py`，`--list` 原始输出 `evidence/workspace_test_list.txt`） |
| 文档门禁 | `python tools/docs_gate/check.py` | PASS（exit 0）；本 WP 不写 `README.md`/`CAPABILITY_SCOPE.md` 的 AUTO 数字块 |
| 完整性工具自检 | `bash apps/workbench-ui/prebuilt-integrity.sh` | 干净时 exit 0；篡改 1 字节后 exit 1（红） |

补充说明：`cargo test --workspace -- --list` 在最终合并树上得到 362 条测试名，是"241 条基线 + 后续各 WP
已合入的测试 + 本 WP 新增 8 条 + sha256 单测 3 条"；本 WP 只新增测试文件，不修改任何既有测试源文件
（见 §4 改动清单）。最终树 = 本分支 + merge 最新 `master@73a61e8`（WP-D1/I4/K6/W2b/S7/S10-r5 等，代码零冲突；
合并后重跑上表全部门禁）。

### 2.6 证据文件索引（`docs/evidence/waves/WP-I5/`）

| 文件 | 内容 |
|---|---|
| `wp_i5_ui_7878.png` | headless Edge 在离线服务（7878）上渲染的真实 UI（内核连接为绿） |
| `wp_i5_ui.png` | 对照：同一二进制在 7891 端口，UI 加载正常但 API base 仍指 7878（P3 边界证据） |
| `evidence/acceptance_packaged_app_runs_offline.txt` | 判据测试原始输出（8 passed） |
| `evidence/server_start_offline_7878.txt` | `env -i PATH=''` 启动日志（"embedded … 3 assets"） |
| `evidence/curl_root_7878.headers.txt` / `curl_root_7878.html` / `http_offline_7878.txt` | 标准检出下 `GET /`、`HEAD /`、assets、API 的 HTTP 证据（头与 body 同一请求） |
| `evidence/bundle_fingerprints.txt` | 每资产字节数 + sha256、聚合指纹说明 |
| `evidence/prebuilt_bundle_provenance.txt` | dist 预构建来源、EOL 固定、blob==worktree sha、完整性清单、外链审计 |
| `evidence/d3a_corruption_replay.txt` | P2 破坏性复现：改坏 1 字节 → 构建失败（红），复原 → 8/8 绿 |
| `evidence/no_node_toolchain.txt` | 本机无 node/npm/pnpm（Git Bash `command -v` + `where.exe` + Windows PowerShell 三路探针，均为可读输出） |
| `evidence/desktop_shell_probe.txt` | Tauri/Electron/浏览器 app-mode 的可行性证据 |
| `evidence/workspace_tests.txt` / `workspace_tests_summary.txt` | workspace 默认套件原始日志与汇总 |
| `evidence/workspace_test_list.txt` / `frozen_test_names_check.txt` | `--list` 原始输出与冻结 241 测试名核对结果 |
| `evidence/preexisting_master_failure.txt` | 历史：rebase 基线 `1db3c0a` 上的 master 既有失败（aether-decompiler）隔离证明；该失败随后已被 master 的 WP-S10 round 4 修复，最终合并树 0 failed |
| `verify_frozen_test_names.py` | 冻结测试名核对脚本（可重跑） |
| `REVIEW.md` | 独立审查报告（结论"可信，0 阻塞"；其中 P1/P2 为本轮整改依据） |

---

## 3. 未做项与带证据的结论（not_covered）

| # | 未做项 | 结论 | 证据 |
|---|---|---|---|
| 1 | **Tauri v2 原生壳**（`aether-workbench.exe`，无浏览器） | **推迟，非不可行**：技术上可编译（WebView2 运行时 158.0.4370.45 已安装），但需要把 `tauri`/`tauri-build`/`wry`/`webview2-com…` 加入 **workspace 根 `Cargo.toml` + `Cargo.lock`**，超出本 WP 允许写入范围（`apps/**` + `crates/aether-app/**` 的 UI 托管接线）；且会给他人的构建引入一个大型依赖树。解锁路径已写入 `apps/desktop-shell/README.md`（独立 crate `apps/desktop-tauri/`，`frontendDist` 指向 `../workbench-ui/dist`，由管 `Cargo.lock` 的 WP 执行） | 本机 cargo registry 中 `tauri*`/`wry*`/`webview2-com*` crate 数 = **0**；`Cargo.lock` 共 243 包无 GUI 壳；`evidence/desktop_shell_probe.txt` |
| 2 | **Electron 壳** | **拒绝**：需要 Node/npm 下载约 100 MB Electron 运行时，本机无 Node（`node/npm/pnpm` 全部 command not found），与"打包程序离线运行"目标相反 | `evidence/no_node_toolchain.txt`、`evidence/desktop_shell_probe.txt` |
| 3 | **PWA manifest / 可安装性** | **未做**：需要重建 `dist`（无 Node），既有 `index.html` 无 manifest 链接。当前以"浏览器 `--app=` 无地址栏窗口"替代桌面应用观感 | `evidence/no_node_toolchain.txt`；`dist/index.html` 中无 `manifest` 字样 |
| 4 | **非 7878 端口的 API base 自动注入** | **未做，已知边界（P3 已按"文案明确必须 7878"路径整改）**：`src/config/runtime.ts` 用 `import.meta.env.VITE_BACKEND_URL` 在 Vite 构建期烘焙（默认 `http://127.0.0.1:7878`），二进制无法在无 Node 的情况下改写。整改后：`--serve 7878` 为默认；启动器**不接受端口参数、固定 7878**；非 7878 端口启动打印"**必须**是 7878"告警；两个 README 都写明换端口会导致 UI 连不上内核及重构建方法 | `wp_i5_ui.png`（7891 下 UI 加载但连 7878）、`src/config/runtime.ts:10,18`、`apps/desktop-shell/{README.md,aether-workbench.bat}` |
| 5 | **release profile exe 产物** | **未产出**：证据均用 `debug` 二进制（同一代码路径）；`cargo build -p aether-app --release` 是文档交付命令，单机 `-j 1` 全量 release 编译时间不在本 WP 预算内 | `target/wt/WP-I5/debug/aether-app.exe`（7 643 648 B）；§2 所有命令 |
| 6 | **UI 视觉/交互回归（vitest / Playwright）** | **未跑**：需要 Node（`pnpm test`）；由前端 WP/有 Node 的环境执行。本次以 headless Edge 截图 + 资源字节一致性作为替代证据 | `wp_i5_ui_7878.png`；`apps/workbench-ui/package.json` 的 `test` 脚本 |

附加已知约束（非缺陷、已文档化）：`apps/workbench-ui/dist` 为入库的预构建产物，前端任何改动都必须由有
Node 的环境重新 `pnpm build` 并重建 `aether-app`；`build.rs` 一旦检测不到 `dist/index.html` 会在运行时
提供显式占位页，判据测试随即失败（失败模式是"红"而不是"假绿"）。

---

## 4. 红线合规

| 红线 | 状态 | 证据 |
|---|---|---|
| 不改既有 241/188 测试、不放宽断言 | ✅ 既有测试文件 0 改动；仅新增 `crates/aether-app/tests/wp_i5_offline_ui.rs`（8 条）与 `src/sha256.rs` 内的新单测；不改任何既有断言 | `git diff --name-status master...task/WP-I5`；冻结测试名逐条核对见 §2.5 |
| 只改 `apps/**`、`crates/aether-app/**`（UI 托管接线）、新测试、`docs/evidence/waves/WP-I5/**` | ✅ 改动集合见下；**唯一例外**：按审查 P1 要求给根 `.gitattributes` 增加了 3 行 `apps/workbench-ui/dist/** -text`（Lead/审查明确要求的整改，仅影响该 UI 产物的 EOL 策略） | `git diff --stat master...task/WP-I5` |
| 不碰契约、`tools/gate_s/**` | ✅ 0 改动 | 同上 |
| 不提交 master，只提交 `task/WP-I5` | ✅ | 分支 `task/WP-I5`，master worktree 未动 |
| 不把"需要 node 才能跑"包装成"离线可用"；不用外网 CDN | ✅ 判据测试在 `PATH=""` 下跑真实二进制；内嵌资源对 CDN 域名的断言为 0 命中；index.html 无任何绝对 URL | `packaged_app_runs_offline`、`packaged_ui_has_no_external_cdn_dependency` |

改动清单（`git diff --stat master...task/WP-I5 -- . ':(exclude)apps/workbench-ui/dist'`，
最终合并树实测）：

```
 .gitattributes                                     |   4 +
 apps/desktop-shell/README.md                       |  82 +
 apps/desktop-shell/aether-workbench.bat            |  54 ++
 apps/workbench-ui/README.md                        |  64 +++
 apps/workbench-ui/prebuilt-integrity.sh            |  44 ++
 apps/workbench-ui/prebuilt.integrity.sha256        |  16 +
 crates/aether-app/build.rs                         | 320 +++++++++++
 crates/aether-app/src/lib.rs                       |   4 +
 crates/aether-app/src/main.rs                      |  91 ++++
 crates/aether-app/src/server.rs                    |  19 +-
 crates/aether-app/src/sha256.rs                    | 229 ++++++++
 crates/aether-app/src/ui.rs                        | 249 +++++++++
 crates/aether-app/tests/wp_i5_offline_ui.rs        | 603 +++++++++++++++++++++
 docs/evidence/waves/WP-I5/**                       | （REPORT/证据/REVIEW，见 §2.6）
 + apps/workbench-ui/dist/**                        | （3 个预构建产物，git add -f 入库，-text pin）
```

（`crates/aether-app/src/{lib,main,server}.rs` 是本 WP 唯一改动的既有产品文件：`lib.rs` +4、`main.rs` +91、
`server.rs` +15/−4；其余均为新增文件。P1 要求下额外修改根 `.gitattributes` +4 行。）

## 5. 三数口径与取值

- **fixed = 3**：本 WP 直接修复/补上的交付缺口
  1. `aether-app --serve` 的 `GET /` 原先 404（无 UI 根路径）→ 现在返回内嵌 UI；
  2. UI 原先只能靠 Vite dev server（需 Node/网络）打开 → 现在整包编译进二进制，离线可开；
  3. 终端用户原先无启动入口 → 现在 `--open` + 双击 `apps/desktop-shell/aether-workbench.bat`。
- **resolved = 6**：判据/证据链闭环项
  1. `packaged_app_runs_offline` 绿（空 PATH + 无 dist 工作目录 + 真实 TCP）；
  2. `GET /` 200 且含真实标题与 `id="root"`；标准检出下字节数 539/737 977/13 826 与提交 blob 一致；
  3. `env -i PATH=''` 启动 + curl 成功（无 node 可执行，Git Bash + where.exe + PowerShell 三路探针）；
  4. headless Edge 在离线环境下真实渲染 UI 且内核连接为绿；
  5. **P2 完整性链**：构建期 `(len,sha256)` 表 + 提交的 `prebuilt.integrity.sha256` + 磁盘 dist + HTTP body
     四方一致；破坏性复现 D3a 由"全绿"变"构建失败"（exit 101），两条负控（坏字节/篡改清单）均变红；
  6. fmt / clippy / aether-app 全量（含新增 8 条）绿；冻结 241 测试名逐条存在（missing 0）。
- **not_covered = 6**：§3 表内 6 条（Tauri 壳、Electron 壳、PWA manifest、非 7878 端口 API base 注入、
  release exe 产物、UI vitest/Playwright 回归），每条均给了原因与可执行的解锁路径。

---

## 6. 审查整改记录（REVIEW.md → 本版）

独立审查 `docs/evidence/waves/WP-I5/REVIEW.md` 结论"可信，0 阻塞"，要求合并前处理 P1/P2，P3 顺手，
并订正 §4 行数。本版整改如下：

| 审查项 | 状态 | 整改内容 | 证明 |
|---|---|---|---|
| **P1** dist 未固定 EOL，报告 sha/长度在标准 Windows 检出不可复现 | ✅ 已修 | 根 `.gitattributes` 增加 `apps/workbench-ui/dist/** -text`；按规范 LF 字节重取 dist；REPORT/证据全部改为**标准检出真实值**（539/737 977/13 826；sha `bd1967…`/`62b87f…`/`74982d…`） | `evidence/http_offline_7878.txt`、`evidence/prebuilt_bundle_provenance.txt` |
| **P2** "字节一致"只比长度且自指，D3a 改坏 JS 仍全绿 | ✅ 已修 | `build.rs` 生成 `(path,mime,len,sha256_hex,bytes)` 表 + 聚合 `UI_BUNDLE_SHA256`；新增零依赖 `src/sha256.rs`（NIST 向量）；提交独立清单 `apps/workbench-ui/prebuilt.integrity.sha256` 并在构建期校验；测试断言 HTTP==表==磁盘 dist；新增坏字节负控与篡改清单负控；更新 `assert_served_asset_is_byte_exact` | 8/8 绿；D3a 重放 exit 101；`evidence/d3a_corruption_replay.txt` |
| **P3** 启动器/README 建议 7879，与 API base 烘焙 7878 冲突 | ✅ 已修（文案路径） | bat 不再接受端口参数、固定 7878 且失败提示改为"先释放 7878"；desktop-shell/README 与 workbench-ui/README 明写"端口**必须**是 7878"；`main.rs` 非 7878 告警改为"must be served on 127.0.0.1:7878" | `apps/desktop-shell/*`、`apps/workbench-ui/README.md`、`main.rs` |
| **P5** `HEAD /` 的 Content-Length 为 0，语义不对 | ✅ 已修（顺手） | `ui::serve` 对 HEAD 返回与 GET 相同字节；`handle_tcp_connection` 对 HEAD 写真实 `Content-Length` 但不写 body；新增断言 + 集成测试 | `evidence/http_offline_7878.txt` 中 HEAD=539 无 body |
| **P7** ui.rs 注释称 index.html 排第一，实际 assets 先 | ✅ 已修 | 注释改为"升序 URL path（assets/* 在 index.html 之前）" | `crates/aether-app/src/ui.rs` |
| **P8** 证据瑕疵（无效 node 探针、7891/7878 混引、provenance 未注明检出形态、§4 行数过时） | ✅ 已修 | 三路可读探针重生成；HTTP 证据统一为 7878 同一请求的头+body；provenance 注明 EOL 固定与 blob/worktree sha；§4 行数按实测重写 | `evidence/no_node_toolchain.txt`、`evidence/http_offline_7878.txt`、本报告 §4 |
| **P4** `.gitignore` 仍忽略 dist / dist 与 src 无自动绑定 | ◐ 部分 | 完整性清单 + 构建期校验补上了"dist 与构建绑定"（P4 的第二半）；`.gitignore` 属根文件、不在本 WP 写入范围，未改（`git add -f` 机制保留，失败模式是红不是假绿） | 本报告 §3 附加约束、`build.rs` |
| **P6** 缺 `proven_red.json` / Gate-S 用例 | ⏸ 待 Lead 裁决 | 本 WP 为"新功能从无到有"型；proven-red 素材 = 改前 `GET /` 为 404（审查 D2 已独立复现：删 `/` 路由→判据红）。未新增 Gate-S 用例（`tools/gate_s/**` 不在写入范围） | REVIEW.md §3-D2、§4-P6 |
| **P9** release 产物未验证 | ⏸ 未做 | 证据仍为 debug 二进制（同代码路径）；release 需一次性 `-j 1` 全量编译，不在本轮整改预算内，未把 debug 结论说成 release | `target/wt/WP-I5/debug/aether-app.exe` |
| **P10** not_covered 真不可行复核 | ✅ 采纳 | 维持 §3 六条结论（其中 Tauri 为"真约束、超出 scope"，非不可行；解锁路径已文档化） | REVIEW.md §4-P10 |
