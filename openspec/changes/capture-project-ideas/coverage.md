# 首版验证记录

## 手写想法与回到原文

- Core 定向测试 36 项与 Host 定向测试 19 项通过，包含隔离项目副本升级。布局 24 移除来源引文，保留事件、版本、发言人与首条偏移。手写想法无须引用消息。
- 浏览器模拟会话测试覆盖手写和可选方向、精简详情、提前松开与 Esc、拖放关联与归组、原文版本不匹配和跨页定位。没有打开真实开发项目库。

## Point 接续与纠偏

- Core 定向回归 32 项通过，覆盖布局 22 到 23 的升级、旧关联保留、重复提交、循环拒绝、人工修订保护、删除前项和移出方向。
- Host 定向回归 85 项通过，另用隔离的旧版项目测试库跑通 1 项升级重开与逐表比对。覆盖结构化结果、短编号绑定、复核材料、批量纠偏、手动批量调整和旧工具调用。Host 测试链接时仍有 `__eh_frame` 体积警告。
- 前端、ACP 和 MCP 的 10 个测试文件共 83 项通过。浏览器使用模拟会话验证折叠提示、来源、临时搜索、前文、预览打开引文和批量调整。通过类型检查、依赖边界、质量边界及 OpenSpec 严格校验。
- 离线检查之前保存的 14 批 Luna High 输出，共 146 条 Point，67 条延续历史，50 条接续本批。检查了字段、引文、说话者、历史编号与顺序。未重新请求云端模型，不能据此推断生产提示词的语义准确率。未用真实开发库或原生 WebView 测试。

## 接入应用级 Observe 后的定向验证

- 桌面 Host 通过 63 项定向测试，覆盖职责选择、旧配置兼容、模拟 ACP 连接的独立观察与清理、结构化输出和会话重开。另有 1 项需要隔离项目库副本的测试，已单独执行并通过。该组测试未调用真实供应商。
- Core 全套测试通过 1,245 项，按默认配置跳过 1 项大库性能测试。5 项想法测试覆盖切换来源、停用观察、保留已有想法和避免重放历史消息。
- 浏览器与前端状态测试通过 54 项，覆盖第五个节点、继承和自定义、辅助补漏、批量灯泡顺序及同步正文、窗口宽度、悬浮层、草稿、焦点及连续预览。使用模拟消息和连接，未在原生 WebView 复测。
- 测试配置下的桌面前端构建、类型检查、依赖边界、质量边界、OpenSpec 严格验证及补丁格式检查均通过。Host 测试二进制链接时有一项 `__eh_frame` 体积警告。

## 独立观察故障回归

- 使用模拟 ACP 连接，在返回合法结果后延迟 5.7 秒退出。修复前返回 `Observe provider did not close`，修复后成功接收结果并释放连接。常规回归使用关闭标记验证先交付、后清理，缩短延迟。
- 使用真实 Codex ACP 2.6.0 和 Luna High 的合成样例，验证短输入和多条中文想法。分离清理后的一次多条样例在 17.20 秒收到结果，18.70 秒完成关闭。该样例验证连接时序，不代表模型质量基准。
- 两份已完成的观察答复在隔离副本分别回放，通过原文核对与事务提交。没有将原始会话发给模型重试。临时排查用例已移除。

## 结构化响应

- 使用合成输入直连 Codex ACP 2.6.0 与 Claude Code ACP 0.106.0。只在 Schema 声明字段名，两条连接都返回指定字段及正确数值。两者也分别通过中文 Point 提取和已有 Topic 归组样例。
- 临时 Host 用例从 `SessionController::observe_once` 调用真实连接，等待关闭后解码并核对合成 Point 的来源 ID。Claude Code 7.30 秒，Codex Luna 12.07 秒。未发送真实会话，未使用项目库，用例已移除。此耗时包含清理，不能当作提取速度基准。
- 首轮 Codex 返回了符合类型的方向标题，这类关联无法通过 Host 的 ID 检查。要求照抄目标 ID 后，两条连接复测都返回了正确的 `t3`。回归测试覆盖标题误填 ID。
- OpenCode 2.2.5 通过 ACP 提示附带 Schema，真实连接通过数字、提取和归组样例。自定义 ACP 使用模拟进程。以上样例不代表稳定性基准，也不证明连接有原生强约束。
- 59 项桥接测试通过，含 Cursor 模拟 SDK 的 Schema 和结构化结果传递，未调用真实 Cursor 模型。沿用完全访问限制，未开放 Cursor 后台观察。

## 批次编号与 Host 还原

- 在 Codex ACP 2.6.0、Claude Code ACP 0.106.0、OpenCode ACP 2.2.5 各使用两个独立会话，分别请求提取与归组。三条真实连接都选择了消息 1 和对应的连续引文，都将 Point 1、2 归组到已有 Topic 3。样例为虚构的侧栏设计，未发送项目历史。
- Host 回归覆盖同文不同来源、不可引用的背景、修订不匹配、编号越界、裁剪后不可选、标题误填编号、成员去重和新建方向。主路工具仍拒绝解除关联，兼容原有参数。

## 证据边界

- 自动化回归使用模拟 ACP 进程，不能证明实际模型的提取质量。参考 [评测样例](evaluation.md)。
- 浏览器测试使用模拟桌面命令，未完成原生窗口、真实 ACP 主路工具调用、完整云端工作流、Windows、安装包和跨版本回滚的人工验收。浏览器测试不打开用户工作项目。
- 会话记录时间指实际写入时间。想法详情定位到对应版本的原文，在会话中高亮消息。关联工作显示名称，尚无统一跳转。独立观察只建议创建方向或添加成员。历史修订、成员解绑与纠正可由用户控制。
- 项目布局由 21 经 22、23 升到 24。升级时用仍匹配的原消息版本还原首条引文位置。未发布的 22 版中间结构不提供迁移。正式项目首次使用前保留升级前备份。旧版程序不能直接使用升级后的库。

## 回归入口

- Core 使用 `node tooling/build/src/application-build-context.ts --env test run cargo test -p sdable-core --lib -- --test-threads=4`。
- Host 使用 `node tooling/build/src/application-build-context.ts --env test run cargo test -p sdable-desktop --lib -- agent_runtime::custom_agent_tests commands::ideas:: agents::intents:: commands::agent_intents:: session_controller::history::local::tests::ideas principle_key_tests project_data::upgrade session_features agent_runtime::connection_shutdown_tests control_plane::task_supervisor::`。
- 前端使用仓库 Vitest 配置，选择 IdeaLibrary、SessionViews、AgentSettingsContent、agentIntentDraft、useAgentIntents 和 agent-intents.page。
