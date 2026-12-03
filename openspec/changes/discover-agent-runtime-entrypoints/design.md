# 设计

## 根因与责任

`prepare_agent_target → prepare_agent_runtime → resolve_runtime_identity → executable_for → runtime_option_executable` 在最后一步把 `codex-app` 映射成已不存在的路径。批量机器观测也引用旧常量。最小责任边界是 Host Catalog 的运行时发现，早于认证和 ACP 初始化。

## 共同规则与 Provider 差异

发现规则是“已选择的来源 → 当前可执行入口 → 实际身份探测 → ACP 初始化”。入口与路径是当前观测，不是永久身份；观测、认证和连接复用同一解析规则，当前来源失败不借用其他来源。

既有 Codex CLI、Claude、Cursor、OpenCode，以及目录中尚属 configuration-only 的 DeepSeek/Pi，通过登录 shell 解析 Provider 声明的命令；自定义 ACP 使用 Human 明确程序。这些已有生产者和消费者足以共享解析分派，不新增发现注册表、状态机或面向未来的 Schema。DeepSeek/Pi 的入口发现不代表对话支持。

## 成熟方案比较与证据

- Apple `NSWorkspace.urlForApplication(withBundleIdentifier:)` 按登记身份返回默认应用，可容忍应用移动和目录改名；系统决定同身份多份 App 的默认值，SDable 不另猜测。采用这一系统机制定位 `com.openai.codex`。
- 本机 Codex App 26.924.22138 的包清单声明 `layoutVersion: 1`、`entrypoint: bin/codex`；启动脚本与运行中的 App 最终使用同一内部二进制，实测版本 `codex-cli 0.158.0-alpha.2.1`。发现唯一 `codex-package.json` 后遵循其入口，保留启动脚本路径，不固定其父目录名称。
- Apple 标准辅助程序 API 在当前 App 返回空，旧布局临时 fixture 的 `Resources/codex` 也不能通过此 API 查询；它没有解决当前问题，因此不纳入运行路径。
- OpenAI 故障排查文档仍给出旧 App 入口，和本机最新安装不一致。公开文档及 Context7 未提供稳定的 App 内 CLI 发现 API；包声明格式仍是明确保留的外部依赖，不能承诺任意未来版本无需适配。直接使用独立 CLI 是既有可选来源，不应自动覆盖 Human 的 App 选择。

参考：[Apple 应用身份定位](https://developer.apple.com/documentation/appkit/nsworkspace/urlforapplication(withbundleidentifier:))、[Apple 辅助程序定位](https://developer.apple.com/documentation/foundation/bundle/url(forauxiliaryexecutable:))、[OpenAI 故障排查](https://learn.chatgpt.com/docs/reference/troubleshooting)、[Codex App Server](https://learn.chatgpt.com/docs/app-server)。

## App 发现与校验

仅遍历系统定位到的 App 的标准 Resources 树，不跟随目录符号链接；发现包清单的目录就是包边界，不继续遍历其依赖。未发现声明或存在多个声明均返回明确诊断。一个有效声明的缺失文件、未知布局或格式错误，不授权回退到别的入口。

声明入口必须为非空相对路径，不含父目录跳转；包和入口真实路径必须仍位于所选应用与包内。保留声明启动路径，canonicalization 只用于范围验证。现有短命令探测拥有版本与可执行性判断，既有 ACP Host 拥有协议与连接事实。每次新的连接重新发现；已有存活连接沿用既有生命周期，失败后显式重试，配置不被改写。

## 验证边界

离线 fixture 覆盖全部内置来源分派、自定义程序既有边界、应用资源和 CLI 包目录移动、声明入口变化、清单缺失/损坏/歧义、未知布局、缺失/不可执行/越界入口、符号链接与修复后重试。真实安装测试经生产解析和 SessionController 到 ACP 初始化；fixture 不代表 installed SDable 或模型 Turn 已验收。

## 发现失败的正常恢复路径

最早失真发生在连接前运行时核对边界：原先只返回 String，连接入口把它记成通用连接失败，availability 又按任意来源可用决策。扩展既有 Host 可用性观测与下一步动作，不建立新的故障注册表或持久状态。

采用既有连接器缺失/修复与 Preview 可用性投影已经使用的模式：可预期的环境不可用是正常结果，实际操作异常继续使用错误通道。连接核对按调用边界分类，不解析错误文案；不可用结果回写同一观测，并使较早后台观测失效。消费者必须区分 connected 与 runtimeUnavailable，后者不能当作连接成功。实际 Session/Turn 准备仍须在缺少运行时时拒绝执行。

修复指引由 Host 按所选来源投影，前端只本地化文案。App 指引要求确认安装/更新完成并能打开，持续失败时复制诊断排查兼容性；CLI 指引检查登录终端可执行性；自定义程序检查配置路径/权限；失去定义的来源要求重新选择。不承诺重新安装一定能修复未知包布局。重新探测独立于连接器目录更新，仅刷新机器观测，不自动连接或变更配置。

验证覆盖所选 App 缺失而 CLI 存在、仅有来源失败、未知选择、失败后重探测成功、陈旧观测丢弃、普通异常保留，以及浏览器中修复指引、诊断复制、主动切换、重新探测和恢复连接按钮。
