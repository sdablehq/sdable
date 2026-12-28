# 同一个 Sdable，两套原生实现

[范围](proposal.md) · [参考实现](references.md) · [工程约束](engineering.md) · [迁移清单](tasks.md) · [验证](verification.md)

首批目标是 Apple Silicon macOS 和 Windows x64 原生桌面。两端运行同一份会话、工作树、定义确认、预览与验收规则。允许系统操作方式、安装包和可选运行环境不同。先交付不依赖容器的核心工作流，再分别验证隔离执行与窗口自动化。Windows 基本使用无需 WSL。Intel Mac、Windows ARM64、跨机器搬迁活动项目不在首批验收范围。

## Windows 选配能力的信任边界

P21 的 SDK 由 Host 在专属 Job 内启动，继承管道只承载一个租约。安装锁、目标 Job、PID 与 HWND、进程代次和临时截图目录由 Host 约束。工具调用不能指定驱动、策略、传输端点或截图文件。撤权先中断工作进程，清理再进入既有实例操作锁。已经送达应用的输入无法回滚，拒收迟到结果且不自动重试。原 macOS 运行时保留现有连接和授权方式。

P20 试验限定在独占引擎。只有受信任的所有者持有引擎配置。服务不发布容器端口。中继持有单代凭据，客户端在同一条连接上通过已登记进程的 IPC 核验对端。容器内部复核 PID 命名空间后才读取请求或请求正常退出。创建意图、容器 ID、运行回执存放在挂载外。状态不明时保留记录，不凭名称或标签接管。普通项目不得选择试验后端。

Windows 会话绑定同时检查 Job 票据和目标进程创建时间。主进程兼任应用时，在确认活动票据和映像后将监督器回执映射到进程创建时间。窗口必须可见、启用且能激活。多个候选窗口一律拒绝。Windows 接入模板只在首个 WebView 就绪后启用本地固定应答。Host 前后核对监听进程、启动代次和唯一可输入窗口。macOS 保留 WDIO。状态接口不解析命令，输入仍需独立租约。

Windows 隔离控制器在启动 Worker 前写入运行所有者记录。只有已登记的同代 Job 成员可以绑定。恢复时可信父进程从运行根目录重新构造票据，要求 Job 已退出且代次相同。停止主进程与结清外部资源分开判断。未结清时禁止换代、释放占用或删除目录。应用层保留回收责任，资源管理层无需调用容器引擎。

快照先写入预备目录。创建前先持久化计划，随后将待执行记录原子改名为创建意图。若创建后客户端未收到容器 ID，必须在原引擎找到唯一匹配的创建事件，核实完整 ID、代次、随机标记、镜像、挂载与隔离策略，并确认从未运行，才允许按该 ID 普通删除。历史缺失、身份冲突或策略变化均保留现场。

Windows 审批期间释放实例锁。收到明确许可后重新检查会话、资源、目标与策略。审批对象不能由 IPC 构造、复制或重复消费。只有与二次读取的策略及目标一致的审批才能交给会话层。注册中断后再次验证租约、接管状态和截止时间，首帧前同时检查 Turn 与控制权。原生接管在同一个实例操作内确认查看租约、业务绑定和原租约释放，再尝试激活窗口。若进程尚未退出则保留原租约的清理责任。只有采集层可以写入已登记的暂存文件。发布前核对原文件身份并拒绝覆盖已有内容。

Windows 隔离适配器复用 Service Bundle 的运行授权和写锁，仅由已登记的可信 Worker 构造。项目、归档库、引擎和外部记录目录由 Host 选择。项目文件与归档合计上限 4 MiB，仅支持锁文件 v3、固定摘要的 npm 归档和 Node 入口。安装与运行在无网络的同一容器执行，忽略安装脚本。启动前先写入绑定回执。未放行的引导进程自行超时，运行中接近 PID 上限则监督进程退出。没有完整 ID 时保留记录，禁止猜测归属。

隔离浏览器在离线的新上下文中为每次运行生成独立来源，禁用 Service Worker。页面只收到经过筛选的 HTTP 响应，WebSocket 流直接绑定到已核验的容器。关闭上下文时停止中继流并等待客户端退出。路由拦截只覆盖经 Playwright 转发的请求，产品放行还需覆盖其他网络通道。引擎选择、发行版和套接字校验留在 Windows 适配层。

## 一、调用关系

```mermaid
flowchart TD
  UI["共享 React 功能"] -->|命令| H["Host 组装、授权、生命周期"]
  H -->|领域请求与观察结果| C["Core 会话、定义确认、验收"]
  H --> P["进程监管、程序发现、凭据、窗口"]
  H --> S["服务与 Preview 协调"]
  H --> D["基础组件管理 · Tilt、CUA、语音模型、Kata"]
  S -->|按需取得使用权| D
  C --> F["通用存储与 Git 契约"]
  S --> B["Web 或原生 Bundle"]
  B -->|已有资源票据与 CLI| H
  B --> R["本机执行或隔离执行"]
  P --> A["各能力内部按目标选择实现"]
  F --> A
  R --> A
  A --> M["macOS"]
  A --> W["Windows"]
```

图中箭头表示运行时调用，Bundle 通过既有协议请求宿主管理资源，不导入 Host 源码。编译依赖沿用 [generic / shared / product](../../../docs/dependency-boundaries.md)。Core 永远不依赖 Host。通用能力没有 Attempt、Turn、Human 或 Tauri 类型。OS 是实现选择，Provider 是执行选择，权限和安装状态是运行事实，三者独立。

## 二、从现状到目标的责任迁移

现状列以 `dev@2069f98cd` 为准。分支上的实际进度以[逐项验收](tasks.md)和[运行记录](verification.md)为准。

下表均为迁移目标。仅 [验证记录](verification.md) 列出的部分已落地。路径从仓库根开始，`host/` 指 `apps/desktop/host/src/`。

| 当前入口及问题 | 保留的共享职责 | 迁移后的系统边界 | 清单 |
|---|---|---|---|
| [App](../../../apps/desktop/src/App.tsx) 识别 Macintosh，Host 接管 AppKit 退出、标题栏 | React 功能和文案、用户是否退出、保存与中断顺序 | `host/desktop_platform` 处理窗口、系统退出事件、打开文件和链接，向 UI 投影布局与操作能力 | P15 |
| Core 的 Session、Experiment、Change、Evidence 及其投影 | 数据模型、状态机、权限与业务决定全部共用 | 只依赖领域所需的最小契约。系统错误在边界翻译成同一错误码及原始诊断 | P02、P16 |
| [项目存储](../../../crates/sdable-core/src/project_storage/filesystem.rs)、[空间检查](../../../crates/sdable-core/src/storage_compatibility/space.rs)、配置与日志直接读 inode、statvfs | 项目升级、迁移恢复、何时允许发布和删除 | [native-filesystem](../../../crates/filesystem/src/lib.rs) 提供文件身份、拒绝覆盖的重命名、卷可用空间与普通文件打开。锁仍由 writer-lock 负责。普通读写继续用标准库 | P06、P07、B02 |
| [工作树清理](../../../crates/worktree-git/src/cleanup.rs) 的回执保存 device/inode，清理 worker 仅 Unix | Git 注册关系、HEAD、分支、清理阶段和重试顺序 | `worktree-git` 调用文件身份契约，Host 提供受管 Git 命令和清理执行器 | P08、B02 |
| [控制面](../../../apps/desktop/host/src/control_plane/process/ownership.rs)、[ACP](../../../apps/desktop/host/src/agent_runtime/acp_process_tree.rs)、[资源所有者](../../../apps/desktop/host/src/resource_owner/process.rs)、Tilt 分别观察或终止进程 | `process-control` 继续提供轻量取消和超时。控制面负责调度、退出及策略，资源所有者负责登记和恢复 | [process-supervisor](../../../crates/process-supervisor/src/lib.rs) 已接入 ACP 启动和退出观察。Windows 后端持有 Job，macOS 进程树观察仍归原 Host 实现。管道、其余调用方按 P10 迁入。Core 不链接原生监管后端 | P09、P10、B01 |
| [Node](../../../crates/node-runtime-probe/src/discovery.rs)、OpenSpec、Agent 和 [Shell](../../../packages/service-runtime/src/shell.ts) 混用程序位置、命令和脚本 | 选用哪个入口、发现顺序、参数含义和原始命令文本 | `node-runtime-probe/src/platform` 选择系统目录与程序名。Shell 适配器单独处理命令方言。直接调用传程序与参数数组 | P01、P11、P12 |
| [Agent 适配器](../../../apps/desktop/host/src/agents/adapter_process.rs) 管凭据，Codex App 发现依赖 Mac | ACP/MCP、连接协商、会话恢复、消息队列和结算 | `host/agents` 内分离安装发现和系统凭据，独立于具体 Agent 的协议实现。优先复用成熟凭据库 | P13、P14 |
| [Web 入口](../../../previews/web/src/service-entry.ts) 对本地与容器统一拒绝非 Mac，打包强制编译 Swift | DAG、就绪、日志、捕获、批注、工作树绑定与证据 | `service-runtime` 保留共享协议。`previews/web` 将本机、Apple 容器和待选 Windows 隔离后端分别探测和打包 | P17–P20、B03 |
| [原生预览](../../../apps/desktop/host/src/native_preview/runtime.rs) 使用 Unix Socket，[驱动打包](../../../previews/tauri/scripts/stage-cua-sdk.ts) 限定 Darwin ARM64 | 目标窗口身份、交接、输入互斥、采集和撤销 | Host 管理 CUA 安装及会话使用权。原生 Bundle 持有客户端 SDK 和窗口适配器。独立于 Web 隔离后端 | P21、B04 |
| [Git](../../../apps/desktop/host/src/managed_git.rs)、[Tilt 和 CUA](../../../apps/desktop/host/src/base_component.rs)、[更新](../../../apps/desktop/scripts/prepare-app-update-manifest.ts) 写死目标 | 版本、完整性、签名、许可、安装事务和恢复 | [构建目标表](../../../tooling/build/src/desktop-target.ts) 负责目标映射。后续让各入口依次接入签名器、运行时匹配与安装。分开 App、连接器、预览组件的版本 | P04、P05、P22–P25 |

## 三、模块组织和稳定接口

每项能力先在已有模块内分离。跨两个调用者、有独立失败语义且可脱离业务测试时再建包。两个平台没有各自的 `Session`、`Workspace` 或 `Definition`。选择具体实现只发生在能力入口或 Host 组装处。单实现小函数可用模块导出，需替身、多种运行环境或运行中切换时才引入 trait 或 Provider。

```text
crates/process-control/              取消、deadline，不引入 Host
crates/process-supervisor/src/       受管进程能力
  lib.rs                             对外操作和结果
  unix.rs / windows.rs               操作系统实现
crates/filesystem/src/               文件身份、受保护创建、同步与安全发布
crates/writer-lock/                  写入租约和 Node 目录同步助手
crates/credential-store/             Windows 用户凭据接口
crates/worktree-git/                 Git 操作及带版本的清理回执
crates/node-runtime-probe/src/       已有调用接口
  discovery.rs                       候选顺序、去重
  platform/mod.rs                    系统位置、名称、权限
apps/desktop/host/src/               生命周期、权限、恢复与组合
packages/service-runtime/src/        执行计划、票据、协议客户端
previews/{web,tauri}/                体验目标和可替换驱动
tooling/build/src/                   目标清单、打包与签名
```

| 契约 | 输入与结果 | 不可破坏的规则 |
|---|---|---|
| 进程监管 | 参数向量、工作目录、环境、截止时间 → 受管引用。观察返回仍运行、已退出、无法核实 | 先登记再允许业务执行。停止请求已发送、根进程返回、所有后代已退出分别记录。身份不符时拒绝操作，无法核实保留诊断 |
| 文件系统 | 根目录、相对路径、期望身份 → 同一对象、已替换、缺失或未知 | 路径字符串不证明身份。区分用户展示路径、Git 相对路径、系统句柄。遇到联接点、重解析点或并发替换时重新核实，无法证明则保留目录 |
| 工具 | 目标、来源、版本 → 已验证入口或明确失败 | 未安装、不可执行、拒绝访问、版本不符分别报告。受管 Git 不回退 PATH。已选 Node 不自动换源 |
| 预览 | 请求的隔离等级、目标、版本、执行环境 → 启动、观察、输入、采集、恢复的独立结果 | 显式要求隔离时禁止退回本机。缺少输入权限不抹去已有观察，停止后旧控制请求失效 |
| 发行 | 组件、版本、OS、架构、渠道 → 精确匹配的签名物料 | 规范化 Cargo、Node、更新清单的名称，缺失、重复、错平台或验签失败均拒绝安装 |

### 同一功能的双端落点

- 服务模板只在创建时按平台选择默认执行方式。保存后的配置和冻结的 Attempt 保留原意。Web 与原生服务复用日志、参数和资源票据。Windows 端口通过 Host 查询同一代 Job 的监听进程，服务组仍存活也不能代替端口归属。
- Tilt、CUA、语音模型和 Kata 由 Host 组件管理。隔离内核按目标系统选用，运行器接收 Host 验证过的本地文件并在运行期间持锁，OCI 镜像仍由容器后端管理。Tauri Preview 仅携带对应客户端 SDK。其他原生 Preview 可以申请同一份已验证驱动的使用权，各自验证窗口、输入和指示能力。
- 应用更新复用同一套平台清单、签名校验、草稿和重试。平台构建机单独完成原生签名。合并时复核提交和物料摘要。启用双端发布、客户端发现更新及平台安装成功分别验收。

## 四、落地顺序与退路

1. 用 Node 和 OpenSpec 的同一调用链验证拆分方式。macOS 先保留原语义，新增 Windows 契约测试。每迁出一个系统调用就收紧相应检查。
2. 并行准备构建和运行所需的物料、目录身份、进程监管。验证最小闭环为打开项目 → 创建工作树 → 启动一个 Agent → 停止 → 重启恢复 → 清理 → 再次打开。只看到窗口不算通过。
3. 扩展到所有声明可用的 Agent、服务和本机 Web 预览。先验证无容器安装的干净 Windows 机器。执行需要隔离的项目时给出缺失原因。
4. 隔离预览和原生自动化独立验收、独立发布。可选后端失败时只撤下对应能力。保持已经冻结的执行环境，拒绝静默切换已有 Attempt。
5. 每次按一个调用链切换所有者。读操作可对照新旧观察，启动、删除、写入和终止只允许一个执行者。回退使用上一份可读取当前格式的产物。涉及持久化格式时先做兼容读取、备份与恢复演练，读不懂新身份时拒绝清理。

## 平台选择和引用方向

- UI 从 Host 初始化脚本读取标题栏与权限展示能力。该值仅供渲染，原生连接仍由 Host 核对窗口、租约、用户决定和审批后的当前目标。macOS 由驱动授权。Windows 每次连接单独审批，使用私有会话，控制工具不提供截图参数的开启选项。独立截图入口仍受 Host 约束。
- Tauri 的两个入口共享启动探测。缺少 Shell 时拒绝启动，查询和释放仍能处理现存实例。目录名通过 service-runtime 与 native-filesystem 一致的编码往返，枚举后按逻辑身份访问观察记录。
- 普通 Web 调度只接受已声明的执行类型。受信 Host 在项目配置之外指定发行版、记录目录与写锁程序，调用 `isolatedHost` 绑定授权，确认工作进程退出后再恢复。该接口已接入专用验收，生产分发和桌面启动扫描仍未开放。禁止使用个人发行版或默认 Docker 上下文兜底。
- 发布验证分别记录旧版本安装、升级中断后的重开、失败回退及数据一致性。更新意图回执只能说明当次安装目标，不能充当恢复证据。
