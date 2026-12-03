# execution-workspace/attempt-workspace Specification

## Purpose

定义 Attempt 和 Draft 如何取得可核验的工作区，以及目录缺失后如何按明确批准的固定材料重建。

## Requirements

### Requirement: 从固定材料验证工作区绑定

一个已批准非空 Change 的 Attempt SHALL 绑定一个可回读的隔离工作区。Host 从获准的精确提交分配，回读路径、仓库、登记、分支与材料。Session、Service、可移动引用和执行进度均不能替代该绑定；分配独立于可选方案、服务、证据。

#### Scenario: 首次分配与进程重启

- **WHEN** Human 已批准精确来源，或保存绑定后 Host 重启
- **THEN** Host SHALL 分别建立并验证工作区，或按原 Change 与 Attempt 绑定对账，返回实际 Git 身份。无法验证时保留现场，不能另选工作区或盲删。

#### Scenario: 选择 Draft 编辑目录

- **WHEN** Draft 会话请求编辑材料
- **THEN** 已有 Active Workspace 时 Host SHALL 核验绑定后使用它；尚未绑定时使用登记的 Project 目录。Agent 可在所选目录读写并保留原有未提交内容，不使用可回收的共享只读快照编辑。返回实际分支、HEAD、未提交状态与单独的目标引用。核验失败结束本次请求，不能转入共享只读快照或另一目录。

### Requirement: 缺失工作区按批准的原路径与精确提交重建

Host SHALL 区分目录缺失、读取失败和身份不符；观察只读。须以原 Change、Attempt、Workspace 身份与工作区版本 核对显式批准，收束可访问原路径的使用者，取得写入资格，并核对调用方提供的已确认方案材料。保留原批准、历史和固定路径。

#### Scenario: 保留的分支或原批准材料

- **WHEN** 原目录缺失且 Human 已看到可恢复提交及本地未提交、未跟踪、准备产物的损失范围
- **THEN** Host SHALL 优先使用原分支当前精确提交，只有该分支确已不存在才可按明确批准使用仍可验证的原 execution commit。不得重置原分支、采用目标新 HEAD 或声称找回未保存文件。

#### Scenario: 登记残留与重建结果

- **WHEN** 原目录已缺失，原登记仍在或已由 Git 清掉，恢复依据仍符合批准
- **THEN** Host SHALL 只处理原资源并回读实际仓库、登记、路径、绑定分支与精确 HEAD。其他工作树的登记、引用和内容保持原样。

#### Scenario: 条件改变或效果未知

- **WHEN** 原路径有异物、不可读、操作未结束或锁定、分支被占用，或绑定、方案原件、使用者退出、提交与批准不能验证
- **THEN** Host SHALL 返回具体诊断，保护原材料；效果已经发生而结算未知时凭原命令与实际后置条件对账。注册新工作区修订前不得仅凭目录存在放行。显式重试只接续尚未完成的部分。
