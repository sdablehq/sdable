## MODIFIED Requirements

### Requirement: Agent 活动通过封闭意图登记准入

系统 SHALL 仅登记 `discuss`、`draft`、`execute`、`review` 四种 Agent 意图。每个产品 Session 创建入口和 Turn 接纳入口 SHALL 声明可校验的意图与 trigger 来源，并由 Host 验证对应关系及真实能力；SHALL NOT 将 `default` 当作意图，SHALL NOT 用未登记入口隐式落到默认配置。意图 SHALL NOT 替代 Stage、SessionSpace、Subject、Attempt、权限或 Human 确认。

#### Scenario: 普通会话选择讨论意图

- **WHEN** Human 从 Project Assistant、Changes 总体、Specs、Principles、Guide 或 Settings 创建普通会话
- **THEN** 系统 SHALL 使用 discuss 并保持该入口原有的 SessionSpace 和 Subject

#### Scenario: Change 讨论和定义选择定义意图

- **WHEN** Human 打开 Change 下普通新会话、Refine plan、Define 或 Definition 修订
- **THEN** 系统 SHALL 使用 draft，且 SHALL NOT 仅因当前 Stage 为 Running 就授予执行身份
- **AND** Definition 物化仍 SHALL 要求 Human 显式确认

#### Scenario: 开始和继续执行选择执行意图

- **WHEN** Human Approve & Run，或 Host 处理 Run、continue、resume、rerun
- **THEN** 系统 SHALL 使用 execute 并经过现有 Attempt/Workspace/Stage 准入
- **AND** SHALL NOT 将 draft Session 直接当作执行 Session，rerun SHALL 只是已登记 trigger

#### Scenario: Host 发起证明复核

- **WHEN** Host对Ready请求绑定的精确代码材料与Evidence快照发起统一Agent review
- **THEN** 系统 SHALL 使用 review、Host 绑定的 ReviewInput、只读 POLICY 与结果校验，对工作材料保持只读，并仅允许通过本轮受限工具报送评估
- **AND** 该工具 SHALL 不授予其他写入权限或允许残余 Provider 许可；普通 execute/draft/discuss Session SHALL 不获得该入口
- **AND** Human 普通消息 SHALL NOT 通过声明 review 绕过受控入口

#### Scenario: 启动入口遗漏或伪造意图

- **WHEN** 新增生产 Turn 启动入口未声明意图，或意图与 trigger 不匹配
- **THEN** 编译或入口覆盖检查 SHALL 发现遗漏，Host SHALL 拒绝非法请求
- **AND** SHALL NOT 自动补 discuss 或 default

#### Scenario: Human 明确继续已有 reviewer

- **WHEN** Human 在原 reviewer 详情发送消息且 Host 接纳该未完成审查的接续
- **THEN** 新 Turn SHALL 使用原 Session 的 review 身份、已绑定的 Agent／模型、只读策略和正式报送能力
- **AND** 新消息 SHALL 不转换为 discuss、draft 或 execute，不刷新为 Settings 的新 default，不开放材料写入、委派、Ready 或额外权限
