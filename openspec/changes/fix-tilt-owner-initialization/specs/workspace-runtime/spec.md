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
