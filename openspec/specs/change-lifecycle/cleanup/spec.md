# change-lifecycle/cleanup Specification

## Purpose

规定 Delete 与 Remove 对不同阶段的准入、原外部清理请求的延续，以及 Cancelled 和永久移除的持久结果。

## Requirements

### Requirement: 清理以持久请求围住同一 Change

Authority SHALL 在任何外部清理前保存 Project、Change、种类、操作所见阶段和资源绑定及适用材料依据，在固定步骤上记录完成或失败。Delete 接受 Draft、Running、Ready；Remove 只接受 Cancelled；Done 拒绝两者。通用转换及旧 Cancel 命令不能进入 Cancelled。

#### Scenario: 并发修改或重启围栏前进

- **WHEN** 清理未完成，另一命令试图启动执行、重建待清资源或以冲突种类、依据提交清理
- **THEN** 拒绝冲突命令，保留同一请求和已确认步骤；允许读取及原请求重试。Stop 或重启推进 revision 后，原依据或新的当前 revision 可以继续该请求。

#### Scenario: 外部清理或最终事务中断

- **WHEN** 步骤失败、外部效果已生效但尚未记录，或最终 SQL 提交失败
- **THEN** 保存原请求及真实完成边界；只核验或幂等继续未确认步骤，已完成步骤不重复执行。最终事务失败保留原阶段、方案和历史，不回滚已完成的外部效果。

### Requirement: Delete 与 Remove 按不同范围结算

Authority SHALL 对已满足必要清理后置的 Delete，在同一事务结算请求并置 Cancelled；保留同一 Change 的 Description、Requirements、Common 及方案依赖，清除所属执行绑定与旧历史，只留唯一 ChangeDeleted，序号不归零。材料 owner 在同一保护边界核对已提交及受保护的待提交引用，保留其他 Change 的材料和 Project Gate 配置。

#### Scenario: 业务清理已完成但独立资源仍待释放

- **WHEN** Delete 必需后置已确认，仍有身份明确、可以独立重试的资源清理失败
- **THEN** 持久记录原请求、资源身份与失败，然后结算业务删除。按原请求继续未完成的释放，重启或 Remove 后仍能回读并继续；不得把资源记为已释放、重复结算或复活 Change。未满足业务必需后置时保留原阶段和恢复进度。

#### Scenario: 删除成功后迟到的结果

- **WHEN** 原 Delete 重试或退休的执行再次回报
- **THEN** 相同请求重放同一结果，拒绝旧写入，已经清除的执行、会话与历史不复活。

#### Scenario: Remove 完成后重放

- **WHEN** Cancelled 方案已确认 Remove 后丢失响应、重启或收到旧执行的结果
- **THEN** 清除对象、上下文引用、最后事件与历史正文。独立的完成回执只保留必要身份及无内容结果；同一请求可重放，其他请求不能冒用、复活或复用该 Change 身份。旧对象、事件、附件和命令结果查询不返回被清除正文；其他有效引用仍保护其材料。

### Requirement: 清理冲突保留确切的 Change 请求身份

清理冲突 SHALL 携带拥有原进度的确切 Project、Change、请求键与类别，以及被拒绝的命令类别，并 SHALL NOT 改动该进度或把它变成项目生命周期状态。

#### Scenario: 冲突的清理请求保留确切归属

- **WHEN** 一个 Change 已有一个待处理的 Delete 或 Remove 清理请求，另一请求与其 revision、类别或请求依据冲突
- **THEN** 清理 owner SHALL 以确切的 Project、Change、原请求键与类别，以及被拒绝的命令类别拒绝后一请求
- **AND** 原清理进度与已完成步骤 SHALL 保持不变
- **AND** 结果 SHALL 保留可读诊断

#### Scenario: 重试与重启继续原清理

- **WHEN** 原清理请求被重试，或清理步骤失败后重新打开 Project 存储
- **THEN** 清理 owner SHALL 暴露同一请求键、原始依据、已完成步骤与失败事实
- **AND** 有效重试 SHALL 继续下一允许步骤，不分配另一清理请求

### Requirement: Change 清理准入按命令类别区分

待处理清理 SHALL 拒绝普通的 Change 变更，同时仅通过其确切既有依据允许原效果恢复与清理 owner 命令。

#### Scenario: 准入区分普通、恢复与清理命令

- **WHEN** 一个 Change 有待处理清理，而普通内容、生命周期或工作区恢复变更到达
- **THEN** 所属 Change 边界 SHALL 拒绝该变更，不替换原清理请求
- **AND** 已发出效果以确切回执和清理交接进行的结算 SHALL 仍对效果 owner 可用
- **AND** 清理 owner 的重试或确认 SHALL 仅对同一请求键和有序进度可用

#### Scenario: 清理区分新建与恢复 Accept 收尾

- **WHEN** 确切 Change 有待处理清理时到达一个 Accept 收尾命令
- **THEN** Change owner SHALL 从既有持久 Accept 进度推导命令类别
- **AND** 不存在收尾标记时，SHALL 以普通变更拒绝新建收尾并保留 Accept 进度
- **AND** 标记属于同一 Accept 命令与 revision 依据时，SHALL 允许原恢复继续该收尾
- **AND** 缺失或不匹配的标记 SHALL NOT 被重新归类为恢复

#### Scenario: 其他 Change 与项目准入保持独立

- **WHEN** 一个 Change 有待处理清理
- **THEN** 同一 Project 的另一 Change 与普通 Project 读取 SHALL 保持可用
- **AND** 项目级关闭、移除或维护 SHALL 保留其既有项目级准入

#### Scenario: 不匹配的清理命令失败且不替换进度

- **WHEN** 清理 owner 命令引用已知请求，但 revision 或类别不匹配，或步骤顺序错误
- **THEN** 清理 owner SHALL 以原清理请求身份与被拒绝命令类别失败关闭
- **AND** 原已完成步骤、工作区依据与结果 SHALL 保持不变

#### Scenario: 未知清理请求不伪造身份

- **WHEN** 清理 owner 命令引用没有持久清理进度的请求键
- **THEN** 清理 owner SHALL 将其作为未知清理请求拒绝
- **AND** SHALL NOT 创建替代计划或冒用另一 Change 的清理身份
