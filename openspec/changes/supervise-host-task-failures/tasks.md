# Tasks

> 2026-10-26 部分推广：本轮执行防御删减已按用户授权进入 Current，范围与证据见收口记录。对应两项 Requirement 不再作为 active delta；本文此前的 Proposed／未推广描述属于当时记录，其余历史提案仍保持 Proposed。

## 2026-10-26 当前修订

本轮已授权删除通用两阶段任务、监督故障准入锁、重复 panic 捕获和回执 Drop 补写；不新增防回归机制。旧阶段关于这些机制的任务与证据仅作历史记录，不构成继续保留要求。当前有效范围见 [design.md](design.md) 首节和更新后的 delta；实际结果见 [verification.md](verification.md)。Current 未推广，Human Accept 与发布未发生。


状态：Proposed；用户于 2026-10-07 后续明确授权实施 B。第 1 节保留已完成规范阶段的事实，第 2—6 节按 2026-10-08 实际进度记录；A 与新 init 已进入 8efc5771c 集成基线，B 实施和独立 CR 修复以本阶段工程提交收束；用户后续授权合入，不推断 Definition 确认或 Human Accept。

## 1. Spec Preparation

- [x] 1.1 归集已确认的请求、后台任务、回执兜底与诊断断点，区分源码证据和隔离复现。
- [x] 1.2 核对 Current 与相关 active Change，保持 A、错误身份、领域结算和现有退出策略的权威边界。
- [x] 1.3 写入三个能力的新增 delta、设计与逐 Scenario 验收计划，明确 Rust 原生约束和运行时保证范围。
- [x] 1.4 完成严格 OpenSpec 校验、coverage 映射检查、内部链接及差量审查，记录实际结果。
- [x] 1.5 审查 staged diff 并限定提交范围为本 Change 的规范文件，保留其他工作区改动。

## 2. Shared Boundaries

- [x] 2.1 按 design 的调用族完成有限清单；逐项确认 owner、结果接收者、取消与结算路径，不凭 spawn 名称判错。
- [x] 2.2 与 A 的执行适配确定共同接口和文件所有权；错误封装、监督、命令注册与 Catalog 由单一 owner 维护。
- [x] 2.3 扩展原生命令与 Agent 请求异常边界，覆盖同步体、Future poll 和 Host 响应投影，并保留普通 Result 语义。
- [x] 2.4 建立由原 owner 提交和持续接收结果的任务接口；启动前归属，根监督接入 App 生命周期，不暴露依赖调用方等待的裸句柄。
- [x] 2.5 审查 UnwindSafe、共享可变状态、回执句柄生命周期及发布 panic 策略，保留异常安全依据。

## 3. Domain Adaptation

- [x] 3.1 先适配 Preview 和 ImplementChange 的原回执结算，覆盖开始前、开始后及已移交责任的异常。
- [x] 3.2 适配队列、子代理、Ready 与其他已确认后台调用族，保留现有 Turn 和 Action 权威。
- [x] 3.3 适配实际需要的探测、reader 与延期清理，复用原资源 owner；保持明确取消和工作线程／子进程真实回收。
- [x] 3.4 删除被替换的可达裸任务路径和重复规则，检查合法独立边界仍有结果消费者；不保留双轨或静默回退。

## 4. Diagnostics and Recovery

- [ ] 4.1 接通本地有界异常记录、现有诊断读取与共享错误复制；验证 stderr 不可见与记录不可写。
- [x] 4.2 主错误、发生身份与 handling_failed 穿过失败结算；处理器 panic 和回执写入失败不能制造成功或被 Drop 覆盖。
- [x] 4.3 监督失效进入应用诊断与受影响准入；健康任务保持隔离，必要清理不被新顶层准入限制阻塞。
- [ ] 4.4 退出保持结果接收至必要收束完成；异常终止后使用原有领域和资源事实核查，不从日志恢复业务权威。
- [x] 4.5 若实际持久 payload 需要改变，先补所属版本与逐段迁移方案；保留历史未知来源，不隐式补写。

## 5. Engineering Gates

- [x] 5.1 将 owner 类型、私有构造和适用的消费式终结接口落实，并以少量编译正反例证明实际边界。
- [x] 5.2 合并 A/B 的 Clippy disallowed_methods 与适当范围 unused_must_use，验证受限原语拒绝、窄例外可用和直接丢弃的真实限制。
- [x] 5.3 扩展现有命令声明／注册检查，验证新增命令遗漏边界会拒绝、合法声明可通过。
- [x] 5.4 将工程检查接入实际必跑的 Catalog 路径；不声称 cargo build 自动执行 Clippy，不冻结源码字节或无关文件清单。

### 实施进度与未完成边界

- 2.2—2.5、3.1—3.4：A 已提交并随新 init 进入集成基线 `8efc5771c`；B 原快照已恢复、冲突已融合。TaskOutcome、请求／App 接收器、Action→Turn handoff、Candidate gate、Connector maintenance、有限进程、协议 reader、native lease 和延期回收均按同一原 owner 接线。标记接线完成不代表 19 个 Scenario 全部验收。
- 4.1：有界本地诊断和现有读取已接通；真实 debug App 的后台 panic 经本地读取与 StartupDiagnostic 回读同 errorId。没有点击原生错误详情 UI，原生不可写诊断组合仍缺证据。
- 4.2：普通 Err 后 settlement 失败与普通 SerializeErr 两项 P2 在原责任边界修正；处理 panic、SQL 写锁失败、已提交结果和 handoff 的邻近组合已有执行证据。原生业务保存与 Provider 清理组合未验证。
- 4.4：正常 Exit 等待实际 owner 的结果和剩余资源；独立 Rust 进程的 SIGABRT、无日志恢复和两次新进程回读通过。真实 debug App 两次正常退出为 exit 0，同 AppData 重启不重放诊断任务；没有 App abort 或原生活动业务／Provider 恢复组合。
- 4.5：本次未修改持久业务 payload 或版本；日志不是业务权威。
- 5.1、5.2：最终 Catalog `2026-10-08T14-40-03-034Z-f9210a99` 的 9 个真实 rustc/Clippy 正反例与生产 Clippy 通过。早期 before-hook 和 6 项生产拒绝记录保留，没有增加例外。
- 5.4 表示 Catalog 必跑路径已接通并保留真实失败退出，不表示所有门禁通过。

## 6. Execution Evidence and Closeout

- [ ] 6.1 按 coverage 的 19 个 Scenario 执行最小邻近与边界测试，统一记录成功、失败、取消、竞态及恢复结果。
- [ ] 6.2 执行相称的静态检查及 Catalog Core、Host、前端构建；保留既有无关失败，不改断言制造通过。
- [x] 6.3 在隔离材料中验证真实打包 App 的请求失败、后台失败回读和退出／重启；记录构建身份与实际可见结果。
- [ ] 6.4 执行真实 Agent 工具路径，验证错误身份、失败通道、断连后归属与不重放；fixture 不替代真实 Provider。
- [x] 6.5 审查 Current、delta、实现和用户可见行为的一致性，完成边界清晰的代码提交；不足证据保持未验证。
- [ ] 6.6 在后续收口授权与所需证据具备后，按完整 Requirement 保留 Scenario 的规则处理 Current 推广和 delta 归档。

## 当前交付限制

- CR 最终 Catalog：Core Rust 747 passed、2 skipped；Host 984 run、983 passed、1 failed、64 skipped。source-size 6、typecheck 10、native-parity 14、host-task-boundaries 11、frontend 3 全部通过。唯一失败为未修改的路径 fixture，按本轮明确授权不修复、不作为合入阻塞；Catalog 仍为 failed，该 Definition 的后续步骤未执行。
- 独立上下文 CR 发现的 5 个 B P2 已统一修复，最终有界复查无新增 finding；44 项 owner 定向回归通过，红测、初次测试编译失败和历史运行均保留。
- 6.3：CR 最终隔离 debug App 通过。真实 IPC、诊断、独立查询、两次正常退出 exit 0、同 AppData 不重放，以及真实二进制 SHA256 已保留；194 项审查候选 SHA 与原生源材料相同。全源 inventory 本身在运行后采集。没有真实 Updater、App 内 Agent/Provider、活动业务、错误详情 UI 点击或 App abort 的完整证据。
- 6.4：真实 Codex run5 通过；run6/run7 前三次 success/Err/panic 通过，但第二会话返回文本且 leaveCount=0。run7 已确认工具发现成功；未调用原因尚未确认，停止进一步 Provider 调查，整体保持未勾选。
- 6.5：本阶段工程提交包含已审查的 B 差量和实际验证记录。OpenSpec strict 1/1、19 行映射、173 个本次 Rust 文件格式检查通过；staged diff 仅 194 项本次文件，无 unmerged 或范围外改动。用户明确授权在上述两个外部失败仍保留时合入；这不是将失败改记为通过，也不授权额外修复。

7 个 Requirement、19 个 Scenario 仍为 Proposed；Current 推广、Human Accept 与发布未发生。工程提交只收束当前代码；未验证组合继续保留在 coverage 与 [verification.md](verification.md)。

## MCP 结果契约衔接（已推广 Current）

- [x] 本次 MCP 结果、拒绝／异常资格与诊断投影已实施并收敛到 Current；执行证据与仍保留的失败、未验证范围见实施记录。本项不完成本 Change 的其他任务，不表示全部 Catalog、所有 Provider 或 Native Cua 已通过。

## 2026-10-26 删减修订

按本次授权撤回低频异常的递归恢复承诺：删除通用两阶段任务与类型擦除、监督故障准入锁、回执层重复 panic 捕获。普通 Result、实际阻塞工作完成、资源 owner 收束继续保留。旧监督故障／恢复及处理链再次 panic 的历史测试记录不作为本次承诺或通过证据。验证使用现有任务接收、普通失败、调用方离开与资源收束测试，不新增防止代码回来的扫描或门禁。当前修订的实际执行结果见 verification.md；原生 App 与真实 Agent 尚未验证。
