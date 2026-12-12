# AETHER-CAD v0.1.0 发布说明

**发布日期**：2026-12-12 ｜ **版本**：`0.1.0` ｜ **信封** `schema_version`：`"1.0"` ｜ **许可**：MIT

> 一句话：这是一个**能把"我以为做完了"变成"机器判定做完了"**的 CAD 内核与工作台。
> 它擅长"形状族明确 + 需要可核验交付（STEP ＋ 图纸 ＋ 审计报告）"的零件与中小装配；
> 它不是通用 CAD，也不假装自己是。

---

## 验证状态（发布后补记，2026-12-12）

- **hosted CI 首次全绿**：run [48981545191](https://github.com/GLFzr/aether-cad/actions/runs/48981545191) @ `b4a8f9c`，五个 job（ubuntu 解析构建 / ubuntu OCCT 构建+库测试 / windows 解析构建+CLI / frontend / scripts）。
- **产品默认（Windows + OCCT）门禁**：`tools/fsec_gate.sh --full` — audit `P0=P1=P2=0`、fmt/clippy CLEAN、`cargo test --workspace` **926 passed / 0 failed**（原始日志在 `docs/evidence/`）。
- **归档内的 `aether-app.exe` 未签名**（无 Authenticode 证书）：SmartScreen 会提示，属已知状态；签名通道已接（`tools/package/make_release.ps1 -SignPfx`）。
- 归档里的文档是**评审后版本**；`v0.1.0` 标签指向 `50b696c`，其后的提交只动测试、CI 与文档，**二进制未变**。


## 1. 这个版本能做什么

按使用场景列，每条都能在仓库里找到判据（命令 + 期望 + 证据路径）。

| 场景 | 能做的事 | 边界（同一句话里必须带上） |
|---|---|---|
| **单件建模** | 拉伸/回转/扫掠/放样、直孔/沉孔/沉头孔、阵列（矩形/圆形/自定义点）、布尔（并/减/交，含 N 元同轴多孔）、抽壳、圆角/倒角（逐边可行性预检，做不到会说哪条边、建议多大半径）、球/锥/环图元、变换 | 自由曲面造型只到"NURBS 控制网输入 + 参与布尔"；SSI/通用修剪/偏置不在范围 |
| **参数化** | 所有尺寸可用 `@param` 表达；设计表/多配置批量出结果；同基数编辑后几何引用不错位（TNP 持久 ID） | 不是特征树编辑器：没有 `edit.deleteFeature` 这类一等命令（等价路径是改写源码） |
| **特殊几何** | 标准渐开线齿轮（体积 rel 8.8e-7，STEP 里是真曲面）、螺旋扫掠、真螺旋牙螺纹 | 螺纹与变位齿轮的**体积口径** `not_covered`；斜齿/内齿/齿条/修形不做 |
| **装配（入口级）** | `part()` ＋ 四种 mate、BOM（件号/数量/材料/质量）、干涉窄相（重叠体积 / 最小间隙）、DOF 与机构运动学 | DOF/机构在 **crate 层**可用；产品 HTTP/MCP 入口仍是旧硬编码运动学 |
| **交付** | STEP（AP242，含 PMI）、DXF（HLR/图纸/钣金展开）、IGES、STL、2D 图纸（尺寸/标题栏/剖视）、质量/惯量/质心、STEP/IGES/DXF 导入并读回 | `export dxf` 是钣金展开通道：对无钣金属性的实体**恒不可用**（501 → exit 4，不落文件） |
| **AI / 自动化** | `aether-app <command>`（22 条命令，一条命令一个 JSON 信封，退出码稳定）、`serve`（HTTP ＋ 内嵌 WebUI）、`mcp-stdio`（JSON-RPC 2.0）、`script`（单进程多命令共享工作区） | 不跨进程共享状态：没有 daemon、没有会话目录；TUI 未做 |
| **仿真** | `aether-fea`：B-Rep 四面体网格 ＋ 线性小变形静力 FEM（悬臂基准 4 级网格单调收敛，最细级对 Euler-Bernoulli 误差 0.034%） | **库级能力，无产品通道**；不做接触/塑性/屈曲/模态/动力 |

---

## 2. 怎么装（三条路径）

前置：Rust **1.99.0**（`rust-toolchain.toml` 已钉住）＋ OCCT **8.0.1 rev4** 预编译包（仓库不打包）。

```bash
export OCCT_ROOT='<path-to>/occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
```

> 不设 `OCCT_ROOT` 也能编译并跑纯解析内核，但 OCCT 桥会**静默缺失**（只在日志 warning）。
> 这是"我这里圆角/NURBS 没反应"的第一嫌疑。

**A. 图形界面（Windows）**

```bash
cargo build -p aether-app --release
apps/desktop-shell/aether-workbench.bat
```

固定 `127.0.0.1:7878`：UI bundle 的 API base 是 Vite 构建期注入的，换端口 UI 能开但调不到内核（启动器会在报错里说明）。

**B. CLI**

```bash
cargo build -p aether-app
./target/debug/aether-app.exe help --json
./target/debug/aether-app.exe eval --source 'let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);'
./target/debug/aether-app.exe export stp --source 'let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);' --out build/part.stp
```

**C. MCP / AI**

```bash
./target/debug/aether-app.exe mcp-stdio        # 旧写法 --mcp-stdio 等价
./target/debug/aether-app.exe capabilities --schema   # 工具清单 + inputSchema
```

**没有的东西**：安装器（MSI/dmg）、代码签名、自动更新、崩溃上报、Linux 产品包。
双击 `.bat` 只有开发者能装；未签名的 exe 会被 Windows SmartScreen 拦，这是已知现状。

---

## 3. 验证数字（2026-12-12，Windows）

| 指标 | 数值 | 怎么复现 / 证据 |
|---|---|---|
| 测试 | **926 passed / 0 failed**（`RUST_TEST_THREADS=1`，产品默认构建） | `cargo test --workspace`；单一数据源 `docs/evidence/docs_gate/test_counts.json` |
| 格式 / Lint | `fmt` 无输出、`clippy -D warnings` 0 warning | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` |
| 交付审计 | `audit_spec_cad --strict` → exit 0，`P0=0 / P1=0 / P2=0` | `docs/evidence/fsec_battery_verify_20261209/audit_strict_20261212.log` |
| 电池包规模 | 861 实例 / 63 master / `exact 63/63`（faceted 0）/ 违规 `PRODUCT` 名 0 | `docs/FSEC_BATTERY_HANDOVER.md` §四（`exports/` 按 `.gitignore` 不入库，重生成见同文件 §七/§十） |
| 电池包质量 | BOM 71.204 kg / 几何 71.341 kg（契约目标 71.8±1.5 → PASS） | 同上 §二 |
| 统一 STEP | 5,589,215 B（分层 6 个 L1，865 NAUO / 7 父节点） | 同上 §四 |
| 实机审图 | 26 张 3064×1804 CATIA 截图逐张读图；7 个派生 STEP（无盖 1 ＋ 剖切 3 ＋ 试样 3） | `docs/evidence/fsec_battery_verify_20261209/L4_REVIEW.md` |
| Gate-S 诚实性 | 303 条用例；产品默认 **S 类 lie = 0**；总体 lie 34（产品默认非 S 15）；解析路径 S 残余 2；`fixed_ratio 0.749` / `resolved_ratio 0.828` | `docs/evidence/gate_s/report_final.json` |
| CLI 契约 | C1–C8 全 PASS（进程内 dispatch ≡ HTTP、导出字节相同、诚实失败、空 PATH 离线、确定性、文档同源）；AI 闭环 T1–T10 10/10 | `docs/evidence/waves/W10_CLI/REPORT.md` |
| CLI 冷启动 | `health` 中位 18.2 ms；`script` 单进程 vs 18 进程 1.77× | 同上 §6 |
| 文档数字门禁 | `python tools/docs_gate/check.py` → PASS | 本地 |

**关于仓库里查不到"861 实例"这个文件**：`exports/` 按 `.gitignore` 不入库（交付物只入库清单与哈希）。
入库的机器快照是 2026-12-11 的 **R4.1 前**状态——859 实例 / 62 master / 1 个 `FACETED_BREP`
（`docs/evidence/fsec_battery_verify_20261209/manifest_snapshot_20261211.json` 与
`step_hierarchy_evidence_20261211.txt`）。最终态 861 / 63 / `63/63`、5,589,215 B 记在
`docs/FSEC_BATTERY_HANDOVER.md` §四；要重新生成就按同文件 §七/§十 跑。**不要把 R4.1 前的快照数字当最终态引用。**

---

## 4. 已知边界（当前没有，不是"计划中"）

1. **Gate-S 34 条 lie 仍然存在**：产品默认 15 条非 S ＋ 解析 19 条；解析路径另有 2 条 S 类残余。
   它们是"已披露并映射 register"，**不是已修好**。`fixed_ratio 0.749` 表示仍有约 1/4 被审行为没真修。
2. **"S 类 lie = 0" 的定义域是产品默认构建**（默认 features 含 `occt`）。解析模式（`--no-default-features`）
   的残余不得被这个 0 掩盖。
3. **性能**：圆盘多孔族仍超目标（失败用例保留在 WP-K11 报告）。
4. **产品接线缺口**：R02/R03 请求级预算端到端、M16 装配/机构产品入口、M17 OCCT-owned 句柄的六个只读通道
   （返回显式 unsupported）、S09 部分可行圆角的产品级 warning。
5. **估计器**：圆角最大安全半径是 bbox/跨度代理，不是严格 rolling-ball 证明；轴承按包络件交付。
6. **CI**：仓库无 remote，`.github/workflows/ci.yml` **从未在 GitHub 上执行过**；所有"绿"来自本机与 WSL2 复现
   （`docs/evidence/waves/WP-I4/ubuntu_run.log`）。**托管 CI 在 v0.1.0 推送后首次运行**。
7. **安全**：未做安全审计与 fuzzing；默认只监听 `127.0.0.1`、无认证，别暴露到网络。见 `SECURITY.md`。
8. **验收红线**：安全关键件不要直接投产，交付前必须人工核验；任何一级绿灯都不代表上一级
   （`P0=0` ≠ 工程安全，`S 类 lie=0` ≠ 没有缺陷）。

---

## 5. 验收清单（拿到包的人自己跑一遍）

```bash
./target/debug/aether-app.exe version                 # 期望 version 0.1.0、schema_version 1.0
./target/debug/aether-app.exe health                  # 期望 kernel=AETHER-KERNEL-L6、status=ok
./target/debug/aether-app.exe eval --source 'let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);'
                                                      # 期望 snapshots[0].volume_mm3 = 4000.0、watertight=true
./target/debug/aether-app.exe export dxf --source 'let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);' --out x.dxf
                                                      # 期望 exit 4（钣金展开通道恒不可用）且 x.dxf 不存在
python tools/docs_gate/check.py                       # 期望 PASS
```

最后一条是刻意的**负向验收**：这个仓库承诺"失败要显式"，所以先验一条应该失败的。

---

## 6. 兼容性与升级

首个对外版本，不存在从旧版本迁移的问题。内部契约版本：`aether-contracts` **v3.7**、CLI 信封 `schema_version` **"1.0"**。
信封字段顺序固定（`ok → schema_version → command → status → [view] → data`），`data` 是内核响应原样 JSON——
下游请按字段名读，不要按位置解析。
