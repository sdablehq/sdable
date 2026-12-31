# 06 独立审查

[冻结任务 6.6](tasks.md) · [对照结果](verification.md) · [真实退回记录](retest.md)

两个审查上下文均独立于实现，2026-12-30 13:42 在第二轮实机结果记录后开始审查。第一位事先根据原任务独立列出 15 格，第二位从固定来源与工程边界检查。下面保留退回时的判定。两人复核了同一份 66 文件清单 `2b3dcbfe…453dcf`。Rust 文件定位相对 apps/desktop/host/src/agent_runtime/，行号均对应当时的版本。实机行号为 parity06-repair-ui/observations.jsonl。

## 正确性初审

**退回。** 受控 15 格有执行记录，另有两条 ACP 准备路径漏掉原归属的交接。真实关闭与认证也不能按全通过汇报。

| P06 | 查验依据与判断 |
| --- | --- |
| 01、02、23、25 | supervisor/registry.rs 26–69、supervisor/driver/independent_driver/route_tests/coexistence.rs 64–282。duration-green.log 35–37、77–102 对照同场操作、参数及调用次数。未协商零次写出，SDK 只续聊，独立驱动不支持分页。 |
| 03–06、26 | session_controller/history/access.rs 36–136。补偿、原身份恢复、冷读、切换在已测路径通过。preparation.rs 263–280、307–320 仍直接移除。driver.rs 428–488 未对任意失效弱引用开放重新绑定，因此原会话可能不能继续。 |
| 07–13 | dispatch.rs 9–23、steering.rs 131–149、250–257、324–333。steering/tests/routing/receipts.rs 128–165 与 validated-wide.log 核对管道、冷读阶段、跨连接与失效。 |
| 14–18 | supervisor/driver.rs 572–633、acp_host/lifecycle.rs 104–157、170–200。重复关闭、旧完成及退出隔离在已测路径通过。另有准备绕行待修。 |
| 19、20 | validated-wide.log 78–86、176–182、220–224、483–488、742、1105–1112。保留能力回归通过。 |
| 24 | 217、229、245、248 行均无新增，249–253 行点击后原会话收到一次。258–260、270–298 行原身份冷恢复。6.2、6.5 在现有证据范围通过。6.1 关闭未确认、6.3 真实会话未验证。 |

## 分工及范围初审

**没有发现职责扩张，另指出相同的准备分支阻断。** 独立核对固定 Orca 原文、参考运行 20 项 274 条事件及起点差异。未将参考产品的全部功能计入 06。

| P06 | 查验依据与判断 |
| --- | --- |
| 01–05、25 | supervisor/registry.rs 30–70、104–139、supervisor/driver.rs 7–37、395–522、719–780。测试驱动通过共同登记进入，无优先匹配。准备阶段须实现 SessionDriver 和发布。通用操作无需新增厂商分支。 |
| 06、26 | session_controller/history 的 access、exact_turn、local、native_pages 使用持久身份。stream.rs 35–55、101–126、179–193、326–375 沿用同一缓存。时长变化有原规范依据，匿名诊断只在测试编译启用。 |
| 07–13、19、20 | steering.rs、supervisor/admission.rs、dispatch.rs、acp_host.rs、cursor_sdk/turn.rs。驱动负责准入、回执和原生调用。Core 仍负责队列、结算。主动通知、Observer 和 Workspace 职责未变。 |
| 14–18 | acp_host/lifecycle.rs、cursor_sdk/session.rs、acp_process/registry.rs、connection_shutdown.rs。普通释放确认唯一归属，组关闭按当次凭据，命令层复制持久事实，未扩展强关授权。全局清理不能替代单会话证明。 |
| 21–23 | 未增产品 TS、存储格式、厂商或调度器。两个测试文件头检查问题在起点存在。 |
| 24 | 核实收发与草稿修复。301–305 行首关失败和重试成功分开。无 Cursor 真实收发。未建立会话的另一草稿不据此判定丢失或找回。 |

共同疑点的可达性由 commands/application/agents/agent_preparation/mod.rs 353–385、927–944 与 acp_host.rs 218–252 补证。同一代次允许重新准备，初始化空键探测失败不代表旧 Host 的其他会话都已退出。原有进程保护能拒绝双写，但不能替代原归属的正常交接。两位审查者均未声称正常 Settings 切换经过这个异常分支。

## 退回后的实证与修正

- **13:46 实际复现。** prep-red.log 29、49 行，两条都先完成真实子进程首发，再走生产 prepare_at_generation_with_intent。同代次重试探测失败并恢复，旧弱引用失效，报原驱动在释放前消失。另一条更换启动材料并保留原 Host 借用，报仍被原驱动占用。两者都没能使用原身份继续。
- **限定修正。** preparation.rs 在换配置和探测失败两处都按预期原实例执行替换或退役。supervisor/driver.rs 的 retire_and_publish 在同一锁序核对当前发布、保留原归属、发布替换者。原生握手在共享索引外执行。SDK 与业务选择规则未改。
- **13:49 初次复验。** prep-green.log 的 49 项通过、0 失败、0 忽略、2816 过滤。两例各只建一次原生会话，原实例一次关闭，新实例一次 load 和一次显式输入。旧握手的迟到测试虽然绿了，但单独运行耗时 15.46 秒，不能排除初始握手串行化后靠旧进程超时放行。不将该结果作为迟到拒绝的证明。
- **13:53 补强证据。** 仅改 [preparation_handoff.rs](../../../apps/desktop/host/src/agent_runtime/supervisor/driver/independent_driver/route_tests/preparation_handoff.rs)。先完成首次能力协商，再用文件信号阻塞旧探测，核对继任者已准备好且旧工作线程尚未返回，才放行并核对实际拒绝标记。继任者仍为当前实例，只收到一次输入。prep-strong.log 三项均通过，0 忽略、2862 过滤，1.78 秒。
- **复审版本。** revision.sha256 为 `1081ed27…92907`，最后 recheck.sha256 为 `fd5e385b53d21a89f62ef3d432a954962768dac648ce43876be74b4470a635ae`。两清单只有上述测试文件不同。相对初审仅多改两个产品文件、一个测试入口并新增该测试文件，合计 67 份。二进制指纹为 `1a3705a99d4a35edf9c066c1173a0a3b5b813873e3c603a161b260b49657ee97`。prep-wide.log 的全组回归在相同产品代码上跑出 1048 通过、0 失败、66 忽略、1751 过滤。原 1056 个用例状态未变，新增 57 个通过及 1 个按需运行的实机用例。两轮共同发现只记一次。37 个不同名称曾失败后通过，包含回归、不同输入和同一机制的多个反例。

## 6.6 复审

- **正确性复审通过退回项。** product06 核对 preparation.rs 263–293、312–321 与 supervisor/driver.rs 551–602。等待探测前已放开代次锁，替换时按绑定、注册表的顺序持锁，核验原对象，锁外析构。没有发现相反顺序。preparation_handoff.rs 161–168、203–242 与 prep-strong.log 19–61 证实新准备先完成，旧拒绝后到。与初审的 1111 项逐名对比，原状态全部一致。
- **分工复审通过退回项。** scope_final06 对 P06-04、17 复核 preparation.rs 263–335、supervisor/driver.rs 547–602 及初审以来的完整文件差异。两处准备路径均走同一交接规则，未移入账户选择、队列或持久化职责。最后一次变更仅强化 Unix 测试。两人各自复核 67 项指纹及实机构建。
- **增量实机。** 两人核实 [最后一轮 Settings](verification.md#双审退回后的最终记录) 33–85 行只有一次主动发送，原会话回复，另三会话不变。重载前的另一份草稿未发送，无法据此证明跨重载保存。88 行本次关闭完成。两项审查均保留 6.1、6.3 的原限制。
