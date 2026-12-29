## MODIFIED Requirements

### Requirement: 交互结果保存与继续投递分离

持久回答 SHALL 按请求身份自动接续来源会话，保存、入队和交付分别记录。

#### Scenario: 不同表面保存同一选择

- **WHEN** 用户在 Modal 或 Blocker 完整回答 Questions，或对 Form、URL 提交 accept
- **THEN** Host SHALL 在同一事务保存整组答案和唯一接续身份，沿原锚点回读并交由来源队列投递，无需再次确认。来源不明只保存，不代发。

#### Scenario: 忽略或取消选择

- **WHEN** 用户关闭、跳过、取消或拒绝
- **THEN** 关闭、跳过或取消 SHALL 收起 Modal 或将 Blocker 记为已忽略，不接续。拒绝记为 decline，仅 Modal 回传拒绝，不推定同意。

#### Scenario: 保存成功而继续失败

- **WHEN** 已保存但未入队、派发失败或结果未知
- **THEN** 系统 SHALL 保留结果及错误，未知先对账，仅按原身份重试接续，不重做处理，拒绝冲突输入。

#### Scenario: 专用确认与原生权限

- **WHEN** 处理 Definition、Accept、业务阻塞或原生许可
- **THEN** 系统 SHALL 保留专用校验，普通回答不授予权限。原生回调仅在原执行有效，过期不得补发。
