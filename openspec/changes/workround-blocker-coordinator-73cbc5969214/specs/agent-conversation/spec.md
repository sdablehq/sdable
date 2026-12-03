## MODIFIED Requirements

### Requirement: 内置消息按同一准入规则投递

所有内置按钮或 Host 生成的 Session 消息 SHALL 复用公共投递入口及相应正文和来源封装；固定业务任务使用既有预设标题，普通交互接续使用真实回答的内容投影；入口 SHALL 在 Turn 准入前统一校验，直接提交、队列派发与内部委派 SHALL NOT 绕过。业务 owner SHALL 在投递前完成各自权限和业务资格校验。

#### Scenario: 内置消息共用投递与展示封装
- **WHEN** 讨论、Definition 修改、执行、Evidence Review、交互处理后继续或内部委派生成下一条 Session 输入
- **THEN** 系统 SHALL 在同一公共入口校验 kind、source 与该语义所需的内容；固定业务任务 SHALL 校验非空预设标题，普通交互接续 SHALL 校验精确已处理交互关联，并由共同展示投影产生历史消息及 Provider 输入展示信息
- **AND** Human 的普通 Composer 输入 SHALL 保持 composer 来源；内置 Human 发起请求 SHALL 为 sdable，Agent 委派 SHALL 保留 delegated 与真实 actor
- **AND** SDable 预设消息 SHALL 使用既有 icon、标题及可展开正文；交互答案本身 SHALL 保留原交互结果和响应展示语义，不因继续请求生成而重复写入或变成执行授权

#### Scenario: 交互继续消息在入队与准入之间保持来源
- **WHEN** Human 对已处理的 Questions、Form、URL、Definition Revision 请求继续，目标 Session 空闲或繁忙
- **THEN** 系统 SHALL 在同一 Session 原子提交中先绑定该交互的稳定继续身份，再让队列发布消息；队列与 Turn 准入 SHALL 从该持久关联读取同一 sdable 来源
- **AND** Questions、Form 和 URL 的新接续输入 SHALL 在正文中承载人类可读的等价回答，在独立结构化上下文中承载对应请求及精确结果，二者 SHALL 在同次实际投递中完整交付，SHALL NOT 要求 Agent 再去寻找已给出的答案，也不把内部接续说明当作固定业务任务；Definition Revision SHALL 保留其专用业务结果与权限边界
- **AND** 重复请求 SHALL 复用原继续身份，不重复处理答案或派发；已保存的旧队列输入、已准入消息及其指纹 SHALL 不因新文案被重写

#### Scenario: 普通交互接续不构成新的授权
- **WHEN** Human 处理并继续普通问题、表单或 URL 请求
- **THEN** Agent SHALL 在来源 Session 收到该请求的真实内容与答案，用户界面 SHALL 在原交互锚点保留结果详情，并在队列实际派发后按普通用户输入展示等价正文；本次接续只继续对话
- **AND** 系统 SHALL NOT 因答案为同意、工具成功或 source=sdable 推导 Definition 确认、Human Accept 或恢复已停止工作的权限
