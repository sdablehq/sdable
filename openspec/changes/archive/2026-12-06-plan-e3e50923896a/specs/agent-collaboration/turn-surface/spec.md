## MODIFIED Requirements

### Requirement: 完整方案提交工具提供校验反馈闭环

Host SHALL 仅向合法 Project/Change 绑定发布实际适用的方案工具，保留领域执行结果、原校验诊断和调用身份。业务生成、提交、修订与 Human 确认各由原 owner 决定。

#### Scenario: 按 Session 范围提交候选

- **WHEN** 当前 Session 经有效提交入口请求新建或修订候选
- **THEN** 系统 SHALL 拒绝不匹配的绑定；可推导身份不由 Agent 重报，不将新建自动改作编辑。

#### Scenario: 根据校验结果继续修订

- **WHEN** 提交后文档校验失败且当前执行可继续
- **THEN** 系统 SHALL 在原调用返回文档、路径、原始原因及可定位的问题，允许按所属工具契约修正后重提。

#### Scenario: 校验失败与执行错误分别返回

- **WHEN** 返回文档问题、校验器不可用、并发冲突或持久登记失败
- **THEN** 系统 SHALL 拒绝或失败沿原身份与诊断回传，处理错误附加，仅在所属校验与登记均已成立时报告提交成功，单有合法 JSON 或进程启动不足以证明提交成功。

#### Scenario: 所有接入 Agent 使用同一提交契约

- **WHEN** 已接入的 Agent 生成或修订完整方案
- **THEN** 系统 SHALL 通过一致的发现、schema、提示与桥接提供有资格的项目及修订工具，聊天代码块不构成提交。

#### Scenario: Draft 与运行阶段使用相同修订输入

- **WHEN** 真实 Agent 分别在 Draft、Running、Ready 请求修改 Description 和 OpenSpec
- **THEN** 系统 SHALL 在支持的阶段使用同一修订工具与字段语义，并保留实际基础及诊断。

#### Scenario: 不可修订范围拒绝新提案

- **WHEN** Project 无绑定 Session、其他 Subject Session、Done 或 Cancelled 尝试调用既有 Change 修订工具
- **THEN** Host／Core SHALL 按真实绑定与当前状态拒绝，不通过客户端 Change 引用或工具旧缓存扩大范围
- **AND** Project 的新建候选和简单创建能力 SHALL 保持原权限，不把新建提交自动转换为修改既有 Change

#### Scenario: 项目工作流类别改变

- **WHEN** 项目治理成功保存不同类别的 schema，下一轮向所属项目会话发布 Plan 创建、编辑工具
- **THEN** 两工具 SHALL 保留名称，由方案域提供当前类别的说明、入参和提交处理。已看到旧定义的未受理写入收到刷新提示；其他项目的工具面保持原绑定。
