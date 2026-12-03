## MODIFIED Requirements

### Requirement: 删除保留方案而移除清除记录

系统 SHALL 仅允许 Draft、Running、Ready 执行 Delete，Cancelled 执行 Remove，Done 拒绝二者。Delete 的业务结算 SHALL 清除 Session 与对话、ActionExecution、Attempt、Candidate、Evidence 和 Gate 等应删除的业务记录，撤销原执行绑定，保留 Description、Requirements、Common 的权威内容及方案所需依赖，并将同一 Change 置为 Cancelled；保留方案 SHALL 不恢复已删除的执行现场。Remove SHALL 永久清除已取消方案及其上下文引用。无绑定及其他 Change 的 Session SHALL 不受影响。独立 Cancel 命令及其生命周期入口 SHALL 保持移除。

#### Scenario: 删除未完成的 Change

- **WHEN** Human 确认删除 Draft、Running 或 Ready Change
- **THEN** 业务退役和数据清除提交后 SHALL 保留同一 Change 的完整可见方案并进入 Cancelled
- **AND** 所有执行记录和 Session SHALL 被清除，不保留原执行绑定

#### Scenario: 删除完成的 Change

- **WHEN** 请求删除或移除 Done Change
- **THEN** Core 与 Host SHALL 在任何清理前拒绝，UI SHALL 不提供按钮

#### Scenario: 移除保留的方案

- **WHEN** Human 在 Cancelled 确认 Remove
- **THEN** 系统 SHALL 永久移除 Change 记录及对它的上下文引用
- **AND** Cancelled SHALL 不提供 Delete，非 Cancelled SHALL 拒绝 Remove

#### Scenario: 清理失败后重试

- **WHEN** 必要写入收束、业务数据清除或最终提交失败
- **THEN** UI SHALL 显示实际失败并允许按原请求重试，阶段和方案记录 SHALL 以 Core 已提交状态为准
- **AND** 已清理的资源 SHALL 不阻碍后续重试，原方案 SHALL 保留

#### Scenario: 确认操作使用用户语言

- **WHEN** 展示 Delete 或 Remove 确认
- **THEN** Delete SHALL 使用“将清除所有执行内容及会话，仅保留方案，便于日后重新发起。”及对应英文
- **AND** Remove SHALL 使用“将永久移除此方案及其记录，无法恢复。”及对应英文
- **AND** 确认文案 SHALL NOT 暴露 Attempt、Evidence 等内部概念

#### Scenario: 旧取消入口不可达

- **WHEN** 调用旧 Cancel Change 入口或通用阶段迁移尝试进入 Cancelled
- **THEN** 系统 SHALL 拒绝，不保留兼容转发或旧 Cancel 生命周期
- **AND** Agent Turn 的停止与取消 SHALL 保持独立且不受影响

#### Scenario: 业务删除提交时仍有独立资源待回收

- **WHEN** 原写入已收束或被可靠隔离，业务数据与执行绑定已经按授权处理，但独立的资源收尾仍有未决效果
- **THEN** Core SHALL 提交业务删除结果，并保证原请求和剩余责任最迟与该结果一起持久成立，提交后仍可读回，包括 Remove 后 Change 记录已经消失的情况
- **AND** Progress SHALL 分别显示已提交的业务结果与实际剩余回收；原 owner SHALL 按原身份、范围及代次继续，未知归属对象保留，重复请求 SHALL 读回业务结果且不重放已完成效果

## ADDED Requirements

### Requirement: 删除接纳按原 Change 的授权范围隔离业务写入

Core SHALL 按操作权限、受管 Change 身份及当前业务阶段接纳原请求并持久记录范围。已接纳的授权 SHALL 保持绑定原 Change 和范围，普通 revision 更新或旧状态回读 SHALL 不撤销授权。Host SHALL 使用该范围建立写入围栏，按 workspace-runtime 的规则关闭并停用所属 Session，之后由各资源 owner 核验和回收。原执行配置、驱动、业务材料、外部服务及派生状态的可用性 SHALL NOT 作为接纳条件。

#### Scenario: 已确认删除时执行状态或记录异常

- **WHEN** Human 确认 Delete 或 Remove，而旧配置、运行实现、材料或派生记录不可用
- **THEN** Host SHALL 依据原授权和受管登记执行可核验的步骤，关闭该 Change 的新活动及旧回调写入许可，不要求重建或修复原执行环境
- **AND** 已证明不存在的所属资源 SHALL 视为满足回收后置条件；不明确的对象仍按原范围保留诊断

#### Scenario: 清理与尚未确认的写入相遇

- **WHEN** 已接纳清理发现已有执行仍可能写入业务状态，或前次操作的写入结果尚未确认
- **THEN** Host SHALL 请原写入 owner 核对实际效果，与该效果无关的清理 SHALL 继续
- **AND** 已成立的目标提交和正式交付历史 SHALL 保留；若回读确认已进入 Done，SHALL 按 Done 边界结清该请求并告知原因

#### Scenario: 正式验收中删除仍可接纳

- **WHEN** Human 对仍可删除的 Change 确认 Delete，已有正式 Accept 正在执行、失败或中断
- **THEN** Core SHALL 持久接纳删除，无须恢复验收、重验 Candidate 或取得可用的目标分支；删除接纳后 SHALL 阻止新验收效果
- **AND** 已发出的写入由原 owner 结算或回读，Git 明确拒绝发出目标写入时可直接继续，结果未知时按原命名目标和提交回读，必要材料在结论确认前保留；删除不重放 Git 或撤销已发生的提交，无关清理可继续
- **AND** 若正式 Accept 已绑定独立准备工作区，删除完成前 SHALL 由其 owner 按原登记回收，包括进程重启后的重试

#### Scenario: 原验收已登记最终结算

- **WHEN** 正式 Accept 已登记最终结算，随后删除被接纳，包括 Guide 写入后 Host 重启
- **THEN** 原 owner SHALL 使用原验收身份和登记时间收束 Guide 与 Done；重试删除 SHALL 告知已完成交付并保留记录，不清理或报告已删除
- **AND** 删除先接纳且最终结算尚未登记时 SHALL 拒绝开启该结算；双方以同一 Project 写事务的提交顺序确定边界

#### Scenario: 旧库已有两条冲突指令

- **WHEN** 读取旧生产者已同时接纳的未决删除和正式 Accept，且无本次明确的交接依据
- **THEN** SHALL 保留两份请求、回执和必要材料，呈现需要 Human 决定的原因；读取、自动续办和普通重试不选择优先级
