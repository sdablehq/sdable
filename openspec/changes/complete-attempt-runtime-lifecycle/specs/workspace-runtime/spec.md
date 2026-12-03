## ADDED Requirements

### Requirement: Attempt 运行回收使用完整精确归属

Host SHALL 在既有 Project、Change、Attempt 与运行代次归属内收束 Service、Tilt、Browser worker、Cua 控制辅助进程及本次可回收私有目录。Preview stop、运行失败补偿、显式重试、Project 停止、App 退出和已授权删除前回收 SHALL 共用同一运行范围及 owner 枚举规则；调用方只决定业务动作、关闭策略与作用范围，不各自维护不同资源清单。Host SHALL 复用既有登记、真实身份核验、关闭和清理回执，不因删除 Binding 或单个 Provider stop / close 返回成功就推断整组完成。Preview stop / 重新 start SHALL 保留已登记 Capture、Change Workspace 及既有日志策略；已授权最终 Attempt 运行资源删除 SHALL 移除所属 Binding、私有 Capture 原件及运行目录。已提交 Evidence 的独立原件、正式审计、共享 Bundle / 缓存不属于 Attempt 私有目录；Workspace 属于 Change，其删除继续由已授权 Change / Project 操作决定。未知归属和未登记且脱离进程组的后代 SHALL 遵守 `guard-preview-bundle-uninstall` 已限定的支持范围，不扩大为任意后代零残留保证。

#### Scenario: 停止确认全部运行 owner

- **WHEN** 某个 Service 已 stopped 或 Binding 已移除，但该 Attempt 仍有 Tilt、Browser、Cua 或私有运行目录归属
- **THEN** Host SHALL 将残余 owner 纳入同一次回收，确认要求的进程关闭和目录处理后才报告整组完成
- **AND** 单个 Provider stop / close 只完成所属关闭步骤，不自动等价于 Attempt 目录删除；最终 remove 属于 Attempt 删除 owner，旧 Provider remove 入口 SHALL NOT 保留；日志和审计按既有保留策略处理

#### Scenario: 多个运行代次和 Attempt 隔离

- **WHEN** 同一 Attempt 有多代运行目录，或多个 Attempt 同时运行，Host 回收一个精确旧代次
- **THEN** 回收 SHALL 仅处理该代次已证明归属的资源及可回收私有目录，其他 Attempt、新代次、共享 Bundle、Change Workspace 和独立 Evidence 原件 SHALL 保持不变
- **AND** 旧结果迟到 SHALL 只能结算旧代次，不能释放新代次占用

#### Scenario: Project 停止发现仅存 owner

- **WHEN** Project 停止或注销前回收时，所属仍存 Attempt 的运行投影为空或 stopped，但 Project 所属根仍有该 Attempt 的已登记 owner
- **THEN** Host SHALL 以该 Project 的真实资源根查询同一 owner 规则并完成允许的回收，不使用全局根造成漏查
- **AND** 文件或 owner 查询失败 SHALL 保留真实错误和未确认状态，不以空清单表示无占用
- **AND** 已由旧删除流程停止、Core Attempt 已清除的历史私有目录 SHALL 按既有最终 Project 注销的数据删除处理；普通 stop SHALL NOT 因历史目录存在推断停止失败、删除历史材料或扩张为无 Core 归属 scope 的自动扫描 / GC

#### Scenario: 目录清理失败后重启重试

- **WHEN** 已登记执行单元已退出，但私有目录删除或完成事实提交失败，随后 Host 重启并收到显式重试
- **THEN** Host SHALL 根据同一 owner 与已提交回执继续尚未完成的目录操作，保留诊断，不重复启动 Service 或猜测清理成功
- **AND** 最终删除 retry SHALL 继续移除该范围所属 Binding、私有 Capture 原件和运行目录，不删除独立 Evidence 原件、正式审计、Change Workspace 或共享缓存；仅停止 retry SHALL 保留已登记 Capture 及既有日志策略，完成回执仅代表其记录的范围

#### Scenario: 无可靠归属的残留目录

- **WHEN** 一个目录缺少已支持 owner 记录，或归属无法与请求 Project、Attempt 和代次一致证明
- **THEN** Host SHALL 保留原件并报告未知，不按名称、路径形似、Bundle 缺失或 settled 文件猜测删除权限

### Requirement: Attempt 运行删除先持久记录完整停止范围

Host SHALL 在全体已登记运行 owner 关闭并核验后，于待删除目录之外原子提交一份精确 Project / Attempt 删除 receipt，再执行本次删除。receipt SHALL 只记录已停止证明及固化的 source / retired 目标范围，不成为 Change / Attempt 的业务状态，也不维护逐资源 phase。每个目标 SHALL 先原子重命名到 receipt 所在作用域的 retired 目录，再删除 retired；所有目标目录处理成功后 SHALL 原子提交 RuntimeStore 的目标 Binding 移除，最后持久删除 receipt。业务恢复 SHALL 继续通过既有 Cleanup RuntimeBindings 与 Accept CleanupWorktree 等已授权入口发起，不新增全局垃圾回收或自动业务删除。receipt 未结时 start 与新的控制连接 SHALL 从同一 receipt 拒绝进入，不能以额外 pending 状态集合成为第二权威。

#### Scenario: receipt 提交前失败

- **WHEN** 全体 owner 已停止，而目录外 receipt 的创建或提交失败
- **THEN** Host SHALL 保留原目录和 Binding，报告失败，不开始退役或删除目录
- **AND** 未持久提交的停止结果 SHALL NOT 作为恢复时目录删除权限

#### Scenario: receipt 提交后 Host 中断

- **WHEN** receipt 已提交而目录处理尚未开始，Host 中断后重新打开 Project
- **THEN** 生产 storage preparation SHALL 识别并校验同一 receipt，允许已授权恢复路径读取原目录与记录
- **AND** 普通准备 SHALL NOT 自动删除、重放启动或改变业务状态；显式重试 SHALL 使用原目标完成删除

#### Scenario: 目录退役后删除中断

- **WHEN** 一个完整 source 已原子重命名到固化 retired 目标，删除 retired 期间失败或 Host 中断
- **THEN** 普通 attempts / tilt reader SHALL 只看到完整 source 或 NotFound，不将部分删除目录作为正常运行输入
- **AND** 恢复 SHALL 校验同一 receipt 与 source / retired 目标后继续删除 retired，不猜测新目标或重建 source

#### Scenario: 目录已删而 Binding 提交失败

- **WHEN** 全部目标目录已删除，但 RuntimeStore Binding 移除尚未提交或提交失败
- **THEN** Host SHALL 保留 receipt，报告未完成，重试 SHALL 幂等认可同一目标已不存在并继续原 Binding 提交
- **AND** receipt SHALL 仅允许移除原目标 Binding 及其私有 Capture，不覆盖独立 Evidence、Change Workspace、正式审计或另一 Attempt 的记录；缺少原目录不单独表示整个删除已成功

#### Scenario: Binding 已提交而 receipt 删除失败

- **WHEN** 目标 Binding 移除已提交，但 receipt 删除或完成事实提交失败
- **THEN** Host SHALL 保留未结 receipt 与可重试失败，重启后显式重试仅完成剩余 receipt 处理
- **AND** 新启动及新控制 SHALL 在 receipt 尚未结清时继续被拒绝；旧删除不得作用于随后创建的新代次

#### Scenario: 没有 receipt 的目录缺少 owner

- **WHEN** 原运行路径仍存在且 owner 缺失，又没有该范围有效的删除 receipt
- **THEN** 正式或未知运行材料 SHALL 继续按既有 owner 契约拒绝猜测接管或删除，保留原件与诊断
- **AND** 仅在已授权精确 Service / Tilt Scope、所属排他写入权且首次尚未发布 owner 时，Host SHALL 允许收束实际 publisher 已知的暂存尾部：空目录、稳定 lock 或实际 48 位十六进制 revision 的 tmp 文件；SHALL NOT 因此制造 settled owner 或 Attempt 删除 receipt，正式 / 未知材料 SHALL 仍被拒绝
- **AND** Starting Binding 已提交但首次 Tilt generation 尚未发布时，所属 owner SHALL 分开验证精确身份/path 与已发布 generation；无正式 owner 时可按上述排他 publisher 规则收束，SHALL NOT 伪造 generation，有正式 owner 时 SHALL 保持既有 generation 精确核验
- **AND** 已支持 receipt 的恢复例外 SHALL 仅适用于其精确已停止目标，不将任意残留目录视为合法退役
