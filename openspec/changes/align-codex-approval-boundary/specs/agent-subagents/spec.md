## MODIFIED Requirements

### Requirement: 子任务审批统一由父会话呈现并返回原执行

子运行时 SHALL 继承父已接纳源 Turn 的权限上界，按所选连接的实际能力协商；模型独立选择 SHALL 不扩大权限。原生权限 SHALL 保留原子 Session、Turn、原 callback 请求与范围身份，Human 回答只返回仍有效原请求。普通输入、选择与 DefinitionRevision SHALL 按统一持久交互合约保留真实 sourceSessionId、稳定 interactionId 及业务引用，普通异步 Modal 的可答有效期归真实子 Session 持久记录拥有；工作流交互沿所属合约处理。两者均在父会话现有交互区域呈现并标明真实子来源。父 Agent SHALL NOT 代替 Human 授予新权限。对子任务一般性澄清，子 Agent SHALL 优先通过父子消息向父 Agent 汇报。

活权限请求 SHALL 可从应用后台注意力投影发现，但子详情仍只读。

#### Scenario: 子任务请求 Human 许可

- **WHEN** 一个子 Turn 发出超出既有自动处理范围且需要 Human 的有效许可请求
- **THEN** 父会话 SHALL 展示真实操作、范围和子任务来源，用户决定 SHALL 路由回该子 Turn 的原请求
- **AND** 子详情 SHALL 保持只读；日志出现 SHALL 不自动创建审批或切换当前页面

#### Scenario: 多个子任务同时等待审批

- **WHEN** 同一父会话的多个子任务有有效待处理请求
- **THEN** Host SHALL 保留全部请求；父交互区 SHALL 按稳定接纳顺序逐项处理并标明来源
- **AND** 回答一个请求 SHALL NOT 消耗另一个请求；其他未等待该许可的子任务 SHALL 可继续执行

#### Scenario: 审批时停止或离开页面

- **WHEN** 父任务被停止、子 Turn 结束，或用户仅切换页面
- **THEN** 停止或执行结束 SHALL 使原生权限 callback 失效并拒绝迟到授权，SHALL NOT 转成 deferred 许可；持久异步问题 SHALL 保留可答并回真实来源 Session 当前输入；工作流交互沿原准入接续；仅导航离开 SHALL 保留事实
- **AND** 恢复页面 SHALL 读取 Host 原事实，不自动接受、拒绝或复制请求；父自身正常结束而子仍活动 SHALL 不撤销子请求

#### Scenario: 子继承源 Turn 且授权不跨会话扩散

- **WHEN** 子任务从已接纳父 Turn 创建，随后 Composer 改变权限或 Human 对一个子请求授予原生 Session 范围
- **THEN** 子执行 SHALL 保留其来源权限快照，并继续遵守原生 grant 的真实作用域
- **AND** 新选择 SHALL 不改变已有子 Turn；某子 Session 的授权 SHALL NOT 被扩展到父、兄弟或另一 Provider Session
