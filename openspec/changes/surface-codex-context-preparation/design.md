# 设计：Codex 上下文准备提示

实现、受管 Connector 构建及原生可见性验证已完成。全量 Catalog 的既有失败仍保留；本 Change 保持 Proposed，结果与验证范围见 [coverage.md](coverage.md)。

## 信号与协议

Codex app-server 的 completed raw response item 是事实来源。双方协商 sdable.dev/codex-context-observation v1 后，Connector 经 ACP session_info_update._meta 发送真实 Thread、Turn、raw item ID 与已报告 kinds；不发正文、notes 或完整 event。Provider 精确识别 compaction.auto_fallback_prompt，token_budget.reminder 不触发。扩展未协商时维持普通 ACP 行为。

协议使用 [ACP v1 Extensibility](https://agentclientprotocol.com/protocol/v1/extensibility) 的 namespaced capability 与 metadata 机制，具体 key 和事件是 SDable 专用版本化约定：

- Client `clientCapabilities._meta` 和 Agent `agentCapabilities._meta` 双方都声明 `sdable.dev/codex-context-observation: {version:1}`。
- 每次 Host `session/prompt` 的 `_meta` 在同一 key 下携带 `{version:1, requestId:String(ACP request id)}`。
- Connector 只在该请求对应的原生 `turn/start` response 确认后，发送 `{version:1, requestId, threadId, turnId, type:'turn_started'}`；若事件早于 response，只暂存必要元数据，待真实 ID 确认后匹配发送。
- 已完成 raw item 使用 `{version:1, requestId, threadId, turnId, type:'response_item', itemId, kinds}`；原生 Turn 完成使用 `type:'turn_completed'`。所有字段放在 `session_info_update._meta` 的同一扩展 key 下。

同一 ACP prompt 的 Plan 批准可能触发另一个真实原生 Turn；每个未见过的 response-confirmed Turn 可以替换绑定并清除旧 hint。Provider 严格校验 ACP Session、request、Thread 和当前 native Turn；拒绝重复 item、旧请求、旧 Turn 绑定重放及错 Session。原生 Turn 完成关闭该绑定，但不推断整个 ACP prompt 成功。`requestId` 只是 ACP 请求关联，不是合成的原生 Turn 身份。`/review`、`/goal` 等没有经过本次 `turn/start` response 绑定的路径不会凭通知猜测绑定；正式 Part 仍走既有 ACP 路径。

Connector 补丁为独立包名/版本，构建期应用，不修改已安装官方 bundle。随 App 的同身份构建沿用 manifest、入口摘要与安装发布。缓存目录和 Registry 选择保持不变。

## Host 与 UI 生命周期

contextPreparation 是当前 Host Turn 易失快照，与 Core message 和 formal Part 分离。增量 DTO 显式携带值或 null，复用既有 Session/event/revision/generation，不清正文或 Parts、不创建合成消息。活动页面重挂可读取 Host 快照；history 只保留实际重放的消息/Part，不还原 hint。

准备 hint 与 Codex formal compaction 开始共用“正在整理上下文 / Organizing context”。formal Part 同次投影清 hint，以真实 Part ID、状态、正文和诊断展示；raw ID 与 Part ID 不合并。completion-only 不合成提示或开始。Claude 文案仍为“正在压缩上下文 / Compacting context”。

普通工具保留 hint；formal compaction 开始/完成、Turn 终结/取消/失败、断连、prompt 结算、新 Turn 和 Session 替换清除。取消即时清除并关闭观察，其它 prompt 退出路径也清理。新 Turn 必须由真实 turn_started 确认。进程重启不从 history 重建提示。

## 恢复与证据边界

真实 ACP 新建、同进程缓存续问与显式 session/load 第二轮均验证自动压缩 hint 和稳定 formal Part。显式恢复报告 warm_resume_verified、重放 2 条消息、2 个自动压缩；同 ID cold resume completed=true、hintObserved=false。冷恢复无 marker 时不补播且可正常完成。缓存续问不是恢复 Session。用户接受恢复后无 marker 的 Turn 缺少实时 hint。

真实 Tauri 首轮有 raw/Host/DOM 记录，但 First Setup Guide 遮住聊天；原始 selector 还误排除静态正式 Part，因此该回执不作为用户可见 live hint 证明。其后只读重启同一 profile，观察到相同原生 Parts 完成、hint 不补播，并检查了无遮挡截图。

修正隔离测试的 setup 流程后，另一个真实原生 Turn 已完成无遮挡验收：两次 hint 在 viewport 内可见，随后转为同一原生 ID 的正式 Part，Part 从 running 到 complete，Turn 完成时 hint 消失。证据保留 raw、Host 与 DOM 的观测时间；Host 在同一 delta 交接 hint 和正式 Part，这不意味着 DOM 每帧或跨层时延有同步保证。可选 ACP stdout 旁录没有生成，不能虚构该文件；ACP 协商和处理另由真实 stdio 测试与契约测试支撑。

原生截图记录的是新建 Turn；同进程恢复和冷恢复由独立真实 ACP/Host 用例验证，本次没有另外录制恢复后的原生界面，也没有重做真实 Claude、手动压缩、取消或断连的完整原生矩阵。相应控制流由受影响契约与 fixture 覆盖，不能提升为已执行的真实 Provider 场景。现场还出现历史读取与 Agent 可用性警告，作为附带发现保留，不扩展修复。

## 安装与延期项

既有目录仍可能选中官方 Connector；无扩展时普通对话可用而不显示 hint。发行兼容目标、阻止 Registry 覆盖、强制升级归属 0.1.0 后独立 Change；本 Change 不升级已安装 App。

许可收集按 Node 实际依赖查找路径及固定 lockfile 中的包目录/版本读取，复用既有 notices 的解析函数，避免漏掉同名嵌套版本。实际构建收录 17 份依赖包许可；安装时仍复制整个包，不改写官方安装。
