## REMOVED Requirements

### Requirement: Preview 释放等待 Agent 但保持有界且可见

**Reason**: Preview Service 与 Agent Session / Turn 各自拥有生命周期；停止 Preview 不拥有停止或冻结 Agent 的权限。旧等待步骤及其准入与本次独立生命周期契约冲突。
**Migration**: Human、Agent 与上层组合动作的 Preview stop 子操作统一使用独立 Preview 生命周期；明确停止 Agent 的上层动作仍独立调用 Session / Turn 停止路径。Human 显式“接管并取消 Turn”继续由 `unify-web-preview-context` 拥有，不转换为普通 Preview stop。

## MODIFIED Requirements

### Requirement: Preview 启停具有统一受管入口

Host SHALL 提供当前 Change 所绑定 Attempt 的整组 Preview start、stop、status 能力。Approve & Run、Resume、Human 界面与 Agent MCP SHALL 复用同一启动实现。停止 SHALL 使用冻结的运行归属按依赖逆序清理所选服务及其依赖、所属控制通道和监督进程；不得停止其他 Attempt。Preview stop SHALL 不请求、等待或取消 Agent Session / Turn，也 SHALL 不建立阻止该 Session 新 Turn 的停止 fence；活动 Turn 或静态控制 lease SHALL NOT 单独拒绝 stop。停止准入 SHALL 撤销旧控制依据，真实在途实例操作 SHALL 继续受既有有界互斥保护。启停 SHALL 不改变 Change 生命周期、Workspace、既有 Capture 或 Human Accept。Preview 启动 SHALL 依据当前绑定 Attempt、健康的运行时关系、可用托管 Workspace 和互斥操作准入，不得复用 Agent 可写会话资格；Running 的停止历史 SHALL NOT 阻止启动。Ready 等待 Human 验收时也 SHALL 可观察 Preview；正在提交、清理或集成及终态 Change SHALL 拒绝创建运行资源。Agent SHALL 无需传递可从 Session 推导的 Change 或 Attempt 身份。

#### Scenario: 无服务目标时拒绝独立启动预览

- **WHEN** 当前 Attempt 的冻结 Basis 没有服务，或尚无 Basis 且 Change 的显式选择或继承默认目标为空，Human 或 Agent 请求独立 Preview start
- **THEN** Host SHALL 在工具准备、Workspace preparation 和运行资源操作前将操作记为失败，说明需要选择服务；SHALL NOT 返回成功的空运行
- **AND** status SHALL 从冻结 Basis 或尚未冻结的配置投影目标存在性，UI 在状态未读取、读取失败或无目标时禁用 Play，并在无目标时显示选择服务的原因；不得用当前 Binding 数量推断配置是否存在
- **AND** 有配置但执行时没有合格的有效服务也 SHALL 在 preflight 失败，提示检查服务选择和 Settings 资格；只读 status SHALL NOT 发起资格或 Node 探测
- **AND** 无 Service 的 Approve & Run 和 Resume SHALL 保持既有合法语义

#### Scenario: 尚未启动的服务配置恢复

- **WHEN** 尚无冻结 Basis 的 Change 从无目标改为显式选择或继承非空默认目标，且没有运行冲突
- **THEN** 下一次 status SHALL 恢复 Play 可用性，即使尚未创建 Binding；真实启动仍 SHALL 即时检查有效服务
- **AND** 已冻结的空 Basis SHALL NOT 因后来修改 Project 默认值而被静默替换

#### Scenario: Human 释放空闲 Preview

- **WHEN** Change 保持 Running 且没有活动 Agent Turn，Human 停止 Preview
- **THEN** Host SHALL 清理整组运行资源并报告 stopped，保留原 Workspace 与 Capture
- **AND** Change SHALL 保持原状态

#### Scenario: Agent 按需启动

- **WHEN** 已绑定 Change 的 Agent 调用 Preview start
- **THEN** Host SHALL 使用与 Approve & Run 和 Resume 相同的实现，在原 Workspace 启动并返回当前状态
- **AND** 已就绪实例 SHALL 被核验复用，断开 Preview 连接 SHALL 不停止运行时

#### Scenario: 冲突操作被拒绝

- **WHEN** 同一 Attempt 正在启停，或同一实例的真实操作尚未收束
- **THEN** Host SHALL 按所属操作已有的有界互斥规则拒绝冲突并允许重试，或在有限预算内等待后执行；不得排队重放输入或伪造停止
- **AND** start SHALL 继续遵守既有目标、Change 状态和控制占用准入；stop SHALL NOT 仅因存在活动 Agent Turn、自动化 lease 或接管记录而拒绝

#### Scenario: 停止失败后重试

- **WHEN** 服务或监督进程清理失败
- **THEN** Host SHALL 保留失败状态、错误和资源身份，允许后续 stop 重试；未确认清理不得报告 stopped

#### Scenario: 等待运行时独立启动预览

此处等待运行指 Agent 停止后的空闲事实，不表示持久运行许可或再次运行准入。

- **WHEN** Change 为 Running 且 Agent 已停止，当前 Attempt 已绑定且无提交、清理或运行时冲突，Human 或绑定 Agent 请求 start
- **THEN** Host SHALL 完成相同的工具准备、Workspace preparation 和服务启动，不因 Agent 停止历史拒绝
- **AND** Change SHALL 保持原阶段且不自动启动 Agent；停止后可在同一 Workspace 再次启动

### Requirement: Preview 状态由 Host 实时观察

Host SHALL 从既有 Runtime Store 和所属监督进程观察生成状态。启动中、就绪、停止中、已停止、失败及未知 SHALL 如实呈现。Human 界面 SHALL 在打开时持续读取有界状态，MCP status SHALL 返回同一观察；只读查询 SHALL 不启动服务。启停变化 SHALL 发布既有 Preview 投影事件。未取得新观察 SHALL 不将历史 ready 冒充当前就绪。status SHALL 复用工作 Agent 与 reviewer 的同一既有环境事实工厂，分别投影配置或冻结目标、当前运行及可观察性；可选工具、未知原因和历史不回填规则由 `align-evidence-review-contract` 的“Preview 作为可用性已知的可选工具”拥有。停止或没有 Binding SHALL NOT 单独证明配置或能力不存在，只读 status SHALL NOT 新增探测或启动 Browser。

#### Scenario: 观察启停过程

- **WHEN** Human 打开 Preview 或 Agent 查询 status
- **THEN** 返回同一 Attempt 的服务状态及失败信息；操作进行中也 SHALL 可读

#### Scenario: Human 控件随运行状态互斥

- **WHEN** Human 查看尚未启动或已完全停止的 Preview
- **THEN** 界面 SHALL 只提供启动操作，并沿用目标存在性与操作互斥门禁
- **WHEN** 任一 Attempt Service 已启动、正在启动或尚未确认停止
- **THEN** 界面 SHALL 只提供停止操作；部分就绪、失败或未知状态 SHALL NOT 再提供重复启动入口
- **AND** 状态读取失败或操作进行中 SHALL 禁用当前操作，不从旧画面推断可再次启动

#### Scenario: 运行进程退出

- **WHEN** 已就绪运行时的监督进程退出或其观察不可读
- **THEN** 下一次状态观察 SHALL 报告失败或未知，不保留虚假的 ready

#### Scenario: 停止后仍有配置或冻结目标

- **WHEN** 当前 Attempt 的 Service 已停止，但冻结 Basis 或尚未冻结的有效目标仍存在
- **THEN** status SHALL 保留目标存在性与已知配置事实，将当前运行事实投影为 stopped，不把它们合并为能力不存在
- **AND** 当前观察缺失 SHALL 按既有环境事实规则保留未知或 owner 已知故障；SHALL NOT 仅为使界面可读把 Unknown 改为 Unavailable

#### Scenario: 状态与工作及复核上下文同源

- **WHEN** Human、绑定 Agent、工作 Turn 或 reviewer 读取同一时点的同一 Attempt 环境
- **THEN** 当前环境事实 SHALL 来自同一 Host 工厂，并保留已有原因与诊断，UI SHALL 不自行重建 availability
- **AND** status 的当前事实 SHALL NOT 覆盖已经持久保留的历史复核环境事实

## ADDED Requirements

### Requirement: Preview 与 Agent 生命周期独立

Host SHALL 将 Preview start、stop、status 与 Agent Session / Turn 的开始、停止和断开分开执行。Preview 是 Human 与 Agent 可按需使用的可选工具；Change、Project 或 App 的显式组合动作 MAY 分别请求停止 Agent 和 Preview，但 SHALL 记录各自执行结果，不将组合动作的 Agent 约束继承到独立 Preview stop。正常 Preview stop SHALL 只作用于精确 Attempt 及其运行代次，并在开始关闭后拒绝该代次的新控制操作。

#### Scenario: 活动 Agent Turn 期间停止 Preview

- **WHEN** Human 或绑定 Agent 在活动 Turn 或其 Preview 控制 lease 仍存在时请求 Preview stop
- **THEN** Host SHALL 受理自身生命周期允许的 stop，撤销旧控制依据，按既有有界实例操作规则回收所属资源
- **AND** SHALL NOT 请求、等待或取消该 Agent，不由 Preview 操作改变其生命周期状态，不阻止该 Session 开始合法的新 Turn

#### Scenario: 停止时旧控制仍被持有

- **WHEN** Preview stop 已进入关闭边界，旧 Human viewer、自动化 lease、接管记录或保留的工具处理器仍存在
- **THEN** 旧观察、输入、Capture、连接及迟到结果 SHALL 不得重新取得该代次执行权，也不得作用于后续新运行
- **AND** 静态 lease SHALL NOT 阻止关闭；已有在途实例操作 SHALL 有界收束，不能以撤销 lease 推断真实操作已完成

#### Scenario: Agent 停止或断开而 Service 仍运行

- **WHEN** Agent Turn 停止、结算或断开 Preview 控制连接
- **THEN** Host SHALL 仅释放该 Turn 的控制通道及所属临时控制资源，保留 Service 与 Preview 运行
- **AND** 新 Turn SHALL 在当前运行仍有效时通过新连接和新观察继续；其他 Session / Turn SHALL 不受旧释放影响

#### Scenario: 显式组合停止分别结算

- **WHEN** Human 明确请求 Change 停止、Project 停止或 App 退出，且该动作同时拥有 Agent 和运行资源关闭权限
- **THEN** 上层 SHALL 分别调用 Session / Turn 与 Preview 所属边界，记录各自成功、待确认或失败；独立 Preview 子操作 SHALL 不复用 Agent 停止 fence
- **AND** 一个边界失败 SHALL 保留主错误和次生失败，不跳过其他允许关闭的独立 owner，不提前报告组合完成

#### Scenario: 显式接管仍定位确切 Turn

- **WHEN** Human 使用明确的“接管并取消 Turn”动作取得被占用 Preview 的输入权
- **THEN** 该动作 SHALL 继续按 `unify-web-preview-context` 的“Human 接管实际占用的 Web Preview”定位并停止确切占用 Turn
- **AND** 普通 Preview stop SHALL NOT 隐式执行此动作，接管记录存在本身也 SHALL NOT 阻止 Preview stop

### Requirement: Capture 文件操作保持可恢复归属

Capture 所属 Host 边界 SHALL 同时管理生成文件与运行记录的接纳或删除结果，复用既有持久化、写入排他和 owner 回收能力。生成后未接纳的本次文件 SHALL 可回收；显式删除 SHALL 保留可恢复的精确操作范围，不留下被报告成功却指向缺失原件的活动 Capture。失败和中断 SHALL 保留可诊断、可重试结果。Preview stop SHALL 保留已登记 Capture；Capture 文件回收 SHALL NOT 推断或修改独立 Evidence 接纳、历史复核及 Human Accept。

#### Scenario: Capture 生成后登记失败

- **WHEN** 本次 Capture 文件已生成，而基础复核、摘要读取或 RuntimeStore 接纳失败
- **THEN** Host SHALL 回收本次未接纳文件，保留原主错误，并以既有 handling_failed 附加回收失败
- **AND** 未能完成回收 SHALL 保留精确文件归属与恢复依据，不删除已有 Capture 或其他运行产物
- **AND** 记录提交结果不确定或正式存储已 fenced 时 SHALL 保留材料直到重新打开后可读正式记录，不得将提交错误猜作未接纳

#### Scenario: Capture 删除在文件与记录之间失败

- **WHEN** 显式删除已开始，而文件操作或记录提交失败或 Host 在两者之间中断
- **THEN** 恢复 SHALL 从所属操作的已提交事实继续完成同一 Capture 删除，或保持原可读状态及明确失败；SHALL NOT 返回伪造成功
- **AND** 重试 SHALL 仅作用于原 Capture，不重复删除其他文件、不重建缺失原件或回填历史事实
- **AND** 恢复 SHALL 仅结算 supported 文件操作标记，在独占 activation 或同实例准入边界执行；无标记或源目录已被最终删除退役时 SHALL NOT 以历史原件缺失阻断 Project 打开

#### Scenario: 停止保留 Capture 而最终删除遵守所属范围

- **WHEN** Preview stop 或同一 Attempt 重新 start
- **THEN** 已登记 Capture、Change Workspace 及既有日志策略 SHALL 保持，不能以停止或重启作为历史清理授权
- **WHEN** Accept / Delete 等既有已授权流程最终删除该 Attempt 运行资源
- **THEN** 所属 Binding、私有 Capture 原件及运行目录 SHALL 按精确删除范围移除
- **AND** 已提交 Evidence 的独立原件、正式审计、共享 Bundle / 缓存和 Change Workspace SHALL 由各自 owner 保留或另行按授权删除；最终资源删除 SHALL NOT 修改独立 Evidence 接纳或 Human Accept
