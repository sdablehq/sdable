# 六个 Agent 上下文的验收记录

以本地 dev 的 `af9413284` 和本轮工作树为准。桌面验收使用 macOS、独立的 Tauri 应用标识、测试 Git 项目、实际 WebView 和本机已有 Agent 登录。所有发给模型的内容均为合成测试输入。通过 WebDriver 操作界面，再对照项目 SQLite 的 sessions、turns、session_message_queues 和 session_history。真实对话只证明本机所选入口与上游回复，无法据此推断计费次数。

## 各域的独立审查

每个上下文分别由独立审查者检查实现与范围。复测由主线程和实现者完成。六个 change 共享一套运行时与验收证据。

| 上下文与变更 | 实现审查和修复 | 分工审查 |
| --- | --- | --- |
| [接入与管理](../../../openspec/changes/verify-agent-launch-selection/) | 移除自定义入口后旧用途可原样保存。禁止跨用途复制、重验或提权。OpenCode 由提供方管理凭据。 | 保留 Rust 目录、钥匙串和现有设置控件。设置不推断登录或新增启动权限。 |
| [协议与适配](../../../openspec/changes/verify-agent-driver-contract/) | 重连时按本次能力及版本判定，恢复会话不继承旧选项。核对原生身份、接收和关闭回执。 | [独立 SDK 试验](../../../openspec/changes/verify-agent-driver-contract/sdk-evidence.md)阻断切换。主工程未加入候选依赖。 |
| [运行时](../../../openspec/changes/bind-agent-session-driver/) | 获取到释放按同一实例核对。修复并发借用、迟到初始化、打开失败残留工具通道和关闭失败后丢失归属。 | [统一入口](../../../apps/desktop/host/src/agent_runtime/supervisor/driver.rs)取代了历史模式、整页读取、分段读取、发送分别查 SDK 再查 ACP 的判断。追加和释放只认原持有者。无第二套进程管理器。 |
| [交互与执行](../../../openspec/changes/reconcile-agent-dispatch-evidence/) | 停止按实际写出点结算。首条请求以项目和轮次交接，正式会话仍按原有父子范围取消。补齐跨轮事件、追加、工具前后正文与迟到回执。 | 继续由 Core 持有唯一队列。现有 Cursor 桥只传递调用事实，Rust 判断交付和历史位置。 |
| [双向协作](../../../openspec/changes/isolate-agent-callback-ownership/) | 取消未决审批、同号隔离、断连清理及相同版本不同来源通知去重。 | 保留原审批授权、工具效果和委托边界。Observer 下一自然轮交付，Workspace 可在工具结束时通知。 |
| [数据与运维](../../../openspec/changes/preserve-agent-history-diagnostics/) | 修复空历史缺口、已有本地正文时的补齐游标、跨行脱敏与停止后错误历史提示。 | 复用本地历史。原生位置为可选字段，缺省兼容旧记录。禁止用历史推断新的派发或授权。 |

## Settings 真实路径

1. 刷新运行环境，看到打包的 Node.js 26.0.0、npm 和 OpenSpec 2.1.1。Codex 使用本机 CLI 0.155.0 和受管组件 2.6.0，Claude Code 使用本机 CLI 2.1.329 和组件 0.106.0，OpenCode 使用本机 CLI 2.2.5。未切换到同时检测出的 Codex App。以下对话权限均为请求批准。
2. 保存默认 Codex，Discuss 选用默认。重启后发送 CW63A，收到 `SDABLE_CW63A`。单独把 Discuss 改为 Claude，原对话要求在上次回复后加后缀，收到 `SDABLE_CW63A_R2`。等待 Codex 回复 SD62T 时停止，轮次记录为 interrupted 且有原生轮次。重启后继续，得到 `SDABLE_RC93L`，这四轮的上游会话尾号均为 787524，模型为 gpt-6-luna、low。
3. Claude 首条 ST61P 立即停止曾报 30122，随后仍收到回复。修复后首次重试 TS11K 已阻止发送，但仍显示错误的历史缺失和准备提示。再次修正，重启后仅显示已暂停。第二次新对话 TS92G 在准备时停止，未产生轮次或上游会话。只发新消息 CL85W，得到 `SDABLE_CL85W`，旧输入仍暂停。实际选择为 haiku、default，界面显示 deepseek-v4.1-flash[1M]。不据别名推断底层服务商。
4. 在该会话留下未发送的 DR97H。Settings 切换到未配置的 API Key 并确认断开，Discuss 显示当前无法启动，Chat 仍指向 Claude 并禁用发送。点击打开配置，取消编辑、选回原账户、连接，回到会话时草稿仍在。点击一次，新增一轮并收到 `SDABLE_DR97H`。未填写或删除用户密钥。系统钥匙串另以合成值做写入、读回和清理。
5. OpenCode 刷新得到 164 个模型，选 opencode-go/subq-savant-1.5、low，收到 `SDABLE_OP31B`。设置中凭据标明由 OpenCode 管理。Cursor 检出当前测试应用内 SDK 1.5.6，刷新显示未登录、需要认证。只验到阻断，不代用户登录，未验证真实 Cursor 对话。
6. 最后退出时一次出现 90806，原 ACP 会话的关闭尚未确认。应用留住原持有者，点击重试关闭后正常结束，退出码 0，未强制退出。测试 WebView 还记录过一次 React 在 ProjectEntry 渲染时更新 App 的开发警告，尚未定位，未观察到它阻断本次流程。

## 模块证据索引

对应六页的验收表。除上面的真实操作及下文注明的额外实测，其余故障和竞争条件均由测试驱动、子进程或夹具制造。测试名可在仓库或本轮日志中定位。

| 模块 | 触发与核对 | 结果 |
| --- | --- | --- |
| 01–04 | [管理域逐项记录](../../../openspec/changes/verify-agent-launch-selection/tasks.md)覆盖移除引用、受管制品修复重试、账户回读、参数顺序、环境和保存冲突。默认和 Discuss 分别走上面的步骤 2–4 | 通过 |
| 05 | [同组协议回放](../../../openspec/changes/verify-agent-driver-contract/sdk-evidence.md)、`agent-transport` 两组测试、`acp_host::turn_supplement_tests` 和 `acp_host::timeout_tests` 核对双向同号、版本、断连、字符串 ID、超时和迟到 | 当前客户端通过，SDK 未达到切换条件 |
| 06–07 | `sdk_contract::tests`、`acp_turn_session::model_switch_tests`、`acp_session_config::tests`、`connection_capabilities::tests` 核对原持有者、无能力、配置被拒及重连后失效。Cursor 用受控进程 | 通过 |
| 08 | `acp_turn_session::acquisition_tests`、`acp_process::ownership_tests`、`acp_host::idle_tests` 核对并发借用、失败补偿、释放、旧退出和超时后重试 | 通过。真实退出一次需重试 |
| 09–10 | `session_message_queue::bound_workspace`、`agent_provider_route`、`protocol_tests::permission_modes`、`exact_rework_handoff` 核对工作目录、权限、原写入者与原生绑定。真实 Codex 跨重启续聊见步骤 2 | 通过 |
| 11 | `host_admission_rejects_images_without_a_current_connection_declaration`、`cursor_sdk::bridge_tests::ordered_image_input`、`turn_supplement_tests` 核对缺少能力时阻断、图片位置与材料隔离 | 可控回归通过。真实图片单列 |
| 12 | `agent_turn_registration_tests::stop_before_worker_write`、`session_controller::first_message::tests`、`steering::delivery_tests`、`cursor_sdk::receipts::tests` 核对零写出、断连、迟到、换轮及重启。已送达但无原生位置时保留接收事实和已观察的正文边界，不伪造原生位置 | 通过 |
| 13 | `agent_turn_execution`、`agent_turn_settlement`、`input_replay` 和 Cursor 进程回归核对工具前后正文、所属轮次、用量和回放。旧连接回执仅供原请求核查 | 通过 |
| 14 | `acp_transport::readers::tests`、`durable_interaction_tests` 核对同内容请求、不同连接的同号请求、取消与重复应答。真实 Codex 通过 MCP 收到目录、受控表单接受和 URL 拒绝 | 通过 |
| 15 | `acp_mcp_bridge::concurrency_tests` 的隔离文件写入覆盖拒绝零次、允许一次、丢回复后凭原身份读取、重连不重复。并发查询与取消按连接隔离 | 通过。未让真实模型对生产数据做写入授权 |
| 16 | `notifications::`、`session_workspace::`、`delegation_controller_tests` 与 ACP Sidecar 复测轮首、工具结束、迟到查询和父子结算 | 通过 |
| 17–18 | [历史与诊断逐项记录](../../../openspec/changes/preserve-agent-history-diagnostics/tasks.md)核对重启读取、重复图片、暂停、缺口、脱敏和连接修复 | 见下文 |

## 离线和真实图片

- `offline_project_copy_reopens_and_recovers_overlapping_windows_without_a_driver` 在测试项目旧数据库的临时副本中读取两页四条消息，删掉其中一条，确认状态为 Partial。用两页重叠的原始记录补齐，重开后核对 Loaded、顺序、正文和轮次数。重复两轮。补页由夹具提供，不向线上会话重发输入。
- `offline_read_is_stable_after_completion_and_a_new_turn_before_paging` 另验两次同图引用和偏移。测试在每个控制器所属的 ACP 进程注册表统计成功启动的子进程，打开、翻页、补齐及重开均为零。`acp_process::registry::tests` 用实际子进程核对正对照为一。计数限于该路径，不包含应用级后台预热。
- [真实图片用例](../../../quality/cases/rust/desktop/agent_runtime/input_images_live_tests.rs)用红色色块，Codex 返回 red。原测试强制请求旧私有分页，原包返回 Unsupported。现按握手选择读取方式。旧分页仍要求验证本地事件 ID。2.6.0 走标准 session/load，重启后只核对一次原文、原图字节及无多余图片标记，并要求没有身份声明时不冒认本地事件。原包实测通过，旧分页分支本轮未连旧包。测试中两次出现技能描述被缩短的上游提示与 red 连在一起，严格单词断言失败。原样重试通过，没有放宽答案断言。该提示仍可能影响严格输出场景。

## 回归范围

主机测试使用 desktop-automation 和测试环境。按本轮改动筛选通过 950 项，跳过 13 个需另备环境的用例。Core 的历史、队列、轮次与 Workspace 相关测试通过 47 项。进程退出与错误脱敏另跑 4 项。需要实际输入的副本、钥匙串、Codex 图片、真实 MCP 和交互测试独立执行。前端类型检查通过，Settings 与连接 89 项、队列和停止 124 项、历史翻页 88 项、Cursor 进程 15 项、ACP Sidecar 56 项通过。各批次可能重叠，不相加作为全仓覆盖率。

本机临时证据位于 `.test-results/agent-six/`。可核对 host7、core7、close10、mcp2、image10、types7、build10 和 app4 的日志。原始日志和本机数据不随文档发布。六个变更均以 OpenSpec 严格模式检查。以上不等同于全仓回归、所有 Agent 的线上验证或发布批准。
