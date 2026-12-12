# 安全策略（SECURITY）

**适用版本：`0.1.0`。** 更早的提交不单独维护。

## 1. 这是什么东西，默认暴露什么

AETHER-CAD 是**单用户本地工具**，不是服务端产品：

- `aether-app serve` 只监听 `127.0.0.1:<port>`（默认 `7878`），**没有认证、没有多用户、没有权限模型、没有沙箱**。把它绑到 `0.0.0.0` 或做端口转发，等于把一个能读写本机文件的进程交给网络对面。
- `aether-app mcp-stdio` 是 stdio 子进程协议，安全性由调用它的宿主决定；它继承你当前的用户权限。
- `--out` / `--stdout` 会把文件写到调用方指定的**任意路径**（父目录不会自动创建）。这是设计如此——不要用它的路径参数处理不可信输入。

## 2. 我们认为的攻击面（按被利用的难易排序）

| 面 | 现状 | 说明 |
|---|---|---|
| **外部 CAD 文件解析**（STEP / IGES / DXF 导入） | 最值得关注 | 解析第三方文件时，畸形输入由内核显式拒绝（4xx + 原因），但**没有 fuzzing 语料、没有做安全审计**；解析器崩溃属于缺陷，请报 |
| **HTTP 路由**（`serve`） | 本机信任边界 | 无认证；跨域来源限制在 localhost/127.0.0.1；不要暴露到公网 |
| **MCP 工具调用** | 本机信任边界 | 工具能改工作区、能导出文件；宿主应只连接可信的 MCP 客户端 |
| **交付文件写出** | 调用方自负 | 见上条路径说明 |

## 3. 已知的安全相关现状（不美化）

- **没有做过安全审计 / 渗透测试**，仓库里也没有对应的证据。任何"安全"表述都只到"默认不对外监听"这一层。
- **CI 从未在 GitHub 上执行过**（v0.1.0 时仓库没有 remote），因此不存在"托管 CI 扫描通过"这类结论。本地复现记录见 `docs/evidence/`。
- 依赖面：Rust 依赖由 `Cargo.lock` 钉住（并有 `vendor/` 目录），OCCT 以预编译包形式**外部提供**（仓库不打包），版本为 `occt-8_0_1_rev4`。OCCT 自身的漏洞请直接向 OCCT 上游报告。

## 4. 怎么报

**走私密渠道，不要开公开 issue。**

- GitHub Security Advisories：`https://github.com/OWNER/aether-cad/security/advisories/new`（`OWNER` 是占位符，首次推送后替换为真实账号）
- 或者在 issue 里只写"需要私密渠道"，维护者会回一个可用的联系方式。

请附：版本或 commit、构建类型（产品默认 / 纯解析 / OCCT crate 套件）、复跑命令、最小复现文件（若是解析类问题）、以及你观察到的后果（崩溃 / 越界写 / 信息泄露 / 仅 exit code 异常）。

**响应预期**：两个工作日内确认收到并给出初判；确认后按"能否机器复现"决定是否进 `not_covered`/缺陷台账。

## 5. 加固建议（给使用者）

1. 只用本机 `127.0.0.1`，不要做端口转发；不需要 UI 时用 CLI。
2. 处理来源不明的 STEP/IGES/DXF 时，用低权限账户或一次性容器。
3. 不要用自动化流程把不可信输入直接拼进 `--out` 路径。

---

## English (short)

AETHER-CAD 0.1.0 is a **single-user local tool**, not a service: the HTTP server binds `127.0.0.1` only and has no authentication, multi-user model, or sandbox. The highest-risk surface is **parsing third-party CAD files** (STEP/IGES/DXF); malformed input is expected to be rejected explicitly, but there is **no fuzz corpus and no security audit** behind that claim. Hosted CI has never run (the repository has no remote yet), so no "scanned by CI" statement exists.

Please report privately via GitHub Security Advisories (the `OWNER` placeholder must be replaced after the first push) or ask in an issue for a private channel. Include version/commit, build flavour, a copy-pasteable command, a minimal input file, and the observed impact. We acknowledge within two working days.
