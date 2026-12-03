# execution-workspace/write-admission Specification

## Purpose

定义工作区编辑范围、受托写入排他和资源释放证明，以及围栏失效后的结算边界。同一工作区存在多个使用者时，调用方据此区分允许协作编辑、可进行的材料观察与需要排他的外部效果。

## Requirements

### Requirement: 工作区写入依据取自调用范围和实际占用

Session 的协作编辑范围 SHALL 来自核验的工作区。消息来源、历史 Action、阶段或其他会话活跃不授予独占 writer；普通消息继续使用同一编辑边界。Host 的 Git 写许可与 Effect 围栏只约束所属受托操作。

#### Scenario: 有界观察与必须释放的资源

- **WHEN** 操作需要等待 Session 静默，或终态清理要求确认工作区已让出
- **THEN** Host SHALL 在等待上限内返回确认或未确认。允许未确认静默的原操作可按其原保护继续；需确认退出的删除、重建保持受阻、保留目录及原 owner，明确恢复。Project/Change 正停止、启动或有未确认清理时保留实际冲突，禁止用超时放行。

#### Scenario: 等待 Ready 工具的 Turn 与其他写入者

- **WHEN** 活 Turn 请求同步当前目标，需要覆盖文件
- **THEN** Host SHALL 核对原请求身份，排除请求者自身，按原准入检查同 Workspace 的其他 Turn、启动停止、Service 与 helper，取得临时写占用并保持到原实际执行收束。其他 writer 未让出时返回具体受阻且不写，不停止其他 Session 或服务；独立范围及只读查询继续。反向准入时，WorkRound 或独立 Session 请求已被占用的同工作区写入 SHALL 收到实际受阻原因，不能抢占或停止持有者。
- **AND** 若另一 Turn 在 Ready 等待仓库许可期间获准使用同一规范路径，Ready 在登记临时写占用后、产生首个同步写效果前 SHALL 按 Turn 准入的同一临界区核对活跃使用者。仅排除本次请求者的精确 Session 与 Turn；其他工作区的 Turn 可继续。
- **AND** 仍有同工作区的其他活跃 Turn 时，本次同步 SHALL 具体拒绝并释放自己的临时占用，保留分支、文件及原请求。该 Turn 让出工作区后，原请求仍适用时可重新排队并同步。

#### Scenario: 材料资格与编辑资格分开

- **WHEN** 工作区为正常分支、合法 unborn、detached 或带 Git 操作现场
- **THEN** Host SHALL 在核验路径、common-dir、private-dir、登记和分支后，允许元数据可核验原绑定分支、原提交与精确目标提交的 rebase 现场继续工作。无归属 detached 或 same-OID alias 替换须拒绝。其他未结束操作仅在确认原归属时可继续编辑；封存要求现场已结束。固定材料的方案投影仅核验其实际目标与写入排他，保留无关冲突。

#### Scenario: 排队同步、内容冲突与未知效果

- **WHEN** 原请求需要同步目标、遇瞬时 index lock、冲突、取消或效果未知
- **THEN** Host SHALL 重新读取精确依据，无冲突时返回本次同步材料；已包含目标也须核验无未完操作。只读观察不用可选 index 锁。仅本次因瞬时锁新建、未改动材料的半启动 rebase 可有界清理重试。已有冲突返回具体路径，等待处理释放仓库占用；取消或未知保留原诊断与收尾责任，不创建持久续 Turn 或重放同步。

#### Scenario: 失效围栏与资源交接

- **WHEN** 旧 Host Effect 返回，或资源仅留历史启动记录、PID 和未确认的退出
- **THEN** 原 owner SHALL 拒绝过期结算；登记可证明的实际归属并按原 request 和后置条件恢复。已交接资源的启动与最终释放分别确认；未知归属保留诊断，不能猜测终止或把旁系资源当作已回收。
