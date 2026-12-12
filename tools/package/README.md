# 打包与发布（v0.1.0）

本目录是 **Windows 发布链路**，不引入任何第三方打包工具就能产出可交付件；Inno Setup 只是可选的美化路径，且**尚未在本仓库门禁里跑过**（构建机没有 ISCC）。

## 1. 默认路径：便携包（已实测）

```powershell
# 需要 OCCT_ROOT（NURBS 桥），脚本会在未设置时回退到 target/occt-prebuilt/…
pwsh -File tools/package/make_release.ps1
# 产物：
#   dist/aether-cad-0.1.0-win64/        便携目录（exe + aether.exe 副本 + 启动器 + 安装脚本 + 文档）
#   dist/aether-cad-0.1.0-win64.zip     压缩包
#   dist/SHA256SUMS.txt                 压缩包与每个文件的 sha256
```

- `aether-app.exe` 与 `aether.exe` **同字节**（`argv[0]` 不参与任何判断），后者只为 `aether eval …` 这种直觉命令。
- 包内 `install.ps1` 是**用户级安装**（`%LOCALAPPDATA%\AetherCAD\<version>`，无管理员、无注册表服务、无联网），并创建开始菜单快捷方式；`-NoPath` 可不动 PATH，`uninstall.ps1` 只删它自己建的三处。
- 启动器固定 `--serve 7878`：UI bundle 的 API 基址是**构建期写死**的 `http://127.0.0.1:7878`，换端口 UI 能开但调不到内核。

## 2. 签名：通道已接好，证书未提供

```powershell
pwsh -File tools/package/make_release.ps1 -SignPfx .\codesign.pfx -TimestampUrl http://timestamp.digicert.com
```

- 传了 `-SignPfx` 就会在**打包前**用 `signtool.exe`（Windows SDK）做 SHA-256 / RFC3161 时间戳签名，然后才计算校验和；
- **没传就明确警告"UNSIGNED"**，不假装签过；
- v0.1.0 发布件是**未签名**的：Windows SmartScreen 会拦（"更多信息 → 仍要运行"）。这是已知状态，不写进任何"生产就绪"的说法里。

## 3. 可选：Inno Setup 安装包

```powershell
ISCC.exe installer\aether-cad.iss /DAppVersion=0.1.0
```

前置是 §1 已经产出 `dist\aether-cad-0.1.0-win64\`。脚本里 `PrivilegesRequired=lowest`（用户级安装），桌面快捷方式可选。**该 .iss 未在 CI/门禁中执行过**，改它时要自己跑一遍。

## 4. 发布检查单（每次发版照做）

1. `cargo fmt --all -- --check` / `cargo clippy --workspace --all-targets -- -D warnings`
2. `cargo test --workspace`（当前基准 926 passed / 0 failed，Windows，2026-12-12）
3. `pwsh -File tools/fsec_gate.sh --full`（含 `audit_spec_cad --strict`、test-count 台账与 docs_gate）
4. `pwsh -File tools/package/make_release.ps1`
5. 用 zip 里的 `install.ps1` 在干净用户下装一次，跑 `aether-app help --json` 与 `aether-workbench.bat`
6. 把 `dist/SHA256SUMS.txt` 粘进 GitHub Release 说明；未签名要在说明里写清
