# 从可信基线到实际交付检查　W00–W03

每行交给一名子代理。前置只列实现所需的已审产物。没有前置的模块按 DESIGN.md 和仓库内 docs/continuation/baseline/ 的既有样本开工，原实验包与真实桌面均非默认依赖。模块内自测由作者负责，运行时跨模块接线、冻结接口和整体验收由总控负责。公共入口由下表指定的唯一作者维护，其他模块不得顺手修改。使用临时替身时需记录替换对象，集成验收换回真实组件。

## W00　解决测错代码的问题，同时开始取证和需求登记

| ID | 独立角色与任务 | 前置子包 | 独占写域 | 具体实现与产物 | 可执行验收或反例 |
|---|---|---|---|---|---|
| W00-A1 | 三构建门禁维护者 | - | tools/lead_gate/gates.sh | 从脚本位置推导仓库，继承 OCCT_ROOT，分别使用本树 target 与 target/analytic。记录当前路径、HEAD、构建选项、程序散列和三份测试列表。对缺少脚本、空名单、列表命令或 comm 失败返回非零。 | 从异地调用副本，用替身模拟一次 list 失败、空名单及缺 Gate-S。逐项检查非零退出，原仓库未写入。真实构建由总控在 A1–A3 合并后串行复验。 |
| W00-A2 | FSEC 运行隔离维护者 | - | tools/fsec_gate.sh | 保护既有 --build、--full 调用。每次在独立目录保存 stdout、stderr 与各步骤退出码。新增只检查模式，分开重建、已有包校验及刷新文档，记录包与候选对应关系。 | 在临时树前后比较文件摘要。只检查时台账、文档、原包均不变。模拟重建失败，旧包依旧可读也应阻断。 |
| W00-A3 | 门禁黑盒测试作者 | - | tools/lead_gate/sandbox/ | 创建两份不同 HEAD 的最小临时 Git 树和可注入结果的 cargo、python、comm 替身，记录调用顺序、读取路径和写入位置。用 Python unittest 固化旧脚本行为与修复期望。 | 替身必须在隔离目录执行，先检查硬编码路径，禁止运行会跳回主树的原脚本。对比伪绿与真实失败，接入 A1、A2 后两树互不污染。 |
| W00-B1 | 实验档案校验员 | - | tools/cad_trials/archive/check.py tools/cad_trials/archive/test_check.py | 按 docs/continuation/README.md 中归档摘要和 geometry.csv 重算 STEP 文件散列，区分试跑、正式轮和专用对照。核对环境、二进制来源和失败记录，缺原包输出 unknown 与缺件索引。 | 本机原包完整时逐项验证 142 条，校验每条路径留在归档内。对临时包执行替换一件、丢一件、混入另一程序摘要三种注入，均不可报全通过。 |
| W00-B2 | 历史代码盘点员 | - | docs/continuation/inventory/history/ | 用 git worktree list --porcelain、git branch --contains 和 git diff 只读定位 349b830、旧 Wave 4 三包及 929b747。逐包列来源、测试入口、未审风险、工作树状态和可恢复边界。 | 每条结论给出提交号与可重放命令。用祖先判定区分已并入与仅保留的工作，禁止把历史绿灯算入新候选。 |
| W00-B3 | 可迁移复现实验作者 | - | tools/cad_trials/archive/replay/ docs/continuation/inventory/replay/ | 从 A–E 源码、时间表和环境记录提取可携带的输入包，列实际实验脚本与最终版本差异；把根目录、模板、可选读器和 SW 连接改成显式参数。默认仅做离线预检。 | 移到含中文和空格的临时目录，禁用原 exports 路径后仍能解析五版及十二厚度。缺外部软件时列缺口，不启动 COM、不触碰用户文档。 |
| W00-C1 | 试点需求与访问边界负责人 | - | docs/continuation/field/ | 制作改版单采集表，记录授权用途、匿名团队、产品族、既有自动化、历史返工、原始工时、下一次真实改版与资料到期处理。定义内部演练和外部记录的标识。 | 用正确、错版、缺批准三份虚构样本演练，未授权资料不能进入归档。无外部数据时保留实际缺口、复查人和日期，不联系外部人员。 |
| W00-C2 | 样本隔离与去重作者 | - | tools/cad_trials/intake/split/ | 按产品族、源件散列和修订链做分组，生成开发集、留出集及冲突列表。内部合成数据单独分栏，疑似重复或授权不明的样本进入隔离列表。 | 改文件名、重排输入、同一件跨团队复用、同族不同修订分别测试，不能跨集泄漏或增加独立样本数。不同顺序产生相同分组。 |
| W00-C3 | 盲测答案与计时协议作者 | - | tools/cad_trials/intake/freeze/ | 按工单冻结允许变更、不可变接口、判据、计时区间与版本；输出开发者可见索引及独立保管人持有的答案索引。只记录授权来源，不把答案放进模型上下文。 | 重复登记、回写答案、计时缺终点、内部样本误标外部时明确报错。模拟先封存输出再揭晓，能追踪每次规则变化。 |

## W01　建立独立基准、故障样本与实测工具

| ID | 独立角色与任务 | 前置子包 | 独占写域 | 具体实现与产物 | 可执行验收或反例 |
|---|---|---|---|---|---|
| W01-A1 | 闭式体积与质心量具作者 | - | tools/cad_trials/centroid/analytic/ | 从九个设计参数独立计算每步移除的体积和三轴一阶矩，沉孔仅扣环体积、E 另扣四角。对镜像、平移、孔序变化生成 JSON 真值，越界或相交时明确拒绝该公式。 | C、D 的 X 分别为 74.291601062 和 74.110850461 mm 附近。把沉孔当完整圆柱或错换轴时必须失败，不能从历史输出表抄答案。 |
| W01-A2 | 双后端测量探针作者 | - | tools/cad_trials/centroid/probe/ | 从已提供的默认和解析二进制逐步执行板、孔、沉孔和圆角，采 MCP、HTTP、STEP 回读的体积、质心、密度来源和精度声明。锁定程序散列，保留原始 JSON 与后端标识。 | 先用对称 A、B，再测偏心 C、D。无读器、缺字段、旧快照或二进制变化均单列。执行回读前后核对活动件不变，禁止假定两个构建等价。 |
| W01-A3 | 逐步分歧定位与回归补丁作者 | W01-A1 W01-A2 | tools/cad_trials/centroid/diagnosis/ | 逐轴将理论值与探针对齐。由 evaluator.rs 的 boolean_op 和 auto_kernel.rs 的 solid_metrics 确认实际句柄后端。仅在命中解析路径时追 exact_tessellator.rs 的 com 和 exact_signed_vol、tessellator.rs 的 solid_metrics。只把经复现的路径定为根因。生成供 W02-A3 应用的 cont_centroid.rs 补丁和基线日志。 | 临时换成离散质心或交换轴，定位首个异常操作及误差。当前版本无偏差则保留实测与可退化测试。禁止将必红用例直接混入常绿套件。 |
| W01-B1 | 交付包副本与故障注入作者 | - | tools/cad_trials/pack_cases/mutate/ | 建临时包，保留时间戳，生成前后板交换、漏件、同件号换几何、名义长度加 5 mm。提供文件级变更清单和原件前后散列，不写回来源目录。 | 在独立虚构包上演练中途抛错、缺源文件与链接越界。检查原件摘要未变，各样本只动预期字段或文件。 |
| W01-B2 | 小型错件夹具作者 | - | tools/cad_trials/pack_cases/fixtures/ | 无需 FSEC 私有文件，按 baseline 生成同体积 B、C 板件对和简化前后板；另含不同 LOD、合法同名配置、缺依据和强制未知样本。附期望规则及独立来源。 | 仅体积对照不能分辨 B、C，坐标对照能指出中心从 75 变 81 mm。改变文件名和时间后，期望仍与实际孔位相关。 |
| W01-B3 | 旧审计边界复现员 | W01-B1 W01-B2 | tools/cad_trials/pack_cases/compare/ | 在临时包上用原 audit_spec_cad.py --strict 与独立实测对照，汇总 P0/P1/P2、程序退出码、期望、实测和漏检类别。支持只有简化夹具时的明确缺项模式。 | 规格长度加 5 mm 的正对照必须触发漂移；若遇历史漏件或错发则指明是否仍复现。复现 ENVELOPE_DRIFT，保留旧 L0 输出与几何结论。 |
| W01-C1 | 多路线运行协议作者 | W00-B3 | tools/cad_trials/runner/run.py tools/cad_trials/runner/record/ | 统一 run_id、模型、提示预算、重试、冷暖、机时和人时记录。用单独进程运行 AETHER 与 Python，保留新鲜工件校验，把 SW 适配器作为可选提供者。 | 故意返回旧文件、空字节、超时或仅 RPC 成功，全部保留失败行。重放三轮时同一订单只计一个独立样本。 |
| W01-C2 | SolidWorks 原生连接作者 | W00-B3 | tools/cad_trials/runner/sw/ | 检查真实 MCP 版本、GB 模板和空闲专用会话，区分新建文档与复用 D1@Plate；记录适配补丁、控件 API、实际文档路径和返回码。仅关闭本任务新建且身份匹配的文档。 | 无软件、已有无关活动文档、模板丢失、保存失败均停在安全点。具备独占窗口时实跑 A 与十二厚度，记录未成功样本，禁止模拟实机。 |
| W01-C3 | 独立 STEP 验收量具作者 | - | tools/cad_trials/oracle/ | 实现 verify.py 独立读实际 STEP，查 B-Rep、实体数、边界、圆柱轴及深度，与数学基准重建体做双向差；冻结读器依赖和单位，注明共享 OCCT 的局限。 | 校验 A–E 和十二厚度，B 当 C 须指出 6 mm。读器缺失、损坏文件和多实体非零退出。试跑件、正式轮次和专用脚本分别计数。 |

## W02　质量属性修复与交付契约

| ID | 独立角色与任务 | 前置子包 | 独占写域 | 具体实现与产物 | 可执行验收或反例 |
|---|---|---|---|---|---|
| W02-A1 | 几何一阶矩修复作者 | W01-A3 | crates/aether-kernel/src/ crates/aether-lang/src/evaluator.rs | 只修改首次分歧对应的函数。核查体积和质心采用同一几何依据，处理扣除重叠、裁剪与布尔组合。无法可靠计算时暴露来源及限制。未复现时保留调查结论，不做推测性重写。 | 以 W01 的补丁在隔离树复跑。镜像和平移不改变体积，质心按变换更新，闭式件各轴误差不超过 0.0001 mm。禁用修复能复现异常。 |
| W02-A2 | 质量精度契约作者 | W01-A2 | crates/aether-contracts/src/lib.rs crates/aether-mcp/src/tools.rs | 分辨惯量可用性、体积和质心的依据，检查 mass_properties_at 与 set_mass_properties，保留旧字段及序列化兼容。不能确认精度的路径给未知或降级及原因。 | 构造无惯量但有质心、未指定密度、网格质心与精确体积混合结果，确认不误标闭式或填 0。wp_d1_mass_properties 保持兼容。 |
| W02-A3 | 跨通道回归作者 | W01-A3 | crates/aether-app/tests/cont_centroid.rs | 应用 W01 的测试补丁，按固化真值测默认与解析路径的 A–E、镜像、平移、孔序和 STEP 回读。基线先红，等 A1、A2 集成后独立复测，严禁削弱断言。 | cargo test -j 1 -p aether-app --test cont_centroid，追加 --no-default-features 再跑。核实测试非空；只改精度说明而数值未修时用例必须失败。 |
| W02-B1 | 清单身份与路径校验作者 | - | tools/delivery_check/inventory/identity.py tools/delivery_check/inventory/test_identity.py | 统一件号、版本、配置、LOD、相对路径和数量的键，规范 Windows 大小写、分隔符与根目录边界。只在可信根目录内读取，保留原始名称与冲突候选。 | 重复键、大小写碰撞、绝对路径、上级路径和链接出界应拒绝。相同件号的合法不同配置均保留，目录外文件不得被打开。 |
| W02-B2 | STEP 文件身份读取作者 | W01-B2 | tools/delivery_check/inventory/product.py tools/delivery_check/inventory/test_product.py | 使用标准库提取文件散列与 STEP PRODUCT 身份，处理跨行、引号、注释、多个产品及未知编码。明确文件完整性与设计正确性两类证据的边界。 | 文件名正确而 PRODUCT 错位时报出原值与期望；多产品歧义、截断文件和缺批准散列不能认作已核验。B/C 位置差留给几何层。 |
| W02-B3 | 逐件核对与清单归并作者 | W01-B1 W02-B1 W02-B2 | tools/delivery_check/inventory/__init__.py tools/delivery_check/inventory/collect.py tools/delivery_check/tests/test_inventory.py | 按 DESIGN.md 实现 inventory.collect，接入 B1、B2 的身份和文件读取器。串联漏件、额外件、替换件、缺摘要和未能测量的原因，建立相对路径到证据的映射。 | 先注入内存样本，再用 B1、B2 对同一案例实测。漏前板必须指出前板，合法版本差不能互相替代，未知仍保留后续量测机会。 |
| W02-C1 | 规则加载与批准状态作者 | W00-C1 | tools/delivery_check/contract/load.py docs/continuation/examples/ | 建立版本化规则解析器，检查唯一 ID、基准、单位、公差、配置、批准来源、适用版本。只读映射旧 spec_contract.json 的 DEC-01、DEC-04；fixture 仅用于测试。 | 同一目标在已批准与待复评时结果有别。改写来源、缺规则、重复 ID、测试规则进入生产模式不得自动通过。旧文件未变。 |
| W02-C2 | 单条判定与误差传播作者 | - | tools/delivery_check/contract/evaluate.py tools/delivery_check/contract/test_evaluate.py | 实现 evaluate，统一单位后按绝对误差界和公差判断 pass、fail、unknown、unsupported。输出原值、单位、差值、误差界和可追溯证据，禁止无来源的默认密度。 | 恰在容差边缘、误差区间跨边界、缺精度、非有限数、单位不明、无对应测量，分别验证结论与 reason。 |
| W02-C3 | 全量覆盖与结果归并作者 | W00-C3 W02-C1 W02-C2 | tools/delivery_check/contract/__init__.py tools/delivery_check/contract/reduce.py tools/delivery_check/tests/test_contract.py | 实现 reduce_findings，核对规则到结果的一一对应，关键项强制必需，按规定优先级归并；固定顺序并保留全部不适用和未测项。接线时从 C1、C2 公开接口导入。 | 有一条必需规则无结果、两条结果抢同一 ID、只有空列表、人工裁决覆盖原失败时均不能误放行；打乱输入不改变报告。 |

## W03　交付检查、复核页与外部实物案例

| ID | 独立角色与任务 | 前置子包 | 独占写域 | 具体实现与产物 | 可执行验收或反例 |
|---|---|---|---|---|---|
| W03-A1 | 真实 STEP 读取与世界基准作者 | W01-C3 | tools/delivery_check/geometry/reader.py tools/delivery_check/geometry/test_reader.py | 独立于试验量具实现生产读器，保留实体与实例计数、原始单位、坐标变换、测量精度及来源。检查文件、读器和有效性，禁止只取第一个实体。 | 单位差 25.4 倍、旋转基准、故障读器、多实体和空 STEP 分别复测。合法变换后同件结果相同，变换无来源须标未知。 |
| W03-A2 | 安装孔和沉孔识别作者 | W01-B2 | tools/delivery_check/geometry/holes.py tools/delivery_check/geometry/test_holes.py | 按法线方向、材料内外侧、轴线、裁剪边和轴向范围识别圆柱，合并同轴分割面。对区间配对判断通孔、沉孔和阶梯深度，排除外圆及 R8 角。 | 一孔被切成两面时只计一次，两个相邻同径孔不得合并。移孔、沉孔端面反向、误把圆角当孔等反例均可定位或显式未知。 |
| W03-A3 | 选择器匹配与测量出口作者 | W02-C2 W03-A1 W03-A2 | tools/delivery_check/geometry/__init__.py tools/delivery_check/geometry/measure.py tools/delivery_check/tests/test_geometry.py | 实现 measure(file, datum, selectors)，按尺寸和轴向一一匹配候选，保留未知与歧义。将量测及其上下界交给 evaluate。用独立 oracle 复核正例，生产代码不依赖测试量具。 | A–E 正例按已冻结阈值通过，B 冒充 C 输出目标 81、实测 75、偏差 −6 mm。孔径对换、漏孔和深度不符分别定位，歧义不自动放行。 |
| W03-B1 | 端到端命令调度作者 | W02-B3 W02-C3 W03-A3 | tools/delivery_check/__init__.py tools/delivery_check/__main__.py | 提供 check 入口，严格校验目录、规则和清单版本，调用 collect、measure、evaluate、reduce_findings 和 report.write。沿用 DESIGN.md 的退出码，保留失败报告，输出目录不与原件重合。 | python -m tools.delivery_check check --help 可用。分别模拟坏规则、执行异常、I/O、失败、未知及不支持，退出码为 2、4、5、10、11、12，全部通过才返回 0。 |
| W03-B2 | 离线复核页与证据导出作者 | W02-C1 | tools/delivery_check/report/__init__.py tools/delivery_check/report/basic/ | 接收统一结果，实现 report.write。输出 report.json、report.html 和 review.csv，按风险与件号排序，逐项展示实测、偏差、批准依据、证据位置与待办。转义 HTML 与表格公式，使用独立运行目录。 | 断网打开页面，恶意标题作为文本展示，CSV 不执行公式，原始数值在 JSON 中可追溯。写入中断不能留下可被误读的成功报告。 |
| W03-B3 | CLI 黑盒验收作者 | W01-B3 W03-B1 W03-B2 | tools/delivery_check/tests/test_cli.py | 在临时目录用子进程测试真实入口，构造正确、错版、缺件、未知、空量测和混合结果。核对退出码、JSON、HTML、CSV 的件号、规则数与证据引用，不依赖命令内部函数。 | 使用 python -m unittest discover -s tools/delivery_check/tests -p test_cli.py。原包前后散列一致。预留上一轮成功页后再故意失败，禁止取旧结果；缺量具不能跳过后声称通过。 |
| W03-C1 | FSEC 清单适配作者 | W02-B1 | tools/delivery_check/adapters/fsec_manifest.py tools/delivery_check/adapters/test_fsec_manifest.py | 把 manifest.parts 的 part_number、step_file、qty_in_pack、lod、mass_model、mass_density_kg_m3、bom_mass_source 显式映射到新契约，缺 revision 或 configuration 时保留未知，分开主件、子装配、派生试样和装配实例。保留多实体声明及原始记录位置。 | 对照历史 63 行并输出本次增删差异。主件数不等于实例数，THM-PLATE-01 不能隐式取首个实体，代理质量不得标材料实测。 |
| W03-C2 | 前后端板规则与覆盖范围作者 | W02-C1 W01-B2 | tools/delivery_check/adapters/fsec_rules.py tools/delivery_check/adapters/fsec_fixtures/ | 对照 fsec_battery.rs 的 build_box_end_plate，把前板沿 +X 的两个 Ø60 圆孔和两个 45×22 mm 矩形口、后板无开口写成独立试验规则。映射 YZ 平面到检测基准，不假定零件从 Z=0 开始。明确来源是试验约束还是批准条款，保留既有 not_covered。矩形口无测量器时返回逐项未知，不用圆孔通过替代。 | 前板被换成带正确件号的后板时，圆孔数必须不符。只缺矩形开口时若未支持须阻止自动放行。未知来源的几何规则不能提升为生产批准。 |
| W03-C3 | FSEC 与旧审计并行对照作者 | W01-B3 W03-A3 W03-B1 W03-B2 W03-C1 W03-C2 | tools/delivery_check/adapters/fsec.py tools/delivery_check/tests/test_fsec.py | 组合适配器、清单和规则，提供无私有数据的最小集成用例及可选真实包运行模式。分别记录旧 L0、新检查、逐件读回和未测范围。说明历史 8 项体积差、1 项不可比在当前版本的去向。 | 在临时包重复漏前板、前后板交换、同件号异几何和仅改长度。逐项比较预期。原包缺失只能签简化用例，真实验证单列未完成。 |
