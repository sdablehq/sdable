# Scenario coverage

下表保留完整规约的验收范围。已执行的局部证据列在表后。

| Capability | Scenario | 待验证 |
| --- | --- | --- |
| workspace-runtime | 旧材料或内部状态异常 | 使用可读原登记和损坏的派生投影，确认请求有效、独立资源继续 |
| workspace-runtime | 仅部分效果可确认 | 模拟活跃写入、归属缺失、目录 I/O 或回执写入失败；核对明确的剩余步骤及 scope 隔离 |
| workspace-runtime | 重试或重启读回原回收请求 | 在物理效果与结算之间中断；回读原请求，已完成效果不重放，新代次保持 |
| change-definition | 已确认删除时执行状态或记录异常 | 通过 Delete／Remove 生产命令确认现有进度、原方案或永久删除结果及会话隔离 |
| change-definition | 清理与尚未确认的写入相遇 | 保留真实写入所需目录，独立 owner 继续；覆盖写入未发生、效果已成立和 Done 已提交 |
| change-definition | 正式验收中删除仍可接纳 | Core 接纳顺序；Git 写前拒绝、executor 启动前收到停止、命名分支已包含原提交或结果未知；重开 SQLite 后核对准备 worktree、回执与目标分支 |
| change-definition | 原验收已登记最终结算 | 最终结算登记先后、Guide 写后中断、原请求重试、Done 拒绝清理 |
| change-definition | 旧库已有两条冲突指令 | 原样保留双方，不依据重启顺序或时间选择 |
| change-definition | 业务删除提交时仍有独立资源待回收 | 从原生 Delete 入口遇到未完成的 rebase，核对 Cancelled 和方案保留；再使独立登记或引用回收失败，核对 Progress 和原请求重启恢复。Remove 后原回执仍可读回，源检出和相邻工作区不受影响。 |
| managed-git-operations | 清理时使用者尚未收束 | 锁或持有者实际结束前保留使用中的目录，结束后从原回执继续 |
| managed-git-operations | 删除保持原有资源边界 | 验证替换路径、外部符号链接及其他工作区的引用保持原样 |
| managed-git-operations | 文件删除完成但登记或引用尚未清理 | 验证目录与 Git 收尾因不同效果独立结算 |
| managed-git-operations | 部分删除后明确恢复 | 使用真实 Git 工作区，在既有删除与收尾之间中断后继续 |
| managed-git-operations | 重启时删除效果与回执不一致 | 重启后从实际效果核对缺失路径和未结算登记，保持相同请求和代次 |
| managed-git-operations | 已知归属的工作区内容或引用变化 | 覆盖目标推进、专属分支 OID 变化、冲突 index、路径已不存在、Git 元数据不可读和并发引用比较删除 |
| project-management | 旧来源不可用或新来源有材料变化 | 从 Projects 恢复同一身份，旧源缺失、新源包含本地变更且回执观察失败时核对绑定提交与独立打开结果 |
| project-management | 新来源归属不符或原绑定提交未确认 | 覆盖异项目、旧源实际写入、Registry 提交失败和提交后响应丢失 |
| 既有 Preview 回归 | Bundle 缺失且 Host 已重启 / Human 与 Agent 共用缺包回收 / 回收失败保留诊断与重试 | 复用 guard-preview-bundle-uninstall 的 Host 资源合约。以原生入口及适用真实 Agent 验证原配置、Bundle 或可选驱动不可用时仍可停止或随 Delete 回收，核对实际退出、其他代次隔离和失败恢复。 |
| storage-compatibility | 相邻转换保留旧删除请求 | 原 v52 精确 basis、请求身份和步骤保持，提交失败后以 v52 重开并接续到 v53 |

## Delete 实施证据

原生命令探针 `definition-command-probe --change-delete` 经生产 `delete_change` 执行，使用隔离 Project 和两次实际 Host 进程。首次运行在同一 Change 上留下真实冲突 rebase，并将 Preview 服务配置从运行时冻结的旧修订推进到新的修订。原生资源 CLI 启动已登记的真实进程。Delete 保留方案、进入 Cancelled、关闭 Preview 并移除其目录，源检出与相邻工作区保留。

同一探针另用 Git 原生引用事务 hook 阻断一个独立引用的最终释放。目录先实际消失，Core 提交业务结果，原回执保存资源身份和结构化错误。第二个 Host 以原 Change、操作和 revision 重试，确认同一业务结果、同一请求键，待回收引用处理后原诊断清除。探针通过生产命令读取结果，未创建桌面窗口，也未运行真实模型 Provider。

独立 CR 核查了目录替换、游离登记、业务与资源结算、跨进程重放、桌面进度和 v52 兼容。正常重试依据原目录和登记身份。首次游离且缺少原分支证据时保留对象。业务结果以 Core 提交为准，未确认的回收状态独立展示。Project 激活可按原回执续办，此自动入口未做原生窗口操作验收。

定向检查包括 Git 10 项、Host 清理 2 项、Host 项目升级 1 项、Core 相邻迁移 1 项及桌面删除契约 6 项，均通过。桌面类型检查、OpenSpec strict 和 Current Scenario Catalog 枚举通过。

### 正式 Accept 与 Delete 重叠

Core 定向执行 17 项，覆盖删除先接纳、最终结算先登记、原回执结算及旧库冲突保留。Host 定向执行 42 项，覆盖原 Git 提交、准备资源、进程停止、Guide 写入与 Done 事务失败后的恢复。真实 Git 与 SQLite 用例在目标已被切换且存在本地改动时按原分支回读，在无法证明结果时同时保留删除请求、验收记录和准备工作区。写前拒绝及执行器收到停止的用例均在重新打开数据库后重试。

桌面浏览器契约 7 项、删除进度和双语文案契约 5 项、TypeScript 类型检查、变更 strict 校验和 Current Scenario Catalog 枚举通过。本次验证覆盖 Human 操作的浏览器投影，以及 Core、Host、Git 和进程 owner 的实现。未运行打包桌面窗口、端到端 IPC 或真实模型 Provider。另一工作树的 Turn 事务围栏尚未合并；集成时需验证原回执结算及已登记最终结算能通过该围栏。

尚未覆盖整版规约。Git 的仓库或登记完全无法读取时，本版仍无法在首次核验时独立回收目录。Project 源目录换绑的 Git 回执前置扫描尚未改动。未推广 Current。
