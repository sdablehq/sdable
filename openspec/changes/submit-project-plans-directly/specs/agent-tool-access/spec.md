## MODIFIED Requirements

### Requirement: 完整方案提交工具提供校验反馈闭环

系统 SHALL 向获得 Project 完整方案权限的 Agent 提供直接 create／edit 工具，并向既有 Draft、Running、Ready 的 Change Session 提供同一个修订 MCP。Project 方案写入 SHALL 接收完整 Review；Change 修订 SHALL 接收标题、Description、完整 documents 的任意有效非空组合，省略字段保持当前权威内容。Host SHALL 从认证调用推导 Project 和可推导的业务身份，不要求 Agent 填写方案来源 Session、Turn、执行 ID、材料路径或权限。工具成功只表示校验和登记完成。

#### Scenario: 按 Session 范围提交候选

- **WHEN** Agent 向所属 Project 提交完整方案，或在既有 Change Session 提出修订
- **THEN** Project 候选 SHALL 包含标题，只有 Human 明确选择时才包含 destinationRef；Draft、Running、Ready 修订 SHALL 共用可选字段契约且不接受 destinationRef 修改
- **AND** 未经授权的范围、缺少适用材料或非法字段 SHALL 明确拒绝。旧候选提交入口 SHALL 不可达。

#### Scenario: 根据校验结果继续修订

- **WHEN** 当前提交未通过文档校验
- **THEN** MCP SHALL 在本次返回值提供具体原因、所属文档或路径及实际可用的位置；当前 Agent MAY 修正后用同一工具发起新的提交
- **AND** 工具 SHALL 不要求 Human 复述诊断，不启动辅助 Agent，不把失败稿当作已登记方案。

#### Scenario: 校验失败与执行错误分别返回

- **WHEN** 返回文档问题、校验器不可用、并发冲突或持久登记失败
- **THEN** 工具 SHALL 区分不合格内容与实际执行错误，保留稳定错误身份和原始诊断；次生处理失败 SHALL 附加而不覆盖主因
- **AND** 只有校验及登记均完成才能返回成功，不能仅凭 JSON 合法或进程启动成功判定合格

#### Scenario: 所有接入 Agent 使用同一提交契约

- **WHEN** 已接入 Agent 生成或修订完整方案
- **THEN** 工具发现、Schema、Prompt 和桥接 SHALL 一致区分直接 create／edit 与既有 Change 修订；三种可修订阶段 SHALL 使用同一修订契约
- **AND** 简单标题／Description 创建与 Human 专用确认及已接纳保存重试 SHALL 保持各自边界。

#### Scenario: Draft 与运行阶段使用相同修订输入
- **WHEN** 真实 Agent 分别在 Draft、Running、Ready 请求修改 Description 和 OpenSpec
- **THEN** 三个阶段 SHALL 使用同名修订工具和同一字段语义，准备结果 SHALL 明确给出真实当前基础，校验问题 SHALL 通过原调用返回
- **AND** Agent SHALL 不需要先编辑 Description、手工传递业务 revision／材料 commit、伪造冻结 Definition 或选择阶段专用保存工具

#### Scenario: 不可修订范围拒绝新提案
- **WHEN** Project 无绑定 Session、其他 Subject Session、Done 或 Cancelled 尝试调用既有 Change 修订工具
- **THEN** Host／Core SHALL 按真实绑定与当前状态拒绝，不通过客户端 Change 引用或工具旧缓存扩大范围
- **AND** Project 的新建候选和简单创建能力 SHALL 保持原权限，不把新建提交自动转换为修改既有 Change

### Requirement: 方案工具分离创建与编辑并按 Session 列举

系统 SHALL 提供分离的 create、edit 和按 Session 读取展示集合的 list。

方案写入 SHALL 按 Project 和目标合法性认证，不能按展示关系授权或拒绝。

已放弃的目标 SHALL 拒绝新的 edit；既有保存 SHALL 不阻止追加新版本。list SHALL 按当前 Session 的展示关联和稳定顺序返回每份方案的最新记录。

#### Scenario: edit 必须携带方案 ID

- **WHEN** edit 的 planId 缺失、为空或属于其他 Project
- **THEN** Host SHALL 结构化拒绝并保留原方案
- **AND** 对授权 Project 的有效非终态 planId，Host SHALL 接受完整替换内容，不要求预期旧版本或 Session 关联。

#### Scenario: 终态方案拒绝编辑

- **WHEN** Agent 对已放弃的方案调用 edit
- **THEN** 工具 SHALL 拒绝并说明方案已放弃，不改变原放弃事实
- **AND** 工具 SHALL 引导通过 create 建立新的 planId

#### Scenario: 按 Session 列出多个方案

- **WHEN** Agent 或界面查询一个关联多个方案的 Session
- **THEN** list SHALL 返回多个方案条目，按其稳定创建顺序排列，每条只含最新版本的内容或其明确不可读状态，最新身份 SHALL 先于可读性确定且不回退旧版本
- **AND** 已放弃方案 SHALL 标记并从 active 集合排除；历史版本 SHALL 不展开为独立方案条目

### Requirement: 方案修改调用重放返回原结果

create 和 edit 的重复交付 SHALL 重放原结果。

#### Scenario: 终态之后重放已完成调用

- **WHEN** create 或 edit 已经完成，同一调用身份与内容在方案保存或放弃后再次交付
- **THEN** 工具 SHALL 重放原结果，不新增身份或版本，也不恢复编辑资格
- **AND** 新的终态 edit 或同身份不同内容 SHALL 明确拒绝；原结果未知时 SHALL 先核对原身份

### Requirement: 方案独立于来源 Turn 生命周期

方案创建与编辑 SHALL NOT 创建 Change、Definition、Requirement、Human 确认或 Change 实施许可，也 SHALL NOT 因 Turn 失败、结算或 Session 归档而退役方案。

#### Scenario: 方案独立于 Turn 与 Session 结算

- **WHEN** 创建或编辑方案所在的 Turn 失败、结算，或来源 Session 归档
- **THEN** 已创建方案 SHALL 保持可查询，SHALL NOT 被工具层自动退役或删除
- **AND** edit 和原调用重放 SHALL 按认证 Project、目标 planId 与调用身份核对；list SHALL 从当前 Session 的展示关系读取。原写入者的聊天生命周期不影响后续提交

### Requirement: 完整方案创建请求按接纳路径返回实际结果

create SHALL 不接收 planId；edit SHALL 带 planId；两者 SHALL 接受完整内容，并在持久校验登记后返回精确方案版本和回执。

#### Scenario: create 返回稳定方案 ID

- **WHEN** 已获准的 Agent 提交完整 create 请求
- **THEN** Host SHALL 在校验和原子登记后返回稳定的 planId，当前 Session 已有其他关联 SHALL 不阻止该调用
- **AND** 同一请求身份同内容 SHALL 重放原结果，不同内容 SHALL 拒绝。

## ADDED Requirements

### Requirement: 方案 create 和 edit 直接写入完整内容

create SHALL 接收完整内容并返回已登记的 planId；edit SHALL 接收 planId 和完整新版，不要求预期旧版本。工具 SHALL 按经认证的 Project 及其目标资格授权，不要求相同 Session 或活动来源 Turn。接纳 SHALL 不派生新的 Agent、独立起草执行或延迟候选提交步骤。完整方案校验结果 SHALL 返回当前调用者。

#### Scenario: 跨项目拒绝

- **WHEN** 已获准访问 Project A 的工具调用使用 Project B 的 planId 进行读取或编辑
- **THEN** Host SHALL 拒绝并保持两项目记录

#### Scenario: 同身份异请求拒绝

- **WHEN** 同一 Project 中重复使用原提交的请求身份，但提交的操作、目标或内容不同
- **THEN** Host SHALL 拒绝并保留原请求的结果

### Requirement: 方案上下文与 Session 上下文分别读取

已获准的 Agent SHALL 通过显式 planId 按所属 Project 读取方案的精确版本、有效材料和登记结果。同一 Project 中，读取 SHALL NOT 按展示关联或来源 Session 授权、装配内容或生成版本令牌。方案与 Session 的展示关联 SHALL NOT 自动注入方案正文、复制别的 Session 上下文或扩大聊天材料可见范围。Host SHALL NOT 从聊天内容补齐提交。

#### Scenario: 关联不传播上下文

- **WHEN** Session B 按 Human 指示成功编辑原有方案，而 Session A 的聊天历史不可用，或一个相关 Session 新增消息
- **THEN** B 的入口 SHALL 展示已登记版本；其默认 Agent 上下文 SHALL 不自动带入 A 的聊天或方案正文
- **AND** 已授权的显式查询 SHALL 与同 Project 其他调用者读取的同版内容及版本令牌一致；会话消息变化 SHALL 不使方案分页失效

#### Scenario: 方案读取不受原会话关闭影响

- **WHEN** 方案已经成功登记，提供上下文的旧 Session 已归档或删除，且另一已获准的 Session 使用精确 planId 查询
- **THEN** Host SHALL 从 Project 方案存储返回完整可用版本，无需重建任何原聊天工作集。
