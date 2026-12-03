## ADDED Requirements

### Requirement: 历史读取模式按当前能力协商并隔离授权

系统 SHALL 沿既有 ACP 唯一连接边界，根据 Agent 首次初始化的固定能力清单、Host 已实现的读取契约和适配策略确定历史读取方式。公共分页、标准完整回放、仅可恢复上下文与不可读取 SHALL 明确区分；消息分页、精确 Turn 读取和原会话继续执行 SHALL 分别按各自能力成立。厂商名称、所选模型、安装记录、目录支持证据或历史成功 SHALL NOT 代替本次协商。协议版本、绑定或能力不足 SHALL 只限制相应读取操作，不授予执行、审批或治理权限。

#### Scenario: 声明与已实现契约共同决定读取模式
- **WHEN** Agent 首次初始化完成，Host 为原会话选择历史读取模式
- **THEN** Host SHALL 仅使用声明且已经实现的目标读取契约，缺少必要声明时报告具体能力限制
- **AND** SHALL NOT 按 Codex、Claude Code、OpenCode、Cursor 名称或模型名推断支持，也不为补齐能力启用 Host 直连 SDK/API 旁路

#### Scenario: 分页能力缺失不影响独立会话能力
- **WHEN** 一个普通流式会话能力已成立的连接缺少目标分页契约
- **THEN** Host SHALL 明确分页未接通并保留原会话身份；适用的普通消息、治理材料和原会话恢复 SHALL 各按既有能力继续
- **AND** SHALL NOT 把缺分页解释为模型不支持、会话永久丢失或全部 Agent 能力失效

#### Scenario: 仅 resume 不冒称历史可读
- **WHEN** 当前连接只能恢复原会话上下文而不能执行目标历史读取
- **THEN** 页面 SHALL 区分可继续原会话与不可读取历史并显示实际边界
- **AND** SHALL NOT 将缺少历史伪装成完整空会话，亦不创建替代会话或注入本地 Transcript

#### Scenario: 连接或后端替换使旧续读位置失效
- **WHEN** ACP 连接关闭、重建或实际后端替换
- **THEN** Host SHALL 保持固定能力清单并重新建立原 Provider 绑定与实例边界；失效续读位置 SHALL NOT 授权新读取。若原能力在新连接上无法履行，SHALL 报告实际读取失败
- **AND** SHALL 复用所属 owner 的既有实例与代次隔离，不改变原身份或自动重放输入

#### Scenario: 连接器交付未完成不宣称分页支持
- **WHEN** 公共分页仅有 SDK 文档、fixture、本地源码补丁或未经实际交付验证的能力声明
- **THEN** 系统与支持说明 SHALL 保持该实际路径未接通或未验证，精确版本和材料的真实证据 SHALL 分别记录
- **AND** SHALL NOT 将安装、目录记录或其他 Provider 的成功当作该连接器的分页与锚点映射已成立；后续调用仍须符合本次协商的实际契约
