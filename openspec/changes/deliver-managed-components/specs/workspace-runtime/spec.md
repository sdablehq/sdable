## ADDED Requirements

### Requirement: 启动要求由基础层与服务目标层组成

系统 SHALL 将启动要求解析为两层：同一执行范围内所有服务目标共享的基础层要求，以及每个服务目标自身声明的组件引用。基础层要求 SHALL 与基础组组件一一对应；一个基础组件 SHALL 服务同一 Attempt 内的全部服务目标。服务目标存在性 SHALL 由既有目标存在性投影决定，本要求 SHALL NOT 定义新的存在性判定。

#### Scenario: 一个基础组件服务多个服务目标

- **WHEN** 同一 Attempt 选择多个服务目标
- **THEN** 系统 SHALL 只解析一次基础层要求
- **AND** 每个服务目标 SHALL 通过自身声明的组件引用解析其专属组件

#### Scenario: 服务目标缺少组件引用

- **WHEN** 某个选定的服务目标没有声明组件引用
- **THEN** 该服务目标 SHALL 被判定为关联不完整
- **AND** 其他服务目标的关联判定 SHALL NOT 受影响

## MODIFIED Requirements

### Requirement: Tilt 执行 Attempt 依赖图
系统 SHALL 为活跃 Attempt 生成私有 Tilt 配置，依赖成功或首次就绪后启动下游。Tilt SHALL 不改变 Core 的 Change 生命周期。实际启动需要 Tilt 而所需材料缺失时，Host SHALL 按 managed-component-delivery 返回可恢复的未就绪状态及显式安装入口，SHALL NOT 静默下载、回退旧串行编排或仅因缺失把该请求作为操作错误结束。应用自身热更新 SHALL 不触发重复的 Tilt 重启。

#### Scenario: 准备失败与恢复
- **WHEN** 准备命令失败后 Human Resume
- **THEN** 失败 SHALL 阻断消费者，恢复 SHALL 复用既有准备重试与成功回执语义

#### Scenario: 独立分支
- **WHEN** 一个启动分支失败
- **THEN** 依赖分支 SHALL 保持未就绪，独立分支 SHALL 可以运行，不自动级联重启已就绪服务

#### Scenario: 多 Attempt 隔离
- **WHEN** 两个 Attempt 同时运行且其中一个停止或重启
- **THEN** 运行身份、目录、端口与日志 SHALL 隔离，另一个 SHALL 不受停止及旧运行输出影响

#### Scenario: 首次启动由编排确定运行目录

- **WHEN** Host 首次为 Attempt 启动 Service，调用方尚未提供本代运行目录
- **THEN** Attempt 编排 SHALL 根据受管 runtime 根与 Attempt 作用域确定本代绝对运行目录，再申领所有权并创建回执
- **AND** owner 回执、冻结的 run 材料与 Tilt 启动命令 SHALL 指向同一代 Tiltfile
- **AND** 所有权核查通过前 SHALL NOT 发布本代运行材料或启动进程

#### Scenario: 首次启动失败后显式重试

- **WHEN** 新建 owner 后本代启动失败，Human 显式重试
- **THEN** 编排 SHALL 复用既有 owner 核查与清理边界，确认旧代清理后才启动新一代
- **AND** 新一代 SHALL 使用不同的运行目录，旧代不可变材料 SHALL 保留
- **AND** 非法或无法确认归属的旧回执 SHALL 保持拒绝并保留原件

#### Scenario: 启动所需 Tilt 缺失

- **WHEN** 已选择的服务目标通过关联检查，实际启动需要的 Tilt 尚未安装
- **THEN** Host SHALL 返回可恢复的未就绪状态并提供显式安装入口，SHALL NOT 静默下载或启动替代编排
- **AND** 未选择 Service 的 Attempt SHALL 保持其既有可执行语义，不因没有 Tilt 被阻挡
- **AND** 安装完成后 SHALL 仅刷新安装事实，原启动请求需 Human 显式重试
