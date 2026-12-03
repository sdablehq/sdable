# Current 推广方案

日期：2026-09-30。状态：第九轮原生与真实 Agent 证据满足后，用户再次直接确认了下述范围；五份 Current、Catalog、三个归档及对应 delta 清理已执行并通过提交前复核。工程批准不代表 SDable 的 Human Definition 确认或 Accept。本文件描述可审阅的约定范围；实际执行状态见 [closeout-verification.md](closeout-verification.md)，支持范围见 [closeout.md](closeout.md)。

## 已执行的推广范围

将已经实现且具有对应验证的 Requirement 完整合并到五份 Current，保留其全部原有 Scenario。草案已按既有 Scenario 解析器核对地址；本次没有删除原有的 108 个 Scenario，新增 53 个，共 161 个。数字是结构核对结果，不表示 161 项均已取得原生或 Human 验收。

| Current 能力 | 原有 → 合并后 Scenario | 主要收口内容 |
| --- | --- | --- |
| `storage-compatibility` | 17 → 59 | 应用与 Project 独立准备、正式版本与相邻迁移、完成态历史准入、显式 Project 恢复、原停写 guard 的所有权 |
| `project-data-isolation` | 10 → 14 | `state/app.sqlite3` 与每 Project 的 `data/project.sqlite3` 所有权、配置及业务表归属 |
| `managed-json-persistence` | 15 → 16 | 已迁入 SQLite 的配置由所属数据库 owner 写入；保留仍在用的文件存储及 transfer 边界 |
| `project-management` | 48 → 50 | 新 Project 首次初始化、既有 Project 缺失拒绝、步骤进度与恢复后重新准备 |
| `error-reporting` | 18 → 22 | 存储准备与恢复沿 Core、Host、事件、界面传递同一错误身份及原因链 |

输入来自当前 Current，以及 `consolidate-storage-and-unify-upgrades`、`unify-stepwise-storage-upgrades`、`admit-completed-session-history`、`recover-unpublished-project-upgrades`、`delegate-conversation-history-to-agents` 和 `complete-structured-error-propagation` 的相关 delta。只合并本次存储范围，不收口这些 Change 内无关的产品能力。

## 仍保留 Proposed 的范围

以下四个存储 Scenario 涵盖本轮未完成的更广发布证明，继续保留于本 Change，不能勾选为通过：

1. `磁盘空间不足或写入所有权被占用`：实际 lease、权限失败与有限样本已验证，完整空间耗尽边界仍未完成。
2. `发布后同步结果未确定`：owner 级提交后丢响应证据不能替代全部 OS 目录同步失败实验。
3. `布局替换后旧程序重开`：已实际验证一个旧 CLI 拒写，尚无全部声明旧 App、CLI、Bundle 的并存矩阵。
4. `布局切换与持久中断证据`：进程中断、混合代次和打包 SQLite 核对不等于物理断电或每个持久边界的验收。

签名内部更新与自动更新渠道的相关 delta 保持原状态。保留 Current 的完整 Requirement 后再附加上述 Proposed Scenario，避免旧 Requirement 文本覆盖较新的 Current。

## 对应清理与 coverage

- 为五份 Current 更新既有 Catalog 的 Scenario basis 和绑定，并把新历史来源 helper 测试接入现有 Definition。保持现有 50 个 Definition；不新增 Runner、Run Store、Workbench 功能或伪造历史 Run。
- `change-history-native` 中原有另一项 Agent smoke 使用 1 次 Provider 调用，本次存储全链路使用 2 次；其资源预算已由 2 调整到 3，与实际执行步骤一致。
- 将 `admit-completed-session-history`、`recover-unpublished-project-upgrades`、`unify-stepwise-storage-upgrades` 三个已由 Current 承接的工程 Change 移至日期归档目录，保留原文件和历史证据；修正此次移动直接影响的链接。
- 对其余仍含未收口能力的 active Change，只移除已由 Current 承接的对应 delta，保留未实施与未验证条目；不删除历史验证记录。
- 归档记录明确区分工程关闭与 Human 验收。`recover-unpublished-project-upgrades` 原生产 Session 的 Provider 续接曾因执行器缺失而未验证，新的隔离会话成功也不能追认它；该历史事实及 Human 未验收状态均保留。

## 执行前后核对

执行前必须具备同一最终原生构建的升级、显式恢复、历史回读与真实 Agent 重启续接结果，并记录源码与可执行文件身份。执行后运行 OpenSpec strict、Scenario coverage、相关实现检查、内部链接核对及 staged diff 审查；确认没有丢失旧 Scenario、失效绑定或互相矛盾的 Current / active delta，再用本任务 commit 收束。

自动批准审查此前曾拒绝批量推广，认为五份 Current、Catalog、三个归档与 delta 清理缺少足够明确的授权；当时未执行这些写入。保全 1138 份文档/Catalog 快照并取得最终原生证据后，用户对再次列明的范围直接确认，本次执行获准。推广前重新校验了 18 份输入源码及原生 App 摘要，保留旧 Scenario、Definition 身份、历史记录及未验收条目；授权本身不替代验证。
