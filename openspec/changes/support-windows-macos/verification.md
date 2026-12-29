# 双端工程验证

初始基线为 `dev@2069f98cd`，独立分支 `codex/windows-macos`。各项放行状态见[清单](tasks.md)。原生任务的单项通过只覆盖对应场景。双端放行需同一提交的两端任务和清单比对全部通过。

## Apple Silicon 复核 · 2026-12-29

本轮以 `2042fb258` 为起点，在 macOS 27.0.1 arm64 上复核。各组有重叠。Mac 本地的 28 项通用契约和 87 项 Core 场景全部通过。通过 GitHub 提供的 SHA-256 校验 [#25](https://github.com/sdablehq/sdable/actions/runs/52321778764) 的 Windows 归档后，解出的 `passed.txt` 与 Mac 清单和仓库目录逐字节相同。此比对只覆盖原提交的用例名称，后续修复以新提交的双端工作流为准。原任务和重跑均因 GitHub 未分配 macOS 15 ARM64 运行器而取消。Desktop contracts 改用项目升级检查已有的 macOS 26 ARM64 运行器，生产构建仍用 macOS 15。

- **构建与存储**　冻结安装、类型和质量边界检查、前端构建、宿主链接、受管 Git、工作树回收通过。原生存储 3 项，Core 全量 1,239 项通过，含大型历史库测量。真实登录钥匙串以随机服务名读写 41、163、6,900 字节的模拟值，覆盖长短替换、读回、删除和重复删除。未验证用户撤权。
- **MCP**　复现已接纳的工作线程在关闭后才配置读超时，macOS 返回 `EINVAL`。改为在接纳前配置，读取器在关闭后返回 EOF。传输测试覆盖先关闭后读取、等待期间关闭、半帧跨超时。Host 定向复测 70 项通过，5 项默认忽略，其中钥匙串另跑通过。并发接纳与关闭单独重复 20 次通过，并加入双端工作流。离线桥接 88 项通过，跳过 1 项 Windows PowerShell 专项。
- **原生预览**　修复 Mac 独有的 Agent 验收测试缺少驱动 PID 导致的 Host 测试编译错误，改由同一运行实例传递端点和 PID。原工作流点名 6 个浏览器文件，受暂缓清单影响只执行了 5 个。原组 44 项及独立启用的权限模拟 11 项通过。仅在 Host 显式启动原生验收时选择另 3 份交互测试，已核对文件选择，未执行真实 Agent 桌面输入。另补齐两份 Windows 验收文件的测试模块标记。
- **服务与交付**　实测 Web 服务启停、并发、端口冲突、归属拒绝以及 1、1.5、2 倍截图和录制替换。平台与隔离契约 32 项、模拟录音 5 项通过。并行编译期间 MCP 和发行校验等待 Cargo 锁超时。预构建写锁工具、隔离验签构建目录后，以原时限通过离线桥接、28 项打包与模板测试及临时密钥验签。未做生产签名或升级回退。
- **Apple 隔离**　临时签名目录和 Swift 探针实测 CUA、Tilt、Kata 共 6 项。另用本次编译并以虚拟化权限临时签名的 `sdable-preview-host`、固定 Kata 3.28.0 内核及 [BusyBox 固定镜像](../../../quality/tools/container-isolation.ts) 运行两轮。仅挂载临时目录，回环 HTTP 读回正确，运行中排他锁获取失败，退出后可重新获取。修复前两次主动停止均误报失败。修复后仅当已成功向来宾发送 TERM 且退出码为 143 时将该非零退出视为正常停止。再次验证两轮主动停止均返回 0，来宾自行退出 0、143、42 分别得到成功、失败、失败。此项直接验证 Swift 后端，完整应用升级和重启恢复仍需另验。

## 隔离恢复、授权和原生回归 · 2026-12-28

本轮从 `9131027` 开始。下列结果均来自 Windows x64。本地用例组有重叠，不累加。未触发 GitHub 工作流，也未修改远程分支或仓库设置。

- **P20**　专用 WSL2 发行版 `Sdable-P20-9131027` 在 UID 1000 下运行 rootless 引擎。`windows-isolated-service.mjs` 实测离线 npm、HTTP、进程数耗尽后的退出和八个中断点。依次覆盖快照未发布、计划已发布但尚未提交创建、创建后丢失 CID、只有 CID、已有创建回执、启动后尚未绑定、运行中、停止中。丢失 CID 的用例在引擎成功创建后移除测试 CID 并让客户端退出。未模拟主机断电。无唯一事件时保留现场。
- **P20 所有权**　`windows-isolated-ticket.mjs` 通过链接的 Host 启动已登记 Worker，并验证重新绑定、受限浏览器、拒绝提前换代和恢复后的正常换代。`--crash-check` 让 Worker 与控制器均退出，独立进程复核原 Job 并恢复。Rust 回归确认未结算标记同时阻止占用释放、换代和删除。已发布服务缺少对应实例、绑定回执或恢复清单项时，单测验证旧标记仍在。正常产品未开放此后端。
- **P21**　审批对象仅能消费一次，二次读取的范围与策略必须一致。检查过期、Turn 关闭和撤权，注册中断后再查控制权。重跑 Windows 专项三项及真实 Tauri 控制租约一项，覆盖隔离 Job、窗口归属、模态窗再授权、私有 SDK 和单次输入。控制进程强退后回收应用、状态监听器、SDK 和指示器。共享管道仍可被第二客户端读取，禁止据此放行。对话框决策、真实受限会话和按钮分别验证，尚无完整人工审批与接管证明。
- **P14、P17、P24**　`agent-transport` 五项通过。跨两个读超时的半帧保持完整，对端保持连接时仍可关闭。共同清单逐名匹配 115 项，其中通用契约 28 项、Core 场景 87 项。Core 包含大型历史库的 1,200 项全部通过。Host 选定回归 241 项通过，七项默认跳过，其中四项由上述专项补跑。三项真实签名发行物与旧版升级未跑。原生 Tilt 精确清单 31 项通过。目录夹具统一使用运行名编码，Windows 进程夹具走原生参数数组。
- **业务与发行**　无头 Chromium 七份文件 86 项通过，包括实验、标注、原件回读、接管和权限。临时配置限定本机回环地址。双窗断言在同一次布局采样中比较两个边界。离线桥接 89 项、交付与模板 13 项、发行 36 项通过。发行测试与 Host 编译分开执行以避免争用 Cargo 锁。临时密钥的 Windows Tauri 归档解包比对通过，生产与目录导入仍拒绝。更新验签覆盖错误提交、缺件及篡改拒绝。未使用生产密钥。
- **机械检查与评审**　`pnpm typecheck`、`pnpm check:architecture` 通过。边界及调度 21 项、预览及物料 44 项、工作流选集 32 项通过。独立上下文 CR 后修复了临时目录清理权限、平台校验时机、预备快照与已发布回执的区别、删除保护、撤权窗口和 MCP 测试与生产读路径不一致。复核未再报告阻断项。

## 架构纠偏与机械检查 · 2026-12-28

从 `c36bb38` 开始，先用旧实现复现同机两个 Tauri 探测入口不一致、目录二次编码、UI 平台判断和凭据越层引用。以下均为 Windows x64 本机结果，不合并计数。

- `pnpm typecheck`、`pnpm check:architecture`、`node quality/tools/native-driver.ts` 通过。通过原有 Rust syn 和 TypeScript AST 检查器验证反向依赖、字面量动态导入、平台别名、命令宏、静态拼接包含路径与凭据别名。扩大检查范围后，修正验收探针向适配器注入的方向，单独登记 Windows 交互示例、生成的 npm 脚本和存储检查的阻塞任务调用。
- Vitest 的依赖与 service-runtime 组 21 项、预览与构建组 43 项、浏览器组 45 项通过。浏览器通过临时本机配置选择原有三份用例，覆盖设置权限、接管与项目读取。另按工作流选择脚本契约 31 项通过，和前几组有重叠。写锁 helper 在测试开始前构建，避免单测等待 Cargo 构建锁超时。
- Host 定向测试 109 项通过，4 项按默认标记跳过。另运行 3 项 Windows 交互契约和真实 Tauri 会话的正常、强退两种路径。进程监管 15 项和 Tauri 集成 18 项通过。真实 Provider 验证启动、查询、过期票据和无租约拒绝。Tauri 本地测试归档通过验证，生产和目录导入被拒绝。
- 专用 WSL2 发行版 `Sdable-P20-c36bb38` 使用 UID 1000 的 rootless 引擎。运行 `windows-isolated-ticket.mjs` 正常和 `--crash-check`、`windows-isolated-service.mjs`，覆盖 Host 绑定、浏览器与中继、离线安装、PID 压力及五个退出点的回收。确认没有残余容器后注销临时发行版。控制引擎生命周期必须独占，未证明对外部并发重启安全。
- 两份独立审查已复核修正。中断仅在支持实际撤权的通道上安装回调。保留已派发操作的原错误，中断后无法确认的副作用不可自动重试。原始共享管道的第二客户端仍能读取授权，产品没有因此开放该路径。
- 未运行远端工作流，尚需 GitHub 托管的桌面启动检查、macOS 原生回归、P20 正式应用启动对账、P21 人工审批与接管、签名安装和升级回退。P16 按 Definition 确认、Confirm Evidence 原件与验收回执校验，旧 Delivery 仅用于迁移测试。

## Windows 受限离线服务与单连接控制 · 2026-12-28

基线为 `3c0d5b1`。本轮只在 Windows x64 本机执行，沿用此前记录的 Windows 工具链。下文旧记录中的 Windows WDIO 仅描述当时的实现。当前 Windows 接入模板已移除其命令接口。

### P20

- 在专用 WSL2 发行版 `Sdable-P20-3c0d5b1` 中以普通用户运行 rootless Docker。设 `SDABLE_TEST_WSL_DISTRO` 后运行 `node quality/tools/windows-isolated-ticket.mjs`，并另跑 `--crash-check`。真实 Host 票据绑定 Job。调度器拒绝不匹配的工作区、过期票据、普通执行配置、重复启动和没有窗口的原生监听。用新控制器查询与刷新、打开 Edge、重复停止。先证实本地对照服务器可达，再验证移除路由后离线上下文仍无法访问。保留双实例、端口复用、HTTP、WebSocket 和跨实例拒绝测试。
- `node quality/tools/windows-isolated-service.mjs` 在容器内离线安装按 SHA-512 固定的 ws 8.23.0。测试项目设置会失败的安装脚本、忽略 TERM。检查 HTTP 内容、源目录未安装依赖、幂等停止、32 个 PID 限制下的自动退出。故障注入覆盖 Docker CID 已落盘、创建记录已发布、已启动未绑定、运行中、已发停止信号五个阶段。新进程逐次核对回执。实测自动删除时网络状态先消失，增加最多五秒只读等待，模拟列表仍返回三次旧 ID。缺失或截断的 CID 另用测试确认拒绝调用引擎。
- 后端只可由已登记的可信 Worker 显式构造。没有给普通项目开放引擎选择。尚无正式发行版安装及更新、通用依赖和浏览器全部出站约束、创建 ID 落盘前的安全回收、完整应用重启与 Apple 实机结论。

### P21 与 B04

- 使用 test 构建上下文，Host 和 lib 测试启用 `service-contract-test-support`，示例另启用 `desktop-automation`。执行 `node quality/tools/windows-tauri-session.mjs <lib 测试程序绝对路径>` 和 `--crash-check`。采用真实 Tauri、WebView2、自定义窗口标签和独立用户目录。经 Host 契约入口调用已暂存的 Service Bundle，验证只读状态标记、Job 与窗口归属、重复启动、过期票据、禁止直接控制、私有 Worker、首帧、受管 PNG 暂存及发布、UIA 写入和读回、指示器失联与重新授权。强退后核实原 Job 成员清空。
- `node previews/tauri/scripts/stage-preview-tauri.ts` 构建本机物料。用 `integration.exe resolve` 解析真实工程。`node quality/tools/windows-tauri-archive.mjs` 使用一次性密钥签名测试包，验证摘要、签名和解包文件。生产打包和目录导入均拒绝 Windows Tauri。没有上传或发布。
- Chromium 用例使用模拟 IPC 验证接管、重试与查看租约释放。Host 用受控回调验证审批拒绝、超时、失联、撤权与明确同意。没有替用户确认系统对话框。实际用户从审批到接管、焦点切换、完整业务重连以及受信任签名安装仍未验收。共享管道仍然可被其他客户端访问，作为负例保留。

### 回归与独立复审

- 本地类型检查与依赖边界通过。Host 定向 81 项通过，4 项显式用例分别执行，Windows 契约 3 项及真实 Tauri 会话 1 项通过。进程监督 15 项，Tauri 集成 18 项，服务运行时和依赖边界 16 项，预览和归档门禁 39 项，Chromium 34 项通过。浏览器在本机使用回环地址和独立测试配置。未执行全仓测试或 GitHub Actions。
- 两个独立上下文复审 P20 和 P21。已修正锁文件覆盖、进程耗尽、停止中断、原生状态接口、截图文件归属、接管跨代竞态、释放等待及失败重试。复审指出的 Docker 自动删除时序另经故障注入验证。保留 P20、P21、B04 未完成标记。
- 校验专用引擎身份后确认容器、卷和构建缓存均为零。已停止用户服务并注销临时发行版，核对原 Ubuntu 保留。删除临时虚拟盘、下载包、Tauri 物料和本轮 Cargo 构建缓存。

## Windows 普通用户隔离与 Tauri 会话 · 2026-12-28

本轮从 `e476321` 开始。只在 Windows x64 本机执行。以下结果补充前一轮，Windows 产品入口继续关闭。

### P20

- 在独立 WSL2 发行版中使用 Ubuntu Base 24.04.5、systemd 用户服务、RootlessKit 和 Docker 29.1.3。准备发行版及安装软件需要管理员环境。运行引擎的 preview 用户 UID 为 1000，未授予 sudo。通过用户套接字验证 rootless、seccomp、cgroup v2 和 systemd 委派。容器内核对 UID 映射、64 MiB、32 个进程及仅回环接口。项目只读且不递归挂载，容器执行用户为 65534，根目录只读。
- 使用源码中固定摘要的 BusyBox 和 Node 镜像。在 8 MiB 临时目录中离线打包和安装 ws 8.23.0，禁用安装脚本。真实 Edge 使用 Chromium 沙箱和独立上下文。验证页面、脚本、二进制 POST、文本及二进制 WebSocket、Cookie 与凭据不外传。先直接请求本机可达的对照服务器，再断言页面请求被拦截且服务器调用次数不变。关闭时等待流进程退出。
- 设置 `SDABLE_TEST_WSL_DISTRO` 指向专用测试发行版，运行 `node quality/tools/windows-isolated-ticket.mjs` 及其 `--crash-check`。真实 Host 登记 Job，检查双实例、端口复用及回执归属。强退发生于绑定完成后，由父进程按挂载外的运行记录回收。迁移目录和不完整记录不可作为删除授权。终场核对容器、卷和构建缓存均为零，专用发行版、虚拟盘和下载包均已移除。
- 该夹具仅覆盖固定离线依赖与受限协议。仍缺运行时安装及更新契约、通用项目的依赖和网络政策、绑定前故障处理以及整个应用重启后的恢复。Playwright 路由未证明所有浏览器出站通道均受控。

### P21 与 B04

- 在 test 构建上下文中构建带 `service-contract-test-support` 的 Host 和 lib 测试程序。示例 `windows-preview-probe` 同时启用 `desktop-automation`。用 `node quality/tools/windows-tauri-session.mjs <lib 测试程序绝对路径>` 分别执行常规和 `--crash-check`。测试使用单独 WebView2 配置目录。默认发现 `apps/desktop` 时只解析到真实 Host。
- 真实 Tauri 应用进入 Host Job。验证 WDIO 状态与监听进程归属、唯一可输入窗口、首次观察、UIA 赋值与读回、截图、错误租约及忙时拒绝。指示器断开后在主动清理前核实原 Worker 与驱动代次均已退出。新授权后旧租约无法中断新会话。强退必须有本轮票据、绑定标记和退出码 37，父进程逐个停止并确认各 Job 成员清空。
- 旧共享管道仍可被其他客户端读取，仅作为反例。夹具从 Host 会话层进入，未覆盖产品界面审批、受管采集、业务状态回写、用户手动接管及签名安装。

### 本机回归与独立复核

- 进程监督器 15 项、Tauri 接入 18 项、Host 定向 14 项通过。默认忽略的 4 项交互用例另行实跑通过。类型检查、架构检查和两组 Vitest 共 45 项通过。嵌套项目变更计划改用协议路径分隔符。原生窗口用例分别覆盖可激活主窗、不可激活辅助窗和多个输入候选。
- 两个独立上下文先审查再复核。修正不可达地址造成的假阳性、浏览器沙箱、强退恢复、WDIO 必测、失联撤权断言、夹具发现冲突和验收输出条件。未消耗 GitHub Actions 配额。共享依赖及 Apple 后端仍需同一提交的 macOS 实机验证。

## Windows 私有驱动与隔离恢复 · 2026-12-28

本轮从 `cf1efbb` 开始。以下记录更新早期对共享管道和固定探测的结论。Windows 上的用户入口维持关闭，macOS 沿用既有运行时。只做本地验证，未运行远端工作流。

### P21 与 B04

- 锁定的 CUA 0.28.2 共享守护进程允许第二个客户端读取授权窗口。保留原测试作为反例。Windows 改由 Rust Host 在专属 Job 内启动内嵌脚本和官方私有 SDK，核对随机值、Worker 和驱动 PID、驱动创建时间、映像及成员资格。授权按单个进程和唯一可输入窗口生成，驱动只向临时目录写入。Host 校验 PNG、目标和路径，发布时禁止覆盖。
- `windows_private_control` 用两个同名 WinForms 进程、独立的目标 Job 和实际准备的辅助进程票据。主窗与模态窗分别授权，验证指示器回执、首帧观察、PNG 色块、真实 UIA 赋值、快照不可重放以及同名进程被私有驱动拒绝。窗口收到第二次输入后故意阻塞 5 秒，主窗由 Host 撤权，模态窗使指示器进程退出。两次均检查调用在撤销后 3 秒内失败、旧 Worker 与驱动进程代次消失、已有 PNG 可读。撤销无法撤回已经送达的输入。
- 独立 CR 指出业务层锁、空闲 Stop 和真实 Job keeper 路径的缺口。Turn 和租约释放先触发中断，退出时丢弃迟到的原生结果。指示器失联走原业务异步释放任务，实例忙时限时等待，已发出的操作不重放。首次使用持久化 Job 时缺少测试用桌面程序路径，又遇到上一代辅助记录未收尾，补齐路径和 `close_helpers` 后复测通过。
- 夹具直接调用 Host 的 Windows 运行时，业务 Turn 另有单测。未用真实产品应用贯通 Tauri 启动、用户批准、受管 Capture、空闲 Stop 后业务状态投影与手动接管。未验证 Windows 签名发布包。只支持受限窗口树、后台截图和最新元素的 `set_value`。不宣称完整 CUA 工具集可用。

### P20

- 使用临时独占的 WSL2 Ubuntu 24.04 Docker 29.1.3 引擎及固定摘要 BusyBox。项目、服务、中继均不接触 Docker socket。服务限制为只读根和只读非递归挂载、非特权用户、仅回环接口、无发布端口。中继只接收单代凭据，Host 测试客户端发送前复核已登记进程与当前 TCP 连接。请求不转发客户端凭据或 Cookie，响应不透传 Set-Cookie。
- `windows_isolated_web_job` 与 `node quality/tools/windows-isolated-ticket.mjs` 验证两个独立实例、真实监听者归属、旧票据和错令牌拒绝、GET、二进制 POST、端口复用、错误命名空间、进程终止、异常退出后的跨进程回收和重复回收。复用发布工具和原生写锁，按意图、完整 ID 和已绑定回执恢复。保留未知状态的记录，不按标签猜测归属。
- 独立 CR 发现连接替换、同 ID 重启、迟到 IPC 回复和写回执失败风险。增加连接核验、消息 ID 分发、已核验实例的失败回滚。转发和正常停止均在执行进程所在的 PID 命名空间复核后进行，拒绝错代，禁止强删。引擎仍须独占，不能证明外部并发管理下的原子删除。
- 仅验证短 HTTP 请求。尚无浏览器凭据交付、并发长连接与 WebSocket、真实项目依赖及受控出站、缺回执对账与应用启动扫描。普通用户环境缺少 newuidmap 和 newgidmap，未改动 Ubuntu 登录组件或系统服务。Windows 通用隔离入口继续拒绝不支持的调用。

### 本地回归

- `pnpm typecheck`、`pnpm check:architecture`、服务运行时和依赖边界 16 项、预览和错误诊断 27 项通过。
- 进程监管 Windows 测试含真实 watcher 共 8 项。Host 的 `native_preview::` 与 `preview_agent_session::` 常规测试 14 项。三项需要交互桌面或临时引擎的用例另行串行运行。
- 使用测试构建上下文、`service-contract-test-support` 及锁定依赖。指定 `SDABLE_TEST_NODE`、`SDABLE_TEST_WORKSPACE_WORKER` 和专用测试根 `SDABLE_TEST_WSL_DOCKER_ROOT`。桌面程序同时用于持久化 Job keeper 和资源 CLI。运行验收前先构建 `writer-lock`。未执行 macOS、签名、公证、更新和双端同提交比对。

## Windows 授权与隔离 · 2026-12-28

本轮自 `800cc97` 起。以下结果更新早期同名进程和转发端口的验证结论。Windows 原生控制、通用容器服务均保持关闭。macOS 保留原有套接字、授权清单和 Apple 后端，本轮未在 Mac 运行。

### P21 与 B04

- CUA 0.28.2 的应用通配与窗口规则可以分别满足授权。只列 PID 时目标窗口也被拒绝。Host 现在从已登记的 Windows Job 核对 PID、创建时间和唯一可输入顶层窗口，只授权一对 PID 和 HWND，不授予应用级权限。无目标、多个可输入窗口或禁用父窗均不接受。会话在操作前后复核目标。
- Windows Worker 从继承的标准输入读取端点和预期驱动 PID，核对 SDK 元数据后回传本次随机值和双方 PID。旧 Windows 命令行格式被拒绝。实际暂存 Worker 与临时签名安装的驱动完成握手和退出。这个回执只证明启动了预期 Worker。
- Host 只接受显式关闭截图的窗口树观察和带最新元素令牌的 `set_value`。输入需要当前指示器目标、匹配快照及已启用的可写元素。尝试前消费快照，失败也不重放。未授权的路径、会话、索引和截图参数被拒绝。单测覆盖这些检查。
- `windows_cua_window_grants` 用真实 Host 测试程序、Job、WinForms、两个独立驱动和 SDK，验证同名主窗与模态框的定向 UIA 输入和 PNG 色块。同一可执行文件的另一进程及旧父窗被驱动拒绝，没有生成越界截图。旧驱动退出后管道消失，先前成功读取过的同一 SDK 连接再次读取失败。单独的 SDK 夹具只在临时输出目录测试截图，没有经过业务首帧与指示器。
- **阻断项**。持有管道地址的第二个 SDK 客户端仍能读取获准窗口。未证明驱动独占 Worker、撤销期间的在途输入取消或真实指示器。当前业务连接首帧使用 `computer`，尚无 Windows 专用观察路径。不得为首帧放宽输入和截图约束。

### P20

- Windows x64 与 WSL2 Ubuntu 24.04 的临时 Docker 29.1.3 引擎。引擎无网桥，不改系统服务。固定 BusyBox 镜像，两个独立 NTFS 项目，容器使用非特权用户、只读根和非递归只读挂载、私有临时写层、移除能力并限制内存和进程数。实际只有回环接口，未发布容器端口。每次通过完整容器 ID 的标准输入输出读取固定 HTTP 探测，核对响应、只读失败和原始项目内容。
- `windows_isolated_web_job` 用 Rust Job 复核中继。另运行 `node quality/tools/windows-isolated-ticket.mjs`，通过真实桌面资源 CLI 的 prepare、启动、监听者查询与停止协议，核对票据代次、PID、创建时间和可执行路径。格式正确但代次不同的票据得到 Host 的代次错误。中继不继承票据或引擎配置。强制结束中继后让另一实例使用原端口，旧绑定仍被拒绝。
- 创建前、启动前和绑定时分别在挂载目录外保存意图、完整 ID 和回执。读取前后核对引擎、实例 ID、代次标签、启动时间、镜像与挂载和网络策略。容器异常退出后禁止继续执行命令，另一个实例仍能访问。回收先停止并重新核对启动时间，再执行普通删除。状态不明时保留恢复记录。首次运行旧停止参数曾使输出校验失败，改用 `--timeout` 后整套复跑通过。
- 独立补测使用新的 Windows 客户端读回磁盘回执。先正常停止引擎，再用另一实例单独强制中断私有 dockerd。两次均从各自原数据目录重新启动，原实例已停止，启动时间未变，拒绝探测且未执行容器命令，随后按回执回收。最终残留容器为零。这两次是独立实验，没有在产品启动时自动扫描回执。
- **阻断项**。实验依赖显式指定的 WSL 测试引擎和 Linux 管理权限。中继只处理固定探测和随机标记，未验证浏览器调用者授权、完整 Web 和 WebSocket、依赖安装和受控出站、通用项目、普通用户部署与应用退出后的自动回收。候选策略未注册为生产服务，旧隔离请求继续明确拒绝。

### 复测和独立审查

- Host 原生回归 6 项，另行运行两个交互式用例和暂存 Worker 私有管道用例。进程监督 4 项单元和 8 项 Windows 集成测试全部通过，包含真实桌面 Job watcher、双可输入窗口拒绝和旧票据验证。暂存 Web Bundle 的生命周期、取消、重启、并发、端口冲突和归属拒绝通过。
- 类型检查、依赖边界通过。16 项共享协议和边界测试通过。另行运行默认不收集的两个 Preview 测试文件及 Worker 诊断，共 25 项通过。修正了 Windows 测试中的 Unix 脚本启动、目录编码和链接夹具。
- P20 与 P21 分开在独立上下文中只读审查。已处理异常清理、收据留存、写入失败断言、旧实例零执行、截图缺省值和 Worker 诊断。复核后又补了同一连接关闭前后检查、双窗口歧义、真实 Host 错误匹配和中继最小环境。未使用 GitHub Actions。

## Windows 项目和真实 Agent · 2026-12-28

以下为本地 Windows x64 分阶段结果。运行时保持测试配置，不使用 Actions，不推送或改变仓库保护。

- **回归结果**。Core 最终以三个测试线程运行，1199 项通过。另行执行默认忽略的大数据量测试，通过。十万和百万条记录的首页分别为 12 和 99 ms，深页均为 2 ms，均返回 50 条。五线程与编译并行时曾有一项读者唤醒测试超时，保留原断言后单测和整套均通过。类型检查、全仓依赖检查、11 项架构边界用例通过。各组有交叉，不累加。
- **P12、P15**。Host 项目注册、启动准备、恢复、原生预览、窗口生命周期和 Git 配置等定向测试共 89 项通过。工作树用相对路径避开 Windows 长路径前缀。项目准备沿用 Git Bash 的查找范围，Unix 保留 `/bin/sh`。仅对 Git for Windows 的四项完整系统默认 LFS 配置剔除执行命令，保留强制转换要求。检出前核对两侧文件和 rebase 中间提交，拒绝需要 LFS 转换的操作。移除前与断点恢复时重新核对管理根目录。尚未覆盖原生多屏、输入法、菜单及安装后完整桌面流程。
- **独立审查**。分别审查 CUA 和项目业务改动。补强同名进程、窗口像素、退出错误、项目根目录、LFS 预检及用户和助手历史断言。项目业务修订经只读复核，未发现新的阻塞问题。

- **P07、P16**。初跑完整 Core 有 54 项失败。Windows 文件系统适配层复用运行目录的编码规则，为项目使用独立前缀。保留逻辑 ProjectId 和 Unix 目录布局。补齐合法的绝对路径夹具，规范 OpenSpec 指纹与诊断中的路径分隔符。nvm-sh 的字面星号别名测试仅在 Unix 运行。SQLite 打开文件时先验证共享冲突和文件身份。关闭后能替换的场景实际更换文件并复测旧对象。事务中不能更换文件的场景注入另一文件身份，要求提交失败并回滚。共同目录 114 项全部通过。
- **P14**。真实 Codex CLI 0.180.0-alpha.5.1、仓库锁定的 ACP 2.6.0 和本地测试 Host 完成 MCP 回声。显式关闭进程树后能回收目录。PowerShell 钩子使用点调用，避免双引号命令被当成字符串，避免命令行中直接出现会被批处理重新解析的路径字符。独立目录验证指令钩子和模型请求钩子。离线 ACP 49 项含空格、引号、特殊字符与 stdin。真实退出协调器在关闭期间拒绝测试工具，恢复不重放，第二次明确请求才执行。共两次调用、一次执行、零未结进程所有者。
- **P16**。单独执行 `real_codex_registered_project_reopens_and_continues_bound_session`，用临时真实 Git 项目注册、写入会话和 Provider 绑定、关闭 ACP 和项目存储、重开并核对持久化身份和目录、完整历史重放、同一会话续聊。先前分页用例在不支持分页时可以走仅恢复分支。现按声明的历史模式读取，注册项目用例缺少历史即失败。未据此认定实验定稿、交付或验收全链通过。
- **P20**。Windows Node 进程从回环地址请求 WSL2 Ubuntu 24.04 私有 Docker 29.1.3 的两个只读 BusyBox 实例，逐个核对随机响应和独立端口。正常停止并重启同一引擎，核对引擎 ID、容器 ID、标签与停止状态，再移除并重新创建。新容器复用 32768，另一个端口为 32769，三次 Windows 监听者均为 `wslrelay`。首次直接重启旧实例出现 HTTP 404，不能据监听状态认定就绪。重建后使用新随机值实测通过。已清理临时引擎、缓存和专用网桥。不能把转发进程或可复用端口当作产品权限凭据，尚缺 Host 绑定、非正常退出和部署验证。

## P21 独立窗口验证 · 2026-12-28

Windows x64 在交互式测试桌面用 Node 24 运行 `node quality/fixtures/native/windows-cua.mjs`。需 .NET Framework 4 的 C# 编译器和仓库构建锁工具。测试使用锁定的 CUA 0.28.2、临时 WinForms 应用和单独的 Node 进程。主窗与同名模态框分别通过 PID、HWND、UIA 快照和元素令牌定向写入，再由应用回报文本变化。解码 PNG，按进程和窗口分别验证色块，确认同名进程的截图不能代替目标截图，核对重连，结束驱动后复核管道消失，清理临时目录。

仅授权目标 PID 且禁止桌面捕获时，同一可执行文件的另一个进程仍可被读取。独立进程可通过管道调用工具，不能以握手或清单代替 Worker 身份验证。SDK 清理需要内部 `end_session`，其成功不代表撤销进程权限。Host 已对禁用的模态父窗拒绝输入，并核对观察返回的 PID、HWND。此实验未覆盖真实指示器、并发撤销或完整产品通道。Windows 控制继续关闭。

## Windows 首轮本机回归 · 2026-12-28

从远端快进至 `1695d0980`。Windows x64 10.0.26300、MSVC、Rust 1.101.0、Node 24.22.3、pnpm 11.5.0、CMake 3.31.6。以下是基线与本地修改的分阶段记录，没有触发 Actions 或变更仓库必需检查。

- **修改前**。冻结安装、测试前端与 Host 链接通过。27 项通用契约与 87 项 Core 场景按包名和完整用例名匹配目录。实测 ACL、临时凭据、工作树身份、真实清理 Worker、Job 退出恢复、窗口与端口归属、受管 Git、Node 和 npm。本机 Web 运行了两个服务、取消、重启和端口冲突。中文代码页首次编译语音依赖失败，指定 MSVC `/utf-8` 后链接成功，5 项语音单测通过。
- **P20**。将仓库隔离脚本和依赖打成临时 ESM，在 Ubuntu 24.04 WSL2 的 Docker 29.1.3 Linux amd64 引擎执行。两个不同项目使用独立随机标记，复核 HTTP 返回、只读挂载、写层、停止后另一端存活、重建与回收。固定 BusyBox 镜像 4,417,150 字节。Linux 临时目录首次、并发和重启各 466、364、276 ms，Windows NTFS 临时目录各 332、280、284 ms。两轮写层报告 0 字节，残留容器 0。预热引擎和下载未计时。引擎禁用 IP 转发，测试仅覆盖 WSL 内回环。尚未证明 Windows Host 访问、出站策略、引擎崩溃后的实例归属或可分发安装。已移除临时引擎和网桥。
- **P21**。0.28.2 拒绝缺少有效期与空闲超时的测试授权。补齐两项后，使用仅允许健康检查、禁止显示采集的临时清单完成 Host 握手。独立 Worker 在首次读取 SDK 元数据时核对驱动 PID，错误 PID 拒绝进入操作。SDK 与诊断共 20 项通过。无桌面输入和采集，Windows 的生产入口保持关闭。
- **P17**。Windows 大文件读取后曾连续返回系统错误 5，独立夹具在解包后约 6.17 秒首次重命名成功。基础组件目录发布只对拒绝访问和共享冲突限时重试，每次核对目录身份，目标存在时拒绝覆盖。Preview 仍走原有单次发布。目录身份复查无法消除检查与操作之间的所有并发窗口。
- **其他回归**。离线 Agent 与 MCP 合跑首次因编译争用超时，复用写锁助手后 88 项通过。浏览器使用短路径及 IPv4 回环，41 项 Chromium 与 1、1.5、2 倍真实 Web 截图、录制回读通过。对齐 Web 的 0.1.1 版本记录后，15 项打包及 13 项选材、模板与环境测试通过。临时密钥更新验签和篡改拒绝通过。类型检查、全仓依赖检查及 11 项边界用例通过。
- **独立审查**。修正了 Windows 工作流可能掩盖前序命令失败、同名替换目录被临时目录析构清理、旧错误端点夹具缺少 PID 的问题。改用暂存 Worker 进行管道验收。复核未报告剩余阻塞项。
- **复跑**。共同目录 114 项再次匹配。Host 与真实 Tilt 生命周期 21 项通过，文件系统 6 项通用和 4 项 Windows 测试通过。开启 `SDABLE_TEST_CUA_PIPE=1` 后组件测试 6 项通过，包含真实驱动与暂存 Worker、安装复用与卸载、损坏拒绝、占用保护、同名替换保留和 Tilt 发布。各组存在重叠。
- **验收限制**。WebView 启动脚本要求隔离的 GitHub 托管运行器。本轮未做安装器、真实账号、UNC 多用户、语音模型、生产签名、升级及 macOS 原生复测。全量发布框架检查在 Swift 目标清单处因本机无 Swift 停止。没有放行双端发布。

## 当前范围

[18 项逐项核对](remaining.md)列出工程进度、尚缺实现与受控验收条件。

- **合并前**。[20d4cb925 的双端任务和清单比对](https://github.com/sdablehq/sdable/actions/runs/51591878813)均通过。两端逐项比对 27 个通用契约和 87 个 Core 场景，另运行宿主、Agent、浏览器和打包测试。Windows 测的是无签名安装包。
- **合入本地 dev@39a8a5559 后**。macOS 实跑的 114 项与[固定目录](../../../quality/catalog/desktop-contracts.txt)一致。跟随 dev 的规则调整，用“引用不产生归属”替换已删除的旧场景。宿主定向回归通过 162 项、忽略 5 项，另跑 15 项宿主与 Tilt 集成测试，其中包含新增的聊天图片和语音模型用例。另有 22 项 Host 配置与更新、88 项离线 Agent、82 项 Chromium、56 项构建与发布测试通过。各套件有交集。
- **独立复审**。生产更新发现按实际发布源限定平台，Host 与 Tauri 共用该决策。发布工具和客户端共用签名版本校验。Windows 聊天图片在解析文件前检查合成路径，拒绝共享路径、映射网络盘和重解析点。Windows MSVC 目标的文件、进程、凭据、Node 探测、Git 和更新校验六个包及测试通过本机 Clippy 检查。合并后尚未在 Windows 原生执行，不能把上轮双端结果沿用到本轮。

### 在 3c7de2f84 上继续推进的本地验证

- macOS arm64。Host 定向通过 109 项，忽略 12 项。另跑 `pnpm check:components` 的 4 项真实归档测试，涵盖双端 CUA 解包、本机安装与复用、占用保护、损坏检测和 Tilt 目录回读。两套用例有交集。进程监管和更新验证的本机 Rust 测试通过 4 项。
- 发布、组件选材、模板和环境共 11 个文件通过 61 项，包含 pnpm 模块入口、CRLF、草稿重试前置和渠道字段校验。独立运行原生应用身份测试通过 3 项。另用临时签名执行 `node quality/tools/update-signature.ts`，测试签名回执、缺平台、摘要不符、非法字段和损坏字节。没有使用发布密钥。
- 本地 SDK、Shell、Web 多服务启动与回收通过。Docker Desktop 使用已缓存的 Linux arm64 BusyBox，本轮首次、并发和重启分别为 446、361、258 毫秒，写层 12,288 字节，测试容器剩余 0。没有启用 Windows 容器。
- 进程监管、Node 探测、文件系统、凭据、Git 工作树和更新验证六个包及其测试通过 Windows MSVC 目标 Clippy。仅为交叉检查，未在 Windows 编译完整桌面程序或运行新增测试。未触发 GitHub Actions。
- 独立复核后增加监听者易主、管道提前退出、签名来源、清单兼容、双端首次切换和重试保护。Windows 手动验证入口见[开发说明](../../../docs/development.md#双端候选和原生验收)。旧提交的通过记录不计入本轮。

### P15、P17 语音与基础组件交付

- 在 Apple Silicon macOS 上使用现有 811 MiB GGUF、缓存归档与临时签名密钥。通过 `SDABLE_TEST_SPEECH_MODEL` 启用 `pnpm check:components` 的模型用例，5 项实物测试通过。语音覆盖签名清单、发布前不可见、损坏检测、卸载、离线导入和保留原件。两个系统共用一份模型目录。
- 定向 Host 回归通过 85 项、常规运行跳过 8 项。实物套件单独执行其中的组件用例，不叠加计数。聊天、设置、构建与打包通过 48 项。类型、依赖边界、测试边界、契约生成检查及本机 SDK 校验通过。
- 独立复审后，安装复用前校验完整内容，复制首块后可取消且释放写锁。链接目录中的旧模型不归卸载器所有。发布前按文件身份排除覆盖原件，包含硬链接别名。
- 这些证据不覆盖 Windows 原生安装、麦克风、生产目录发布或公网下载。保留[隔离内核与其他专用安装器的边界](../../../docs/development.md#运行时下载清单)。

### P20 与 P21 本机验证

#### 托管内核与窗口校验

- 在 Apple Silicon 上按[组件交付说明](../../../docs/development.md#基础组件交付)设置 `SDABLE_TEST_KATA_ARCHIVE` 和 `SDABLE_TEST_KATA_RUNNER`，用临时密钥运行 `pnpm check:components`。5 项实物回归通过，含 Tilt、CUA 和 Kata。固定归档 596,775,193 字节，解出普通内核文件 16,151,040 字节。验证离线复用、安装与移除互斥、旧缓存保留、拒绝损坏和无签名目录。Swift 编译通过，真实探测拒绝错误长度、摘要、符号链接及排他锁冲突。
- Host 定向回归 123 项通过、13 项默认忽略，另跑 1 项隔离服务配置测试。忽略项中有实物套件覆盖的测试，各组不累加。设置界面 6 项、构建及服务等 33 项通过。暂存 Web 入口已测运行器缺失、不可执行、原生未就绪与有效响应。旧版未知归属的服务按资源管理器现有契约拒绝回收和占用查询，保留原始记录。
- Windows 进程模块及测试通过 MSVC x64 交叉 Clippy。Host 在已验证驱动 PID 的管道上确认嵌入模式，测试覆盖分片、超时、超长和错误绑定。输入目标须匹配已观察窗口，调用前后复核进程代次和窗口归属。Windows 真机运行 `cargo test --locked -p process-supervisor --test windows` 验证可见顶层、隐藏、子窗口、其他进程和退出。设置 `SDABLE_TEST_CUA_PIPE=1` 后运行 `pnpm check:components` 验证真实驱动握手与退出。两者均不授予桌面控制权。
- Apple 实机验收仍需具备虚拟化权限的运行器和隔离测试目录。`SDABLE_TEST_CONTAINER_FIXTURE` 下准备 `a/index.html`、`b/index.html`，两者均含 `/src/main.ts`。在其 `runtime/bundles` 安装已签 Web 包，`runtime/components/kata` 安装同一信任配置下的内核。设置 `SDABLE_TEST_WORKSPACE_WORKER`、`SDABLE_TEST_TILT_ENTRY` 和 `SDABLE_TEST_NODE` 后，在测试构建环境执行 `cargo test --locked -p sdable-desktop --lib live_tilt_two_tricycle_containers_keep_workspaces_and_stop_isolated -- --ignored`。用两份带独立标记的临时项目入口确认挂载归属，并核对依次停止时的内核占用状态。本轮未启动虚拟机，未发布目录，未操作 Windows 桌面。

#### 先前验证

- `node quality/tools/container-isolation.ts` 在 macOS arm64 的本机 Docker Linux 引擎运行。脚本要求已缓存固定摘要的 BusyBox 镜像，缺少时不会拉取。镜像 1,911,167 字节，首次、并发、重启到 HTTP 就绪各为 462、179、149 毫秒。非特权只读挂载与临时数据隔离通过，结束后测试容器为零。单次测量不含引擎启动与拉取，不能证明 Windows 或 WSL 的隔离和性能。
- [上游 0.28.2](https://github.com/trycua/cua/releases/expanded_assets/cua-driver-rs-v0.28.2) 有 Windows x64 发行包。核对 ZIP、五个 PE 文件及 npm 客户端绑定。Windows 只验证了物料，尚未运行驱动。Tauri Preview 仍只在 macOS arm64 构建。
- `pnpm check:components` 使用临时签名及真实归档，跨 TypeScript 与 Rust 验证生成目录、签名校验、按平台解包、占用保护、离线复用和卸载。原始压缩包只进入本机缓存。未操作用户桌面。
- Host 定向测试通过 79 项，默认忽略 7 项。上述脚本另跑 4 项并通过，其中 3 项是被忽略的真实归档测试，1 项与定向测试重叠。没有执行依赖正式签名材料的 Tilt 启动及 3 项 Preview 发布升级测试。验证了无可信归属目录保留、占用拒绝、旧版同摘要 CUA 在归档离线时补收据。
- 本机另通过 33 项构建、配置与界面测试和 4 项单独的 Preview 打包与 SDK 测试。用 Windows x64 归档及一次性密钥生成候选目录，核对架构、文件、版本地址、签名与跨组件拒绝。独立复审再次检查了卸载、锁冲突、迁移、可配置的本地归档路径。未触发线上任务，未发布生产目录，未在 Windows 真机运行。

### 之前各轮的修复记录

修正 Windows 的绝对路径夹具后，[Windows 原生任务](https://github.com/sdablehq/sdable/actions/runs/51564441499/job/159367642929)跑完 87 项 Core 用例。该次另有 Job 断言失败。后续测试按后代的 PID 与创建时间辨认进程，并允许系统控制台辅助进程存在。最后一个 Job 句柄关闭时以挂起进程已退出且业务标记未生成作为判断依据。

[030f0d273 的 macOS 任务](https://github.com/sdablehq/sdable/actions/runs/51571161159/job/159389953241)通过。当轮 Windows 暂存 Web 服务测试失败，后续运行中断。

[5ff0b0a70 的 Windows 任务](https://github.com/sdablehq/sdable/actions/runs/51577601237/job/159411575406)通过共同清单、实际 Job 重开、Web 生命周期、Chromium、模拟语音、临时更新签名与无签名安装。该轮 MCP 测试退出、打包工具选择与宿主测试编译失败，macOS 排队取消。后续将协议助手和诊断输出纳入宿主验证。

[6d1c0b8c0 的 macOS 任务](https://github.com/sdablehq/sdable/actions/runs/51581926208/job/159425993757)通过。[Windows 复跑](https://github.com/sdablehq/sdable/actions/runs/51581926208/job/159438951011)通过打包、Agent、浏览器及共同清单。宿主单元测试已完成编译，执行前加载失败。后续为 MSVC 库测试链接应用相同的公共控件清单。

本机 macOS 已通过 88 项离线 Agent、41 项 Chromium、12 项打包、1 项浏览器物料、4 项模拟语音和真实 Tilt 停启测试。两种平台的最终记录请按提交号查看 [Desktop contracts](https://github.com/sdablehq/sdable/actions/workflows/desktop-contracts.yml?query=branch%3Acodex%2Fwindows-macos)。只有两端原生任务及汇总均通过的提交才算双端通过。

## 历史记录

以下各轮中的限制与数字只描述当时的提交。当前支持范围见上表链接。

### 功能提交 f67660979

[macOS 桌面任务](https://github.com/sdablehq/sdable/actions/runs/51545373956/job/159304194119) 已通过。[Windows 原生任务](https://github.com/sdablehq/sdable/actions/runs/51545373956/job/159304194103) 已通过，含修复后的真实 ACL 检查，验证私有文件只向所有者和系统授予权限且不继承其他条目。两端的构建、工作树清理子进程、测试环境启动、WebView 渲染、IPC、Shell 脚本和两次 Web 录制回读均已执行。macOS 本机完整 Core 默认运行 1,237 项通过。单独执行默认忽略的十万与百万条历史分页用例也通过。

[Windows 桌面任务](https://github.com/sdablehq/sdable/actions/runs/51545373956/job/159304194169) 通过了 NSIS 测试安装、PE 架构及资源检查、已安装宿主重开、WebView IPC 和卸载检查。只在临时 Windows Server 2022 运行器中使用无签名调试包，没有上传安装包。签名安装、真实用户升级、回滚及卸载后的用户数据保留仍须独立验证。

该轮 macOS 共享任务在启动步骤前被取消，Windows 在安装验证后的包管理器收尾阶段长时间没有进展。另在本机 Apple Silicon 上使用相同的七组收集脚本，逐项核对 Windows 原生日志，25 个包名及用例名全部一致。工作流改为每个系统使用同一台临时运行器完成共享和桌面检查，Node 24 和 pnpm 11.5.0 版本不变。只有汇总任务成功才能证明整轮远端通过。

### 先前各轮与修复过程

- [Windows 共享与平台测试](https://github.com/sdablehq/sdable/actions/runs/51540985255/job/159289727959) 通过。七组共 25 个共同用例，包括 7 个工作树用例。另测目录替换、嵌套仓库、联接点、文件占用、凭据写读删除、Job 后代和激活失败、真实 Node 与 npm、写锁和 3 个 Core 存储场景。
- [Windows 桌面构建](https://github.com/sdablehq/sdable/actions/runs/51540985255/job/159289728159) 完成冻结安装、类型校验、前端构建、隔离系统 Git 后的受管 Git 操作、宿主链接和真实清理工作进程。首次启动的 WebView 通过 IPC 报告 Inspect 阶段 90513，发现应用数据库仍用只读文件句柄刷盘，已改用原生文件和目录同步。
- [修复后的 Windows 桌面任务](https://github.com/sdablehq/sdable/actions/runs/51542576636/job/159294926944) 全部通过。WebView 已出现应用外壳并经 IPC 返回测试环境配置。实测 0.37.7 版 Tilt 和 236 条声明、服务脚本中的中文与引号、无容器静态页面截图及滚动高度。此轮尚未包含录制回读。
- 同一提交 `ee9b139f0` 的 [macOS](https://github.com/sdablehq/sdable/actions/runs/51542576636/job/159294927338) 与 [Windows](https://github.com/sdablehq/sdable/actions/runs/51542576636/job/159294927504) 原生测试均通过。从两份日志取出的 25 个共同用例名称排序后一致。该运行的 macOS 桌面任务当时仍在排队，不能记作整条流水线通过。
- [Windows 进程专项](https://github.com/sdablehq/sdable/actions/runs/51543890258/job/159299267567) 的 4 个单元和 3 个 Job 集成用例通过，其中用仍存活的外部进程模拟 PID 已复用，验证错误归属被拒绝并验证重复停止。此任务另有 ACL 测试受 PowerShell 模块加载阻断，已将权限读取改为直接调用系统接口。P09 对应监管原语。跨宿主重启恢复仍属 P10 和 B01。
- [macOS 早期契约测试](https://github.com/sdablehq/sdable/actions/runs/51536643419/job/159275495909) 通过。后续本机 macOS 并发复测 Git 和进程共 20 项通过。另一次首次安装、升级恢复、Git 缓存与进程回归 49 项通过，2 项需要独立数据库副本等条件而忽略。两组存在重叠。原先两次跨工作区缓存失效由测试共用 Git 实例引起，已分开测试实例，保留缓存断言。
- 本机已验证 Windows x64 的 Rust 交叉检查、真实 macOS 受管 Git 和 Tilt、脚本参数及非零退出码。Web 测试启动本地静态站点，验证 540 × 900 全页截图、页面变化、两次 HTTP 录制和回读。受管服务、容器与原生自动化单列验收。

本机 macOS 已链接测试环境的宿主并以真实清理子进程验证错误文件身份会被拒绝、正确身份可回收且保留 Git 元数据。脚本和质量规则测试 51 项通过。默认测试配置排除的受管 JSON、文件发布与 Shell 测试另行运行，3 个文件共 10 项通过，含提交状态未知后的恢复。独立复审已复核第二轮四处修改。

## 初期基线与本机复测

| 检查 | 实际结果 | 证明范围 |
|---|---|---|
| `pnpm check:architecture` | 通过 | 全仓受检作用域与首批平台规则 |
| `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project quality quality/cases/scripts/dependency-boundary.vitest.test.ts` | 10 项通过 | 初次新增反例发现带条件的 use 被漏检。修正语法访问器后重跑通过 |
| `pnpm exec tsc -b quality/tsconfig.node.json --pretty false` 和 `pnpm typecheck` | 通过 | 起初 NodeNext 不能解析会话类型依赖，补全 sessionMessage.ts 和 structuredInput.ts 中两处类型导入后缀。无运行时行为改动 |
| `cargo test --locked --offline -p node-runtime-probe -p agent-transport -p process-control -p preview-integration-protocol -p writer-lock -p native-filesystem -p process-supervisor` | 21 项通过 | Node 7，传输 4，取消 1，预览协议 1，写锁 2，文件 4，进程 2。新建的 4 个 Node 共同用例含注入输出，未在 Windows 启动 npm.cmd |
| `cargo test --locked --offline -p sdable-core --lib openspec::gateway` | 5 项通过 | 原有显式 CLI、隔离搜索路径、工作目录和环境约束 |
| `cargo test --locked --offline -p sdable-core --lib node_runtime` | 22 项通过 | 入口选择、恢复、超时、发现、诊断与版本处理 |
| `cargo test --offline --locked -p sdable-core --test native_storage` | 3 项通过 | macOS 实际完成创建、替换、删除及重启确认，容量检查区分空间不足和路径不存在 |
| `cargo test --offline --locked -p sdable-core --lib` | 最终默认并发运行 1,237 项通过，0 失败，1 忽略 | 含临时文件替换反例。原有生产规模数据库测量用例默认忽略，此前单独筛选的 Core 单测也计入全量 |
| Host 定向回归 | 81 项通过 | test 构建上下文，使用既有本机托管运行物料，覆盖 runtime_log、preview_capture_files、acp_process_tree 和 acp_process。含启动回滚后会话可重试的反例。未运行其他 Host 场景 |
| `cargo clippy --locked --offline -p native-filesystem -p process-supervisor --tests -- -D warnings` | 两个目标通过 | macOS 本机及增加 `--target x86_64-pc-windows-msvc` 的交叉检查 |
| Vitest 构建与发行脚本 | 4 个文件共 9 项通过 | 一次与 Host 编译争用 Cargo 锁导致超时。改用独立 Cargo 目录，重新构建写锁助手并通过原时限 |
| `node quality/checks/check-quality-boundary.ts` | 通过 | 补了基线 structured_input 单测文件所缺的测试标记。单独运行源码行数检查，基线另有 9 个未改动文件超限，本分支新增超限为 0 |
| [CI](../../../.github/workflows/desktop-contracts.yml) 本地演练 | 六组共 16 个共同用例。相同清单通过，删掉一个 Agent 用例后 diff 拒绝并列出差异 | 从 YAML 提取实际收集与比对命令，在临时目录执行。使用本地 Cargo 清单和独立编译目录，指定运行器系统为 macOS。对照清单均来自同一台 Mac，不是 Windows 结果 |
| `openspec validate support-windows-macos --strict` | 通过 | 通过现有本机托管 OpenSpec 入口校验纯工程变更，未修改 Current Spec |

有一次默认并发 Core 全量运行中，`project::tests::manifest_writer_rejects_stale_and_corrupt_sources_without_overwriting_them` 未得到预期的 `ProjectControlConflict`。当时断言未打印实际返回值。项目相关 28 个场景串行通过，最新测试二进制单独连续执行该场景 50 次通过。随后默认并发完整复跑也通过。未改动断言或加入自动重试，尚未确认这次失败的原因。

## 本轮交付与独立 CR

| 位置 | 已实施 | 验证重点 |
|---|---|---|
| [目标清单](../../../tooling/build/src/desktop-target.ts) | 统一下载依赖、声明、工具路径、资源目录与更新键。Preview 缓存含目标，合并目录按产品、平台和架构替换 | 构建与发行四组测试覆盖不支持的组合、缺文件、目录重复、保留其他平台和重复发布。Windows 更新键仅用于目标映射，正式清单在安装器及目标核验接入前拒绝输出 |
| [文件适配器](../../../crates/filesystem/src/lib.rs) | Unix 保留设备号及 inode。Windows 以卷序列号和完整 128 位文件标识生成带版本的项目回执，拒绝重解析点。工作树回执另属 B02 | 长路径、中文、空格、换行、已有目标、目录链接及同名文件替换。身份检查无法消除所有路径并发替换窗口 |
| [进程监管](../../../crates/process-supervisor/src/lib.rs) | macOS 保留原有进程树观察。Windows 先挂起，再绑定独立 Job，核对初始线程后激活。正常关闭沿用原有授权 | 共享场景验证非消费式退出观察和启动失败。Windows 专属用例覆盖父进程先退、立即派生、超时、分组隔离、激活失败和清理重试 |
| [存储集成](../../../crates/sdable-core/tests/native_storage.rs) | 两端运行实际 Core 的写入、替换、项目创建、删除和重启回执 | Windows 目录预检失败时，测试验证修改前拒绝和无待处理删除回执。它只能证明安全拒绝。放行 P07 必须在 Windows 上实际走完成功路径 |

独立审查先审查 `8bcd774e5..694c94d77`，再复核修复。末次只读复核确认数据库句柄与进程回滚问题均已修正，未发现新增阻断项。具体改动如下。

1. 目录同步改在创建、发布和删除前检查。Windows 对目录使用带写权限的句柄并先尝试同步。已创建的 SQLite 数据库和采集文件也使用可同步的文件句柄。提交后同步失败仍报告结果不确定。
2. Windows 私有文件在创建时设置受保护的 ACL，权限给所有者与系统，缺少持久 ACL 能力则拒绝。真实机器上仍需验证账户和文件系统组合。
3. 写入保留原始句柄，发布前、发布后及清理前复核身份。故障注入移走临时文件并放入同名替代品，校验替代品未被发布或误删。
4. 暂不开放 Windows 安装器更新清单。文件后缀和签名注释不能证明安装器来自可信构建，也不能证明它的目标架构。
5. Windows 进程回滚不能确认退出时，向 ACP 返回子进程、Job 和原始错误。登记后重试清理。已确认清理的失败启动跳过业务退出码判断和 Provider 正常关闭通知，允许会话重试。

## 早期独立复审与当时的剩余条件

工作树删除前先检查嵌套仓库，凭据超时不再携带子进程内容，Windows 管道在拥塞时限时取消。强停必须核实子进程句柄的 Job 归属。无法跨进程重启验证的工作区恢复与持久 Preview 服务在启动前拒绝。服务探测与启动使用相同的 Shell 校验。Windows 录制与运行状态通过写锁助手同步父目录，提交结果未知时保留原有隔离和重读流程。

排查启动故障先看任务名及阶段。未收到页面入口时检查测试服务端口 1420 和 WebView 环境。进入 Inspect 后核对数据目录权限与持久化错误码。保留原始数据库和恢复回执，不删除锁文件或重放结果未知的命令。公开报告仅附已脱敏的阶段、数字错误码和提交号。

本分支仅触发只读权限的构建与测试。尚需真实共享卷与账户权限、跨重启进程所有权、四种 Provider 登录与业务闭环、原生桌面交互、隔离后端、签名安装与升级回退证据。未更改仓库必需检查、发布密钥、默认分支或正式发行物。
