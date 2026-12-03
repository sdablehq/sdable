## MODIFIED Requirements

### Requirement: 交互在弹窗与 Blocker 之间保留持久身份

Modal 是交互的呈现而非生命周期。普通异步请求 SHALL 保持同一 interactionId；普通会话 SHALL 不因 Turn 结算产生 blocker。原运行期间问题 SHALL 用多个上下叠加且全部展开的 modal，modal SHALL 不提供仅处理；原 Turn 结束或被中断后，持久异步 Modal SHALL 保留可答且不转 blocker，Agent 直接提交 deferred 请求 SHALL 立即为 blocker。blocker SHALL 逐条折叠展开且保留来源；旧 blocker SHALL 不因新 Turn 变 modal。通用 Schema 与专用业务 handler SHALL 共享交互内容、输入和处理契约，并按普通交互与专用业务各自语义复用既有视觉规则；各容器的位置、尺寸与焦点 SHALL 归原 owner，不共享整个 Composer shell。原生权限仍按执行过期。

modal 保留原即时动作、全展开且无仅处理；原生 Permission 保留 optionId 和原 live callback，不增加延迟授权或仅处理。

#### Scenario: 连续问题叠加并转 blocker

- **WHEN** Agent 在一轮中顺序提出多个问题后结束 Turn
- **THEN** modal SHALL 全展开并使用各自稳定身份，原 Turn 仍有效时 SHALL 逐条展示；结束或中断后持久异步 Modal SHALL 保留可答，重读 SHALL 恢复同一请求

#### Scenario: 新 Turn 不改变旧 blocker

- **WHEN** 来源 Session 开始新 Turn 或 Human 展开其中一个 blocker
- **THEN** 旧记录 SHALL 保持 blocker；仅目标条目的折叠状态改变，不清空其他问题或改变其结果

#### Scenario: 普通请求转 blocker 不升级为业务确认
- **WHEN** Questions、Form 或 URL 以普通 Modal 或已声明的工作流 blocker 呈现
- **THEN** 系统 SHALL 保留问题、字段、真实 URL、答案、必要动作和实际错误，以中性交互呈现，不增加通用治理说明或品牌能力卡
- **AND** Definition Revision 与原生权限 SHALL 继续沿各自已有 handler 和确认边界处理，普通答案不得代替它们

#### Scenario: 当前 WorkRound 专用 blocker

- **WHEN** Human 查看当前 WorkRound 的 Change 详情卡或原 worker 会话
- **THEN** Change 详情卡的运行页 SHALL 由轮次身份展示待决事项和决议入口，原 worker 会话 SHALL 依可验证报告位置提供 pill
- **AND** 当前轮次 SHALL 只提供处理与忽略，已提交决定 SHALL 继续保存在轮次，回复 SHALL 不产生独立 Session 继续请求

#### Scenario: 关闭与跳过不消费异步问题

- **WHEN** Human 关闭、跳过或 Escape 收起普通异步问题
- **THEN** UI SHALL 保留重新回答入口及同一 reader 的已填草稿，不调用响应命令，不启动或中断 Turn
- **AND** 重载 SHALL 由 Host 恢复未答问题；本地草稿不宣称跨进程持久化

### Requirement: 同一交互的多处展示隔离并保留本地输入

同一交互在多个表面同时挂载及定时刷新时 SHALL 保持原生输入分组独立；Questions 在多个请求/同时挂载表面中的选择 SHALL 保持独立，不因相同 question id 互相取消选择；不新增领域身份。同一有效 Modal 在多个表面呈现时，同一 requestId 的已填答案/草稿 SHALL 在最近 UI owner 保留，不新增持久状态或跨 Session 缓存。普通刷新 SHALL NOT 重播入场动画。

#### Scenario: 双表面轮询不争抢输入

- **WHEN** 同一 interaction 同时在可见与隐藏表面挂载，或多条 Questions 都使用 question id q1，并发生普通投影刷新/轮询
- **THEN** 原生 radio 分组 SHALL 按 DOM 实例/问题隔离，各自输入与展开保持稳定，不互相取消选择、不重复挂载或抢焦点
- **AND** Runtime 每次进入仅高亮两次，普通数据刷新不重播，reduced-motion 时不闪烁

#### Scenario: modal 转 blocker 保留编辑现场

- **WHEN** Human 已填写问题或表单且同一有效请求在多个表面呈现
- **THEN** 本地答案/草稿 SHALL 保留，后续处理提交同一已校验内容；不同 Session 不泄漏草稿
- **AND** 多个 modal 初次出现 SHALL 不夺取正在编辑的输入焦点，隐藏消费者不抢焦点或滚动

### Requirement: 交互处理与按来源接续保持各自结果

HumanBlocker、Questions、Form 与 Url 的肯定处理 SHALL 直接提供“处理”和“处理并继续”按钮，分别提交同一已校验 response 与 continue=false/true，不先选择处理方式再保存。DefinitionRevision SHALL 明确提供“确认采纳”和“确认采纳并继续”，并保留拒绝/忽略及精确 proposal 可用性；Form/Url 保留 accept/decline/cancel，Questions 保留完整答案/skip，ignore 仍为未答。未知来源可处理但不得猜测来源接续；处理成功接续失败只重试接续，不重放处理。已处理历史及接续失败面 SHALL 保留原说明、已保存答案/业务结果与来源，历史不可编辑。

无论在聊天流、Composer modal 或 blocker 处理，结果 SHALL 属于同一原交互并在可验证原锚点以用户响应气泡直接可读；忽略和取消 SHALL 不生成独立结果消息。

#### Scenario: 直接处理与业务决定保持精确

- **WHEN** Human 对不同 kind 的 blocker 提交肯定、拒绝或忽略
- **THEN** 直接处理按钮 SHALL 提交该 kind 的同一已校验结果和明确接续布尔值，Definition 仍需精确确认，原生许可不得走此路径
- **AND** 处理成功后仅接续失败 SHALL 保留原说明和答案，仅重试接续；未知来源 SHALL 不可猜测接续

#### Scenario: 操作结果与恢复可读

- **WHEN** 仅处理成功或处理成功而接续失败
- **THEN** 界面 SHALL 在原交互详情保留答案/业务动作结果；排队和派发 SHALL 使用统一消息队列的事实，失败 SHALL 提供真实错误与仅重试接续入口；切换页面 SHALL 不回答或重置请求
- **AND** 运行页的持久 Questions、Form 和 URL blocker SHALL 在决议后原位折叠，并在重新进入后从持久记录回读原请求和结果。同一普通交互列表 SHALL 共用外框和分隔线，按来源 Turn 开始时间倒序，时间相同且来源相同时使用持久顺序。接续失败时 SHALL 保持错误和仅重试接续入口可见，恢复后 SHALL 保留折叠历史。普通 Modal 和原生权限不进入阻塞历史。

#### Scenario: 接续状态只表达已观察事实

- **WHEN** 处理已记录且接续返回 commandId、可空 turnId 或错误
- **THEN** 界面 SHALL NOT 显示“接续已受理”“接续已接收”或独立的接续成功状态行；排队和派发 SHALL 仅由统一队列表达，不声称 Agent 已使用答案
- **AND** 消费未知 SHALL 保持未知，接续失败只重试接续，来源导航不提交动作

#### Scenario: 同轮回答按真实输入定位

- **WHEN** 普通异步回答已通过 steering 送到当前 Turn
- **THEN** Timeline SHALL 复用 Host 已确认的同 Session 输入身份和原交互关系定位结果，不要求不存在的第二个 Core Turn，不重复展示同一回答
- **AND** 未确认、冲突或跨 Session 输入 SHALL 不建立关联
