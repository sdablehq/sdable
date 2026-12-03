# 按来源发现 Agent 运行时入口

## Why

Codex App 更新后调整 CLI 打包布局，Host 的旧固定路径让有效的 `codex-app` 选择在连接前报 30106。只替换成新的固定路径或固定包目录，会在下次目录调整时重复失效。机器观测、认证和连接需要同一来源规则，并重新读取当前安装事实。

## What Changes

- 收敛全部内置 Agent 的批量观测与独立连接解析分派，保留 CLI 登录 shell 和自定义 ACP 明确程序的来源边界。
- Codex App 按 macOS 应用身份定位；在当前应用资源内发现唯一的包清单并读取其相对入口，不固定 App 安装路径或 CLI 包目录。
- 校验包布局、入口范围和实际文件；失败保留具体诊断及用户选择，重试重新发现，不静默切换运行时。
- 用应用移动、包目录移动、入口移动、歧义与修复 fixture 验证耐受目录变化的范围，并验证本机真实 ACP 初始化。

- 连接前发现失败归入正常的运行时不可用结果，按所选来源提供修复指引、诊断复制和重新探测；其他可用来源需 Human 主动选择。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `agent-connection`：按来源进行统一运行时发现，以及 Codex App 声明入口的失败和恢复。

## Impact

Host Agent Catalog、机器观测、连接前身份核对与测试目录。未新增配置字段、认证渠道或连接协议；无需新发现服务或持久状态。旧版无包声明的 App 不因本次改动获得兼容承诺；不会自动选择独立 CLI。Current 推广和 Human Accept 不由工程提交推断。本次通过外部开发工具完成，未声称由 SDable 自托管。

## 2026-10-26 Current 语义收口

本 Change 的环境预检、最低版本准入和失败资格陈述已按 [agent-connection Current](../../specs/agent-connection/spec.md) 精确收口：配置输入直接尝试，必要入口显式发现，当次诊断报告而非执行资格。真实 ACP、认证和模型期限，以及本 Change 其余未完成事项与原证据保持原边界；本 Change 未归档。Connector 的 6 小时远端候选更新属于原维护业务，未撤销。
