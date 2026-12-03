# execution-workspace/attempt-execution Specification

## Purpose

定义 Attempt 执行步骤如何消费已获准的材料、准备依赖，并在中断后回读实际结果。调用方通过原执行记录区分已提交的绑定、实际启动效果、未执行的步骤和待恢复的资源。

## Requirements

### Requirement: 执行步骤消费固定 Attempt 的材料和依赖结果

首次分配 SHALL 使用本次批准的精确提交。已绑定的 Attempt 在核验过的当前工作区继续，使用实际材料和适用的已确认 Definition；不得把已推进工作区重置到原提交。缺失目录仅依明确批准的恢复材料重建。Host 回报实际步骤、开始时间、结束时间、复用或跳过。宿主重启可从原回执读取；重新打开、导航或命令响应丢失不得重放。Service Binding、Session 与 Action 不提供替代 Attempt 身份。

#### Scenario: 来源移动或缺少可选材料

- **WHEN** 源分支推进或变脏，或绑定的 Attempt 没有 Service、Definition 或证明 Gate
- **THEN** Host SHALL 首次分配时只从本次授权的可验证提交准备；对已绑定 Attempt 复核原工作区身份，不用移动的源 HEAD 替换实际材料。无 Service 时跳过 Tilt，准备和治理命令仍可执行；多个 Service 均引用同一 Attempt。

#### Scenario: 准备工具或依赖步骤

- **WHEN** 当前启动计划依赖受管 OpenSpec 或项目准备命令
- **THEN** Host SHALL 先记录 managedTools 的真实准备结果，再在核验的工作区执行准备；该项目准备命令的执行和预算展示使用同一时限。工具版本、摘要、文件不符时保留原失败和未执行的下游步骤；不以外部工具替代。只有后续业务请求执行 OpenSpec 时，才由已配置 Node 直接调用受管 CLI；调用方消费实际错误。

#### Scenario: 绑定建立前后失败

- **WHEN** 材料尚未获准、准备中断或下游启动失败
- **THEN** Host SHALL 报告实际已验证效果和剩余义务，只按原 owner 补偿本次新取得、仍匹配的资源；合法已绑定目录与既有运行保持。业务未成立时不发布半成立绑定。响应丢失按原命令回读；后续独立观察失败不覆盖已提交成功。

#### Scenario: 恢复执行与重建

- **WHEN** 同一 Attempt 恢复、明确返工或因目录缺失获准重建
- **THEN** Host SHALL 使用同一身份、固定路径和适用的已确认 Definition，以该目录的真实材料复核；源目录的未提交 Spec 不参与。当前 Spec 或 Principle 的变化不触发冻结指纹门禁。物理缺失按 attempt-workspace 对账；历史证据随原绑定保留，重建成功不自动授予 Ready。
