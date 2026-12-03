## ADDED Requirements

### Requirement: Attempt 服务编排具有完整模块边界

Host SHALL 通过一个按 Project 与 Attempt 绑定的受管模块完成 Service 图的启动、运行观察与确认停止。模块 SHALL 拥有运行代次、私有材料、监督进程及所有权恢复；调用方 SHALL 只提供既有冻结业务输入，不传递模块可确定的运行目录、PID、端口或要求调用方维护技术操作顺序。Core、Provider 与 Host 投影 SHALL 保留既有权威。

#### Scenario: 首次启动只提交业务输入

- **WHEN** Host 首次请求启动某个 Attempt 的 Service 图
- **THEN** 模块 SHALL 从冻结输入一次生成完整绝对运行材料，再依次完成 owner 核查、持久发布与进程放行
- **AND** 调用方与测试 SHALL NOT 通过预填 generation 或 owner 记录绕过此入口

#### Scenario: 不同调用方使用同一技术闭环

- **WHEN** Preview、Run/Resume、退出、删除或失败补偿请求启动或停止资源
- **THEN** 相同技术操作 SHALL 复用同一模块入口；调用方 SHALL NOT 分别组合 owner 恢复、Tilt disable 和监督进程回收
- **AND** 业务准入、Agent 协调、记录删除及 Core 生命周期 SHALL 继续由原 owner 决定

#### Scenario: 整组停止核查各资源完成

- **WHEN** Host 请求停止一个 Attempt 的服务图
- **THEN** 模块 SHALL 按冻结图的依赖逆序收束 worker 与 Provider，并确认监督进程和进程组释放
- **AND** 单个 disable 成功或直接子进程退出 SHALL NOT 等同整组 stopped；失败 SHALL 保留回执和主次诊断供后续显式重试

#### Scenario: Host 重启后仍通过同一停止入口

- **WHEN** 进程内 Session 已丢失而 owner 尚未确认停止
- **THEN** 显式 start 或 stop SHALL 在模块内部复用既有精确身份核查及遗留清理
- **AND** 只读观察 SHALL NOT 接管或清理；另一 live Host 或身份不符 SHALL 拒绝操作并保留事实

#### Scenario: 运行观察不制造运行状态

- **WHEN** Human 或 Agent 查询运行状态、日志或指标
- **THEN** Host SHALL 消费模块对同一 generation 的真实观察，不启动、重放或清理资源
- **AND** 监督进程存活 SHALL NOT 推导 Service Ready；过期或缺失观察 SHALL 使用既有 Unknown 或诊断语义
- **AND** RuntimeStore、ActionExecution 和 Capture SHALL 保持原有持久权威，不新增平行状态库

#### Scenario: 项目绑定隔离运行身份

- **WHEN** 两个 Project 或 Attempt 同时运行、观察或停止资源
- **THEN** 模块 SHALL 使用所属 Project 已接纳的 runtime 根及 Attempt 身份定位材料和 Session
- **AND** 调用点 SHALL NOT 自由切换全局与项目 runtime 根；停止一方 SHALL NOT 操作另一方资源

#### Scenario: 调用方断开后仍有监督拥有者

- **WHEN** 启动已接纳后页面关闭、等待被丢弃或观察订阅断开
- **THEN** 所属 Host SHALL 持续拥有进程、owner lease 和可读取结果，直至通过既有停止边界收束
- **AND** 断开 SHALL NOT 被解释为 stopped 或自动重启授权

#### Scenario: 停止投影仍有未释放 owner

- **WHEN** 服务投影已为 Stopped，但监督 owner 尚未确认释放或无法校验
- **THEN** 模块观察 SHALL 继续要求清理或返回明确失败，退出与删除 SHALL 保留对应门禁
- **AND** 不得根据旧服务投影或读取失败假定没有资源
