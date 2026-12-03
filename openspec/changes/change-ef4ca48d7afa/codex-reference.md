# Codex 交互生命周期依据

核对日期：2026-11-13。已安装 Codex Desktop 26.1106.51428（build 26605）。这是内部调查和验证记录，不是已推广的 Sdable 产品能力，也不是所有 Provider 的支持声明。

## 分界与交互

| 生产者 / owner | Turn 结束或中断 | Human 操作与结果 |
| --- | --- | --- |
| 原生 request_user_input 待答 RPC | app-server 终止待答请求；UI 收到 resolved 清除可操作入口 | 回答原请求；无新用户 Turn。isBlocking 不能代替是否存在 waiter |
| request_user_input_async 的持久 AgentMessage | 问题保留可答；活跃提醒可结束 | 关闭仅收起，skip 为本地状态；发送经正常用户消息，运行中 steer、空闲开后续 Turn；重载由历史重建 |
| 命令、文件、网络权限与 permissions 请求 | 随原执行失效，不允许迟到补授权 | 接受、拒绝、取消走原决策协议；许可 scope 不等于面板寿命 |
| MCP form / URL elicitation 与 App 审批 | 随原请求失效 | accept / decline / cancel 回原请求；URL accept 不证明外部认证完成 |
| planImplementation | completed 后由客户端创建，不是原待答 RPC | 确认或反馈产生后续输入；dismiss 不执行；新 Turn 清除旧合成提示 |
| 可选自动结算 | 仅适用于具有相应资格/元数据的原生请求 | 具体版本中空回答或 decline；不默认许可。异步问题不能据此统一过期 |

Sdable 映射：立即返回的 sdable_request_user_input / form / URL 对应持久异步生命周期；现有原生 callback 对应原请求等待；Definition / Accept / WorkRound 继续由专用 owner 持有。没有当前生产者的 Codex 专用 onboarding、计划自动执行和 App 认证计时器不新增为 Sdable 泛化模型，也不声称已支持。

## 来源

- OpenAI Codex core：codex-rs/core/src/tools/handlers/request_user_input_async.rs：发出带 questions、delivery=Async 的 AgentMessage 后立即返回 accepted，无等待者。
- 同目录 request_user_input.rs：await 原 Session 请求；是否 blocking 是另一属性。
- codex-rs/app-server/src/bespoke_event_handling.rs：TurnStarted、TurnComplete、TurnAborted 终止 pending server requests；outgoing_message.rs 管理待答与 resolved。
- 本机 app.asar 的 739301.37a39f26d6.js：HAYt 持有面板/草稿，Lezo 从原 Turn 与后续 Turn 消息恢复回答，Avyg 只承认用户消息或 accepted/acknowledged steering。
- 776931.823645b85e.js：异步答案封装 send_user_message_question_reply 后经 sendMessage(send-now)。
- 832348.30e8a216b3.js：关闭、跳过和提交；172660.695d0a9c96.js 的 inProgress 过滤属于提醒，不是可答性。
- 官方源码：[openai/codex](https://github.com/openai/codex)。本机已安装版本与仓库 main 不保证同一版本，结论分别注明。

## 已执行证据

1. 用户指定的“修复聊天流重载渲染”会话：已完成 Turn 的两条异步问题在后续用户 Turn 收到对应 questionItemId 回答，并继续工作；同会话还存在运行中回答的 accepted steering。只记录行为证据，不复制用户对话内容。
2. node /tmp/sdable-codex-reference-probe.mjs：10 项检查通过。执行本机包内原始 HAYt / uHDr / Avyg 函数，替换状态容器、文本适配及无关依赖；覆盖 inProgress、completed、interrupted、failed 的可答和重开，历史回读、accepted / pending / failed steering 与无关答案隔离。
3. 探针是生产模块级验证，不是完整桌面 E2E。完成后真实回答有会话证据；Codex 完整桌面中断、崩溃和计时操作未逐一执行。不能将源码或模块测试写成原生 UI 验收。

## 本地实现验证

新 Host 回归 settled_turn_retains_async_modal_and_accepts_late_response 在旧实现实跑失败，失败断言为持久问题被错误标记 expired，确认触发链路。修复后结果见本 Change 的 coverage / validation 记录。
