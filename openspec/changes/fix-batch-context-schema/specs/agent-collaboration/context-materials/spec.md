## MODIFIED Requirements

### Requirement: Batch context reads share one scoped snapshot

Host SHALL 提供只读 sdable_read_context_batch，单次调用仅构建一个当前 Session 固定范围内的上下文快照。批量与单项读取 SHALL 共用材料身份、排序、版本和拒绝语义，不允许 Agent 指定另一个 Project、Session 或文件路径扩大范围。

Host SHALL 在每个操作分支中完整声明该操作的输入类型与边界；材料 requests SHALL 明确为包含 ref、version 和可选 offset 的对象数组，Guides ids SHALL 明确为有界字符串数组。顶层与分支 SHALL 由同一属性定义产生，SHALL NOT 要求 Agent 把请求对象序列化成 JSON 字符串，或由 Host 静默反解字符串来扩大输入契约。

#### Scenario: Read several exact materials together

- **WHEN** Agent 提交最多 16 个精确 ref/version 及可选材料 offset
- **THEN** Host SHALL 从同一快照按请求顺序返回各项内容、原请求位置和每项 nextOffset
- **AND** 一项缺失或版本过期 SHALL 仅返回该项错误，其他有效项仍可读取，SHALL NOT 自动替换过期版本
- **AND** 含错误项的 MCP 结果 SHALL 标记 isError，同时保留成功项，防止错误详情被成功输出预算丢弃

#### Scenario: Invalid batch and retry

- **WHEN** 请求为空、超过 16 项或包含非法参数，包括用 JSON 字符串代替材料对象项
- **THEN** 系统 SHALL 拒绝请求且不改变领域状态
- **AND** 修正参数或刷新目录后 SHALL 可重新读取

#### Scenario: Agent 按操作分支发现完整输入类型

- **WHEN** Agent 从 MCP tools/list 获取批量读取工具，并按 guides、index 或 materials 分支生成调用类型
- **THEN** 各分支 SHALL 包含完整属性 schema，使材料项被识别为含 ref、version 及可选 offset 的对象，Guide ID 被识别为字符串，且保留数量、长度与非负偏移约束
- **AND** Agent SHALL 能按所发现类型直接提交对象数组并完成批量读取；跨操作字段 SHALL 继续被拒绝
