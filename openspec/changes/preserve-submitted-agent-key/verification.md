# 接入与管理验收

起点为 5b16a3fe0253f18571292ffc3ab526599ceb480f 加本机未提交工作。以下文件名均相对本机忽略目录 `.test-results/parity-access/`，不随仓库分发。工作树清单指纹 178fba836bda6d53335ca4e3677ddc88b4db983fb7e9881a59696287d350b890。先由独立范围会话清点，再比对冻结，随后跑原版，实测差距放行见 inventory.md、freeze.md、release.md。F1 的 A1–A7 全部保留。仅核选择到启动和修复，不迁移 ID，不引入多实例、多版本或新的设置界面。

## 复跑与结果

- **登记与冲突**。在两个自定义入口中改名一个并移除另一个，用过期 revision 整表写回应失败。重启 Host，按保留 ID 显式连接。测试子进程断言参数为 `["--acp","  a b  ","","a\nb"]`，环境 MODE 为 `"  a=b  "`，然后协商 ACP。前后均通过，见 before/argv.ok、after/argv.ok 与两份 reopen 日志。原用例 reopened_discuss_override 另验旧缓存不能恢复已移除选择。浏览器 concurrent 用例以受控 Host 保留草稿、锁住覆盖并能读回对方版本。
- **组件与占用**。在本地 Registry 运行 exact_candidate_recheck_and_busy_publish、shared_directory_install、recheck_selected_candidate、initializing_host_reference、controller_allows_one_active_turn 等。完整性变化和忙时旧字节不变，修复后显式重试至 1.12.1。占用、取消和释放分段验证，同期另一 Agent 可用。未在真实厂商环境做破坏性安装。
- **账户与认证**。复用 agent-upgrade-probe 的隔离 Host，在临时副本中仅为钥匙串使用专属随机服务，追加测试调用入口。先保存两个账户的合成值，更换其中一个，提交两端各两空格的非空随机值。保存返回成功时，改前 48 字节实际只读回 44 字节，改后 48 字节逐字节相等。纯空白被拒，改名和移除登记不影响两项凭据，最后分别删除并确认缺失。旧账户和旧密钥的正负结果在新结果后调用真实发布函数，四次均被拒绝。受控结果不代表厂商切号。见 accept.rs、probe.sh、before-save.log、after-save.log。
- **资格和修复**。browser.log 的 6 文件 99 项通过，含 agent-connection-layers、agent-intents、settings-connection-repair、settings-agent-catalog 以及 AgentConnectionsPanel 的 catalog 和 recovery。浏览器使用受控 Host。native.log、boundary.log、source-check.log 的 36 项基线通过，覆盖按序继承、显式阻断、无效来源不启动、配置与实时状态分离。执行入口与环境见 driver-plan.txt。无新增永久测试。
- **来源**。Zed a83ce671 的 external_agents_page.rs:224–247、717–776 和 agent_server_store.rs:119–135，Orca 9cd26919 的 keychain.ts:19–39、190–212、279–337 仅静态对照。按 Sdable 的 connection-preparation、intent-selection 与 verify-agent-launch-selection 保留原语义。历史验证只用于选取复跑场景。

## 候选与审查

审查候选差异 SHA-256 为 b281d388337cfdfb0cf8342fa301c47893099462e548902155c9ae87523eead2。实施者一人，范围和正确性各一个独立会话，均未参与施工。范围会话先独立清点，候选后同一轮双审均通过，无退回。范围意见见 range-cr.md。正确性独审在其沙箱中第一次读专属钥匙串返回 -50，未独立打通系统调用；改用临时 Rust 边界复跑 14 项，恢复旧裁剪行为后反例失败。见 correct-cr.md 和 correct-run/boundary.log。真实钥匙串证据来自施工者。候选后只追加验收记录和任务状态。

基线检查通过后仅对 A5 实测失败放行，先建 Change 再修改 Host。候选测量与构建期间并行审查，真实主线在两份意见通过后启动。候选的 33 项 Rust 回归均通过，另有临时历史核对在测试副本中重开相同 Session ID，确认 local-one 仍指向改名后的项。见 retest.log、history.py、history.log。OpenSpec 严格校验、格式和类型检查通过。准备阶段复用隔离运行时副本和锁定的离线依赖。未执行全仓 full 或发布验证。

## 一次真实 Settings 验收

本机测试标识 `com.sdable.desktop.accesse89b1230`，开发前端 127.0.0.1:17863，WebDriver 端口动态分配，专属空白项目。App SHA-256 为 469debe34e6b3e1d0db184e68ca9693643bea02db90525a512383be0361e9b20。由原仓库 parity06-repair-ui 驱动复制适配，使用真实 App、Settings、Host、两套已装连接器副本及本机已有账户。项目登记、空白 Draft 测试数据由真实 Host 命令准备，配置、修复和发送通过窗口控件完成。未代登录、改动真实凭据或使用真实项目。

1. 初次来源未就绪，设置显示需准备 Node。在隔离运行环境显式选中 Node 24.15.0 后检测两项 CLI，刷新已有账户。先保存默认项，再单独覆盖 Discuss。重启后回读版本仍为 2，两项已获得资格；当时实时连接为 disconnected。两次启动时的程序及制品与设置比对见 paths.jsonl、processes.jsonl、observations.jsonl。
2. 从交付卡片的 Draft 对话发送合成消息，changeNewSession 命中默认 Codex CLI 0.155.0、连接器 2.6.0、gpt-6-luna / low。会话尾号 96c5a8b2，原生绑定 e69ed262。首次查回复时界面已回到项目列表，Host 已收齐。重开原会话看到对应回复，未重发。
3. 从新讨论发送第二条合成消息，changesNewSession 命中 Claude Code 2.1.329、连接器 0.106.0、haiku / default。本机目录显示 deepseek-v4.1-flash[1M] (haiku)，只确认本机目录及会话选择，不推断远端路由。会话尾号 a2c795ea，原生绑定 28824e3c。
4. 在上述讨论留草稿。取消切换仍合格；确认改用未配置的 API Key 后，Discuss 原引用仍在，解析为空，原因为认证不可用，默认项不变。原文仍在，发送禁用。从「打开配置」进入 Discuss 修复，选回账户并刷新，返回后原文逐字相等且可发。修复前后均只有两轮；主动发送一次才出现第三轮，仍为 28824e3c。重开 Draft 保留原绑定。三条合成标记均对应一条用户记录、一条精确回复和界面可见结果。见 check.py、e2e.log。
5. 最终退出首次提示 ACP 会话关闭未确认。只执行界面「重试关闭」，退出码 0，无该实例子进程，前端端口已释放。未扩展调查运行时或界面域。

A1–A7 在上述证据层级下通过。未实测真实厂商账户间切换、合成密钥对厂商发信、线上升级故障或其他厂商收发。未用历史记录替代。本轮产品 Rust 增减各 2 行，永久测试增量 0，真实主线 1 次，审查返工 0 次。
