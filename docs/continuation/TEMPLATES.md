# 执行记录模板

这些都是待填项。未完成的格子保持空白或 null，不能作为验收凭据。总控复制到 docs/evidence/continuation/<轮次>/，首次建目录时在 docs/evidence/continuation/.gitattributes 写入 `** -text` 这一行（两个星号后有空格），保证 Git 不转换已签收证据的换行。此设置只作用于新证据目录。先 git check-attr text -- <实际文件> 核对，再记录摘要。

## BOARD.md

- 当前轮、目标、负责人、实际时间窗口、共同 base、接口版本、验收人、上一轮剩余问题
- 编译窗口、SW 独占窗口、磁盘余量、盲测保管人、允许使用的样本和外部动作
- 集成顺序、候选提交、门禁 run ID、继续条件、复评日期、恢复命令

| 模块 | 状态 | 实现者 / 树 / 基线 | 资源窗口 | 审查人 / 提交 | 阻塞与下一条命令 |
|---|---|---|---|---|---|
| A1 | queued | 待分配 | 未预约 | 待分配 | 读 next |
| A2 | queued | 待分配 | 未预约 | 待分配 | 读 next |
| A3 | queued | 待分配 | 未预约 | 待分配 | 读 next |
| B1 | queued | 待分配 | 未预约 | 待分配 | 读 next |
| B2 | queued | 待分配 | 未预约 | 待分配 | 读 next |
| B3 | queued | 待分配 | 未预约 | 待分配 | 读 next |
| C1 | queued | 待分配 | 未预约 | 待分配 | 读 next |
| C2 | queued | 待分配 | 未预约 | 待分配 | 读 next |
| C3 | queued | 待分配 | 未预约 | 待分配 | 读 next |

BOARD.md 记录资源、跨岗和异常；实时占用以 active.json 为准。每张子卡的批准材料各放在 A1、A2、A3、B1、B2、B3、C1、C2、C3 对应目录。REVIEW.md 先填写以下三行，替换尖括号及其中内容。通过时将 rework 改为 accepted。每个字段只能出现一次。

```text
reviewer=<复核人准确 ID>
commit=<被审完整 SHA>
verdict=rework
```

每次尝试在 BOARD.md 留下一行，时间统一为带时区的 ISO 8601。

```csv
module,attempt,slots,claimed_at,submitted_at,review_started_at,accepted_at,verdict,resource_wait_min,lead_minutes,agent_cost,cost_unit,reason
```

## 每卡的 proven_red.json

```json
{"base":null,"case_id":null,"hypothesis":null,"expected":null,"actual_before":null,
 "command":null,"exit_before":null,"raw_log":null,"cause_of_failure":null,
 "actual_after":null,"exit_after":null,"evidence_after":null}
```

先证明失败来自目标行为，不接受编译器缺失或零匹配作为业务红灯。若记录中展示旧审计命令返回 0 却漏掉错误，另写验证期望的测试并记录该测试非零。已修历史问题用旧提交或临时故障注入，不得伪造当前基线失败。

## REPORT.md 与 REVIEW.md

实现报告按目的与输入、改动及例外、命令与实测、负例与残余、交接五段写。注明 fixed（根因修复）、resolved（包括明确拒绝等有效处置）、not_covered（未测范围）的计数和分母，不将三者直接相加。

审查报告独立填写审查人与提交号、预先推导的期待、自己的测量、负向注入与恢复、是否影响旧功能、未决问题和裁决。每条阻塞附最小复现，结论只取 accepted 或 rework。replay.log 保留原始输出与退出码。

## ledger.json 和 negative.json

```json
{"candidate":null,"run_id":null,"workspace":null,"binary_sha256":{},
 "three_lists_ok":false,"missing":null,"fsec_ok":false,"docs_ok":false,
 "negative_ok":false,"source_logs":[],"remaining_risks":[]}
```

```json
{"cases":[{"case_id":null,"input_sha256":null,"expected":null,"observed":null,
 "reason":null,"detected":null,"restored":null,"log_ref":null}]}
```

## 指标明细与 metrics.json

每个独立工单一行，重复机时另存。个人自用同样区分作者和实际操作者。缺数据用空值。没有取得许可的材料只保留缺口描述。

```csv
pair_id,team_alias,family,revision,scope,held_out,repeat_use,manual_min,script_min,sw_min,aether_min,setup_min,review_min,rework_min,maintenance_min,unknown_count,critical_false_pass,complete,proof_ref
```

各路线的 *_min 是端到端总人工分钟，setup/review/rework/maintenance 是本方案已包含的拆项，不能重复累加。每条对照要有同质量判断和验收依据。另记基线脚本复用成本、机器等待以及失败补完成本。metrics.json 只对去重且可追溯的有效配对汇总。目标 basis 事前登记，个人路线另填扣除维护后的净节省，外部路线填团队维度。

```json
{"basis":null,"registered_before":null,"pairs":null,"teams":null,"repeat_teams":null,
 "paid_intent_teams":null,"median_saving":null,"net_saved_minutes":null,
 "critical_false_pass":null,"unknown_rate":null,"false_alarm_rate":null,
 "source_rows":null,"decision_supported":false}
```

## DECISION.md 与中断交接

1. 这轮原定验证什么，实际哪几项通过，哪些不确定？
2. 最佳对照与反对继续的最强证据是什么？是否有关键误放行？
3. 决定 continue、hold、stop 或 finish，写出触发依据、剩余投入上限和支持范围。
4. 留下 HEAD、候选、在途树、测试输出、临时文件归属、下一条命令和恢复条件。hold 给复评日期，stop 列维护范围。
5. 在证据齐全后才运行 draft。独立审查和人工决策由明确的负责人完成。

## 给阻塞任务的返工消息

> 只返工 <卡号>。被审提交 <SHA>，失败用例 <ID>。在 <树> 用 <命令> 复现，实测 <值>，期望 <值与来源>。保留原始失败材料。先改最小根因，再复跑本卡和相邻回归。禁止放宽验收、改基线或直接修改其他代理文件。若需要扩大写域，回报最小路径、原因和冲突卡。交新提交号和复核所需命令，上一签署作废。

