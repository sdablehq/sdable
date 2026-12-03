# macOS 运行可靠性验收

本任务在独立工作树外部实施和验证，未声称 SDable 自托管、Ready 或 Human Accept。

基线：`b3d74c5f`（最新 init），许可证 `90df24c5` 的独立分支等价提交 `94d4d282`。
分支：`codex/macos-runtime-reliability`。

## 范围与验收

| 能力 | 要验证的真实路径 | 状态 |
| --- | --- | --- |
| Web Preview | 隔离项目启动、连接、操作、Capture、停止、重开、失败提示 | 已分层实测，完整路径仍有未证明项 |
| Tauri Preview | 独立数据目录和原生窗口，启动、操作、空 requirementKeys Capture、停止与恢复 | 待协调原生窗口后执行 |
| 现存 Agent | 安装发现、认证、协商、真实 Turn、工具、停止、恢复逐层记录 | 已分层实测，完整路径仍有未证明项 |
| Web/Tauri Bundle | 下载来源、平台版本、签名与校验、安装升级卸载和失败恢复 | 已分层实测，完整路径仍有未证明项 |
| Settings | 本机权威安装状态、Node 与 Agent 默认值、项目 Service 边界、中英文一致性 | 已分层实测，完整路径仍有未证明项 |

暂停的 Board 全屏项目、其 Change/Attempt/Preview 和 Human Accept 不在本任务执行范围。
App 自更新、聊天呈现和 Session 命名由其他任务负责。

## 证据规则

源码、fixture 和 build 仅证明对应层次。真实浏览器或 Provider 测试不自动证明完整 App UI；
凭据、额度、外部下载不可用明确记为未通过，不缩减首版能力范围。
测试使用任务自有临时目录；不停止既有会话、不替换已安装应用。

## 初始核查

- 独立工作树初始干净，HEAD 与 init 均为 `b3d74c5f`。
- Current `preview-runtime` 已规定 Bundle 原子发布、升级版本比较、签名/摘要验证及局部 Settings 投影。
- 存在真实 MCP 浏览器测试 `scripts/check-preview-browser.mjs` 和原生 Provider 测试
  `scripts/verify-tauri-preview-provider.mjs`；它们的成功不能代替完整安装包验收。
- 此工作树尚无 node_modules、.runtime、target；需要先准备隔离构建材料。

## 已执行（2026-09-09，第一批）

### 实际运行

- `scripts/check-preview-browser.mjs`：两个真实 MCP Chromium、同源 storage 隔离、点击、PNG 图像字节、路径逃逸和 symlink 拒绝、单实例停止及干净重开通过。
- `scripts/check-preview-integration.mjs`：现有打包 integration 二进制的只读规划、apply/verify、重复 ready、协议不兼容和冲突拒绝通过；这是接入协议验证，不是原生应用运行。
- `signed_release_bundles_install_reopen_and_uninstall`：两个现有官方项目签名的 1.1.11 darwin/aarch64 归档，在临时 Registry 安装、重新读取、拒绝重新安装/等版本升级、卸载通过。来源为主工作区 `.runtime/preview-dist/catalog-v1.json`；没有进行公网发布。
- Web 归档 SHA256：`5d75a957a70d866b41d409b53eba512a7d66ab1e568ae8514c85b13e269b1835`。
- Tauri 归档 SHA256：`a855c4865849fbd32234e7a0975f4b2c570935f6a5cab66c448def30199e8715`。
- Tauri Provider 真启动/显示/停止通过：instance `runtime-reliability-native`，runtime root `/tmp/sdable-runtime-reliability-preview`，WebDriver 19387，frontend 19388，App identifier `com.sdable.desktop.preview.pe4816011036943ef`。未占用暂停项目。
- 独立 debug `.app` 位于本工作树 `target/debug/bundle/macos/SDable Runtime Reliability.app`，identifier `com.sdable.runtime-reliability`，数据目录 `~/Library/Application Support/com.sdable.runtime-reliability`。
- 通过 CUA 正常原生入口完成：空 Projects → 原生目录选择 `/private/tmp/sdable-reliability-project` → 确认接管 → Node 检测 → Codex App Runtime 测试 → 正常下载 ACP 1.6.0 → 重新测试 → 连接 → 保存 Host Process Web Service `node server.mjs` → 进入项目。
- 首次 Node 检测选中 `/opt/homebrew/bin/node` v26.0.0，同时展示 v24.15.0 与不支持的 v16.13.1。这里的正常 UI 路径不等同于 CLI 测试进程使用的 Node v24.15.0。
- Settings 两个 Bundle 均显示待安装 v1.1.11；点击 Web 安装实际显示 `Preview Bundle catalog URL is not configured`，按钮恢复。此时 App 未注入发行 catalog，不能记安装通过。
- 原生 App 已 Cmd+Q，进程检查确认退出；Provider 已 stop。已将桌面交还执行体验任务，无后台 UI 自动点击循环。

### Agent 实测分层

| Agent | 实际来源/版本 | 普通真实 Turn | 准备期立即 Stop | 工具执行中 Stop / Host 重启续接 |
| --- | --- | --- | --- | --- |
| Codex | Codex.app CLI 0.153.4 + 官方 ACP 1.6.0 | 通过，含动态 echo 工具 | 修复前仍生成完整回答；修复后请求取消确认，但首 Turn 未落盘，重启 load 报 no rollout found | 通过；真实 checkpoint 工具，turn/interrupt 成功，上游 turn/completed=interrupted，重启加载原会话后新 Turn 完成 |
| Claude | 本机 Claude Code 2.1.227 + ACP 0.70.0 | 通过 | 原取消及重启续接通过 | 通过真实 checkpoint 工具、取消确认、Host重启同Session续接 |
| Cursor | 本机 agent 2026.09.02-c22c1a3 | 通过 | 取消确认，首 Turn 重启 session/load 报不存在 | 通过；真实 checkpoint 工具获窄范围测试授权、执行后取消、Host 重启同 Session 续接（54.21s） |
| OpenCode | 本机 1.18.16，目录模型 opencode/big-pickle | 通过 | 不支持 $/cancel_request，session/cancel 也未取消准备期；未通过 | 通过实际 checkpoint 工具、取消确认和重启续接；仍记录可选通知不支持的诊断 |
| DeepSeek | login shell 未发现 dsh | 未提供会话能力 | 不适用 | 实际 probe=Missing、authenticated=false、chat_capable=false，不能记可用 |
| Pi | 本机 0.84.3 | 当前仅配置能力 | 不适用 | probe=Detected、authenticated=true、chat_capable=false；现有官方接入不能强制 SDable writable 边界，未启用 Chat |

Codex 上游运行中终态证据在 `/tmp/sdable-reliability-codex-active-logs/app-server.log`：
`Prompt request cancelled` → `turnInterrupt succeeded` → 对应 `turn/completed` 的 `status=interrupted` → 重启后 load 包含既有 completed/interrupted Turn → 后续 Turn completed。
这里的上游事实来自实际日志，不能由通用 `-32800` 自动推断。

Cursor 首次工具阶段失败来自测试入口未提供 permission handler，指定工具被拒绝，未实际执行；补入仅允许 `sdable_lifecycle_checkpoint` 的测试授权后通过。此测试没有改变产品权限策略。上表覆盖当前完整 catalog 的六个条目；四个会话型通过不代表 DeepSeek/Pi 已完成聊天实验。

官方 Codex connector 准备期门控实验的前两版证据均有限：原版仅观察释放后的 500ms；`0d22abd1` 等待外层 `Prompt completed`，但取消可赢得 `Promise.race`，该日志不证明内层 `sendPrompt` 的 `refreshSkills` 已结束。此前将其描述为同步成立的结论撤回。

本轮改为在临时复制的官方 ACP 1.6.0 connector 中，为内层 `sendPrompt` 原方法体添加仅记录日志的 `try/finally`，不改取消条件、返回值或调用。测试仍使用真实 Codex app-server，暂缓第三个 `skills/list` 响应；确认收到请求取消后释放，等待该内层 finally 再检查无 `turn/start`。这是明确带观测插桩的实验，不能标为未经修改的发行 connector 黑盒证明；原始文件不被修改，源码锚点不匹配则测试失败。增强版实测通过（1.47s，Codex CLI 0.153.4）。首 Turn 未持久化的恢复仍未解决。

### 验证入口

- 普通真实 Turn：既有 `agent_runtime::live_tests` 中各 Provider 的 ignored test，指定对应 `SDABLE_*_EXECUTABLE` / `SDABLE_*_ACP_CONNECTOR`。
- 生命周期：`real_provider_cancel_then_continue_after_host_restart`，指定 `SDABLE_TEST_AGENT`；默认先建立持久会话，然后在实际 MCP checkpoint 调用时 Stop 并重启续接。`SDABLE_TEST_STOP_PHASE=preparing` 单独复现首 Turn 前置取消与未落盘恢复，不自动当作默认阶段通过。
- 配置型 Agent（DeepSeek/Pi）：`chat_adapter` 对这两个 id 返回 `None`，它们不进入连接与 Turn 路径；原来的 `inspect_configuration_only_agents` 探测入口已随配置测试一并删除，本条目不再有验证入口。
- 真归档：`SDABLE_TEST_BUNDLE_CATALOG=<catalog URL>` 后执行 `signed_release_bundles_install_reopen_and_uninstall --ignored --nocapture`。安装根使用 tempfile，不写用户 Bundle store。

### 尚未证明

- 正式 HTTPS catalog/归档下载、Developer ID 签名与公证分发：由发布交付任务准备，当前本地 file catalog 不能代替。
- Bundle 真归档升级、安装/卸载中途失败恢复，及重新注入 catalog 后的原生 Settings 安装。
- App 原生 Capture 空 requirementKeys 路径、所保存 Web Service 的真实启动/停止/恢复。
- Codex/Cursor 首 Turn 取消后无已持久 Provider 会话的恢复；OpenCode 准备期取消。


## 第二原生时段：Bundle 安装与待确认 Definition

两个 Bundle 经独立 App 正常 Settings 入口安装，均显示已安装 v1.1.11 可用；仅进程环境注入上述本地 file catalog，未验证公网分发。创建测试 Change `change:ee78a0a88ff9` 后，首次 Definition 指引因源检出未跟踪的接管生成 `openspec/config.yaml` 被拒绝；临时测试源仓库以独立提交 `1becc5d` 记录该配置后，重试成功。真实 Codex 完成单 Requirement review，UI停在同意/自定义，未点击确认。精确内容与身份见 [待确认 review](macos-runtime-test-definition-review.md) 和同名 JSON。

Core仍为Draft rev0、无Attempt、无已写入Definition；Service/Capture及跨Session实际重走仍待此具体review的Human确认和后续正常执行。App已Cmd+Q退出，ps确认无进程，无点击循环；原生窗口正式交给更新任务。


最终待确认对象现为 [final review](macos-runtime-test-definition-final.md)，由原Session新Turn重呈；旧review的Agent空keys方法已经撤回，改为Agent当前Requirement+rationale与普通原生UI独立未关联截图。新JSON哈希及消息身份见final封套，未获得Human确认、无Attempt。第三原生时段结束已正常退出并正式交窗。
