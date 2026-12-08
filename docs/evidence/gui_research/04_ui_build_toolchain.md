# 04 — 前端构建链可行性（AETHER-CAD GUI 重构前置调研）

- 日期：2026-12-08（Asia/Shanghai）
- 仓库 / 分支：`G:\newcad`，`master`，HEAD = `7a9e579`
- 任务性质：**只调研**。未修改任何 tracked 文件、未 `git commit`、未覆盖 `apps/workbench-ui/dist`（ln 与本题唯一允许的写入 = 本文件）。
- 运行时：Windows 10/11 x64，28 逻辑核；node `v24.21.0`；pnpm `11.28.5`；vite `6.4.6`；typescript `5.9.3`；vitest `2.1.9`；cargo/rustc `1.99.0`；python `3.12.10`。
- 结论一句话：**链路可行，且离线可复现**——同一源码/锁文件下重新构建出的 `dist` 与入库的 dist、`prebuilt.integrity.sha256` **逐字节一致**；重生成清单、增量重建 exe、WP-I5 门禁全部实测通过；热构建下端到端约 **22–26 s**。

---

## 0. 结论摘要（先看这一段）

| 问题 | 结论 | 证据 |
|---|---|---|
| 打包 node/pnpm 能否离线驱动 tsc/vite/vitest | **能**（需把 node 目录加入 PATH，见 §1） | tsc 4.52 s / vite build 9.36 s / vitest 58 passed 3.07 s |
| 能否离线产出 dist（不写仓库） | **能**，且与入库 dist 逐字节相同 | 产物 3 文件 sha256 = 清单 3 行，见 §2 |
| 产物是否有外部 URL / CDN / 远程字体 | **没有** | 12 个 CDN 标记全 0；只有 W3C 命名空间串、React 文档错误串、`127.0.0.1:7878`，见 §2.4 |
| 清单能否离线重生成 | **能**，给出 python 方案实测与 HEAD blob **逐字节一致**（1163 B） | §3.2 A；certutil 方案亦一致 |
| deck 增量重建 exe 多久 | **≈ 6.9 s**（dist 或清单 mtime 变化即触发 `Compiling aether-app`） | §4.2 / §5 |
| `packaged_app_runs_offline` 是 debug 还是 release | 默认 **debug（dev/test profile）**；`cargo test --release` 则可覆盖 release | CARGO_BIN_EXE = target/debug/aether-app.exe |
| 端到端（改 UI → dist → 清单 → exe → 门禁） | **≈ 22–26 s**（target 已热；冷构建未测得，见 §5.4） | §5 逐步实测 |
| 是否必须新增依赖才能深度重构 | **不必**：lucide-react 已装且按图标 tree-shake；CSS 已是系统字体栈（无 @font-face/字体文件） | §6 R4 / §2.4 |

环境事实校正（与任务书假设不一致，实测为准）：本机 **有** `sha256sum` / `tee` / `nproc` / `du` / `stat`（Git for Windows coreutils：`C:\Program Files\Git\usr\bin\`，MSYS `/usr/bin` 也有一份），只是**默认 PATH 不一定解析到**；`python` 3.12 与 `certutil` 均可用。因此 §3 同时给出“有 coreutils”和“无 sha256sum”两条重生成路径，均实测。

---

## 1. 工具链调用口径（复现前提）

node/npm/pnpm 不在 PATH。必须显式用打包运行时，**并把 node 目录加进 PATH**，否则 `pnpm exec` 解析 `.bin` 的 `.CMD` 后回退找 `node` 会失败（实测：rc=1，436 ms，stderr `'node' 不是内部或外部命令`）：

```bash
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
NODE="$NODE_DIR/node.exe"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"

node "$PNPM" --version                                              # 11.28.5
node "$PNPM" --dir apps/workbench-ui exec vite --version            # vite/6.4.6 win32-x64 node-v24.21.0
node "$PNPM" --dir apps/workbench-ui exec tsc --version             # Version 5.9.3
```

要点：

- `--dir apps/workbench-ui` 是 **pnpm 全局参数**，必须放在 `exec` 之前；它使 vite/tsc 以 `apps/workbench-ui` 为工作目录，从而读到 `vite.config.ts` / `index.html`。
- `vite build --outDir` 传**绝对路径时必须用 Windows 形式**（`C:\...`）。Windows 版 node 不认 MSYS 的 `/c/...`；bash 下用 `cygpath -w` 转换（本机 `cygpath` 可用；Git Bash 的 `cygpath` 可能不在 PATH）。
- `node_modules` 已存在（pnpm isolated，242 个包目录），**不需要 install** 就能跑 tsc/vite/vitest。
- cargo 重建 exe 必须导出 `OCCT_ROOT`（否则 NURBS 桥静默缺失，只在日志里 warning）：
  ```bash
  export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
  CARGO=/c/Users/zsfzr/.cargo/bin/cargo.exe
  ```

---

## 2. ① 命令与耗时实测总表

所有命令**串行**执行（避免互相污染 CPU/缓存）。耗时 = bash 层 wall clock（`date +%s%3N` 包围），保留三位有效数字；rc 为真实退出码。

### 2.1 工具链与测试

| # | 目的 | 完整命令（cwd=`G:\newcad`） | rc | 实测耗时 | 关键输出 |
|---|---|---|---|---|---|
| T1 | pnpm 版本 | `node "$PNPM" --version` | 0 | **0.367 s** | `11.28.5` |
| T2 | vite 版本 | `node "$PNPM" --dir apps/workbench-ui exec vite --version` | 0 | **0.801 s** | `vite/6.4.6 win32-x64 node-v24.21.0` |
| T3 | tsc 版本 | `node "$PNPM" --dir apps/workbench-ui exec tsc --version` | 0 | **0.734 s** | `Version 5.9.3` |
| T4 | 类型检查 | `node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit` | 0 | **4.522 s** | 无输出（Clean） |
| T5 | 单元测试 | `node "$PNPM" --dir apps/workbench-ui exec vitest run` | 0 | **3.072 s** | 2 文件 58 tests passed（vitest 自身 Duration 1.82 s） |
| T6 | 生产构建（离线，输出到 %TEMP%） | `node "$PNPM" --dir apps/workbench-ui exec vite build --outDir "$(cygpath -w "$TMP")" --emptyOutDir` | 0 | **9.363 s** | `1594 modules transformed`，vite 内部 `built in 8.15s` |

超时口径：每条命令上限 8 min（480 s），全部远低于上限，无超时发生。

### 2.2 完整性清单重生成

| # | 方案 | 命令 | rc | 耗时 | 结果 |
|---|---|---|---|---|---|
| T7 | python hashlib | `python %TEMP%/regen_manifest.py apps/workbench-ui --write` | 0 | **0.118 s** | 1163 B，与 HEAD blob **逐字节一致** |
| T8 | python 校验 | `... --check` | 0/1 | **0.1–0.2 s** | 干净时 `OK`；篡改 1 字节后 exit 1 并打印漂移行 |
| T9 | certutil（无 coreutils 依赖） | `bash %TEMP%/regen_manifest_certutil.sh`（Git Bash） | 0 | **0.676 s** | 与 HEAD blob **逐字节一致** |
| T10 | 仓库自带脚本 `--write`（Git Bash） | `./prebuilt-integrity.sh --write`（在 %TEMP% 镜像里跑） | 0 | **0.257 s** | 275 B 裸清单 + `*` 二进制标记（丢注释头，见 §3.3） |
| T11 | 仓库自带脚本 `verify` | `./prebuilt-integrity.sh`（在 %TEMP% 镜像里跑） | 0 | — | `OK: dist matches prebuilt.integrity.sha256` |

### 2.3 cargo：exe 重建与 WP-I5 门禁

| # | 目的 | 命令 | rc | 耗时 | 关键输出 |
|---|---|---|---|---|---|
| T12 | release 无改动（热） | `cargo.exe build -p aether-app --release` | 0 | **0.572 s**（cargo 0.38 s） | `Finished release ... in 0.42s`（另一次 0.72 s） |
| T13 | **touch dist 后重建** | 先 `touch apps/workbench-ui/dist/...`（内容未改），再同上 | 0 | **6.928 s**（cargo 6.75 s） | `Compiling aether-app v0.1.0` + 重新链接 exe（27,891,200 B） |
| T14 | **touch 清单后重建** | 先 `touch apps/workbench-ui/prebuilt.integrity.sha256`，再同上 | 0 | **6.929 s**（cargo 6.70 s） | 同上（证明清单也被 `rerun-if-changed` 监视） |
| T15 | debug 单测（首次，需编 debug 依赖） | `cargo.exe test -p aether-app --test wp_i5_offline_ui packaged_app_runs_offline` | 0 | **18.769 s**（cargo 编译 17.87 s；测试本体 0.62 s） | `1 passed` |
| T16 | debug 单测（热） | 同 T15 再跑 | 0 | **1.211 s**（测试本体 0.55 s） | `1 passed` |
| T17 | release 单测（首次需编 test harness） | `cargo.exe test --release -p aether-app --test wp_i5_offline_ui packaged_app_runs_offline` | 0 | **4.350 s**（cargo 3.43 s；测试本体 0.59 s） | `1 passed` |
| T18 | release 全文件（8 条） | `cargo.exe test --release -p aether-app --test wp_i5_offline_ui` | 0 | **1.186 s**（测试本体 0.53 s） | **8 passed; 0 failed** |
| T19 | pnpm 离线安装探针（空 node_modules） | `node "$PNPM" install --offline --frozen-lockfile --ignore-scripts` | **1** | 1.213 s | `ERR_PNPM_NO_OFFLINE_TARBALL`（见 §6 R1） |

> T13/T14 的 touch 只改 mtime、不改内容（`git status` 无变化），是在“不得覆盖 dist”约束下对“dist/清单变化 → aether-app 重编译”触发链的最强合法验证；真正的字节变化会走完全相同的路径（外加清单失配时 build.rs 直接 panic，见 §3 / `integrity_manifest_check_goes_red_on_tampered_entries` 单测）。

### 2.4 离线构建产物 + 无外部依赖证明（②）

命令（`$TMP` 为 `mktemp -d` 出来的空目录，用 `cygpath -w` 转 Windows 绝对路径）：

```bash
TMPBASE=$(mktemp -d /tmp/aether_ui_build.XXXXXX)
OUT_WIN=$(cygpath -w "$TMPBASE")
node "$PNPM" --dir apps/workbench-ui exec vite build --outDir "$OUT_WIN" --emptyOutDir
```

产物（`vite v6.4.6 building for production... 1594 modules transformed`）：

| 产物 | 字节 | sha256（同时 = `prebuilt.integrity.sha256` 中的值） | gzip |
|---|---|---|---|
| `index.html` | 539 | `bd1967282be6b231d124993f6ff7abdf894fb6da665ab9420d52c7060058d4b3` | 0.37 kB |
| `assets/index-B52g5LG4.js` | 737,977 | `62b87f1c00e7490fcef2e2500ba1c98d1d4248762cc827a689dca6fe99fea6af` | 201.92 kB |
| `assets/index-BQiYSRel.css` | 13,826 | `74982d1b41cdbb2d1b75154d5af3a702f2c6369853af2b9b84ab73c641f160fa` | 3.48 kB |
| **合计** | **752,342 B（734.7 KiB / 0.72 MiB）** | — | — |

**逐字节一致性实测**（python hashlib 独立计算，再与清单、与工作区 dist 三方对比）：

```
dist/index.html:                built=bd1967...d4b3 manifest=bd1967...d4b3 equal=True
dist/assets/index-B52g5LG4.js:  built=62b87f...a6af manifest=62b87f...a6af equal=True
dist/assets/index-BQiYSRel.css: built=74982d...f160fa manifest=74982d...f160fa equal=True
ALL_EQUAL= True
=== vs working-tree dist files ===   （三个文件均 equal=True，size 一致）
```

外部依赖 grep（对整个产物目录）：

```bash
grep -aoE 'https?://[A-Za-z0-9._~:/?#@!$&()*+,;=%-]+' index.html assets/*.js assets/*.css | sort | uniq -c
#   7 http://www.w3.org/1999/xlink
#   6 http://www.w3.org/2000/svg
#   3 http://www.w3.org/XML/1998/namespace
#   3 http://www.w3.org/1998/Math/MathML
#   2 https://react.dev/errors/
#   1 http://www.w3.org/1999/xhtml
#   1 http://127.0.0.1:7878
```

分类：W3C 命名空间是 **XML/SVG 常量**（浏览器不发起请求）；`react.dev/errors` 是 React 错误提示字符串；`127.0.0.1:7878` 是内网 kernel 默认地址（`src/config/runtime.ts` 构建期注入，属产品行为，不是外链）。WP-I5 测试的 12 个禁止标记全部为 0：

```
cdn.jsdelivr.net 0 | unpkg.com 0 | cdnjs.cloudflare.com 0 | cdn.skypack.dev 0 | esm.sh 0
fonts.googleapis.com 0 | fonts.gstatic.com 0 | ajax.googleapis.com 0 | code.jquery.com 0
stackpath.bootstrapcdn.com 0 | use.typekit.net 0 | cdn.tailwindcss.com 0
```

字体：CSS 里没有任何 `@font-face` / `url(...)`，font-family 只有系统栈：

```
ui-sans-serif, system-ui, sans-serif, "Apple Color Emoji", "Segoe UI Emoji", ...
ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, ... monospace
```

即：**离线自包含**成立；且本次产物与入库 dist 完全同字节，证明该构建是**可复现**的（同源码+同锁文件+同 node ⇒ 同内容哈希文件名、同字节）。

> 备注：vite 有 `Some chunks are larger than 500 kB` 警告（JS 738 kB 主要是 three.js，`Viewport3D.tsx` 静态 import）。这不是错误；exe 内嵌与本地 HTTP 服务都没有 500 kB 限制。

---

## 3. ③ 完整性清单的精确格式与离线重生成

### 3.1 格式规格（按源码与字节实测）

相关实现：`crates/aether-app/build.rs`（`parse_integrity_manifest` / `verify_integrity_manifest`）、`crates/aether-app/tests/wp_i5_offline_ui.rs`（同构 parser）、`apps/workbench-ui/prebuilt-integrity.sh`。

- 位置：`apps/workbench-ui/prebuilt.integrity.sha256`；路径**相对 `apps/workbench-ui/`**，一律以 `dist/` 开头。
- 条目行格式：`<64 位小写 hex sha256>` + **两个空格** + `dist/<相对路径>`；**无 `*`**（committed 文件里没有二进制标记）。
- 注释：文件开头有 **13 行**说明注释（`#` 开头），build.rs / 测试 / `sha256sum -c` 都忽略。是否“有文件名/注释头”：**有注释头，没有文件名列**（就是标准 `sha256sum` 两列）。
- 行序：`dist/index.html`，然后 `dist/assets/*.js`（字典序），最后 `dist/assets/*.css`（字典序）——即 `sha256sum dist/index.html dist/assets/*.js dist/assets/*.css` 的输出顺序（实测与 committed 顺序一致）。
- 覆盖范围：build.rs 是**递归遍历整个 dist**（任意扩展名）。当前仓库清单只列 html/js/css；**若重构新增字体/图片/svg/额外 chunk，清单必须覆盖全部文件**，否则 build.rs 会 panic：`asset '<path>' is not covered by the manifest`。
- 换行与 git：
  - HEAD blob（真正被 git 保存/交付的字节）：**LF**，1163 B = 注释头 888 B（13 行）+ 3 条目 275 B。
  - 工作区检出：**CRLF**，1179 B（16 个 `\r`），因为 `core.autocrlf=true` 且 `.gitattributes` 没有给该文件 `eol=lf`。build.rs 用 `trim()` + `split_whitespace()` 解析，**CRLF/LF 都接受**；`git add` 时 autocrlf 会归一化回 LF，所以“逐字节一致”的基准应取 **HEAD blob**（`git rev-parse HEAD:apps/workbench-ui/prebuilt.integrity.sha256` = `34490806f81aa18e27348fdc451bff821adb435a`）。
  - `.gitattributes` 只对 `apps/workbench-ui/dist/**` 设了 `-text`；清单文件本身未 pin EOL（不影响语义，但会让 `cat -A` 看到 `^M$`）。
- 解析器容忍度（build.rs 与测试一致）：忽略空行与 `#` 注释；`split_whitespace()` 取前两列；路径前允许一个 `*`；只接受 `dist/` 前缀；摘要统一 `to_ascii_lowercase()`。因此“Git Bash 的 `sha256sum` 默认 `*` 格式”**能通过**，只是与 committed 文件的外观不同。

### 3.2 方案 A（推荐）：python hashlib，离线、无 coreutils 依赖

实测：从**空清单**（模拟被 `--write` 破坏后的状态）重生成 → 与 HEAD blob **逐字节一致**（`cmp` 无输出，1163 B）；干净时 `--check` 输出 `OK`；把 JS 追加 1 字节后 `--check` exit 1 并打印漂移（`sha256 mismatch: ... manifest=62b8... actual=9b26...`）；再加回后 regen + check 通过。

完整脚本（保存为 `%TEMP%\regen_manifest.py`；也可直接提交进 `docs/evidence/` 或 `tools/` 供团队复用）：

```python
import hashlib, os, sys

HEADER = [
    "# AETHER-CAD Workbench prebuilt bundle integrity manifest (WP-I5)",
    "#",
    "# The Vite output in apps/workbench-ui/dist is force-tracked as a prebuilt artifact (the delivery",
    "# hosts have no Node). crates/aether-app/build.rs embeds those bytes with include_bytes! and",
    "# verifies them against this file at build time, so a byte-level change to dist that is not",
    "# accompanied by a deliberate manifest update fails the build and the WP-I5 tests instead of",
    "# shipping silently. This file is the independent oracle: it is NOT regenerated by the build.",
    "#",
    "# Regenerate only after an intentional UI rebuild (needs Node):",
    "#   cd apps/workbench-ui && pnpm build",
    "#   sha256sum dist/index.html dist/assets/*.js dist/assets/*.css > prebuilt.integrity.sha256",
    "# (Git Bash / coreutils format: \"<sha256>  dist/<path>\", one line per bundle file, no spaces in",
    "#  paths; comment lines starting with '#' are ignored.)",
]

def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()

def bundle_entries(ui_dir):
    dist = os.path.join(ui_dir, "dist")
    ordered = []
    index = os.path.join(dist, "index.html")
    if os.path.isfile(index):
        ordered.append(index)
    assets = os.path.join(dist, "assets")
    if os.path.isdir(assets):
        for name in sorted(os.listdir(assets)):
            p = os.path.join(assets, name)
            if os.path.isfile(p) and (name.endswith(".js") or name.endswith(".css")):
                ordered.append(p)
    known = set(ordered)
    for dirpath, dirnames, filenames in os.walk(dist):   # 兜底：覆盖任何新类型资产（字体/图片/svg…）
        dirnames.sort()
        for name in sorted(filenames):
            p = os.path.join(dirpath, name)
            if p not in known:
                ordered.append(p)
                known.add(p)
    out = []
    for p in ordered:
        rel = "dist/" + os.path.relpath(p, dist).replace(chr(92), "/")
        out.append((rel, sha256_file(p)))
    return out

def read_manifest(path):
    entries = {}
    if not os.path.isfile(path):
        return entries
    with open(path, "rb") as f:
        for line in f.read().split(b"\n"):
            parts = line.split()
            if len(parts) >= 2 and not parts[0].startswith(b"#"):
                rel = parts[1].lstrip(b"*").decode("ascii")
                if rel.startswith("dist/"):
                    entries[rel] = parts[0].decode("ascii").lower()
    return entries

def main():
    ui_dir = os.path.abspath(sys.argv[1])
    mode = sys.argv[2] if len(sys.argv) > 2 else "--write"
    manifest = os.path.join(ui_dir, "prebuilt.integrity.sha256")
    entries = bundle_entries(ui_dir)
    if not entries:
        sys.exit("ERROR: no bundle files under " + os.path.join(ui_dir, "dist"))
    if mode == "--check":
        committed = read_manifest(manifest)
        problems = []
        for rel, digest in entries:
            if rel not in committed:
                problems.append("missing from manifest: " + rel)
            elif committed[rel] != digest:
                problems.append("sha256 mismatch: " + rel + " manifest=" + committed[rel] + " actual=" + digest)
        for rel in committed:
            if not any(r == rel for r, _ in entries):
                problems.append("manifest lists absent file: " + rel)
        if problems:
            print("ERROR: prebuilt bundle drifted from manifest")
            for p in problems:
                print("  " + p)
            sys.exit(1)
        print("OK: dist matches manifest (" + str(len(entries)) + " assets)")
        return
    lines = list(HEADER)
    for rel, digest in entries:
        lines.append(digest + "  " + rel)
    data = ("\n".join(lines) + "\n").encode("ascii")
    with open(manifest, "wb") as f:
        f.write(data)
    print("wrote " + manifest + " (" + str(len(data)) + " bytes, " + str(len(entries)) + " entries)")

main()
```

用法：

```bash
python "$TEMP/regen_manifest.py" apps/workbench-ui            # 重生成（覆盖清单）
python "$TEMP/regen_manifest.py" apps/workbench-ui --check    # 只校验（CI/门禁友好，exit 1=漂移）
```

### 3.3 方案 B：certutil（完全不需要 coreutils；Windows 自带）

`certutil -hashfile <file> SHA256` 的第 2 行就是小写连续 hex（第 1/3 行是本地化文案，不用管）。脚本实测 0.676 s，产物与 HEAD blob **逐字节一致**：

```bash
#!/usr/bin/env bash
# 在 Git Bash 中运行；Windows 用户即使 PATH 里没有 sha256sum 也可用
set -euo pipefail
cd "$(dirname "$0")"
manifest=prebuilt.integrity.sha256
files=(dist/index.html dist/assets/*.js dist/assets/*.css)
tmp=$(mktemp)
grep '^#' "$manifest" > "$tmp" || true               # 保留注释头（若已有）
for f in "${files[@]}"; do
    h=$(certutil -hashfile "$f" SHA256 | sed -n '2p' | tr -d '\r' | tr 'A-F' 'a-f')
    printf '%s  %s\n' "$h" "$f" >> "$tmp"
done
cat "$tmp" > "$manifest"
rm -f "$tmp"
echo "wrote $manifest"
```

> 若重构后 dist 出现字体/图片等新类型文件，把 `files=(...)` 换成 `mapfile -t files < <(find dist -type f | sort)`。

### 3.4 方案 C：仓库自带 `prebuilt-integrity.sh --write`（可用，但有两个坑）

在 **Git Bash**（`C:\Program Files\Git\bin\bash.exe`）里实测：

```
$ ./prebuilt-integrity.sh --write
wrote prebuilt.integrity.sha256          # 0.257 s, rc=0
$ cat -A prebuilt.integrity.sha256
bd1967...d4b3 *dist/index.html            # 275 B，只有 3 行；丢掉了 13 行注释头
62b87f...a6af *dist/assets/index-B52g5LG4.js
74982d...f160fa *dist/assets/index-BQiYSRel.css
$ ./prebuilt-integrity.sh                # verify 仍 OK
OK: dist matches prebuilt.integrity.sha256
$ sha256sum -c prebuilt.integrity.sha256 # 也 OK（`*` 是合法二进制模式标记）
```

坑 1：**丢注释头、格式变 `*`**。build.rs / 测试都接受（会 `strip_prefix('*')`），但会让 committed diff 变成“13 行说明消失”，不利于审计。若在意逐字节一致，不要用它，或改脚本用 `sha256sum --text`（输出两个空格）并保留头部。

坑 2（**危险**）：`--write` 分支是 `sha256sum "${files[@]}" >"$manifest"`，**没有检查 sha256sum 是否存在**；`set -uo pipefail` 没有 `-e`，随后 `echo wrote` 并 `exit 0`。实测在没有 sha256sum 的 PATH 下：清单被重定向截断为 **0 字节**，脚本**仍然退出 0**（静默破坏）。因此：**在不确定 coreutils 的环境里不要跑 `--write`，用方案 A/B。** 一旦被截断，build.rs 会在下次编译时 panic（`asset ... not covered by manifest`），可恢复，但会浪费一次全量排查。

另：该脚本工作区是 CRLF（blob 1651 B/LF → 工作区 1695 B/44 个 CRLF），`.gitattributes` 没 pin `*.sh` 的 EOL。实测 **Git Bash 能正常执行 CRLF 脚本**（verify/write 都 OK）；但用 DSH 自带的无 coreutils MSYS bash（`/usr/bin/bash.exe`）直接跑会报 `$'\r'` 语法错误（`syntax error near unexpected token '$'in\r''`）。跨 shell 使用时先 `tr -d '\r'` 或统一走 python。

### 3.5 逐字节一致性的验收命令

```bash
# 1) 重生成后与 git 里保存的字节比（最严格；注意工作区可能是 CRLF，见 §3.1）
cd /g/newcad
git show HEAD:apps/workbench-ui/prebuilt.integrity.sha256 > "$TEMP/manifest_HEAD.sha256"
python "$TEMP/regen_manifest.py" apps/workbench-ui
cmp apps/workbench-ui/prebuilt.integrity.sha256 "$TEMP/manifest_HEAD.sha256" && echo IDENTICAL

# 2) 与工作区 dist 比（Git Bash）
cd apps/workbench-ui && sha256sum -c prebuilt.integrity.sha256

# 3) 或 python --check（任何 shell）
python "$TEMP/regen_manifest.py" apps/workbench-ui --check
```

实测 1) 无输出（IDENTICAL），2) 三行 `OK`，3) `OK`。

### 3.6 dist 变更如何触发 aether-app 重编译（build.rs 覆盖分析）

`crates/aether-app/build.rs` 输出的 `cargo:rerun-if-changed`：

| 路径 | 是否覆盖 | 说明 |
|---|---|---|
| `build.rs` 自身 | ✅ | 开头显式输出 |
| `../../apps/workbench-ui/dist`（目录） | ✅ | 目录条目变化（改名/增删）触发 |
| dist 内**每个文件**（绝对路径） | ✅ | `collect_files()` 后逐个输出 |
| `../../apps/workbench-ui/prebuilt.integrity.sha256` | ✅ | `verify_integrity_manifest()` 内输出（实测 touch 也触发重编，T14） |
| `src/sha256.rs`（被 build.rs `include!` 复用） | ❌ **遗漏** | 若该文件改动，build 脚本不会因它重跑；正常重构不碰它，影响低 |
| `apps/workbench-ui/src/**`（UI 源码） | ❌（设计如此） | 源码变化**不会**触发 exe 重编——必须先产出 dist。见 §6 R2 |

实测：仅 `touch` dist 中一个文件（内容不变）→ `Compiling aether-app` + 重新链接（T13）；仅 `touch` 清单 → 同样触发（T14）。即“dist 或清单变化 ⇒ exe 必重编”成立。

潜在小缺口（未实测，因为禁止改 dist）：向 `dist/assets/` **新增**一个文件而没有改写 `index.html` 等被监视文件时，目录 mtime 变化是否被 cargo 视为变更取决于目录监视实现。**真实链路不受影响**：Vite 每次构建都会重写 `index.html`（内容 hash 变化时文件名也变），而 `index.html` 是显式监视项。若手工往 dist 里塞文件（不走 Vite），建议同时 touch `dist/index.html` 以强制重编。

另外：dist 缺失时 build.rs 会 embed 占位页并打 `cargo:warning`，`packaged_app_runs_offline` 会红（不是静默成功），行为符合预期。

### 3.7 `packaged_app_runs_offline` 的目标 profile

- 测试用 `let exe = env!("CARGO_BIN_EXE_aether-app");` 启动真实二进制。
- **默认 `cargo test` = dev/test profile = debug**：`target/debug/aether-app.exe`（本次 T15/T16 即此路径）。
- `cargo test --release ...` 则对应 `target/release/aether-app.exe`（T17/T18，8/8 通过）。
- 仓库内文档/历史证据里的调用是 `cargo test -j 1 -p aether-app --test wp_i5_offline_ui`（debug）。**交付物是 release exe，建议门禁同时跑一次 release 版本**（本报告配方已包含，代价仅 +1–4 s）。

---

## 4. ④ 端到端重建配方（改 UI → 双击可用 exe）

### 4.1 前置（每个新 shell 一次）

```bash
cd /g/newcad
export NODE_DIR="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin"
export PATH="$NODE_DIR:$PATH"
NODE="$NODE_DIR/node.exe"
PNPM="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs"
CARGO=/c/Users/zsfzr/.cargo/bin/cargo.exe
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TERM_COLOR=never
```

### 4.2 步骤（编号命令块，可直接复制；耗时为本次实测）

```bash
# S1 类型检查（可跳过，vite 不做类型检查）                          ≈ 4.5 s
node "$PNPM" --dir apps/workbench-ui exec tsc --noEmit

# S2 重建 dist（写到仓库 apps/workbench-ui/dist；Vite 会清空重建）   ≈ 9.4 s
node "$PNPM" --dir apps/workbench-ui exec vite build
#   等价单命令：node "$PNPM" --dir apps/workbench-ui build   # tsc --noEmit && vite build ≈ 14 s

# S3 重生成完整性清单（python 方案；逐字节保持 committed 格式）        ≈ 0.2 s
python "$TEMP/regen_manifest.py" apps/workbench-ui
python "$TEMP/regen_manifest.py" apps/workbench-ui --check      # 期望：OK: dist matches manifest

# S4 重建 release exe（dist/清单 mtime 变化会自动触发重编）           ≈ 6.9 s
"$CARGO" build -p aether-app --release

# S5 门禁：WP-I5（release 目标；首次约 4.4 s，之后约 1.2 s）           ≈ 1.2–4.4 s
"$CARGO" test --release -p aether-app --test wp_i5_offline_ui

# S6 冒烟（双击等价：启动内嵌 UI 的 HTTP 服务，默认端口 7878）        ≈ 1 s
target/release/aether-app.exe --serve 7878 --ui
#   浏览器打开 http://127.0.0.1:7878/ ，应看到 index.html title 与 React root；
#   注意 backend URL 是构建期写死的 127.0.0.1:7878，换端口需带 VITE_BACKEND_URL 重建 UI。

# S7 若本次要入库（注意 dist 被 .gitignore 忽略，新文件必须 -f）
git add -f apps/workbench-ui/dist
git add apps/workbench-ui/prebuilt.integrity.sha256
git status --porcelain apps/workbench-ui/     # 应看到：旧 hash 文件 D、新 hash 文件 A、清单 M
git diff --cached --stat apps/workbench-ui/
```

### 4.3 耗时汇总（target 已热的增量场景）

| 阶段 | 实测 |
|---|---|
| tsc --noEmit | 4.5 s |
| vite build（1594 modules） | 9.4 s |
| 清单重生成 + 校验 | 0.3 s |
| `cargo build --release`（触发重编+链接） | 6.9 s |
| WP-I5 release 门禁（首次/热） | 4.4 / 1.2 s |
| **合计（含门禁）** | **≈ 25.5 s（首次） / 22.4 s（热）** |
| 仅改 UI、不重跑门禁 | ≈ 21 s |
| 仅重建 exe（dist 已新） | 6.9 s |

### 4.4 边界与注意

- **本次未实测 `vite build` 直接写入仓库 dist**（任务禁止覆盖 dist）；但实测其输出到临时目录的**字节与入库 dist 完全相同**，且 S2 是 `vite build` 的默认行为（`vite.config.ts` 的 `build.outDir: "dist"`），风险极低。S1+S2 等价于 `package.json` 的 `build` 脚本。
- **冷构建未测**：`target/` 目前是热的（release exe 已存在）；若 `target/` 被清空，`cargo build` 需要重编全部依赖（含 OCCT 原生桥），预计数分钟级别（本报告不给未实测数字）。首次 `tsc --noEmit`/`vite build` 的 node 侧启动缓存也已是热的。
- S4 若日志出现 `cargo:warning=... NURBS bridge built` 是正常；若出现 `NURBS bridge not built`，说明 OCCT_ROOT 没导出——**测试不会因此变红**（除 OCCT 相关测试外），极易漏，务必核对这一行。
- `--serve` 只是启动；WP-I5 测试内部会用 `PATH=""` + 临时空目录启动同一 exe 并校验 HTTP 字节，是“离线双击”的最强自动化证明。

---

## 5. ⑤ 风险清单与结论

### R1（高）离线 pnpm store 不完整 —— 现有 `node_modules` 是唯一可用工具链

- 实测：`node_modules`（242 个包）存在时 tsc/vite/vitest 全部可用；但把 `package.json`/`pnpm-lock.yaml` 复制到空目录后 `pnpm install --offline --frozen-lockfile` **失败**（1.2 s，rc=1）：`ERR_PNPM_NO_OFFLINE_TARBALL`，缺 `lucide-react@0.460.0` 以及 `@esbuild/win32-x64`、`@rollup/rollup-win32-x64-*` 等 optional 平台包。
- 现有安装实际使用的 store 是 `G:\.pnpm-store\v11`（`.modules.yaml` 记录；index.db 240 条），但同样缺上述 tarball；默认 `%LOCALAPPDATA%\pnpm\store\v11` 的 index.db 是 **0 条**（空）。即“换机器/删 node_modules 后离线重装”不可行。
- 另一面：本机当前**实际有网**（`https://registry.npmmirror.com/lucide-react` → 200；`pnpm exec` 在空目录触发过一次自动安装，81.4 s 完成 240 包）。但任务前提是“无网络保证”，不能依赖。
- 结论/对策：**不要删 `apps/workbench-ui/node_modules`；本次重构不要新增 npm 依赖。** 图标用已装的 `lucide-react`（已按具名 import，Vite tree-shake 只打包用到的图标，当前只 import 7 个）；字体用现有系统字体栈（CSS 已无 @font-face）。若确需新依赖：需要网络（一次性 1–2 min），且要在报告里记录 store 变更。

### R2（高）dist 是“预构建入库”，门禁不证明 src↔dist 同步

- `wp_i5_offline_ui` 的 8 条测试证明的是 **dist ↔ 清单 ↔ 编译期字节 ↔ HTTP 服务字节** 一致，**不比较 `apps/workbench-ui/src` 与 dist**。
- 危险路径：改了 `src/*.tsx` 但忘记 `vite build`，直接 `cargo build` → 清单仍匹配旧 dist，**构建与全部测试全绿，但 exe 里是旧 UI**。
- 对策（流程）：把“S2 vite build”作为不可跳过步骤；或临时用 `find apps/workbench-ui/src -newer apps/workbench-ui/dist/index.html` 自检；长期可在构建脚本/CI 增加“src 比 dist 新则失败”的门（本次不改仓库，只建议）。

### R3（中）清单重生成工具链的坑

- `prebuilt-integrity.sh --write`：丢注释头、产出 `*` 格式；**sha256sum 缺失时会静默把清单截断为 0 字节仍 exit 0**（实测）。
- 脚本工作区 CRLF（`.gitattributes` 未 pin `*.sh`）；Git Bash 可执行，无 coreutils 的 MSYS bash 会 `$'\r'` 报错。
- 对策：统一用 §3.2 的 python 脚本（已实测逐字节一致、带 `--check`）；提交前 `git add -f apps/workbench-ui/dist`（dist 被 `.gitignore:10` 忽略，普通 `git add` 不会收新文件）。

### R4（中）Tailwind 3.4 → 4.x 升级在离线条件下不可行

- 现装 `tailwindcss 3.4.19`（`postcss`+`autoprefixer` 经典链路，`tailwind.config.js`）。Tailwind 4 需要新增 `@tailwindcss/vite` 或 `@tailwindcss/postcss`（**node_modules 与 store 中都没有**），CSS 入口要改成 `@import "tailwindcss"`，配置迁移到 CSS-first，且 Tailwind 4 的浏览器基线更高。
- 结论：**本次深度重构锁定 Tailwind 3.4**；不要照抄 v4 文档的 `@import`/`@theme` 写法。现有 CSS 产物仅 13.8 kB，样式重写空间足够。

### R5（中）Windows 路径 / 大小写 / 换行坑

- `node`/`npm`/`pnpm` 不在 PATH：`pnpm exec` 不加 node 的 PATH 会 rc=1（436 ms，报 `'node' 不是内部或外部命令`）。
- `vite --outDir` 传 `/c/...` 这类 MSYS 路径会被 Windows node 误读 → 必须 `cygpath -w` 或写 `C:\...`。
- 文件系统大小写不敏感，但清单是**逐字符比较**：只改大小写的重命名（`Button.tsx`→`button.tsx`）在 Windows 上可能保留旧文件、导致 import 解析到旧模块或残留旧资产；重构时避免“仅大小写”改名，必要时 `git mv` 两次并确认 `git status`。
- autocrlf=true：dist 用 `-text` 钉住（blob==checkout==嵌入==HTTP）；清单未 pin（语义不受影响）；`*.md text eol=lf` 要求文档按 LF 写入（本文件）。

### R6（中）OCCT_ROOT 遗漏是“静默降级”

- 不导出 `OCCT_ROOT` 时 `aether-kernel-occt` 只打 warning（`NURBS bridge not built`），构建与大部分测试仍绿，但产品能力缺失。配方固定导出即可。

### R7（低）构建时间/内存/体积

- Vite：1594 modules、8.15 s、无 OOM（28 核机器）；产物 JS 738 kB 触发 >500 kB 警告（three.js 为主体），不影响内嵌/服务。若重构想拆 chunk（manualChunks），注意会新增文件——python 清单会覆盖，shell 版 glob 不会。
- 体积：当前 dist 752,342 B。深度重构（更多组件/图标/样式）预计 **0.79–0.90 MB**（+5%–20%）；exe 只增约 0.1 MB（当前 release 27,891,200 B），可忽略。仓库历史每次重建约增 ~0.8 MB（旧 hash 文件删除、新文件加入，净增约一个 bundle 的量，取决于 git 压缩）。

### R8（低）build.rs 监视缺口

- `src/sha256.rs` 被 build.rs `include!` 但未声明 `rerun-if-changed`（该文件几乎不会变）。
- 新增 dist 文件依赖 Vite 重写被监视的 `index.html` 来触发重编（真实链路可靠）；手工塞文件需额外 touch。

### 结论

**可行，且不需要触碰构建系统之外的任何东西。** 关键不变量（建议写进重构任务的 DoD）：

1. 源码改动后**必须**重建 dist（S2），并重生成清单（S3）——否则 exe 会带着旧 UI 全绿通过。
2. 清单用 python 方案（逐字节一致，可离线、可 `--check`）；不用 `--write` 的裸格式做交付。
3. `cargo build --release` 前导出 `OCCT_ROOT`，并核对日志里 `NURBS bridge built`。
4. 不新增 npm 依赖、不删 `node_modules`、不升级 Tailwind 4；图标 `lucide-react`、字体系统栈。
5. dist 入库要 `git add -f`；dist/** 的 `-text` 与清单格式不要动。

按上述步骤，热 target 下“改 UI → 双击可用 exe”约 **22–26 s**，门禁 8/8 绿，且产物离线自包含、可复现。

---

## 附录 A：关键原始输出摘录

```
$ node "$PNPM" --dir apps/workbench-ui exec vite build --outDir "$OUT_WIN" --emptyOutDir
vite v6.4.6 building for production...
✓ 1594 modules transformed.
rendering chunks...
computing gzip size...
.../index.html                   0.54 kB │ gzip:   0.37 kB
.../assets/index-BQiYSRel.css   13.83 kB │ gzip:   3.48 kB
.../assets/index-B52g5LG4.js   737.98 kB │ gzip: 201.92 kB
(!) Some chunks are larger than 500 kB after minification. ...
✓ built in 8.15s
```

```
$ "$CARGO" test --release -p aether-app --test wp_i5_offline_ui
running 8 tests
test ui_handler_stays_out_of_the_api_namespace ... ok
test integrity_manifest_check_goes_red_on_tampered_entries ... ok
test packaged_ui_has_no_external_cdn_dependency ... ok
test ui_is_served_from_embedded_bytes_only ... ok
test committed_prebuilt_integrity_manifest_binds_the_embedded_bundle ... ok
test committed_dist_assets_match_the_build_time_fingerprints ... ok
test asset_integrity_check_goes_red_on_a_corrupted_byte ... ok
test packaged_app_runs_offline ... ok
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.53s
```

```
$ touch apps/workbench-ui/dist/index.html   # 仅 mtime
$ "$CARGO" build -p aether-app --release
   Compiling aether-app v0.1.0 (G:\newcad\crates\aether-app)
    Finished `release` profile [optimized] target(s) in 6.75s
```

```
$ python regen_manifest_final.py <mirror> --write     # 从空清单开始
wrote ...\prebuilt.integrity.sha256 (1163 bytes, 3 entries)
$ cmp prebuilt.integrity.sha256 $TEMP/manifest_HEAD.sha256
（无输出 = 逐字节一致）
$ python regen_manifest_final.py <mirror> --check
OK: dist matches manifest (3 assets)
```

## 附录 B：实验痕迹与清理

- 所有实验产物在 `%TEMP%`：`aether_ui_build.hQKjHp/`（临时 dist）、`manifest_HEAD.sha256`、`regen_manifest*.py`、`mirror3..8/`、`aether_manifest_test*/`、`pnpm_offline_probe/`。可直接删除，不在仓库内。
- 唯一仓库写入：`docs/evidence/gui_research/04_ui_build_toolchain.md`（本文件，untracked）。
- 结束前核对：`git status --porcelain` 仅显示本目录（`docs/evidence/gui_research/`，含同批其他调研文件）与任务开始前就存在的 `docs/evidence/plan_review/*.log`（12 个，基线已有）；`git diff --stat` 为空；`apps/workbench-ui/dist` 三文件 sha256 仍等于清单；`prebuilt.integrity.sha256` 工作区 sha256 仍为 `cd7f74dcfe09aedd26a3bca6c5bd139e677cc11d93df7e302d981b340f13441d`（CRLF 检出态）。
- 说明：`apps/workbench-ui/dist/` 三个文件的 **mtime 被故意更新过**（`touch` 实验，用于实测 §3.6 的 `rerun-if-changed` 触发链）；**内容与 git 均未变**（sha256 相等、`git diff` 为空、`-text` 属性保证字节不受 EOL 影响）。这是内容不变的合法触发证明，不是 dist 被重建。
