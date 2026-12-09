## ADDED Requirements

### Requirement: 本轮输入包含适用 Feature 的职责指引

Host SHALL 在向 Agent 提供本轮输入时，按实际发布工具所属的 SessionFeature 匹配提示声明。声明所需 Feature 全部具备即命中，每份命中提示在本次输入中出现一次。计划指引依次声明为 [Plan]、[Initiative]、[Plan, Initiative]，分别说明方案职责、专项职责和拆分依据。

#### Scenario: 总览与绑定 Change 的会话同时具备两项能力

- **WHEN** Changes 总览或绑定 Change 的普通 Session 本轮同时具备 Plan 和 Initiative
- **THEN** 首次工具调用前的实际输入 SHALL 包含三份指引各一次，其他可用 Feature 不影响命中。绑定 Change 的会话只获得自身范围适用的操作说明。

#### Scenario: 工作流或角色缩小可用范围

- **WHEN** 当前工作流只发布 Plan，或独立评审会话两项能力都未发布
- **THEN** 前者 SHALL 只收到方案指引，后者收到零份计划指引；恢复会话后的新 Turn 按该轮已发布能力取值。

### Requirement: 明确的计划请求按实施和验收边界选择交付方式

Agent SHALL 在 Human 明确要求出具计划时，综合一个 worker 完整实施的可行性、Human 验收负担和拆分后的交接成本，选择足以覆盖目标的最少方案数，并沿本轮可用入口提交。仅讨论可行性时继续讨论。各成员的验收结果、直接依赖和交界行为应能明确归属。

#### Scenario: 多处改动共同交付一个结果

- **WHEN** Human 在绑定 Change 的普通 Session 明确要求为一项新工作出计划，几个上下文共同实现一项可连贯实施、整体验收的结果
- **THEN** Agent SHALL 将实现步骤、失败处理和验证写入一份 Project 方案并登记，沿原来源 Session 返回可审阅版本。

#### Scenario: 多组场景需要分开实施和验收

- **WHEN** 同一目标包含可分别验收的结果，交给单个 worker 容易遗漏具体场景，按责任拆分后各成员及其交界均有明确验收归属
- **THEN** 两项能力均可用时，Agent SHALL 建立专项草稿，按实际直接依赖登记成员并提交整组审阅。仅有 Plan 且交付确实需要专项时，Agent SHALL 说明拆分依据、建议边界和当前工作流限制，保留该组织意图。