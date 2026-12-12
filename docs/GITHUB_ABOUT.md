# GitHub 仓库展示配置（GITHUB_ABOUT）

给 `gh repo edit` / 网页 Settings 用的**逐字可复制**内容。原则：只写能核验的，不写"production-ready"这类词。

> **第一次推送后**，把下面所有 `GLFzr` 换成真实账号（或用 `gh repo view --json nameWithOwner -q .nameWithOwner` 取）。

---

## 1. Description（仓库简介，≤350 字符）

**首选（英文，96 字符）**：

```
Pure-Rust CAD kernel + parametric .aether DSL + AI-native workbench (CLI/HTTP/MCP) with self-verifying STEP delivery.
```

**备选（中文，41 字符）**：

```
纯 Rust CAD 内核 + .aether 参数化语言 + AI 原生工作台；交付前自己读回自己写出的文件。
```

**不要用**（会变成虚假声明）：`production-ready CAD kernel`、`industry-leading geometry engine`、`fully validated STEP AP242`、`CI-verified`。

理由：项目当前的口径是"工程可用（需人工核验）"——产品成熟度 3.5/5、Gate-S 已知缺陷 34 条、CI 从未在 GitHub 跑过。
简介里写 `self-verifying` 是准确的（STEP 写出后读回重解析、三方体积对账 1e-6），写 `validated` 就不准确了。

---

## 2. Topics（≤20 个；小写、用连字符）

```
rust
cad
brep
geometry-kernel
computational-geometry
parametric-cad
aether-dsl
step-ap242
dxf
iges
occt
open-cascade
mcp
json-rpc
cli
ai-agents
feature-recognition
sheet-metal
```

逐个理由（避免堆标签）：

| topic | 为什么准确 |
|---|---|
| `rust` | 工作区 12 个 crate 全是 Rust；前端 TS/TSX 只是 UI |
| `cad` / `parametric-cad` | 参数化单件建模 + 装配入口子集 |
| `brep` / `geometry-kernel` / `computational-geometry` | 混合 B-Rep（精确 manifold + 多面体）、容差体系、HLR |
| `aether-dsl` | 仓库自有语言的名称，避免和通用词混淆 |
| `step-ap242` | 交付格式与 PMI 通道；注意 AP214 只在特定路径出现，不是默认声明 |
| `dxf` / `iges` | 真实存在的导入导出通道（`dxf` 走钣金展开，对普通实体恒不可用——这是已知限制，不是标签错误） |
| `occt` / `open-cascade` | 产品默认后端 |
| `mcp` / `json-rpc` | `--mcp-stdio` 是真实入口 |
| `cli` | 22 条命令、一条命令一个 JSON 信封 |
| `ai-agents` | AI 原生操作面是设计目标，且有 `docs/CLI_PLAN.md` 的 AI 契约 |
| `feature-recognition` | `aether-decompiler` 的 AAG 特征识别（反推 DSL） |
| `sheet-metal` | 仅单直折弯 + 展开图 DXF（库 API 级），标签本身不夸大 |

**不建议加**：`3d-printing`（STL 有但不是主打）、`fea`（只有库级线性静力、无产品通道，加标签会被读成"能算仿真"）、
`robotics`、`manufacturing`（会暗示 CAM/PLM）。

---

## 3. Homepage（主页）

**建议：先留空。**

原因：仓库目前没有可访问的站点；填一个占位域名比留空更糟。等有真东西再填，优先级如下：

1. **有 GitHub Pages 的文档站** → 填站点根 URL（`https://GLFzr.github.io/aether-cad/`）。
2. **只想让人先读 README** → 填 `https://github.com/GLFzr/aether-cad#readme`（真实可访问，不是幻觉）。
3. **要放 release 包** → 填 `https://github.com/GLFzr/aether-cad/releases/latest`。

**不要**填：`aether-cad.com` 之类未注册域名、内网地址、`localhost`。

---

## 4. 一次跑完（复制粘贴）

```bash
GLFzr=GLFzr   # 换成真实账号
REPO=aether-cad

gh repo edit "$GLFzr/$REPO" \
  --description "Pure-Rust CAD kernel + parametric .aether DSL + AI-native workbench (CLI/HTTP/MCP) with self-verifying STEP delivery." \
  --homepage "" \
  --add-topic rust \
  --add-topic cad \
  --add-topic brep \
  --add-topic geometry-kernel \
  --add-topic computational-geometry \
  --add-topic parametric-cad \
  --add-topic aether-dsl \
  --add-topic step-ap242 \
  --add-topic dxf \
  --add-topic iges \
  --add-topic occt \
  --add-topic open-cascade \
  --add-topic mcp \
  --add-topic json-rpc \
  --add-topic cli \
  --add-topic ai-agents \
  --add-topic feature-recognition \
  --add-topic sheet-metal
```

> `--add-topic` 是**增量**操作：重复执行不会报错，但也不会去重旧标签。要清空重设，先在网页 Settings 里清掉 topics，再跑上面这条。
> `--homepage ""` 表示清空；要设置就换成真实 URL（见 §3）。

## 5. 其它 Settings 建议

| 项 | 建议 | 理由 |
|---|---|---|
| Issues | **开** | 模板已经把"判据 + 原始输出"变成必填项 |
| Discussions | 关（先） | 没有人回答问题时会变成荒地 |
| Wiki | 关 | 文档在 `docs/` 里，双份会漂移 |
| Projects | 关（先） | 单人 + 代理协作，看板是额外维护成本 |
| Releases | 打 `v0.1.0` tag 并挂 `docs/RELEASE_NOTES_v0.1.0.md` 的内容 | 首个对外版本；**不要**在没有可下载包时写 "installer available" |
| Actions | 开，但**不要**把徽章改成 passing | 首次 run 之前状态就是 UNVERIFIED |
| Security | 开 Security Advisories | `SECURITY.md` 里的私密渠道依赖它 |
| Branch protection | `master` 要求 PR + 至少一次审查 | CI 绿之前**不要**把 required check 设成 `ci.yml` 的 job，会把所有 PR 卡死 |

## 6. 徽章的真实性检查（提交前自查）

- [ ] 没有任何徽章指向 `actions/workflows/*.yml/badge.svg`（没有 hosted run 时会 404 或显示 unknown）
- [ ] 没有 codecov / stars / downloads 之类"没有数据"的徽章
- [ ] `rust` 徽章的版本与 `rust-toolchain.toml` 一致
- [ ] `release` 徽章的版本与 `Cargo.toml` 的 `workspace.package.version` 和 `aether-app version` 输出一致
- [ ] 测试数只出现在 `<!-- AUTO:test-counts-inline -->` 块内（`python tools/docs_gate/check.py` 必须 PASS）
