## ADDED Requirements

### Requirement: Bundle 缺失不剥夺 Preview 资源管理
Preview 的资源状态读取、日志与历史 Capture 读取、停止和删除前回收 SHALL 依赖 Host 已接纳的运行身份与资源 owner，不要求当前或冻结 Bundle 可用。需要 Bundle 的新启动、专属刷新、Capture 或控制 SHALL 明确呈现不可用；材料缺失与资源是否存活 SHALL 分开表达。UI 与 Agent SHALL 复用既有入口，不要求补传可推导的 PID、目录或清理协议。

#### Scenario: 缺包时查询和停止仍可用
- **WHEN** Human 或绑定 Agent 查询一个 Bundle 已缺失的 Preview
- **THEN** Host SHALL 返回实际可核验的资源状态、材料不可用及允许的停止操作，保留日志和历史 Capture 的可读性
- **AND** 查询 SHALL NOT 启动 Provider、下载 Bundle、接管资源、自动清理或把材料缺失等同 stopped

#### Scenario: 缺包时请求新启动或专属操作
- **WHEN** 请求依赖缺失 Bundle 的新启动、重新连接、专属刷新、Capture 或控制
- **THEN** 操作 SHALL 明确拒绝并指明材料不可用，不使用最新 Bundle 解释旧运行或自动恢复旧版本
- **AND** 该不可用状态 SHALL NOT 禁用资源停止及删除前回收入口

#### Scenario: Human 与 Agent 共用缺包回收
- **WHEN** Human、绑定 Agent、项目停止、应用退出或已授权删除流程请求回收缺包 Preview
- **THEN** 它们 SHALL 调用同一 Host owner 并遵守原有业务、租约和关闭策略
- **AND** 仅在实际资源清理和所属业务条件均满足后才能报告相应操作完成，不能由 UI 或工具回执自行改变 Change 生命周期

#### Scenario: 回收失败保留诊断与重试
- **WHEN** 缺包回收不能确认资源身份、释放或结果持久化
- **THEN** Host SHALL 保留原资源身份、结构化失败和必要恢复材料，并允许按原运行显式重试
- **AND** 主错误与 handling_failed SHALL 保留，不能以缺包提示掩盖真实清理失败

#### Scenario: 缺少可选执行工具仍可回收
- **WHEN** 原 Bundle 的 Node 入口或可选交互驱动不可用，但 Host 的通用进程能力正常
- **THEN** Host SHALL 仍能通知存活的已登记进程退出并回收所属进程组，不要求重新加载 Bundle 或随 Host 提前交付专用平台清理器
- **AND** 若通用进程身份核验、关闭或目录处理失败，SHALL 准确报告相应失败，不伪称已停止；异常终止后的未登记后代限制遵循 workspace-runtime
