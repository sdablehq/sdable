## MODIFIED Requirements

### Requirement: Session 独立拥有普通消息队列

系统 SHALL 在 Session 内持久记录待发送消息及输入配置，并让所有 Human 普通消息（包括建立 Session 的首条消息）经同一队列准入后派发。入队与后续派发 SHALL NOT 依据 Change 阶段、工具调用、导航或页面挂载。队列 SHALL 复用普通 Turn 准入；Change 的停止历史与创建阶段 SHALL NOT 阻止连接或普通消息，SHALL NOT 产生 Definition 确认、Accept 或恢复 Change 自动执行的授权。队列派发 SHALL 由一个 Host-owned dispatcher 驱动，并以持久队列和 Turn 事实为准；SHALL NOT 依赖发送调用的未来继续存在。

#### Scenario: 空闲 Session 收到消息
- **WHEN** Session 没有活动 Turn、没有暂停保留的待发送消息且 Human 发送普通消息
- **THEN** 系统 SHALL 在同一 Core 提交中持久接纳该消息并将其作为队列头；统一 dispatcher SHALL 启动下一 Turn，SHALL NOT 通过独立直发路径绕过队列
- **AND** 消息 SHALL 按既有 user-message 身份在 Transcript 中出现一次

#### Scenario: 运行中连续发送
- **WHEN** Session 有活动 Turn 且 Human 发送多条消息
- **THEN** 消息 SHALL 按接纳顺序显示于输入框上方，前一 Turn 正常结算后顺序自动启动后续 Turn
- **AND** 每条消息 SHALL 只派发一次，不受导航和同 Session 多个调用方影响

#### Scenario: Turn 失败后继续队列
- **WHEN** 一个已派发 Turn 以 Failed 终态结算，且队列未被暂停
- **THEN** 统一 dispatcher SHALL 继续启动下一条 Pending 消息
- **AND** 该失败 Turn SHALL NOT 被重放；只有 Interrupted 或 Unknown/Uncertain 结果 SHALL 停止自动续发

#### Scenario: 派发准入失败与重试
- **WHEN** 队列头消息的派发或 Turn 准入失败，且该 Turn 尚未被建立
- **THEN** 消息 SHALL 保持 Pending；Host SHALL 按 10 秒退避重试，最多 3 次，其他 Session SHALL 继续派发
- **AND** 第 3 次失败后 Session 队列 SHALL 暂停并保留真实失败原因，Human 明确恢复后 SHALL 重置重试计数
- **AND** Turn 已建立后的执行失败 SHALL NOT 计入该重试计数，并按「Turn 失败后继续队列」处理

#### Scenario: 编辑或删除排队消息
- **WHEN** Human 编辑或删除尚未派发的消息
- **THEN** Session SHALL 使用版本检查持久移除目标消息并保持其余消息顺序；编辑 SHALL 在撤回成功后将原文与图片交给主 Composer，重新发送按新消息接纳；已开始派发的消息 SHALL 拒绝修改

#### Scenario: 暂停、失败与重启
- **WHEN** Human 暂停/Stop、Turn 被中断或结果未知，或 Host 重启
- **THEN** 尚未派发消息 SHALL 保留，自动续发 SHALL 停止，只有 Human 明确继续才恢复；重启后的 Pending SHALL 转为 Suspended 并保留真实原因，SHALL NOT 自动派发；Human 新发送消息 SHALL 进入同一队列并可独立调度，不恢复暂停旧消息、不被旧队列永久挡住
- **AND** Unknown 派发结果 SHALL 对账原 Turn 身份，不自动重放；Dispatching/Uncertain SHALL 继续停止
- **AND** 存在已保留旧消息时，提示 SHALL 位于消息列表顶部，展示 Core 记录的真实原因，右侧为 Play 图标与“恢复旧消息”；Human 中断提示 SHALL 表达旧消息已保留且后来的明确新消息可独立调度，其他原因 SHALL NOT 冒称 Human 中断；真实 Uncertain 提示 SHALL 明确须先解决未决准入，SHALL NOT 声称新消息可绕过它
- **AND** 空队列 SHALL NOT 展示暂停行；原整行“继续发送”按钮 SHALL 移除；未知投递结果未解决前“恢复旧消息” SHALL 禁用

#### Scenario: 旧保存意见入口退役
- **WHEN** 系统启用 Session 消息队列
- **THEN** 旧保存意见 API、工具提示与准备消费路径 SHALL 不可达，旧意见 SHALL 不自动转换或发送

#### Scenario: 旧的未准入继续消息按原身份重试
- **WHEN** Human 明确重试一个已保存结果且尚无 Turn 的继续请求，旧队列发布记录错误地保存为 composer 来源
- **THEN** Core SHALL 依据精确的已处理交互、来源 Session、继续身份和待发送消息，在既有重试原子边界内将该未准入发布记录的来源校正为 sdable，并只恢复该条意图
- **AND** 校正 SHALL 保留事件身份、显示顺序、输入、答案及其他暂停消息；无匹配交互的普通输入、已准入 Turn、未知投递结果或不符合原队列发布形态的记录 SHALL NOT 被改写
- **AND** 重试失败 SHALL 保留已保存答案与稳定继续身份，成功准入后不同来源仍 SHALL 按既有冲突规则拒绝，重启 SHALL NOT 自动重放

#### Scenario: 首条消息接纳回执不依赖 Turn

- **WHEN** 新 Session 的首条普通消息已持久入队，Host 返回 Session 与当前消息计数的接纳回执，尚未返回 Turn
- **THEN** Renderer SHALL 接纳该回执、绑定真实 Session 并结束本地首发忙碌态，不读取不存在的 Turn，也不把该回执当成失败或触发重复发送
- **AND** 该回执 SHALL NOT 被解释为 Turn 已完成；后续执行事实仍由既有 Session 事件与权威读取投影
- **AND** 专用发送或中断消息编辑返回完整 Turn 结果时，错误观察 SHALL 继续使用原 Action 身份或 Turn 失败信息，保留真实失败而不从成功或中断推断异常
