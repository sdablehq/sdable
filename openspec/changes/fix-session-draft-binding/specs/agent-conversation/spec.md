## MODIFIED Requirements

### Requirement: Chat Draft 与 Agent Session 相互独立

对于 Human 发起的根讨论，系统 SHALL 在首条 Human 消息被接纳前，将 New Discussion 保持为只属于当前 SessionSpace 与可选 Subject 的本地 Draft。Draft SHALL NOT 拥有 Session 身份，也 SHALL NOT 在 Rail 中生成“新讨论”或其他临时 Session 条目。查看已有子 Session SHALL 只打开只读详情，不创建 Draft 或把子作为 Composer 发送目标。

系统 SHALL 从触发入口确定 Draft 范围，不得在打开 Draft 前展示目标 Change 或关联 Change 选择 Dialog。Draft 的 SessionSpace、Subject、关联 Change 上下文和入口意图 SHALL 共同作为空白会话展示及首次创建请求的唯一来源；导航选中项或同一手势派生的点击 SHALL NOT 单独改写该绑定；显式打开新 Draft 时，展示与提交 SHALL 同步切换到新绑定。Change 内入口 SHALL 直接使用当前 Change 作为 Subject，并继承该 Change 已记录的直接关联 Change 上下文；Changes 总体入口 SHALL 使用空 Subject 和空关联 Change 上下文，且 SHALL NOT 从当前选择或上一次入口继承关联关系。

#### Scenario: 打开并关闭空白 Chat

- **WHEN** Human 打开 New Discussion 但没有发送消息
- **THEN** 系统 SHALL NOT 创建 Agent Session 或 Rail 条目
- **AND** 关闭 Draft SHALL NOT 要求清理 Session

#### Scenario: 首条 Human 消息被接纳

- **WHEN** Human 通过可用 Agent 发送首条被接纳的消息
- **THEN** 系统 SHALL 建立具有稳定身份、固定范围和创建 Stage 的 Session
- **AND** 新 Session SHALL 插入对应 scope 的 Rail 顶部并成为主区域当前选择

#### Scenario: Human 从 Change 内开始新讨论

- **WHEN** Human 在 Change A 的 Detail 或 Discussion 中选择 New Discussion
- **THEN** 系统 SHALL 直接打开以 Change A 为 Subject 的本地 Draft，不展示 Change 范围或关联 Change Dialog
- **AND** Draft SHALL 继承 Change A 当前记录的直接关联 Change 上下文

#### Scenario: Human 从 Changes 总体入口开始新讨论

- **WHEN** Human 从 Changes Session Rail 的总体 New Session 入口开始讨论
- **THEN** 系统 SHALL 直接打开不绑定任何 Change Subject 的本地 Draft
- **AND** Draft 的关联 Change 上下文 SHALL 为空，且 SHALL NOT 继承当前 Board selection、上一次入口或其他 Change 的上下文

#### Scenario: Human 将 New Session 拖到 Change

- **WHEN** Human 将 Changes Rail 的 New Session 拖到 Change A 的 Board 卡片并释放
- **THEN** 系统 SHALL 打开以 Change A 为 Subject 的本地 Draft，继承其直接关联 Change 上下文并使用 Change 内新讨论意图
- **AND** 空白会话的 Change 标题、内容与首次创建请求 SHALL 来自同一 Draft 绑定；首次消息接纳后 Session SHALL 保持该绑定并进入 Change A 的 Rail 分组
- **AND** 同一拖放手势派生的点击 SHALL NOT 再打开总体 Draft

#### Scenario: 已绑定 Draft 首次提交失败后重试

- **WHEN** Change A 的 Draft 在首条消息接纳前失败，Human 重试
- **THEN** 草稿文字与 Change A 绑定 SHALL 保留，重试 SHALL 使用界面显示的相同绑定
- **AND** 失败 SHALL NOT 回退为无 Subject 的总体 Session

#### Scenario: 拖放后独立点击 New Session

- **WHEN** Human 在完成拖放后独立点击或以键盘激活 Changes Rail 的 New Session
- **THEN** 系统 SHALL 打开新的总体 Draft，其 Subject 与关联 Change 上下文 SHALL 为空
- **AND** 空白界面 SHALL 同步展示总体讨论，不沿用前一个 Change 的标题或内容

#### Scenario: 拖放没有 Change 目标

- **WHEN** Human 将 New Session 拖到没有 Change 的区域并释放
- **THEN** 系统 SHALL 保持原工作区，不创建 Draft 或 Session
- **AND** 随后的独立点击或键盘激活 SHALL 仍可正常打开总体 Draft
