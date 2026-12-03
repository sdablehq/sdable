## Why

Git 已确认工作材料在读取期间发生变化时，返工上下文及部分 MCP 操作会将该事实报告为系统故障。返工现场的短暂变化还会阻断同一读取中的其他材料。

## What Changes

- Git owner 识别材料变化，MCP 操作按各自的结果和恢复指引返回。
- 返工现场提示重新观察时，仍可读取版本匹配的其他上下文。
- Ready 沿用 continue 回执。真实执行、存储、清理和未知结果继续保留原故障身份。

## Capabilities

### Modified Capabilities

- `agent-tool-access`：明确 Git 材料变化在 Context、Evidence、Review、Candidate 和 Capture 工具中的正常结果。
