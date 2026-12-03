# Root causes and ownership

| 现象 | 最早错误环节 | 修复 owner |
| --- | --- | --- |
| Codex 冷读丢失插入前正文 | 生成过程中原生 turn/steer 抢占，未完成 item 未持久化 | ACP 适配器在原生 PostModelRequest 边界提交 |
| 原生已暂停但实时插入点仍偏早 | RPC 回执与正文更新异步消费，Host 尚未应用所有先前通知 | 复用 ACP 会话 FIFO 加入进程内消费屏障，再写 Core 结果与分段 |
| CC 安全同轮输入回放不可见 | 官方普通历史过滤 hook attachment | ACP 适配器按原生父链补充本产品输入 |
| reasoning 首部冷读少两个换行 | 官方实时转换把首个 summaryPartAdded 也变成分段符，历史只在段间连接 | 原生传输适配按 summaryIndex=0 消除首段协议分隔，不修剪正文 |
| 回放状态、时间、操作缺失 | 桥接丢失真实 item/Turn/输入关联 | 适配器传递身份；Host 验证 Core anchor 后复用原投影 |

# Minimal model

复用 Core 既有 Steering claim；适配器仅保存连接期未决请求，不另建持久队列。模型继续输出期间不投递、不取消。收到安全 Hook 后处理一个 claim；成功沿原请求回执，结束前未消费返回 promptRequired，断连/超时保留 Uncertain。关闭会话清理其未决请求，父进程关闭退出子进程。

Codex：原包不变，以 CODEX_PATH 的透明原生传输适配保留其原生事件身份，仍由官方桥接渲染标准 ACP 内容。PostModelRequest 同步 Hook 调用原包 Steering 并等回执。仅信任本应用生成的精确 Hook，不授予任意项目 Hook 信任。同步 Hook 会把工具派发延至当前模型响应结束，记录为该安全策略的成本。

CC：官方原包及其 SDK 读取器提供历史。Stop 覆盖纯文本，PostToolBatch 覆盖自带工具；过滤子 Agent Hook。适配器调用连接声明并已验证的 `_session/steering` 投递同一次提交的完整有序输入；当轮必需补充经同一次提交的 UserPromptSubmit Hook 交付，用户正文不经 Hook 重复投递。回放沿原生 UUID/parentUuid（压缩边界使用官方读取器语义）定位，补充 attachment 仅作规范化。原生消息 UUID 和 API message ID 分别保留，不虚构 Turn。

所有回放仍在标准 session/load 内完成，不发送 Prompt 或执行模型。Host 只验证身份和投影；失败不发布部分替换快照，不按内容匹配。历史没有这些事实时保留未知，不补造过往丢失正文。

# Existing design reconciliation

此前 unify-agent-history-read-contract C.3 的“不加包装运行时”限定的是等待官方公共分页交付。本次用户明确授权消费者端安全同轮投递，采用随应用交付的适配器；官方制品身份与完整性保持原样，增强能力单独声明。公共分页仍未接通，不借本次实现宣称分页或精确 Turn 读取。

# Evidence and limits

原生验证见 unify-agent-history-read-contract/verification.md；本次生产入口、失败/恢复及 App 证据记入 verification.md。真实 Agent 与 UI 分别记录；此前 CC 使用兼容后端的成功不能证明 Anthropic 模型验证。未知投递结果不能证明 exactly-once。

# Verified timing persistence

实现检查发现 CC SDK result.duration_ms 没有对应的原生可回读记录；只恢复 Core 身份仍会让前后采用不同钟源。补充范围：Core Turn 保存已验证 whole-prompt 用时（可选，无正文），Project SQLite 49→50 通过既有相邻执行器原子迁移。来源 verifier 固定为 v49；未知旧用时为空。实时及回放均从该已验证观察投影，避免把 CC result UUID 冒称原生 Turn。

## 验证范围确认

用户确认本次收口安全同轮投递与正文回放，CC 工具详情差异单独记录。真实 Host 验证保留完整实时/冷读原始 Parts 作为证据；对两种 Provider 使用同一比较范围：逐字正文与 reasoning、item 身份、工具参数及生命周期、用时、输入与切分位置。工具结果的 `result` 与 `tool_data.content` 展示形式不属于本次相等保证，不修改其生产实现。

v19→v20 历史验证阻塞经用户授权修正：在相邻 v20 边界检查原始交互 JSON 逐字不变；升级到当前版本后，明确检查既有 v38 转换移除空 `historicalDecision`、增加未知 `sourceCall`，其余全部交互字段仍相等。保留原始失败证据和失败回滚、提交后重试、业务恢复验证，不修改历史转换实现。

另一个 Catalog 阻塞经用户授权排查：范围读取测试把 `json_extract(b.record_json, ...)` 中的逗号误判为完整 JSON 投影。测量器改为识别已有完整轮次投影，保留原查询次数及历史增长成本断言，并在既有 Rail 实际查询上断言完整 payload 读取仍被计入；空 blocker 摘要按现有合约明确为 null。生产查询和 blocker 行为未修改。
