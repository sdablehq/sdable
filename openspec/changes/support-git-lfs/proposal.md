## Why

一位设计师把空目录交给 Sdable 管理，应用已创建 `.git`，却在首次读取状态时因全局配置的 LFS 过滤器报 90903。她没有选择过文件存储方式，也没有任何文件需要转换。要求她在终端改配置，既无法保护真正采用 Git LFS 的项目，也把故障留给了无关操作。

用户应该可以直接打开和处理普通项目。当项目确实使用 Git LFS 时，交给执行者的文件应当能用，验收后的修改应当能从项目取回。当前操作缺什么、哪些内容已保存、从哪里继续，都应能在原处看清。

## What Changes

- **BREAKING** 桌面版最低系统提升到 Apple Silicon 上的 macOS 14.0 Sonoma。旧系统应先升级再安装。此要求对整个应用生效，使用普通项目的用户无需另装 Git LFS。

- 区分机器配置、仓库规则、实际文件、当前操作所需内容。允许提前发现，按依赖范围阻断。仅安装 LFS、规则没有匹配文件、无关历史版本缺失，均不增加正常路径的点击次数。
- 随桌面应用交付官方 Git LFS。通过第一方 Git 入口控制文件转换和明确授权的传输。原生 Agent、用户终端和项目脚本继续沿用自己的权限。保留用户配置、钩子和原有存储。
- 从项目登记到定义、执行、复核、验收、恢复和回收都核对所需的真实内容。用现有变更、命令、进度和恢复记录，区分已在本地保存、已上传文件内容和已推送提交。
- 在验收摘要按本次变更列出“独立管理的文件”，在项目设置提供“存储与资源”。用户可以获取文件、导出可用副本、查阅版本、发起恢复及显式上传。无需识别文件用途或理解 LFS。
- [操作与恢复矩阵](design.md#操作与恢复矩阵)逐步说明检查、阻断、界面反馈与继续条件。[验证计划](verification.md)给出跨阶段反例、验收证据与既有实验边界。

## Capabilities

### New Capabilities

- `execution-workspace/git-lfs`：按指定对象和授权获取、校验、上传、保留和取回文件内容。属于现有执行工作区的 Git 能力。

### Modified Capabilities

- `managed-toolchain/git-runtime`：交付可单独核验的 Git LFS 运行资源。
- `project-lifecycle/registration`：项目登记与打开只要求本步必需的材料。
- `execution-workspace/git-operations`：限制第一方过滤器、钩子及传输的执行范围。
- `execution-workspace/git-material`：按规则和实际字节核对路径、指针、对象及修改。
- `execution-workspace/git-worktrees`：完整交付、按原绑定恢复、保护唯一副本。
- `execution-workspace/target-integration`：在精确快进前后核实最终内容，沿原回执对账。
- `acceptance-evidence/candidate`：将实际内容和管理规则绑定到候选材料。
- `change-lifecycle/acceptance`：区分可送审、可验收、集成已生效、回收完成与远端结果。
- `user-interface/change-workspace`：准备、暂停和重试回到原操作。
- `user-interface/accept-interaction`：按候选展示清单、风险和实际验收结果。
- `user-interface/settings`：按项目管理本地可用性、传输和文件版本。

## Impact

影响 macOS arm64 交付、Host Git 与进程监督、项目接入、受控工作区、候选依据、验收回执、桌面中英文界面及回归测试。新增状态按原所属对象持久化和升级。既有项目无需重建、迁移 Git 历史或改写全局配置。继续使用已有 Context 职责与调用关系，项目操作经项目入口、变更操作经所属命令交给 Host Git，界面不直接执行 Git。

范围是已采用标准 Git LFS 的仓库及变更期间新增或调整的跟踪规则。包含显式的 LFS 对象传输与外部 Git 互操作。不新增通用分支推送、历史迁移、自动跟踪大文件、全局缓存清理、服务端锁管理、每回合撤销或虚拟文件系统。自定义转换、传输程序及无法满足的强制锁要求必须在实际依赖处明确处理。
