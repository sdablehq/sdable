## ADDED Requirements

### Requirement: 会话工具路由与错误来源决定失败回执

会话 MCP 对可履行的已识别调用 SHALL 复用统一工具结果。工具失败时，领域 owner SHALL 按本次操作明确的检查或实际发生的运行故障提供原因，应用报告遵循 error-reporting。相同来源和上下文经不同 Host 入口返回时，Agent SHALL 获得等价的业务反馈及适用诊断。属于协议层的错误 SHALL 交由 JSON-RPC 返回；在 Sdable 可控且可用的客户端路径上，Agent SHALL 能获得协议失败的具体原因。

#### Scenario: 请求未知工具与当前已公告处理器缺失

- **WHEN** tools/call 信封无效或工具名无法在请求所属的有效工具面路由
- **THEN** MCP SHALL 返回适用的 JSON-RPC 错误；无效输入或已正常移除的工具本身不触发全局故障通知
- **AND** 若同一有效工具面的权威声明与实际处理器确实不一致，Host SHALL 同时按源错误报告一次；过去轮次的旧目录不能单独证明当前故障

#### Scenario: 已知工具的输入拒绝在各入口等价

- **WHEN** 当前工具已识别，Agent 输入未通过所属操作的解码或业务检查，且必要处理均已完成
- **THEN** handler 与 bridge 消费同一纯拒绝时 SHALL 返回等价的 isError=true、具体 message、可用业务 issues 和适用诊断；应用 SHALL 保留调用记录并且不弹故障 toast
- **AND** Agent 修正后 SHALL 能按该工具原有权限、版本及阶段条件重新提交

#### Scenario: 转发依赖的失败保留上游事实

- **WHEN** Preview 的浏览器或原生工具返回失败结果，或连接在调用期间失效
- **THEN** 已声明的本地拒绝或依赖契约可证明的常规拒绝 SHALL 返回调用原因；缺少稳定分类的上游执行失败与真实传输异常 SHALL 保留可用诊断并沿既有通道报告
- **AND** Host SHALL 保留上游可用的内容、附件、结构化数据及适用元数据；连接失效的判断 SHALL 依据该连接的生命周期和传输事实
