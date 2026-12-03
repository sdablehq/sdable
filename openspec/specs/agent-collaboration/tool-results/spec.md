# agent-collaboration/tool-results Specification

## Purpose

规定工具调用结果及其到标准 MCP 返回的投影。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: 结果说明沿用实际适配器的返回形态

工具说明 SHALL 反映实际消费此结果的适配器外壳，保留原附件和错误含义。

#### Scenario: 业务说明不虚构客户端返回外壳

- **WHEN** 工具经标准 MCP 或由客户端代码调用适配器消费
- **THEN** 共享业务描述 SHALL 不断言所有客户端都返回裸 JSON，也不命令 Agent 忽略实际存在的 content、structuredContent 或 isError
- **AND** 所属适配器 SHALL 负责解释自身实际返回形状；标准 MCP 同源文本与结构化映射、媒体附件和原始错误 SHALL 保留

### Requirement: 所有 MCP 工具使用统一调用结果

Sdable 暴露的每个 MCP 工具 SHALL 使用逻辑结果 `{ isError, message, data? }`。isError SHALL 仅表示本次请求是否正常履行；成功为 false，常规拒绝和运行异常均为 true。message SHALL 非空并由最小业务 owner 组织为实际结果或具体原因；data MAY 省略，或承载本次业务数据与 Agent 可见的错误载荷。共享边界 SHALL NOT 根据错误文案、数字区间、工具名或任意业务字段重新猜测分类。结果 SHALL NOT 引入由 Agent 维护的通用报告、重试或恢复状态机。

#### Scenario: 成功与两类失败使用同一结果

- **WHEN** 任一已注册工具成功履行请求、因已声明条件拒绝请求或遇到运行异常
- **THEN** Agent SHALL 收到同一逻辑形状及真实的 isError、组织后的 message 和适用 data
- **AND** 常规拒绝与异常 SHALL 都使用 isError=true，报告资格 SHALL 由 error-reporting 的独立规则决定

#### Scenario: 否定业务事实不等于调用失败

- **WHEN** 有效复核提交 approved=false，正常读取 failed 回执，等待按约定到期，或成功取得 Human 的拒绝／取消回应
- **THEN** 对应提交、读取、等待或交互处理 SHALL 返回 isError=false，data SHALL 保留原领域事实
- **AND** 已接纳等待的正常到期 SHALL NOT 与请求传输超时或未知执行结果混为一类

#### Scenario: 批量请求部分拒绝保留成功条目

- **WHEN** 有效批量上下文请求中的部分条目被常规检查拒绝
- **THEN** 聚合调用 SHALL 返回 isError=true，保留成功条目、逐项拒绝原因、原分页与附件身份
- **AND** 仅常规条目拒绝 SHALL NOT 生成系统故障；存在真实条目异常时 SHALL 按原异常身份报告且保留其他结果

#### Scenario: 无法确认效果时不伪造拒绝或成功

- **WHEN** 提交后响应丢失、传输超时或后处理异常使调用方不能确定效果
- **THEN** 可用结果 SHALL 明确已知提交事实与未知范围，保留原请求、回执及错误身份
- **AND** 不确定结果 SHALL NOT 被描述成确定未执行，也不授权更换身份重放；恢复 SHALL 先沿既有身份回读

### Requirement: 统一结果确定性映射标准 MCP

MCP 边界 SHALL 将逻辑 isError 投影为 CallToolResult.isError，将 message 与可选 data 投影为 structuredContent，并在首个 text block 输出同源等价 JSON。message/data SHALL 作为 Sdable 输出 Schema，而非 MCP 标准顶层字段。上游原生 content、结构化业务内容、附件关联和适用协议元数据 SHALL 保留。所有注册路径 SHALL 采用同一映射；协议协商、JSON-RPC 语法及方法错误 SHALL 保持原协议责任。

#### Scenario: 结构化与文本消费者得到同一业务事实

- **WHEN** 同一次调用被读取 structuredContent 的 Provider 和只读取 text 的 Provider 消费
- **THEN** 两者 SHALL 得到相同 message、业务 ID、data 和标准 isError 事实
- **AND** 工具声明的输出 Schema SHALL 与实际 structuredContent 一致，不保留第二个可独立填写的成功标记

#### Scenario: 图片与上游结构化结果保持可用

- **WHEN** 浏览器、原生 Preview 或上下文工具返回图片、资源、文本和结构化数据
- **THEN** 原 content 的语义、顺序关联、必要 annotations 与上游结构化业务数据 SHALL 保留；上游 structuredContent SHALL 置于 data
- **AND** 新结果说明 SHALL NOT 丢失媒体，也不得在 data 或文本预算中重复媒体编码

#### Scenario: 注册入口没有旧外壳回退

- **WHEN** 工具来自 Sdable 闭合集合、浏览器目录、原生目录或新增 Definition 候选入口
- **THEN** 当前执行 SHALL 统一使用新结果，不通过旧 AppResponse 外壳、_mcpIsError 或 _mcpNativeResult 返回旁路绕过映射
- **AND** 旧历史记录 MAY 只读展示原文，SHALL NOT 因读取而执行、重新登记或上报；持久格式变更 SHALL 遵守 storage-compatibility

#### Scenario: 工具检查与协议错误保持各自责任

- **WHEN** 已识别工具的参数或业务检查未通过，或请求本身不是有效的 MCP 协议请求
- **THEN** 前者 SHALL 返回可供 Agent 修正的工具结果；后者 SHALL 由原协议边界处理
- **AND** 已注册工具缺少 handler、序列化失败或可捕获 panic SHALL 保留真实异常，不伪装为 Agent 输入拒绝
