# Agent 设置到真实会话的验收

基线为本地 dev 的 `f75cf7571`，包含通知、Session Workspace 和本工作树中的 Agent 变更。使用同一套 Rust Host 和桌面 WebView，单独的应用标识、空白 Git 项目及本地已安装的连接组件。使用已有的 Agent 登录环境。测试消息只要求返回合成字符串，不请求工具调用或文件改动。未接触正常项目的会话。

## 从设置到发送

| 操作 | 实测结果 |
| --- | --- |
| 在运行环境刷新 Node，在 Agent 连接核对程序、组件、账户与模型 | Codex CLI 0.155.0 与 Claude Code CLI 2.1.329 均已连接。Cursor SDK 1.5.6 可检测，刷新后显示未登录，未替用户登录。 |
| 默认档选择 Codex、GPT-6-Luna、low、标准，保存并重启 | Settings 回读一致。原生新会话继承 default，Host 记录 `gpt-6-luna`，收到 `SDABLE_C9X72`。进程树中的 Codex 路径与设置一致。 |
| 只把 Discuss 改为 Claude Code 的 haiku、default、标准，保存并重启 | 新会话记录 `claude / haiku`，收到 `SDABLE_K7D28`。该 CLI 在本机将 haiku 展示为 `deepseek-v4.1-flash[1M]`。这是本机路由下的 Claude Code 验证，未独立验证云端模型身份。 |
| 重新打开原 Codex 会话，要求复述上一轮答案再追加后缀 | 同一 Sdable 会话和上游会话收到 `SDABLE_C9X72_R2`，未跟随 Discuss 改绑。 |
| 临时把 Claude Code 切到未配置的 API Key | Discuss 报需要认证，未顺延到 Codex。检查连接定位到 Claude Code，恢复账户并刷新认证后，先等待模型目录，再恢复 haiku。返回用途设置时焦点位于 Discuss。 |
| 点击停止 | 首次在准备阶段复现 `invalid agent session transition`。修复后 Claude Code 准备中停止和 Codex 等待响应时停止均显示已中断，Host 均记录 `interrupted`。保留修复前的失败记录作为复现证据。 |
| 停止后冷启动并主动发送新消息 | 原两轮仍为 `interrupted`，准备中停止无上游轮次，等待响应时停止保留 Codex 的上游轮次。Codex 原会话收到新标记 `SDABLE_N3T82`，Claude Code 在凭据修复后收到 `SDABLE_V4A83`。 |
| 在 Settings 重新检查 OpenCode，回到会话选择它 | OpenCode v2.2.5 连接成功，发现 164 个模型。以 `opencode-go/subq-savant-1.5` 收到 `SDABLE_O5Q24`。 |

共 9 次手动提交，5 个独立会话，队列和 Host 各有 9 个不同的 Turn ID。6 次完成，2 次按要求中断，1 次为修复前发现的准备阶段停止错误。重启后未出现额外轮次。

托管执行权限跟随被选中的执行档。普通聊天的权限由输入框独立选择，此次人工发送均用请求批准。钥匙串回归通过独立随机服务名写入、回读和删除合成值，未修改真实密钥。

## 独立审查与自动化

- 正确性复审覆盖选择切换、凭据观察、旧结果回流、会话与托管权限。原 Worker 恢复必须核对该轮的输入归属和原始权限，普通 Composer 消息不能提供恢复权限。
- 边界复审覆盖基础层与业务层分工、预览与启动的一致性、显式失败和默认顺延。保留现有 Rust 连接隔离和 Core 的派发结算。未引入新的 TypeScript 运行时模块。
- 编号复用、旧读取器退出、写出后断线、未确认状态与显式重试计数使用可控传输回放。厂商会话验收核对本地 Turn 和队列，无法据此推断上游计费次数。
- 通知回归包含字符串请求编号路由、取消、超时、迟到结果隔离和 Session Workspace，保留现有 ACP bridge 行为。

## 检查结果

- Rust Host 定向回归 220 项通过。另单跑系统钥匙串 1 项通过，`agent-transport` 7 项通过。
- Settings、会话与 ACP 的 25 个测试文件共 258 项通过。并行期间发现两个诊断复制用例争用系统剪贴板，改为各用例核对自身写入后，按原并行度通过。
- 五个变更均通过严格规格校验。类型、依赖边界、质量边界和差异空白检查通过。本次改动没有新增超限文件。仓库其他区域仍有既存超限文件。
