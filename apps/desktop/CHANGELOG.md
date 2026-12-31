# App changelog · 应用更新日志

## [0.3.0](https://github.com/sdablehq/sdable/compare/v0.2.6...v0.3.0) (2026-12-31)

### English

Adds session-centered workspaces, unified Agent connections, local diagnostics and monitoring, plus session and form fixes.

#### New Features

- Honor built-in CLI launch settings, manage account profiles, and unify Rust connection handling, Settings and session recovery. ([c7be14f](https://github.com/sdablehq/sdable/commit/c7be14f73d1cddf1b71d01c8017dd3d23fea0b23)) ([af94132](https://github.com/sdablehq/sdable/commit/af94132843bec9e3876593a04145065b78216a7a))
- Integrate session workspaces, Agent connections, local diagnostics, local traces, workload monitoring and incident reports for 0.3.0. ([d635298](https://github.com/sdablehq/sdable/commit/d635298eca395382226e1fa4effa562f9352237e)) ([0822bf6](https://github.com/sdablehq/sdable/commit/0822bf650e1cc699d7127b8ab979032b255cde71))
- Organize the workspace around sessions and unify concept icons. ([6986e11](https://github.com/sdablehq/sdable/commit/6986e11ee7194016e2d485fbb533ad602850885e))
- Notify Agent of workspace advances and pending Observer reviews. ([f75cf75](https://github.com/sdablehq/sdable/commit/f75cf757176cd3b806a1458c33501007ed39af14))

#### Bug Fixes

- Guard session writers after host loss, settle session resources and keep release ownership across retries. ([eeb944b](https://github.com/sdablehq/sdable/commit/eeb944b826ca246a44fd1ff0a9743c076ecc27bd)) ([d6eeed9](https://github.com/sdablehq/sdable/commit/d6eeed9451c4f4792272443fd955b58cdfe29023))
- Honor legacy ACP model selection and grouped reasoning options. ([33ecadd](https://github.com/sdablehq/sdable/commit/33ecadd4b5a84bfa64a84f6a8ca82891408371f8))
- Keep queued inputs bound to their execution settings and receipts, persist prompt delivery evidence and attribute live usage to the right turn. ([17aef6b](https://github.com/sdablehq/sdable/commit/17aef6b7e547c7c902cbfa7271db1a777f4da38b)) ([cc7d96a](https://github.com/sdablehq/sdable/commit/cc7d96a6b1776035c07d5b304f2267d75ca1b097))
- Preserve submitted Claude credentials during storage. ([b988b2b](https://github.com/sdablehq/sdable/commit/b988b2b94ebca23dad934ba8ede59879ccfbc537))
- Redact sensitive fields in Agent diagnostics. ([8522158](https://github.com/sdablehq/sdable/commit/85221582790c4d72a1f72b2f586cda8b51dde1cf))
- Report supported version for incomplete ACP initialization. ([2bb708d](https://github.com/sdablehq/sdable/commit/2bb708d3f775376303da48ec133de346ff26e009))
- Retain local pagination across native history backfill. ([31c73c6](https://github.com/sdablehq/sdable/commit/31c73c6794b323b2de8ec2a280a2bdd4c4a136f0))
- Retire stale tool waits and avoid reentrant elicitation cleanup. ([264721f](https://github.com/sdablehq/sdable/commit/264721f937c7b4bd5a5ec8c52fc8a62a7fc5e0a0))
- Support native form selections and initial values. ([ce7dd6d](https://github.com/sdablehq/sdable/commit/ce7dd6d68207cd0863e44052cbea51d4564199cb))
- Attach the application task owner to bundle delivery. ([959b7a9](https://github.com/sdablehq/sdable/commit/959b7a988a57efc2c4284730a63a23e2419e920a))

### 简体中文

新增以会话为中心的工作区、统一的 Agent 连接、本地诊断与监控，以及会话和表单修复。

#### 新功能

- 遵循内置 CLI 启动设置、管理账户配置文件，并统一 Rust 连接处理、Settings 和会话恢复。 ([c7be14f](https://github.com/sdablehq/sdable/commit/c7be14f73d1cddf1b71d01c8017dd3d23fea0b23)) ([af94132](https://github.com/sdablehq/sdable/commit/af94132843bec9e3876593a04145065b78216a7a))
- 为 0.3.0 集成会话工作区、Agent 连接、本地诊断、本地追踪、工作负载监控和事件报告。 ([d635298](https://github.com/sdablehq/sdable/commit/d635298eca395382226e1fa4effa562f9352237e)) ([0822bf6](https://github.com/sdablehq/sdable/commit/0822bf650e1cc699d7127b8ab979032b255cde71))
- 以会话组织工作区并统一概念图标。 ([6986e11](https://github.com/sdablehq/sdable/commit/6986e11ee7194016e2d485fbb533ad602850885e))
- 向 Agent 通知工作区进展和待处理的 Observer 审查。 ([f75cf75](https://github.com/sdablehq/sdable/commit/f75cf757176cd3b806a1458c33501007ed39af14))

#### 问题修复

- 在主机丢失后保护会话写入器，结算会话资源并在重试间保留发布所有权。 ([eeb944b](https://github.com/sdablehq/sdable/commit/eeb944b826ca246a44fd1ff0a9743c076ecc27bd)) ([d6eeed9](https://github.com/sdablehq/sdable/commit/d6eeed9451c4f4792272443fd955b58cdfe29023))
- 遵循旧版 ACP 模型选择和分组推理选项。 ([33ecadd](https://github.com/sdablehq/sdable/commit/33ecadd4b5a84bfa64a84f6a8ca82891408371f8))
- 使排队输入保持绑定其执行设置和回执，持久化提示交付证据并将实时用量归属到正确轮次。 ([17aef6b](https://github.com/sdablehq/sdable/commit/17aef6b7e547c7c902cbfa7271db1a777f4da38b)) ([cc7d96a](https://github.com/sdablehq/sdable/commit/cc7d96a6b1776035c07d5b304f2267d75ca1b097))
- 在存储期间保留已提交的 Claude 凭据。 ([b988b2b](https://github.com/sdablehq/sdable/commit/b988b2b94ebca23dad934ba8ede59879ccfbc537))
- 在 Agent 诊断中脱敏敏感字段。 ([8522158](https://github.com/sdablehq/sdable/commit/85221582790c4d72a1f72b2f586cda8b51dde1cf))
- 针对未完成的 ACP 初始化报告受支持版本。 ([2bb708d](https://github.com/sdablehq/sdable/commit/2bb708d3f775376303da48ec133de346ff26e009))
- 在原生历史回填过程中保留本地分页。 ([31c73c6](https://github.com/sdablehq/sdable/commit/31c73c6794b323b2de8ec2a280a2bdd4c4a136f0))
- 淘汰过期的工具等待并避免重入式征询清理。 ([264721f](https://github.com/sdablehq/sdable/commit/264721f937c7b4bd5a5ec8c52fc8a62a7fc5e0a0))
- 支持原生表单选择和初始值。 ([ce7dd6d](https://github.com/sdablehq/sdable/commit/ce7dd6d68207cd0863e44052cbea51d4564199cb))
- 将应用任务所有者附加到捆绑包交付。 ([959b7a9](https://github.com/sdablehq/sdable/commit/959b7a988a57efc2c4284730a63a23e2419e920a))

## 0.2.6

### English

#### Important Notes

- **Project data.** Back up your projects and local Sdable data before opening them in this version. Older versions cannot open an upgraded project database directly.
- **Git extensions.** Authorized writes can now run hooks, filters and signing tools configured in your repository. Review those settings before working with a project you do not trust.

#### New Features

- **Ideas.** Capture a thought in the conversation sidebar or let the current Agent record it. Group ideas by topic, follow related points and jump back to the original message. Browse ideas across conversations in the same project.
- **Independent observation.** Optionally assign Observe to an Agent connection in Settings. During discussions and drafting, the selected connection receives conversation text and relevant ideas for extraction. Model usage may incur charges.

#### Improvements

- **Session replies.** Answering a question in a blocker or submitting a form now resumes the source conversation automatically. If resuming fails, retry without answering again.
- **Git compatibility.** Fixed project operations that stopped with error 90903 when using a custom hooks directory or included configuration. Worktrees, commits and Git LFS now follow more of your existing Git settings.

### 简体中文

#### 重要提醒

- **项目数据。** 首次打开项目会升级数据库。请先备份项目和 Sdable 本地数据，旧版无法直接打开升级后的项目库。
- **Git 扩展。** 已授权的写入操作现在可能运行仓库配置的钩子、过滤器和签名程序。处理不熟悉的项目时，请先检查这些配置。

#### 新功能

- **想法。** 在会话侧栏随手记下想法，也可以由当前 Agent 记录。按讨论方向整理、展开查看相关想法，或跳回当时的消息。在探索页还能跨会话浏览项目里的想法。
- **独立观察。** 可在设置中为 Observe 选择 Agent 连接。开启后，讨论和草拟会话的对话正文及相关想法会交给该连接提炼，可能产生模型调用费用。

#### 体验优化

- **会话接续。** 在阻塞卡中回答问题或提交表单后，来源会话会自动继续。接续失败时可以直接重试，无需重新作答。
- **Git 兼容性。** 修复自定义钩子目录、引用其他 Git 配置文件等情况下项目操作因 90903 中断的问题。工作树、提交与 Git LFS 更好地沿用项目现有配置。

## 0.2.5

### English

#### Important Notes

- **Compatibility.** Sdable now requires macOS 14 or later on Apple silicon. Opening a project upgrades its database. Back up your project and local Sdable data before upgrading. Earlier versions cannot open the upgraded database directly.

#### New Features

- **Project resources.** See files managed by Git LFS in project settings. If content is missing, Sdable identifies the affected files and helps you prepare them before retrying. Having Git LFS installed no longer blocks importing an ordinary folder.
- **References and acceptance.** Choose snapshots while drafting a change and review which requirements they support when confirming the definition. Adding a snapshot no longer creates an acceptance item automatically.
- **Spaces.** Move a change or experiment between spaces while retaining its source and references to work in other spaces.

#### Improvements

- **Chat.** Preview local Markdown images in the conversation. When your agent is ready after a restart, send a message directly. Connection notices, approvals and questions share one panel above the composer.
- **Project setup.** New projects start with the Sdable schema selected. You can still choose plain OpenSpec or a custom schema.

### 简体中文

#### 重要提醒

- **兼容性。** Sdable 现需搭载 Apple 芯片且运行 macOS 14 或更高版本的 Mac。打开项目时会升级数据库，请先备份项目和 Sdable 本地数据。旧版无法直接打开升级后的数据库。

#### 新功能

- **项目资源。** 在项目设置中查看由 Git LFS 独立管理的文件。缺少内容时，Sdable 会列出受影响的文件，帮助你准备好资源后重试。电脑上安装了 Git LFS 也能正常导入普通文件夹。
- **参考材料与验收。** 新建变更时可以选择定稿，确认定义时再核对每份定稿对应的验收项。添加定稿不再自动生成验收项。
- **空间。** 可以调整变更或实验的所属空间，同时保留来源和跨空间引用。

#### 体验优化

- **对话。** 可以在对话中预览 Markdown 引用的本地图片。重启后，Agent 就绪即可直接发送消息。连接提示、权限审批和提问共用输入框上方的面板。
- **项目初始化。** 新项目默认选中 Sdable 治理方案，仍可选择纯 OpenSpec 或自定义方案。

## 0.2.4

### English

- **Creating a change.** Start with a title or write a delivery plan straight away. Adding a finalized version as reference material creates an editable acceptance item. You can link several versions to one item or reuse a version across items.
- **Delivery navigation.** Switch between the board, all changes and cancelled changes from the sidebar. The conversation panel shows unread activity.
- **Agent connections.** Fixed a macOS Keychain issue that could save an empty or incomplete API key. If your key was affected, enter it again and press Enter or click Save. In narrow windows, scroll the connection table horizontally to reach all controls.
- **On-device dictation.** Use the microphone in the composer to dictate editable text. Finish dictation to review your draft, then send it when ready. First use requires a local speech model (about 850 MB).

### 简体中文

- **新建变更。** 可以先填标题，也可以直接写交付方案。添加定稿作为参考材料时，会生成一条可编辑的验收项。同一验收项能关联多个版本，同一版本也能用于多个验收项。
- **交付导航。** 在侧栏可直接切换看板、全部变更和已取消的变更。会话入口会提示未读动态。
- **Agent 接入。** 修复了 macOS 钥匙串可能存入空密钥或截断 API Key 的问题。受影响的用户请重新输入密钥，按回车或点击「保存」。窄窗口下可横向滚动整张接入配置表。
- **本地听写。** 点击输入框中的麦克风即可口述，完成后可编辑文字，再自行发送。首次使用需要安装约 850 MB 的本地语音模型。

## 0.2.3

### English

- **In-app updates.** Install 0.2.3 from the DMG once. Sdable checks for future versions at startup and every 24 hours. You can turn checks off or check manually in Settings → About.
- **You choose when to restart.** Review release notes and download a signed update while you work. If work is active, Sdable asks before stopping it to install and restart.

**Upgrading from 0.1.0?** Back up your project and local Sdable data first. Versions 0.2.0 through 0.2.3 share database layout 18.

### 简体中文

- **应用内更新。** 请先通过 DMG 安装 0.2.3。此后 Sdable 会在启动时和每隔 24 小时检查新版，也可以在「设置 → 关于」关闭自动检查或手动检查。
- **自行决定重启时间。** 工作时即可阅读更新说明和下载签名更新包。点击「更新并重启」时，如果有任务运行，Sdable 会先询问是否停止任务。

**从 0.1.0 升级前请备份项目和本机 Sdable 数据。** 0.2.0 至 0.2.3 沿用数据库布局 18。

## 0.2.2

### English

- **Web annotations.** Click an element or drag over a region in an experiment. Markers follow the page as you scroll, resize or compare views. If Sdable cannot identify the same target after a reload, it keeps the original selection and comment instead of guessing.
- **Annotations in conversations.** Quote a note on its own, add a message or request an edit. The composer, queue and history show the selected annotations and the version they refer to. Later edits to the workspace leave sent references intact.
- **Reopening an experiment.** Continue an edit in the original project conversation. If the queue rejects a message, your selected references stay in the draft for a retry.
- **First launch.** A new overview introduces Explore, Deliver and Spaces before you set up Node.js and your agent.

**Upgrade notes.** Projects from 0.2.0 and 0.2.1 keep database layout 18. If you are upgrading from 0.1.0, back up your project data before opening it. To return to the older layout, restore that backup.

### 简体中文

- **网页批注。** 在实验预览中点选元素或拖框圈选区域。滚动、调整窗口或并排比较时，标记会跟随页面内容。重新加载后若无法确认原目标，仍保留原始选区和批注，不会猜测位置。
- **会话引用。** 可以单独引用批注、附上文字，或直接请求修改。输入框、发送队列和会话历史都会显示所选批注及对应版本。工作区后续的修改不会改写已发送的引用。
- **重开实验。** 重新打开实验后，可以在原项目会话里继续请求修改。消息入队被拒绝时，所选引用会留在草稿中，方便重试。
- **首次引导。** 配置 Node.js 和 Agent 之前，新增的产品介绍页会说明「探索」「交付」和「空间」分别能解决什么问题。

**升级须知。** 0.2.0 和 0.2.1 的项目沿用数据库布局 18。从 0.1.0 升级时，请在打开旧项目之前备份项目数据。回退到旧布局时需恢复该备份。

## 0.2.1

### English

- **First launch.** Projects and the setup guide now use the same language. With no valid saved preference, Chinese system languages select Simplified Chinese and other languages select English. Opening the guide no longer saves a language for you.
- **Your preference.** Choose a language in the guide or under Settings → General. Project details and error messages follow your choice. It stays in effect when you return to Projects or restart Sdable.
- **Documentation.** Installation instructions, public guides, contribution guidelines and the App and Connector Catalog changelogs are now available in English and Simplified Chinese.

**Upgrading from 0.1.0?** Back up your Sdable project data before opening a project. The upgrade to database layout 18 is one-way. To roll back, restore your original backup. Projects already on 0.2.0 use the same layout.

### 简体中文

- **首次启动。** 项目列表和配置引导现在使用同一种语言。没有有效偏好时，中文系统使用简体中文，其他系统语言使用英文。打开引导不会自动保存语言偏好。
- **手动选择。** 在引导或「设置 → 通用」中切换语言，项目详情和错误提示会沿用你的选择。返回项目列表或重启 Sdable 后，选择仍然有效。
- **文档。** 安装说明、公开指南、贡献指南，以及应用和连接器目录的更新日志均提供简体中文和英文版本。

**从 0.1.0 升级？** 请在打开项目之前备份 Sdable 项目数据。项目数据库将单向升级到布局 18，回退时需要恢复原备份。已使用 0.2.0 的项目沿用相同布局。

## [0.2.0](https://github.com/sdablehq/sdable/compare/v0.1.0...v0.2.0)

### English

Branch a conversation, try several prototypes in parallel, then send the version you choose to an agent for implementation and review. If you already know what you need, start a change directly from a project document. [Feature overview](https://github.com/sdablehq/sdable/pull/2)

#### Before you upgrade

- **Back up your Sdable project data before opening an existing project.** Sdable upgrades the project database to layout 18. Earlier versions cannot open the upgraded database. To roll back, restore the backup you made before upgrading.
- **Session history.** Saved messages and images stay on your Mac and remain available offline. The original provider determines how much older history can be restored. Gaps are marked.
- **Availability.** Experiments support self-contained web pages and Markdown reports. Standalone Web and Tauri Preview bundles are not included. Cursor now uses an experimental local SDK. Available models, parameters and actions depend on your installed version and account permissions.

#### What's new

- **Spaces.** Branch from an existing session and keep the shared context. Each conversation can continue independently. Record findings and decisions in the space so other agents can look them up.
- **Experiments and snapshots.** Edit prototypes in isolated workspaces, annotate a region of the preview, and compare a working copy with a saved snapshot. Further edits leave snapshots referenced by other changes intact.
- **Review by requirement.** Create a draft from a committed Markdown document or a saved snapshot. Link scenarios and source material to each requirement. Review results, terminal output and screenshots by revision. Send several comments on a candidate back together and check each one on the next pass. Large files, animations and scenarios that cannot be replayed still need human review.
- **Initiatives and managed mode.** Arrange changes and dependencies on a canvas. Set separate limits for running and blocked work. When a task needs your input, the next queued task can start. Choose to review before merging if you want managed work to wait for your approval.
- **Workspace and connections.** Skip the guide during initial setup or try a Chinese or English example. Switch between sessions, spaces and the delivery board in the sidebar. Model choices, mid-run instructions and permission options depend on the connection.

#### Improvements and fixes

- Fixed a background recovery failure (20513) when opening a project for the first time or reopening it. Sdable restores worker and reviewer wait states and clears wait registrations for paused tasks.
- Delivery plans now refer to the project workflow and specific versions of source material. Two identical drafts keep separate identities.
- Each change in an initiative can save and resume interrupted delivery independently. Deleting a change clears its membership. The initiative closes when all member changes finish.
- Improved migration of older projects and the display of permission requests. Fixed notification compatibility with Safari 16.4. The desktop app uses its bundled Git runtime.

#### Developer compatibility

- Custom workflows that omit `apply` require all declared artifacts, including wildcard paths. Use exact paths and `Context` and `Capability` identifiers. Paths cannot begin or end with whitespace. A revision may change just the title or description. If you supply `documents`, include the complete set. For older requests reserved without a registered version, submit a new request identity if you receive `plan-request-unverifiable`.
- Unloaded specification entries no longer include `characters`. Use `read_context` or `read_context_batch` for the text or exact character count. Read `paused` from the top level of managed status. Persistent configuration no longer stores `paused` or `pauseReason`.
- Each product has its own release PR. The `release:mark` and `release:pr` commands, `release:impact`, and per-change release intent files have been removed.

### 简体中文

现在可以从同一段对话分出多个方向，并行试做和比较原型，再把选定的版本交给 Agent 实施和复核。需求已经明确时，也可以直接从项目文档创建变更。[查看本次集成](https://github.com/sdablehq/sdable/pull/2)

#### 升级前须知

- **项目数据**　项目数据库升级到布局 18。请在首次打开旧项目之前备份 Sdable 项目数据。旧版无法直接打开升级后的数据库，回退时请使用升级前的备份。
- **会话历史**　已保存的消息和图片留在本地项目中，离线也能查阅。旧会话可补回的内容取决于原连接提供的历史，缺失部分会标明。
- **可用范围**　「实验」目前支持自包含网页和 Markdown 报告。独立的 Web 和 Tauri Preview 安装包不随本次 App 发布。Cursor 改用实验性的本地 SDK，模型、参数和可用操作取决于本机版本与账号权限。

#### 新增

- **探索空间**　从已有会话分叉，保留共同的上下文。会话可以分别继续。在空间的公共记录中保存发现和约定，其他 Agent 可以查阅当时的决策依据。
- **实验与定稿**　在隔离的工作区里修改原型、圈选批注、并排比较工作稿与定稿。继续修改时，已经被其他变更引用的定稿保持原样。
- **按需求交付**　从项目中已提交的 Markdown 文档或空间定稿创建草稿。为每条需求指定场景和原稿，按代码版本查看复核结论、终端记录与截图。同一候选版本的多处修改意见可以一次发回，下一次复核时再逐项查看。大文件、交互动效和无法重放的场景仍需人工核对。
- **专项与托管**　在画布上编排多项变更及其依赖。分别设置运行和阻塞名额，任务等待输入时，队列中的下一项可以开始。选择「合入前等我确认」后，托管在复核完成后等你验收。
- **工作区与连接**　首次配置时可跳过引导，也可以从中文或英文示例开始。可以从侧栏切换会话、空间和交付看板。模型选择、执行中追加指令和权限选项按各连接的实际能力显示。

#### 改进与修复

- 修复首次打开或重新打开项目时后台恢复失败（20513）的问题。现在可以正确恢复执行与评审的等待状态，并清理已暂停任务的等待记录。
- 交付方案绑定项目工作流和具体材料版本。创建两份内容相同的草稿时，各自保留独立身份。
- 专项成员可以分别保存和恢复中断的交付，删除变更时同步解除所属关系。全部成员完成后，专项自动完结。
- 改进旧项目迁移和权限请求展示，修复 Safari 16.4 的通知兼容问题。桌面应用使用随包提供的 Git 运行时。

#### 开发者兼容性

- 自定义工作流省略 `apply` 时，所有声明的产物都必须提交，包括通配路径。路径首尾不能带空白。创建和编辑方案时，请使用准确的材料路径及 `Context` 和 `Capability` 标识。修订可以只改标题或说明，传入 `documents` 时须提供完整材料。仅预留而未登记版本的旧请求若返回 `plan-request-unverifiable`，请用新的请求身份重提。
- 规范目录中尚未载入正文的条目不再提供 `characters`。需要正文或精确字符数时，使用 `read_context` 或 `read_context_batch`。托管状态从响应顶层的 `paused` 读取，持久配置不再保存 `paused` 和 `pauseReason`。
- 各产品通过独立的 Release PR 维护发布版本。`release:mark`、`release:pr`、`release:impact` 和逐变更发布意图文件已移除。

## 0.1.0

### English

First source preview.

### 简体中文

首个源码预览版本。
