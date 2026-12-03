# 展示 Agent 运行期初始化并支持 Settings 恢复

## Why

Project 工作区可见后 Host 在后台发现已验证 Agent 的模型目录，页面却可能因没有 resolved intent 将 Composer 显示为「没有可用 Agent」。目录超时又被归为进程结果接收或回收失败，使等待、初始化失败与未配置混淆。模型发现的 6 秒期限也与认证短探测混用。需要在现有运行期发现责任边界完成可见的等待、明确失败和显式恢复。

## What Changes

- 扩展现有运行期模型发现：首个工作区可见后按 Agent 投影初始化中、就绪或初始化失败，未配置由已有配置事实独立判断。
- 完整一轮 Provider 模型发现执行允许最多 30 秒，各协议步骤共享绝对 deadline；真实认证等本地协议操作保持各自期限；不恢复程序版本预检，不把 30 秒解释为整个 App 初始化期限。
- Composer 显示初始化中和初始化失败，保留草稿及历史，失败后提供对应 Agent 的 Settings 入口。
- Settings 展示原始诊断；重新初始化复用 Host 发现能力、同 Agent 在途去重及配置变更的旧结果淘汰；一个 Agent 失败不阻塞其他就绪 Agent。
- 超时保留所属探测阶段和结构化错误身份；本轮结算前已观测的真实清理失败仅附加为处理失败，不能覆盖超时。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `agent-connection`：扩展「模型目录由 Host 在应用运行期发现」。
- `agent-input-presentation`：统一 Composer 投影初始化状态及 Settings 恢复入口。
- `error-reporting`：扩展既有错误传播，区分探测超时与结果接收、回收失败。

## Impact

Host Agent 运行期目录、探测执行与错误投影；Renderer Agent 选择、ProjectEntry 准入和统一 Composer；Scenario coverage 与邻近测试。复用配置、连接与目录事实，不新增持久化初始化状态、不将目录就绪当作连接就绪、不改变 Session Agent 绑定。相关 active Changes `discover-agent-runtime-entrypoints`、`supervise-host-task-failures`、`unify-managed-process-execution` 继续拥有其入口发现、异常监督和进程托管范围。

本次通过外部开发工具及手工协调执行，未声称 SDable 已自托管此流程。代码 commit 不代表 Ready、Human Accept、Current 推广、合并或发布。

## 2026-10-26 Current 语义收口

本 Change 的环境预检、最低版本准入和失败资格陈述已按 [agent-connection Current](../../specs/agent-connection/spec.md) 精确收口：配置输入直接尝试，必要入口显式发现，当次诊断报告而非执行资格。真实 ACP、认证和模型期限，以及本 Change 其余未完成事项与原证据保持原边界；本 Change 未归档。Connector 的 6 小时远端候选更新属于原维护业务，未撤销。
