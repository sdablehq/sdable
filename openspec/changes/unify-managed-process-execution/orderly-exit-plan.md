# 应用退出方案：由资源所有者完成正常关闭

状态：Proposed，2026-09-30。用户已明确要求按照本方案实施；本轮源码与定向工程验证已收束，保留门禁及原生/真实 Agent 验收待处理。代码和局部测试不作为推广 Current 或 Human Accept 的替代证据。

行为权威为 [application-exit delta](specs/application-exit/spec.md)；本文解释责任、执行顺序与验收。[coverage-plan.md](coverage-plan.md)映射 Scenario，[validation.md](validation.md)区分历史执行结果与本次方案检查。

2026-10-25 接口细化见 [生命周期协调与资源 owner 方案](owner-lifecycle-plan.md)。该轮仅设计，复用本文的正常/明确强制行为；以下保留此前实施及验证边界。

## 1. 本轮边界

正常退出：停止接纳新工作 → 审查并取得所需的活动工作中断确认 → 通知各资源所有者正常关闭 → 等待真实结束、回收和必要保存 → 结束应用。某项未结束时，保留所有者并告知用户；只有用户随后选择并确认强制退出，才升级终止。

本轮落实四项行为：

1. 补齐现有所有者的通知、等待与回收责任，关联清理入口遵循同一策略。
2. 删除无实际资源关联的 Project 前置判断；未打开、离线或准备失败不自动等于有工作不能关闭。
3. 正常等待、忙态与拒停作为具体通知；仅真实操作、身份核查或必要保存失败产生错误。
4. 首轮存在活动工作时先确认中断，只有空闲资源时直接正常关闭。明确强制退出另行提示风险。

不实施全量 ProcessExecutor 迁移，不改变应用正常运行时一般任务的超时规则，不新建资源数据库、业务生命周期或后台守护服务。既有显式 Stop、删除与安装更新保持原授权边界；其回调与本轮退出重叠时，必须遵循同一资源所有者的决定。

## 2. 已归集的问题

| 现象 / 触发 | 可确认的最早错误边界 | 统一处理 |
| --- | --- | --- |
| Projects 刚出现，探测仍运行，退出被拒绝 | exit.rs 把未激活 Project 与无关的全局有限进程数量组合成所有权门禁 | 从实际所有者取范围；展示用读取不决定能否通知 owner |
| 首轮中断时机 | ExitCoordinator 对活动业务与辅助资源需要作出不同决定 | 关闭顶层准入后核实范围；活动工作先取得中断授权，正常关闭超时后再提供继续、返回与明确强制的选择 |
| 拒停、忙态与失败混在一起 | 停止结果不能区分仍持有资源与操作失败 | 所属边界区分关闭完成、待关闭和真实失败，不按字符串重新分类 |
| 主入口正常等待，回调却强杀 | Browser 错误移除 slot、Native 租约释放、探测 Drop、有限命令 deadline/reader 清理仍可直接 kill | 先建立 owner 关闭策略，再触发取消；所有释放与超时入口服从同一决定 |
| 慢关闭导致其他资源迟迟未被通知 | 通知与等待逐项串行，或总 timeout 丢弃整个编排 | 独立 owner 先全部发起关闭，再各自有界等待；依赖顺序留在领域 owner |
| Preview 正常拒停被自动升级 | Bundle stop 默认 TERM 后 KILL，Tilt worker 清理没有区分应用退出模式 | 显式正常 shutdown 与 force；待关闭保留 process record、binding 和 owner |
| 父进程结束仍有后代，或 owner 忙 | 直接 Child 结束、锁忙或 Stopped 投影被误作整组结果 | 保留组身份与 owner；忙态有界返回待关闭，整组核实后结算 |

这些是源码与局部测试暴露的责任缺口。本次刚启动 App 的原生现场没有完整保留，不能把源码分析写成原生复现；排查止于上述关闭链和同一根因的关联入口。

## 3. 资源所有权

| 既有所有者 | 范围与调用链 | 完成、失败与恢复责任 |
| --- | --- | --- |
| 最小 Host / ExitCoordinator | 菜单、Cmd+Q、Dock、应用内退出 → 同一请求、准入和阶段 | 汇总 owner 结果；全部正常收束且必要保存完成后放行，不另存资源生命周期 |
| Session / Turn / Project 执行 | 已接纳启动、排队项、活动 Turn、Goal 续跑、Stop All | 关闭续跑准入，按既有取消竞态结算并保存；历史 needsInput 不算活动执行 |
| ACP 连接所有者 | 当前及退役连接，独立于 Session 注册表 | 先给协议取消机会，再 EOF、等待、回收 Child；无子树证据不宣称任意工具均已回收 |
| 有限进程与探测所有者 | process.rs、adapter_process.rs、Agent refresh | 登记与启动不可漏过围栏；正常通知后保留 Child/等待任务；reader 也须有界 |
| Preview 实例 / Provider | 全 Host RuntimeStore → 原实例停止边界 → frozen Service / Bundle | shutdown 返回 stopping/stopped；未完整收束不写 settled，不清空身份伪造成功 |
| Browser / Native 辅助所有者 | Browser worker；Native channel、daemon、indicator 与 Turn lease | 协议关闭；回调、租约释放与 Drop 不丢失仍活着的资源，同一 owner 重试 |
| Attempt / Tilt 监督所有者 | 已有 Session、generation、进程组、worker、Provider | 模块内按依赖停整组；主进程退出或 disable 成功不等于整组完成 |
| App / Project 准备所有者 | 最小 Host 已接纳的准备和维护 | 停在既有持久安全边界；未到达是等待，真实写入失败保留诊断；Registry 未建也不能绕过 |

同一 OS 资源只有一个关闭决定来源。底层信号、等待与登记工具可复用；全局 PID 计数或通用回收器不能绕过 ACP/Preview 协议及其关闭模式。此表用于审查既有调用链，不要求新增运行时总注册表。

## 4. 统一关闭合约

每个实际 owner 负责以下动作；具体类型留在所属模块，不强制新建通用框架：

- 接受正常关闭意图，停止新使用方与业务续跑；意图必须先于取消回调、EOF、等待丢弃或租约释放生效。
- 发出所属协议的正常通知，如 Turn cancel、EOF、TERM、Provider shutdown；重复请求不能产生第二个 owner 或重复终态。
- 有界观察与回收；发送通知、调用超时都不算资源结束，未结束时保留 owner。
- 接受明确的强制决定，仅升级已证明归属的残留，仍有界回收并保留未核实结果。
- 返回应用时解除本轮限制；已停止工作不重跑，剩余资源仍服从原冲突规则。

| 结果 | 必需事实 | Host / UI |
| --- | --- | --- |
| 关闭完成 | 所属资源已核实结束并回收，必要记录已保存 | 移除剩余项；全部完成后正常退出 |
| 待关闭 | 具体资源存活、正在收束、暂时忙或未到安全边界 | 通知对象和原因，保留 owner，提供继续关闭、返回应用和强制选择 |
| 真实失败 | 关闭所需身份、协议、系统操作或必要保存确实失败 | 保留原始错误及主次诊断，继续其他独立 owner，允许重试、返回或明确强制 |

未知归属不是普通拒停，不得误杀或伪称已清理。仅展示名称、Project 元数据或业务清单读取失败，在实际 owner 能核实并完成关闭时不构成退出门禁。

## 5. 正常退出顺序

1. 最小 Host 建立同一退出请求，关闭顶层准入。各 owner 原子处理“已接纳并受监督”与“未接纳不能启动”；重复退出回读原请求。有活动工作时，先列出范围并等待 Human 确认中断。
2. 在任何取消、lease release 或通道关闭前，给关联 owner 建立本轮正常关闭策略。局部 busy 不得跳过这一步；超时和错误可保留真实失败，但不能自行升级 force。
3. 所有独立 owner 先获得关闭请求，不等首项耗尽宽限才通知下一项。内部依赖仍由 owner 管理：Turn 取消与保存所需 transport 先保留；Preview 正常停止不得先触发会强杀的 worker 清理。
4. 各 owner 有界等待与回收。控制调用不能无限等锁；IPC/Future/观察结束不释放资源所有权。必要清理和保存子命令可继续，但仍有归属、登记和期限，不借此接纳新业务。
5. 汇总结果：全部完成则正常退出；待关闭显示通知；真实失败显示诊断，并保留其余剩余项。资源自然结束后自动更新并继续原退出，不要求再次发起退出。

owner 的宽限沿用资源契约，是观察期限，不是自动强杀授权。禁止以一个会丢弃全部 owner 的总 timeout 跳过尚未通知的资源。UI 不拥有重试和完成判断，不显示推测百分比。

## 6. 返回、重试与强制

- 继续关闭：同一 owner 复核剩余资源并补齐保存；不重跑 Prompt、业务命令、已结束服务或历史执行。
- 返回应用：退出请求回到 Idle，恢复可恢复的准入。旧观察者可完成原资源收束，但不能结束 App、改写下一轮退出或释放新租约。
- 选择强制：显示“剩余工作会被强制中断，未保存记录可能丢失，外部资源可能残留”的确认；取消确认仍处于待关闭状态。
- 确认强制：仅在正常尝试后仍有待关闭项或真实失败时接受；所有独立 owner 均得到强制与有界回收机会，再结束 App。必要保存失败不再无限阻止此明确异常退出，不能记为正常成功。
- 自然结束：决定页面或强制确认可见时，若已全部收束，Host 可正常退出；迟到按钮不能强制另一轮请求。
- App 更新：复用关闭实现，仍需原安装批准和校验；待关闭或失败不能继续安装。失败/取消只释放自身限制，不获得额外强制权限。

## 7. 必查的关联入口

| 入口 / 触发 | 正常退出期间的约束 | 验收 |
| --- | --- | --- |
| 关闭命令、Stop All、Preview stop | 同一 owner 去重与模式判定，不能相互升级 | E03、E09、E34–E35 |
| Browser / Native 请求失败、EOF、broken pipe | 不移除 owner 后 Drop 强杀；区分预期关闭与真实错误 | E39 |
| Turn 完成、取消、lease release | 使用权释放与底层回收分开，只处理匹配租约 | E40 |
| deadline、reader 超时、probe early return | 保留真实超时，升级权限仍由同一 owner 决定 | E41 |
| IPC 等待丢弃、Future abort、组件卸载、Drop | 监督所有权保留到真实收束 | E42、P17 |
| 操作锁或停止围栏忙 | 有界待关闭；其他独立 owner 继续，不绕过锁走另一 kill 路径 | E35 |
| 返回后旧回调、新退出请求 | 复用现有请求/资源身份防止串代 | E32 |
| 关闭期间的必要子命令 | 仍登记、受范围与期限约束，不重新开放业务准入 | E33 |

## 8. Spec 与协议关系

- 本 Change 修改 Current application-exit 的完整 Requirements。保留旧 Scenario 标题作追溯；首轮活动工作确认与正常关闭后的决定各自遵循对应 Scenario。
- managed-process-execution 的 deadline/cancel 在应用退出模式下统一引用 application-exit；不再允许错误与超时清理自行升级。
- [Tilt 监督差量](../encapsulate-tilt-supervision/specs/workspace-runtime/spec.md)拥有整组停止、generation 和恢复；本轮不顺带完成其全量重构，调用方不能另组恢复、disable 与强杀路径。
- [存储准备差量](../unify-stepwise-storage-upgrades/specs/project-management/spec.md)拥有持久安全边界；本轮只衔接退出请求与结果，不改变迁移规则。
- Bundle 需要明确的正常 shutdown 协议；旧 Bundle 不支持时报告协议失败，不能静默回退到自动强杀的 stop。App、Web/Tauri Bundle 配套交付和 release impact 属于实现验收。
- 不新增持久业务字段或版本；若已有记录不足，必须先回到 Spec 调整方案，不能施工时临时补 Schema。

采用已有 Tokio 的通知并等待模型和单 owner 监督语义，参见 [Tokio Graceful Shutdown](https://tokio.rs/tokio/topics/shutdown)与 [systemd KillMode / KillSignal](https://github.com/systemd/systemd/blob/main/man/systemd.kill.xml)。macOS 不依赖 systemd，进程组不冒称 cgroup；由 Human 决定强制时机是本产品差量。

## 9. 开工条件与有限批次

按用户实施指令恢复施工；已先完成一轮有边界的调用链审查，并按以下条件控制各批次：

1. 每个 owner 的启动/登记、正常关闭、错误、超时、租约释放、Drop、重试与强制均明确归属，缺口归入同一清单。
2. 固定结果语义、模式生效顺序、监督所有权与必要清理准入。共享接口只有一名负责人修改，下游随后适配。
3. 把未完成草稿逐项对齐方案，删除冲突的旧退出路径；草稿已有测试不直接等于新方案通过。
4. 每批验证后再推进；新证据改变责任边界时，暂停相关批次，先更新清单、Spec 和 coverage。

| 批次 | 责任边界 | 进入下一批的条件 |
| --- | --- | --- |
| A：资源合约 | finite/probe、ACP、Browser/Native；协调者审查共享接口 | 真进程证明合作、拒停、force、回调/Drop 不越权、登记竞态与重试 |
| B：领域适配 | Preview/Bundle/Tilt、Session/Project、准备 | 依赖顺序、整组回收、保存失败、busy、旧租约与恢复通过 |
| C：Host 与 UI | ExitCoordinator、编排、投影、IPC | 首轮正常、全部独立通知、返回/重试/强制、请求隔离和更新授权通过 |
| D：综合验收 | 协调者统一验证与旧路径检查 | Spec/coverage、受影响实现、原生与真实 Agent 分层留证 |

接口确定后，A 内不同 owner 可以并行；不能由各 Agent 分别定义关闭模式或同时改共享状态。协调者拥有 finite/probe 和共享 Process API；资源 Agent 拥有 ACP、Browser/Native；Host Agent 拥有请求身份和编排；UI Agent 拥有投影与浏览器夹具。

## 10. 验收与成立条件

| 组 | 必须证明的情况 | 证据层 |
| --- | --- | --- |
| 首轮与范围 | 未打开 Project + 探测/ACP、活动 Turn、多项目、无 Session 的 Preview；活动工作先确认，纯辅助资源直接清理 | Host、浏览器、原生 |
| 所有权与并发 | 启动登记、取消回调、Turn 结束、Drop、deadline、busy、返回后迟到观察 | 同步握手的真实子进程和契约测试 |
| 正常 / 强制 | 合作资源正常结束；EOF/TERM refuser 存活并通知；明确 force 后回收 | 真进程、Provider、原生 |
| 依赖与回收 | 一项等待不遗漏其他 owner；父进程退出但后代存活；清理子命令可执行 | 编排与真实进程组测试 |
| 失败与恢复 | 保存失败、未知身份、部分完成后重试、异常重开，不重放业务 | 故障注入、原生恢复 |
| 入口与授权 | Cmd+Q、菜单、Dock、窗口关闭原意、更新批准、丢事件回读 | 浏览器、原生、更新回归 |
| 真实 Agent | 运行、工具使用、取消、transport 退出与资源核查 | 真实 Agent 路径；注明 Provider 子树证明边界 |

逐条映射 Scenario；测试发现、编译、执行与正式原生产物分开记录。Current 只在能力成立后推广；测试或 commit 不代替 Human Accept。

实施验证记录见 validation.md。IPC / writer / 更新诊断夹具的既有问题继续按用户决定保留：完成不受影响的工作后等待处理，不绕过失败门禁提交，不顺带修复。原生和真实 Agent 验收独立列示。

## 2026-10-01 Cursor 正常关闭补充

本轮只修复 Cursor 连接关闭，不扩展全量进程迁移。现场确认 Host 已关闭输入，Cursor 仍存活；同版本仅 initialize/authenticate 的独立实例在 EOF 后等待 10 秒仍存活，SIGTERM 后约 19 毫秒退出，观察到的诊断进程组无残留。该对照不证明活动 Prompt、原生 App 或任意脱离归属的工具后代。

问题按一个责任边界归组：

| 现象 | 原因与责任 | 实施边界 |
| --- | --- | --- |
| 空闲 Cursor 长期 pending | 当前 Cursor 的 EOF 只关闭输入流，正常终止还需要 Provider 通知 | 扩展现有 ProviderLocalHooks，由 Cursor 定义 SIGTERM；共享 owner 执行 hook 并等待 |
| 通知后退出 143 会被当作异常 | 通用 owner 只接受零退出码，缺少本次通知对应的 Provider 结果判断 | Cursor 定义允许的结果；owner 只有记录本连接通知成功后才应用，不放行其他 Provider 或未请求的异常 |
| 退役、重试与正常退出可能不同步 | 多个既有入口均拥有同一 Child | 从原关闭输入边界接入同一 hook；Child 锁保护通知与回收，忙态仍有界，成功通知不重复 |

成熟约定采用 [Cursor 官方 ACP 示例](https://cursor.com/docs/cli/acp)的 stdin.end() 后终止子进程；[Node.js child_process](https://nodejs.org/api/child_process.html#subprocesskillsignal)说明默认信号为 SIGTERM，通知成功不代表子进程结束。共享 ACP 协议本身不增加 Cursor 专属信号、退出码或名称分支，也不新增 Provider 生命周期或持久字段。SIGKILL 与完整工具树强制收束继续受既有 Human 明确强制边界约束。

有限批次：先补 delta 与覆盖，再接 Provider hook/原 owner，最后验证成功、拒停、异常、重试、其他 Provider 与真实 Cursor 空闲连接。原生安装版和真实活动工具关闭分别留证，工程 commit 不代表其已完成。
