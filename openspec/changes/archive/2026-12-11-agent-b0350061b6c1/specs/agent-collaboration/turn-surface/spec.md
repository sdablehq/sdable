## MODIFIED Requirements

### Requirement: Session 范围内的 Chat 工具保持治理和协作式写入

Session 工具 SHALL 按已绑定 Project、Space、Subject 及最新权威状态接纳。业务写入要求 Human 对精确结果的同意及业务 owner 的最终校验，不开放安装、认证、Secret 或跨 Project 写入。

#### Scenario: 同一 Subject 存在其他活跃 Session

- **WHEN** Agent 准备在 Subject-bound Session 中写入，且上下文工具报告同一 Subject 下存在其他活跃 Session
- **THEN** Agent SHALL 避免并发修改可能重叠的材料，并在可能重叠时等待后重新检查 Workspace 和权威状态
- **AND** 系统 SHALL NOT 通过全局写锁或跨 Session 队列把另一 Session 变成写入权威

#### Scenario: Subject Session 请求修改另一个 Subject

- **WHEN** Human 或 Agent 在 Subject-bound Session 中请求修改同 Space 或其他 Space 的另一个 Subject
- **THEN** 系统 SHALL 拒绝以当前 Session 修改另一 Subject。

#### Scenario: Principles 或 Reachability Session 请求写入

- **WHEN** Agent 在 Principles 或 Guide SessionSpace 中工作
- **THEN** 系统 SHALL 先查实际材料，经 Human 明确同意后仅向本 Project owner 请求精确写入，Project Session 不得修改 Global Principle。

#### Scenario: Settings Session 请求写入

- **WHEN** Agent 在 Settings SessionSpace 中检查 Agent 或 Service 配置
- **THEN** Agent SHALL 先发现当前配置，并仅能操作已验证 Agent 路由或当前 Project 的 Service 定义
- **AND** SHALL NOT 安装 Agent、打开登录、存储凭据、跳过 Runtime 资格或把检测到但未验证的软件宣称为可用

#### Scenario: Settings Agent 管理 Service

- **WHEN** Agent 在 Settings SessionSpace 中检查、创建、更新或删除 Project Service
- **THEN** 系统 SHALL 分别发布适用的服务 list/create/update/delete 输入与确认边界；通用 Settings 不暴露相同写入。

#### Scenario: Settings Agent 管理剩余简单配置

- **WHEN** Agent 在 Settings SessionSpace 中管理其他尚未拆成专用工具的简单配置
- **THEN** 系统 SHALL 继续通过通用工具集提供该能力
- **AND** 通用工具集 SHALL 明确排除已有专用工具拥有的 Service 写入

#### Scenario: 六个混合入口按职责发布
- **WHEN** 普通 Agent 在有资格的 Session 中发现或调用下表中的功能
- **THEN** Host SHALL 将原动作拆成下表的独立工具，按原 SessionFeature、阶段及各动作的角色与 Subject 范围发布。每个 schema 只接受该动作需要的参数。
- **AND** 旧混合入口 SHALL 从实际工具目录和调用分派退出，恢复会话后亦然；历史工具回执保持可读。

| SessionFeature | 退出的入口 | 发布的入口 |
| --- | --- | --- |
| AgentSettings | sdable_manage_agents | sdable_read_agent_settings、sdable_update_agent_intents |
| Principles | sdable_manage_principles | sdable_read_principles、sdable_create_principle（复用）、sdable_update_principle、sdable_delete_principle |
| Guides | sdable_manage_guide | sdable_read_guides、sdable_create_guide、sdable_update_guide、sdable_delete_guide |
| Preview | sdable_preview_runtime | sdable_read_preview_runtime、sdable_start_preview_runtime、sdable_stop_preview_runtime |
| Preview | sdable_preview_session | sdable_read_preview_services、sdable_connect_preview、sdable_disconnect_preview |
| ChangeDelivery | sdable_request_ready | sdable_read_ready_receipt、sdable_submit_ready_request |

#### Scenario: 单独查询后再写入
- **WHEN** Agent 读取设置、原则或 Guide，随后发起一项获准修改
- **THEN** 写入口 SHALL 使用原 owner、Human 同意及已有并发检查；AgentSettings 在同一 Turn 复用 Host 保存的检查依据，版本过期沿原入口返回冲突后重新读取。原则创建只发布已有合法范围的一个入口。
- **AND** 仅有 Ready 回执查询资格的会话 SHALL 只获得回执读取；工作轮次重复提交和历史查询沿用原请求身份及权限。
