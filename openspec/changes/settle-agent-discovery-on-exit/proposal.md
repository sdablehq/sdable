# 正常退出结算 Agent 启动探测

## Why

启动后停留在 Projects 页立即退出时，Host 关闭有限探测进程及 ACP 连接，已接纳的模型发现却把关闭拒绝、被 Host 终止或正常关闭产生的 EOF 当作 Provider 故障上报。2026-10-25 13:44:40 +08:00 的同一真实 App 运行记录连续出现 ACP 关闭拒绝、Cursor 与 OpenCode 模型目录失败。

## What Changes

- 资源 owner 用有类型的关闭中断结果说明其自身关闭动作，不再由上层解析错误文本或只根据 App 正在退出判断。
- 模型发现消费该结果，结束当前 Loading 代次并回到 Pending；不制造目录就绪或初始化故障。
- 返回应用后只补充 Pending 的只读目录发现；保留就绪、真实失败、配置资格与业务工作。
- 真实 Provider 错误、超时、reader/回收/保存失败仍传播原身份；退出仍由现有 owner 核实收束。

## Impact

涉及 application-exit、agent-connection；关联 active Changes 为 supervise-host-task-failures、surface-agent-initialization、enforce-host-execution-boundaries。不改持久格式、Agent 权限、Prompt、Turn 或业务恢复规则。本次采用外部工具与手工治理，不声明 Sdable 自托管、Ready、Human Accept、Current 推广或发布。
