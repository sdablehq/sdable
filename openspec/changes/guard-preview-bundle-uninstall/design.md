# Preview 独立回收与单版本 Bundle 交付方案

状态：运行占用 Requirement 已 Current，其余仍 Proposed；本轮有界推广见 [promotion.md](promotion.md)。历史方案状态：2026-10-03 按用户确认收敛为通用受管进程、私有目录与正常级联退出；产品约束由本 Change 的 delta 定义。此前方案及实施结果保留历史语义，不证明新范围已验证。

## 1. 目标与边界

Host 管理每次 Preview 已直接登记的进程组、辅助执行单元和私有运行目录。Bundle 负责配置、命令、环境、readiness 以及运行器内部资源的正常关闭。普通停止先通知再等待，超时服从既有正常与显式强制策略；异常终止后未登记且脱离进程组的后代零残留不作为要求。

已登记运行即使 Bundle、manifest、Node 入口或可选控制材料缺失，Host 仍能核验并通知存活进程退出。完成条件限于已登记执行单元及本次操作要求的目录处理。未知 PID 身份、仍存活的已登记单元和目录删除失败仍需报告并可重试；不通过名称扫描猜测归属。

运行停止、所属生命周期允许的目录删除、Bundle 安装材料卸载仍是各自已有操作。停止不自行删除源码、Workspace 或正式 Evidence，也不改变 Human Definition、Ready 或 Accept。安装事务保持第 6 节的既有范围，不在本轮重写。

## 2. 问题归集与统一修法

| 表现与触发 | 已确认的责任问题 | 本轮处理 |
| --- | --- | --- |
| 未安装 Web Preview 的 App 也构建、包含 Swift Containerization | `build-app-runtime` 和 Tauri resources 为 Host 容器清理器提供常驻副本 | 删除基础 App 入口，运行器仅进入 Web Bundle |
| Host 停止通用进程后还解析容器身份并执行专用 cleanup | `resource_owner` 接收 `spawnProcess.container`，调用 `container_resource::cleanup` | 删除执行字段、适配器注入和专用回收；只通知与等待已登记进程组 |
| 容器实例文件在共享 runtime store，无法随运行目录处理；迁入复用运行目录后，残留 initfs 会阻止新代次再次解包 | ContainerManager 的默认 root 同时承载镜像与实例；Host 新代次复用目录，不负责解释运行器临时磁盘 | 使用公开的 ImageStore 注入和 create(image:)；共享镜像保留原缓存，获准启动的运行器重新准备自己的私有实例目录 |
| Playwright 创建独立 Chromium 进程组 | 进程组信号范围与库持有的生命周期不同 | 复用 worker EOF/finally/browser.close 与 Playwright 的 SIGTERM 关闭，正常级联验证，不新增启动器或后代登记 |
| 历史资源记录缺失或身份未知 | 不能从目录存在推断有效进程身份 | 保留现有精确历史读取及拒绝语义，不在本轮猜测转换用户数据 |

文件责任先收敛再并行：Host owner 删除执行/清理分支并保留历史格式；Bundle runtime 管 Swift、运行目录及交付；主任务连接 Host caller、Spec 与 Catalog；验证任务只编辑集成和打包测试。无关发现只记录。

## 3. 成熟能力与最小取舍

- Playwright 的公开 `handleSIGTERM` 默认开启，现有 browser worker 已在输入 EOF 后经 finally 关闭上下文和浏览器。采用这条正常退出能力，不改变浏览器协议或启动方式。[Playwright 文档][4]
- POSIX 进程组与已有 Host 的 PID/启动时间核验、WriterLease、登记后放行、有限等待直接复用。正常退出不会因缺包自动获得 SIGKILL 权限。
- Containerization 0.40.1 的公开 ContainerManager(imageStore:) 与 create(image:) 允许共享源镜像而将可写实例放在另一个 store 下。内核继续是显式传入的共享路径，不复制容器框架或新增缓存管理层。
- systemd 的先请求正常停止、再按策略处理超时的责任分工可参考；当前 macOS 实现不引入 cgroup 等价承诺、launchd 服务目录或完整进程收容机制。[1][2]

这次取舍降低异常后的回收保证；它不删除对已登记进程的身份核验，也不把发送信号当作进程退出证据。

## 4. 唯一责任分工

| owner | 本轮责任 |
| --- | --- |
| Core / RuntimeStore | 既有 Attempt、Service、Basis、业务准入与权威运行投影 |
| Host Preview 编排 | 既有租约与依赖逆序停止、聚合已登记执行单元、错误与重试 |
| Host resource_owner | 通用直接进程登记、进程组身份核验、退出通知、等待及运行归属；不接收容器实例 |
| Web Bundle | Swift Containerization 运行器、共享镜像/内核使用、私有实例目录、浏览器与内部资源正常级联关闭 |
| Tauri Bundle | 本机应用及自身原生辅助程序的技术接入与正常退出 |
| Bundle Registry | 已验证安装材料、活动版本及既有升级/卸载事务 |

Host 提供已有通用执行协议，Bundle 把自身配置转成 command/cwd/env/logPath。资源执行协议升为 v2，旧 v1 和 container 字段在启动前拒绝；Service 配置的 appleContainer 类型仍有效且继续由 Bundle 解释。此执行协议版本独立于持久记录版本。

## 5. 最小运行与退出合约

### 5.1 登记与目录

继续使用既有 Project、Attempt 或启动测试、Service、generation，不新增产品实体或状态。直接进程在登记门闩后创建，实际身份持久成功后放行；失败时由持有真实句柄的 owner 关闭。未放行时控制通道关闭使等待进程退出，缺少 readiness 不重放启动。

本次可回收的容器磁盘、临时文件及浏览器临时 profile 位于所属运行目录。新代次沿既有 Host 准入确认已登记前代执行单元已结束后，Web 运行器重建其 `containerization` 子目录，避免临时 initfs/实例磁盘阻止显式重启；该准备不清除父目录日志或 Workspace。共享镜像、内核、源码与正式 Evidence 维持原有独立归属。浏览器 worker 通过通用 TMPDIR 环境使用该运行目录，无须改变 Playwright 启动协议。

### 5.2 正常退出、强制与删除

统一顺序为关闭新增工作准入、通知直接运行进程、等待运行器内部级联关闭、按当前动作策略处理超时、结算已登记执行单元。现有通信 worker 使用 EOF，普通进程使用 SIGTERM；运行器再关闭自己持有的浏览器、容器和连接。不能在通知后立即强杀负责清理的运行器。

Host 不再解释容器实例、不调用专用清理 CLI、不为运行器内部后代建立另一份登记。已登记进程组仍未退出或发生真实目录错误时保留失败与重试；运行器异常死亡后未登记的逃逸后代不进入本轮成功条件，也不能声称它们已被验证清除。

停止保留既有日志/历史策略；已授权删除先关闭已登记执行单元再删除其私有目录。共享目录与其他 Preview 不受影响。正常应用退出宽限到期返回待关闭，显式停止与强制退出各自保留既有授权策略。

### 5.3 按需交付与缺包

Web 运行器在已验证 Bundle 根的 `preview-host/sdable-preview-host`。Web Bundle 构建准备 Swift 与对应来源说明；基础 App 不再构建或打包该二进制。探测显式传递所属 runtimeRoot，不回退到 App 内或旧开发 adapter 路径。

材料缺失只使新启动和材料依赖操作不可用。停止已有运行使用 Host 已保存的身份和存活进程已有的退出处理，不重新加载该 Bundle。若运行器此前已经异常消失，则按本轮限定的直接进程与目录范围结算。

## 6. 单版本安装与升级事务

### 6.1 版本事实

Bundle Registry 拥有一个版本化安装记录：唯一活动 `id/version/digest`，以及未结材料操作恢复所需的原版本、候选和待退役材料身份。使用现有 ManagedJson / WriterLease / 原子发布能力；不新增数据库、停止范围授权或排空状态。

活动引用选择材料；签名和 manifest 验证材料身份。两者由同一 Registry 对外生成 `PreviewBundleVersionState`，不能分别成为版本真相。旧目录的存在或版本号高低不再自动赋予运行资格。

新包先在同一安装根内完整下载、验签、解包、验证并持久化。活动引用与发布结论在所属安装记录的同一原子更新中提交；禁止把跨多个目录的 rename 宣称为原子事务。提交后才退役旧目录。安装记录不可读时不得扫描目录猜当前版本，但 Preview 回收仍不受阻。

### 6.2 升级资格与按钮说明

升级和卸载复用 Preview owner 的同一只读占用查询。目标 Bundle 被准备中、启动中、运行中、停止中或清理尚未确认的 Preview / 启动测试引用时，升级入口禁用。包含已登记但未打开 Project 的资源；不为此激活所有 Project。其他 Bundle 的独立运行不构成目标 Bundle 的占用。

2026-10-06 扫描边界修订：当前运行由 `ProjectDataPaths` 路由到各 Project 的 `data/resources/runtime`。占用查询只合并已激活 Project 的运行快照与资源根，以及未打开的已登记 Project 的资源根；Service 与 Tilt 仍由原 owner 查询。删除全局 `preview-runtime` 的占用扫描参数及 Host 状态字段。这个全局路径仍用于共享 Bundle 材料和缓存，其中遗留的 `attempts` / `tilt` 不再作为当前运行事实；查询不转换或删除这些目录。项目根内未知归属、失败与未结算资源继续遵守原拒绝规则。

升级按钮附近持续显示原因，例如：“此环境包仍被预览或启动测试占用，请先停止并完成清理后升级。”不能只放在禁用按钮的悬浮提示中。读取占用失败时显示“无法确认使用状态，暂不能升级”，同时保留可操作诊断。列表、详情和已打开的确认入口遵循同一投影。

用户通过原 Preview / 测试入口完成停止；全部相关 owner 确认释放后，Host 失效通知或回读更新资格，按钮在其他升级条件也满足时恢复可用。界面不根据点击停止、单个 Service stopped 或文件缺失提前放行；恢复可用也不自动执行升级。

### 6.3 顺序、锁与取消

1. Human 请求升级；Host 重新校验候选及目标 Bundle 占用。有占用、未知占用或使用冲突时拒绝，保持当前运行和安装。
2. 复用既有 Bundle 独占使用锁，在锁内重验无占用；新启动及重新冻结继续经过同一材料使用边界。
3. 保持交付操作排他，下载并验证新材料，再提交唯一活动新版。升级全过程不调用 Preview stop、取消测试或 Agent 的接口。
4. 按操作记录回收旧材料，释放使用锁并返回结果。下一次 Preview 启动仍由 Human 或 Agent 显式请求。

若启动先接纳，其占用使升级失败；若升级先获得交付排他，新启动在创建资源前返回操作进行中，不能用旧材料穿越切版。复用现有锁粒度和失败返回，不新增跨运行停止编排或持久排空门禁。资源回收不加载 Bundle，仍可执行；不能持有 RuntimeStore 锁跨下载或进程等待。

发布前失败或取消保留旧安装，删除仅属本次操作的暂存材料；不改变任何运行状态。发布后取消不能成为回滚许可，仍对同一提交结果核对并保留待退役项。重试复用原材料操作身份，且升级准入仍须重新检查。

### 6.4 故障与重启恢复

| 故障点 | 活动版本 | 运行与材料处理 |
| --- | --- | --- |
| 目标 Bundle 有占用、占用未知或新启动先接纳 | 旧版 | 拒绝升级并解释原因，不停止运行、不准备发布 |
| 下载、签名、平台或完整性验证失败；发布前取消 | 旧版 | 清理仅属本操作的暂存材料，不改变运行 |
| 检测候选变化或另一个使用者仍持锁 | 旧版 | 拒绝并刷新候选 / 操作状态，不采用旧候选或强制接管 |
| 活动引用提交前中断 | 旧版 | 恢复核对材料操作；显式重试重新检查无占用，不自动停止或启动 Preview |
| 活动引用提交结果不确定 | 由记录复读确定 | 不靠返回码、最高目录版本或 UI 猜测；未确认前阻止新材料使用 |
| 新版已提交，旧目录回收失败 / 中断 | 新版 | 旧目录不可用于运行，保留该操作的退役项；明确显示新版已生效但清理未完成，不回滚 |
| 全部成功但响应丢失 | 新版 | 复读并结清同一操作，不能重复安装或启动 Preview |
| Bundle 被外部删除 | 已记录身份保留但材料不可用 | 新启动拒绝，Host 资源回收和状态读取继续可用；不把缺包当已停止 |

恢复只处理已接纳材料操作的精确范围，不引入运行停止权限。已经确认发布、仅旧材料退役失败时，新版仍是可用的唯一活动版本；重试只处理原待退役材料，不能触及后来建立的新运行。提交事实无法确定时才保持新材料使用拒绝，直至核对完成。

### 6.5 卸载与再次启动

卸载继续使用同一只读占用投影和锁内回查，有占用拒绝且不停止运行。用户于 2026-10-02 确认的原则是：活动身份移除前失败保留完整原安装；活动身份移除与所属待清理材料在同一原子记录提交后，Bundle 保持未安装，物理清理失败不回滚，按原操作身份恢复。递归删除开始前必须已有该提交事实，不把部分删除后的 rename 回去称为完整恢复。

复用 Registry 的既有材料操作与退役恢复；卸载没有新候选材料，活动引用为空即表达已卸载，不另建清理队列或第二安装状态。Settings 的待清理状态由 Host 从该记录推导。显式“重试清理”只重试已登记材料，不复用有权移除当前活动安装的请求，防止旧页面误卸载后来安装的版本。删除完成但结算写入失败时，下次恢复核验材料已不存在并补齐结算。

缺包不释放运行占用；整组运行资源清理确认后才释放。材料卸载与恢复不触碰项目配置、运行资源及历史事实。

下一次显式 start 使用当前服务配置和唯一活动 Bundle 校验。配置不兼容则明确要求编辑 / 重建，不迁移、降级或加载已退役旧包。复用已选目标、同一 Attempt / Workspace、runtimeRevision 和 Basis digest；只有完整旧图确认清理后才能建立新运行基础。既有历史 Bundle 身份、Capture 和 Human 决策不改写，空目标与默认目标规则不变。

## 7. 历史数据与替换边界

持久 resource-owner schema v1 的布局与既有状态不变量保持。历史 container 与 imported.legacy_container 字段只由历史格式读取器验证既存事实；新准备与启动不产生容器身份，成功停止沿用原先清空进程/容器字段的结算行为。没有数据重编号、启动时自动转换或用户数据删除。

旧 `resourceAdapters`、spawnProcess.container、Host adapter 路径及 Swift cleanup 子命令删除。旧资源执行协议 v1 明确拒绝，不保留双轨执行。已有准确历史来源读取与新的执行协议是不同边界；历史记录不能触发旧容器清理代码。

本次最初报错所涉 ownerless settled 记录仍需单独、基于真实来源的恢复判断。本轮不从 service.json 或 settled.json 猜造进程归属，不把源码替换宣称为用户现场已经恢复。

## 8. 实施与验证

有限批次为：更新 Spec/coverage 与共同执行协议；并行收敛 Host owner、Bundle runtime 和测试；统一调用方、交付与 Catalog；执行验证并审查旧入口残留；一个边界清晰的 commit 收束。任务状态见 [tasks.md](tasks.md)。

验证覆盖通用启动/登记失败、正常级联退出、允许的超时强制、PID 身份不符、重试、缺包停止、目录及相邻运行隔离。级联测试中的子进程使用独立进程组，证明它由运行器通知关闭，而非恰好收到 Host 的同组信号。打包验证基础 App 无 Web Swift、Web Bundle 有完整运行器、Tauri 专属辅助材料保持。

原生容器、真实浏览器和真实绑定 Agent 路径分别记录。测试编译、单元/fixture、原生执行和 Agent 证据不得互相替代；未执行部分明确保留。异常强杀后的任意后代零残留不在验收范围。旧安装事务的历史结果保留原语义，不借本轮更新宣称其全部完成。

## 9. 来源与实施定位

- [Host Bundle 调用与回执](../../../apps/desktop/host/src/service_bundle.rs)
- [冻结 Bundle 入口解析](../../../apps/desktop/host/src/preview_bundle/service.rs)
- [Host 运行资源 owner](../../../apps/desktop/host/src/resource_owner.rs)
- [Host 进程所有权](../../../apps/desktop/host/src/control_plane/process/ownership.rs)
- [Bundle 通用执行客户端](../../../packages/service-runtime/src/process-group.ts)
- [容器执行](../../../previews/web/src/container.ts)与[Web 容器运行器](../../../previews/web/native/Sources/SDablePreviewHost/main.swift)
- [产品方向](../../../docs/refactor/product-principles.md)与[存储兼容 Current](../../specs/storage-compatibility/spec.md)

[1]: https://github.com/systemd/systemd/blob/main/man/systemd.service.xml "systemd 服务停止语义"
[2]: https://github.com/systemd/systemd/blob/main/man/systemd.kill.xml "systemd 进程集合终止"
[3]: https://nix.dev/manual/nix/2.34/package-management/garbage-collector-roots "Nix 引用与依赖保留"
[4]: https://playwright.dev/docs/api/class-browsertype#browser-type-launch-option-handle-sigterm "Playwright 正常信号关闭"


## 配置页占用查询的资源读写边界（2026-10-15）

配置页 Bundle 与 Tilt 查询共同进入公开占用投影，原 `run_settled` 以 `ManagedJson::open` 获取资源写租约，导致纯读取参与排他竞争。只读投影改由 owner 的 `observe_run_settled` 观察已提交记录；服务重新冻结与关闭完成确认继续使用原排他 `run_settled`，不能把观察结果当命令授权。

只读观察直接复用 `read_current`、既有 Schema/路径/作用域验证和 revision，不添加缓存、全局锁或持久状态。每轮按 main → helper 集合 → main 读取并核对 main revision/generation，再比较两轮 main 与有序 helper 集合的 revision/路径。任何观察到的变化保留占用；真正读取或格式错误由资源 owner 的既有错误工厂传播。只有稳定观察且 main、所有 helper 均 stopped 才释放占用。旧代 stopped helper 允许保留为历史事实；旧代未 stopped helper 继续占用。同代 helper 必须匹配 main 作用域，该校验与既有关闭/资源观察共用。

这是一份有界观察快照，不承诺观察返回后资源不再变化。实际 upgrade/uninstall 仍在 Bundle 排他使用锁内用同一公开规则重查，资源 prepare/spawn/stop/close_helpers/删除仍保留其原写入保护。查询不写用户配置，也不写资源运行事实。


## 2026-10-15 有界推广与工程收束授权

用户在已披露 Host 测试编译的三组29条基线诊断、既有 source-size 失败及未执行范围之后，明确要求“合并init并推广current”。本轮据此将完整“Bundle 卸载资格由 Host 运行占用投影”Requirement（7条 Scenario，含本次2条）移至 Current；其余 Change 继续 active。此前“未推广 / 等待验证通过后提交”的记录保留为当时状态，最新范围和工程收束依据见 [promotion.md](promotion.md)。这项授权不将测试失败改为通过，也不补足原生、真实 Agent 或 Human Accept 证据。
