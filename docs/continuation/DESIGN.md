# 工程实现契约与最小演示

本文件规定下一阶段拟实现的接口与验收，只有 tools/continuation 下的派工工具已经随计划提供。新模块当前尚未交付。所有示例使用虚构件号和内部测试阈值，不代表制造标准。

## 1　第一条能给用户用的流程

工程师交给工具一个目录、一份经确认的需求和上一版交付件。首个输出回答三个问题：哪些文件有出入，哪些指定尺寸发生了变化，哪些结论还需要人判断。沿用原 CAD，先支持机加工安装板和 STEP。首月不要求迁移模型历史。

1. 准备 approved.json、pack/、manifest.json、可选 previous/ 与 change.json。规则和预期保存于独立批准区域，记录审批主体、时间、来源、版本、单位、适用配置和散列。受检输出不得自动改写批准记录。输出目录须在原件目录之外。
2. 先核对逐件清单，禁止路径逃逸，按文件内容识别而非假定扩展名可信。读取失败记录明确位置。散列只证明与受信任版本相同，不能证明符合设计。新设计没有批准的几何散列时按适用条款记录缺证，不阻止其他量测。
3. 将长度转换为 mm，保存原单位和坐标变换。基准不明、重复匹配、退化、读器少读实体时不可猜测。STEP 的文件名、PRODUCT、实体数量、装配实例和采购 BOM 行分别核对。
4. 用实际文件重算几何指标，将规则逐项落到量测证据。对比上一版后，先核对允许变化的范围，再检验其他不应改变的接口。规则未加载、测量不全、跳过验证不允许输出整体 pass。
5. 输出 report.json、独立可读的离线 report.html、仅含失败和待核对项的 review.csv。明细至少保留规则 ID、零件和版本、来源、期望、公差、实测、差值、精度与单位、证据文件、状态和建议动作。报告带工具版本和输入清单摘要。
6. 只在新目录生成修正版，重新测量。人工裁决作为单独记录，关联原结论与适用范围。原错误结果不可被覆盖成通过。

拟定命令，W03 完成后用第一个，W04 后用第二个。

```powershell
python -m tools.delivery_check check --contract approved.json --manifest manifest.json --input pack --out review-001
python -m tools.delivery_check diff --before previous --after pack --change change.json --contract approved.json --out review-002
```

## 2　跨代理的输入与结果约定

W02 总控先冻结 Python 数据结构、测试 JSON 和函数签名，变更记入 BOARD。下面是最小的可读示例，内部样本 D 偏心孔沿 X 的绝对位置。

```json
{
  "schema_version": "1.0",
  "part_id": "PLATE-D",
  "revision": "D",
  "configuration": "default",
  "units": "mm",
  "datum": "box_min_xyz",
  "approval": {"status":"fixture", "source":"contract.json#tasks.D"},
  "rules": [
    {"rule_id":"D-CENTER-X","kind":"axis_x","selector":{"axis":"+Z","diameter_mm":42},
     "expected":81.0,"tolerance_abs":0.001,"critical":true}
  ]
}
```

- manifest.parts[] 的单行至少包含 part_id、revision、configuration、step_file、quantity、sha256 或明确缺省原因。批准身份和 manifest 来源分别记录。fixture 仅在显式测试环境生效。生产模式需要已确认的证据来源。
- inventory.collect(root, manifest, contract) 返回文件身份映射及 findings。geometry.measure(file, datum, selectors) 返回测量列表和可用性。contract.evaluate(rule, observations) 返回 finding。contract.reduce_findings(rules, findings) 按规则覆盖和阻塞程度归并。report.write(result, output_dir) 以一次运行一个目录落盘。W03-B 作为编排者，不重新计算几何。
- finding 必备字段为 rule_id、part_id、revision、status、critical、expected、measured、unit、delta、bound、reason、evidence_refs。缺测数值用 null，禁止用 0 代替未知。每项证据至少携带输入文件散列、测量后端版本、原始值和来源。人工处置追加 disposition，不替换原状态。
- 检查后端能力声明有粒度。文件存在、身份、体积、孔值、装配干涉分别报告。多实体在单实体接口可返回 unsupported，不能仅选第一实体。密度缺失时可给体积；未指定材质不能声称实测质量。禁止把测量网格精度标为解析精度。

| 状态 | 解释 | 检查器进程结果 |
|---|---|---|
| pass | 有充分证据满足条款 | 所有必需条款通过且覆盖完整时 0 |
| fail | 证据证明违背要求 | 10 |
| unknown | 输入、精度、批准或测量不足 | 必需项存在时 11 |
| unsupported | 明确不在支持范围 | 必需项存在时 12 |

输入或规则损坏返回 2，运行时故障 4，I/O 5。正常报告归并先 fail，再 unknown，再 unsupported，最后 pass；非必需项仍列明。若规则是关键项就强制必需。所有进程的输出都要区分调用失败与业务失败。W09 适配现有 AETHER CLI 的 0/2/3/4/5，不破坏旧契约。10/11/12 映射到 3，JSON 中保留原判定、报告路径和 check_exit。不得以 HTTP 或 RPC 成功当成业务通过。

有可证明的绝对测量误差 u 时，对称公差 t 的判断为 |实测−目标|+u ≤ t 则 pass，|实测−目标|−u > t 则 fail，其余 unknown。公差为零且误差未知时不能声称精确。缺公差、未知单位和精度不足不能套用示例阈值。误差上限由量具给出或记录不适用理由，禁止默认为零。

## 3　可直接落地的质心诊断

历史前提：均匀材料、无相交的四个对称安装通孔、内部中心通孔、可选同轴沉孔。沿用 baseline/contract.json 的 L、W、T、H=mountD、D=boreD、O=offsetX、B=counterD、Z=counterDepth。沉孔自上表面向下。无沉孔时令去除环体积为零。

```text
V0 = L W T
V4 = 4 π (H/2)^2 T
Vc = π (D/2)^2 T
Vr = π (B²-D²) Z / 4
V  = V0 - V4 - Vc - Vr
X  = L/2 - O (Vc + Vr) / V
Y  = W/2
Zc = T/2 - ((T-Z)/2) Vr / V
```

E 版在四竖棱做 R8 后，V 再扣 (4−π)·8²·T。对称去除不改变相对板心的偏矩。平移后按向量加回。此公式不能直接套用到越界孔、相交孔、斜孔或非均匀材料。

从 crates/aether-lang/src/evaluator.rs 的 drill_hole 追踪每步输入，核对布尔后体积和三轴一阶矩、Handle 与快照转换、contracts/src/lib.rs 中 mass_properties_at 和 set_mass_properties、mcp/src/tools.rs 的精度说明。完整路径见各 crates/aether-* 目录。历史实现根据有无惯量给出精度标签，单靠这个标签不足以断言质心算法的精度。区分实际数值偏差和报告错误。将 D 的沉孔当完整大圆柱重复扣孔是必须捕获的负例。

默认入口依次发送 initialize、notifications/initialized、tools/list、aether_apply_code_patch、aether_audit_geometry_health、aether_mass_properties、aether_export_manufacturing_bundle，保存 bundle.stp 原始文本到文件，再 aether_import_step(activate=false)。密度固定 2700 kg/m³，仅与相同密度或按均匀体积计算的理论质心比较。先只测体积/质心，能力未覆盖的惯量仍用 null。原始日志保留后端与错误，及时截取第一处分歧，不允许把 STEP 回读结果写回工作区掩盖来源。

## 4　场景矩阵与回归

| 样本 | 独立判断 | 最低验收 |
|---|---|---|
| A、B、C、D、E | 数学体积加独立几何重建，双向布尔差，B-Rep 有效性 | 一个有效实体；孔轴、直径、深度、外廓误差 ≤0.001 mm；体积相对差 ≤1e-5；多料与少料合计 ≤0.01 mm³ |
| B 冒充 C | 体积相同，Ø42 的 X 从 81 变 75 | 位置差 6 mm 必须报警；不得由体积替代检查 |
| A 的 12 种厚度 | 6–17 mm，逐件重新读文件 | 12 个独立正确实体，错版、断写或缺件定位到行 |
| FSEC 交付包 | 逐件检查与原装配检查分开 | 缺件、前后板对调、同件号换几何、条款长度变化分别定位 |
| 回转件、小装配 | 闭式剖面、独立坐标变换、指定装配对 | 明确几何误差、接触和装配规则的适用范围，未测不可放行 |
| 盲测 | 独立保管者给出的批准答案与人工复核 | 逐件统计 TP/FP/FN/TN，单列 unknown、unsupported、放弃、重试和耗时 |

独立几何量具与产品同用 OCCT 技术体系时必须披露。最终候选增加真实异种 CAD 抽检和人工量测，无法取得时限定外部兼容声明。负样本不参与计时均值，单独报告误放行。机器耗时重复测量必须记录环境、冷暖状态、是否复用原生特征、输出格式、程序散列和重试；独立用户数与机器重复次数分开。

## 5　后期模块的连接顺序

W05 将求值与交付分开。原参数扫描保留，新增批处理只调用已有稳定几何入口。单行以 job_id、configuration_id、source_hash、parameters、backend_version、requested_outputs、artifact_hashes、status、reason 和 elapsed_ms 可恢复。W06 只让已通过的候选进入排序，最后重算入选者。缺测不伪造成大罚值或零分。W08 的装配约束按明确实例与世界变换给出，不把所有零间隙当冲突。

W09 开始前，由总控把后端无关的请求与响应类型、能力注入接口放在 aether-contracts，app 负责调度，mcp 只依赖接口，避免循环依赖。先接只读 check 和 diff，再接有配额的 batch 和 search。保持现有工具名称、返回结构与旧脚本可用。Python 原型若确实成为瓶颈才迁到 Rust，迁移后必须逐条对照同一测试集并明确唯一权威实现。
