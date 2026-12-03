## ADDED Requirements

### Requirement: 第一方外部执行经过统一托管边界

系统 SHALL 将所有由 SDable 第一方运行时代码发起的外部进程启动、通信、等待、取消及回收纳入统一执行边界或具有明确归属与关闭合约的平台适配器。所属身份 SHALL 由 Host 从既有业务上下文派生。领域 SHALL 保留准入、业务结果和恢复权威；执行器 SHALL NOT 从退出码推断业务完成。旧执行旁路 SHALL 被删除。

#### Scenario: 不同入口请求同一类外部执行

- **WHEN** Human 界面或 Agent 工具触发 Git、OpenSpec、安装、Gate、Service 或系统工具
- **THEN** 外部执行 SHALL 经过相同托管合约并关联正确的既有业务范围
- **AND** 调用方 SHALL NOT 自建执行器或因相同命令文本而合并两次合法执行
- **AND** Gate 非零、启动失败和成功退出 SHALL 由所属领域按既有语义分别解释

#### Scenario: 运行涉及多层进程或外部交接

- **WHEN** 执行涉及第一方 Provider、第三方驱动、容器内进程或用户 Terminal 登录交接
- **THEN** 第一方直接启动路径 SHALL 统一接入，第三方与容器 SHALL 由所属运行器或适配器声明并验证正常关闭范围
- **AND** Preview SHALL 按 guard-preview-bundle-uninstall 的受管进程与目录边界执行，复用 EOF 或 SIGTERM 的级联关闭；异常强杀后未登记且已脱离进程组的后代零残留不属于该 Preview 范围，不扩展为其他执行领域的豁免
- **AND** 用户已有 Terminal 或文件浏览器 SHALL NOT 被冒认为 SDable 受管进程
- **AND** 外部交接 SHALL NOT 用于规避 Agent、Gate 或 Service 的执行托管

### Requirement: 执行调度保持有界且不阻塞控制请求

系统 SHALL 限制排队数量与并发资源占用，并独立保障查询、取消和清理路径。等待外部进程期间 SHALL NOT 持有领域 Store 锁或同步阻塞 UI 事件线程。Host Effect 的资源互斥 SHALL NOT 改变既有跨 Session 协作式写入语义。

#### Scenario: 长期连接与有限任务同时运行

- **WHEN** Agent、MCP 或 Preview 长期进程与安装、验证任务同时存在
- **THEN** 长期进程 SHALL NOT 永久占用有限重任务执行许可
- **AND** 独立资源的工作 SHALL 能在总资源上限内推进，查询 SHALL 保持可响应

#### Scenario: 队列满载时收到停止请求

- **WHEN** 普通任务已达到队列或并发上限且 Human 请求停止
- **THEN** 新任务 SHALL 有界等待或收到明确的未接纳结果
- **AND** 停止及清理 SHALL NOT 等待普通任务队列排空才能执行

#### Scenario: 多个 Host 操作修改共享 Git 资源

- **WHEN** 多个 Host Effect 需要修改同一工作树、目标引用或共享 Git 元数据
- **THEN** 系统 SHALL 按实际冲突资源和步骤边界互斥执行并避免多资源死锁
- **AND** 不冲突 Workspace 的工作 SHALL 保持可并行
- **AND** 其他符合条件的 Agent Session SHALL NOT 仅因同级 Session 活跃而被排入独占写队列

### Requirement: 取消与期限以实际进程收束为准

有限任务 SHALL 有执行期限，启动与停止 SHALL 有各自有界期限；长期进程 SHALL 由其领域生命周期控制。取消通知、异步等待结束或直接子进程退出 SHALL NOT 单独证明清理完成。有限执行的 deadline/cancel SHALL 先请求正常停止，再按该操作合约在宽限期后终止已证明归属的残留并回收；无法确认的清理 SHALL 返回明确失败。应用退出的升级权限 SHALL 遵循 application-exit：本轮正常关闭策略生效后，原执行期限、输出排空期限、取消和错误清理入口均不得自行升级尚未执行的强制终止；正常宽限后返回待关闭资源，保留有界回收的所有者，只有 Human 明确强制退出才升级。预期等待不得归为错误，真实超时事实不得被抹除。

#### Scenario: 有限命令超过执行期限

- **WHEN** Gate、安装或其他有限任务超过其实际执行期限
- **THEN** 执行器 SHALL 停止受管进程集合并有界回收
- **AND** 结果 SHALL 保留超时原因及实际清理结果，不得仅填写 deadline 后无限等待

#### Scenario: 尚未启动的工作被取消

- **WHEN** 排队中的执行被确认取消
- **THEN** 该执行 SHALL NOT 随后启动外部进程
- **AND** 系统 SHALL 释放其排队与资源占用并返回确定的取消结果

#### Scenario: 取消与进程自然退出同时发生

- **WHEN** 同一执行同时收到取消请求与退出观察
- **THEN** 技术结果与清理 SHALL 幂等收束一次
- **AND** 领域 SHALL 按其既有终态和取消竞态规则结算，不得以迟到回调覆盖已成立终态

#### Scenario: 无法证明残留进程归属

- **WHEN** 旧 PID 已复用、后代脱离受管边界或资源身份无法核实
- **THEN** 系统 SHALL NOT 依据旧 PID 终止无关进程
- **AND** SHALL 返回可诊断的未知归属或清理失败，不得声称残留已清除

#### Scenario: 直接子进程退出但后代持有输出管道

- **WHEN** 直接子进程退出或被终止后，后代仍持有 stdout 或 stderr
- **THEN** 后代处理、输出排空与 reader 收束 SHALL 受清理期限约束
- **AND** 系统 SHALL NOT 因无限等待 EOF 或 reader join 而无法返回清理结果

### Requirement: 输出处理有界且保留协议与凭据边界

系统 SHALL 并发消费 stdout/stderr，并为输出缓存、持久日志和订阅提供明确容量边界。协议数据、私有结果与用户可见日志 SHALL 保持各自用途；日志截断不得阻止终态回执。通用日志和 Projection SHALL NOT 自动复制凭据、私有输入输出或未经处理的环境及参数。

#### Scenario: 命令连续输出而订阅者缓慢

- **WHEN** 子进程输出大量无换行数据或 UI 暂停消费
- **THEN** 子进程输出 SHALL 持续被排空，内存与日志保留量 SHALL 受限
- **AND** 遗失或截断部分 SHALL 明确标记，取消与终态反馈 SHALL 保持可用

#### Scenario: 协议或凭据通过进程管道传输

- **WHEN** ACP/MCP、Keychain 或认证探测通过管道传输协议帧或机密结果
- **THEN** 原协议消费者或私有结果消费者 SHALL 获得所需数据
- **AND** 通用日志、诊断、通知与 UI SHALL NOT 暴露凭据或把协议帧当作普通日志改写

### Requirement: 运行反馈来自可重建的所属事实

系统 SHALL 复用领域 Store 与 ActionExecution 记录用户可见运行阶段及结果，在持久化后通知 Projection。高频日志 SHALL 独立传输；进程已启动 SHALL NOT 等同服务就绪，订阅消息 SHALL NOT 成为唯一状态源。

#### Scenario: 界面错过运行状态通知

- **WHEN** 界面断开、隐藏或 Host 重启后重新建立订阅
- **THEN** 界面 SHALL 重查所属执行状态并按游标恢复可用日志
- **AND** 不同 Host 的易失计数 SHALL NOT 导致新事实被误判为旧事件
- **AND** 无可靠总量的执行 SHALL NOT 显示推测的完成百分比

#### Scenario: Service 正在启动但尚未就绪

- **WHEN** Service 启动已被接纳且 Provider 尚未返回 readiness
- **THEN** 系统 SHALL 先保存并投影所属 Service 的启动阶段
- **AND** Ready 或失败 SHALL 仅在对应领域获得可证明结果后成立

### Requirement: 崩溃恢复与结果写回保留围栏

系统 SHALL 以既有业务关联和最小必要执行回执核查崩溃后的外部效果。缺少成功回执 SHALL NOT 等同未执行；执行器 SHALL NOT 自动重放业务命令。结果写回 SHALL 继续服从既有 Host Effect 围栏与材料约束。

#### Scenario: 外部修改完成但结果持久化前 Host 崩溃

- **WHEN** Git 或其他有副作用的命令可能已完成而成功回执尚未保存
- **THEN** 启动恢复 SHALL 由所属领域核查真实材料与回执并形成已知结果或明确的结果未知
- **AND** SHALL NOT 自动再次执行命令，也不得伪造成功、失败或尚未启动

#### Scenario: 旧执行在围栏失效后返回结果

- **WHEN** 执行期间所属 Effect 的围栏或材料基础已失效
- **THEN** 旧结果 SHALL NOT 写成新的权威业务事实
- **AND** 技术执行及可能发生的副作用 SHALL 保留可诊断记录，由领域决定恢复

### Requirement: 执行所有权独立于调用方等待

执行被接纳后 SHALL 由明确的监督拥有者负责直至结果和资源收束，不以 UI 组件、调用方等待或日志订阅的存在决定所有权。

#### Scenario: 调用方等待被丢弃

- **WHEN** 页面卸载、IPC 调用方断开或等待 Future 被丢弃
- **THEN** 执行 SHALL 按既定策略继续受监督或显式取消并回收
- **AND** 领域 SHALL 仍能查询其实际结果，系统 SHALL NOT 遗失进程所有者
