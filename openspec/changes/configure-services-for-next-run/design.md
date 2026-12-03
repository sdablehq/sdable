## Context

选择配置表达下次运行意图；AttemptRuntimeBasis 与 Binding 表达本轮已采纳选择和运行事实。当前 UI 的 editDraft 限制与 RuntimeStore 的冻结复用规则共同阻止 Running 修改选择生效。这是已授权的行为调整，不把旧行为追认成缺陷。

## Decisions

1. Core 在现有 ChangeRuntimeCapabilities 增加派生 editRuntimeSelection decision。可编辑 Draft 与健康 Running 允许；Ready/Done/Cancelled 不适用，清理、损坏关系等既有拒绝边界保留。运行中的普通 Agent Turn 不阻止保存下次选择。Host 写入入口与 UI 使用同一 decision，保留 selection revision 冲突检查。
2. ChangeRuntimeSelection 仍是唯一可编辑选择。Some([]) 明确表示无服务，None 仍表示既有默认继承；不得把空选择猜回默认。选择编辑不触发 Start/Stop，不修改 Definition 或当前 Basis。
3. Human Approve & Run / 再次运行在一次启动准入边界捕获选择和解析后的依赖图。组件准备、资格检查、ActionExecution 计划与启动均引用同一输入，不在各步骤重新读取可变选择。后续编辑合法，但只影响下一次启动；不得被旧 RuntimeStore 快照覆盖。
4. RuntimeStore 在显式新运行模式采纳这份输入，使用既有 runtime_revision/digest；同一完整输入（包括 selection revision）可复用相同基础，不为点击次数制造新身份。选择修订、服务图或必要配置变化时建立新的基础，空图与非空图对称。Preview 普通启停继续复用本轮选择及现有配置刷新规则。
5. 新基础发布前，以旧 Basis、Binding 和所有权回执清理旧运行，覆盖被取消的服务及其依赖。不能按新选择计算旧资源清理范围。清理失败不发布新基础、不启动新服务；旧资源已清理但后续启动失败时如实保留失败，不宣称旧运行仍在运行，也不静默回退。
6. 已提交新基础后，启动失败沿现有补偿记录清理本次创建资源。普通恢复读取已提交基础及回执；不得在重启时重新读下次选择并自动替换或重放结果未知的操作。
7. 当前 Preview/worker/reviewer 继续读取本轮 Basis 与真实运行状态。当前交互与 Agent list 按本轮 Basis 成员及 digest 解析；历史 Capture 读删保留原 Binding，旧 Viewer lease 按既有 owner 中的 Attempt、可选 Service 与 leaseId 释放，不依赖当前目标数量。保存下一次选择不改写历史 Capture/Evidence/Review；Requirement 仍按承诺验证，不因取消 Service 自动通过或删除要求。
8. UI 通过 editRuntimeSelection 提供编辑，直接展示保存的下一次服务选择。按 Human 的展示精简要求移除下次生效说明、本轮选择摘要和依赖自动启动说明，并删除仅供摘要使用的 Preview 读取与刷新参数。本轮事实仍由既有运行与 Preview 投影负责，选择编辑不改变本轮 Basis。配置读取未知与已知空集合分开，出错不补空、不开放原本不可编辑的状态，不持久化第二状态源。

## Reuse and ownership

已有的配置意图与冻结运行输入足以承载此能力，无需新增控制面或生命周期。复用一次命令上下文、已有 CAS/revision、Runtime owner、清理回执和 startup dependency plan；不引入通用调度、独立恢复框架或自动 reconciliation。

- 协调者：本 Change 方案、所有 Spec/coverage/verification、冲突 delta 对齐、最后 staged 审查、提交和 init 合并。
- 后端 Agent：crates/sdable-core 下相关 runtime/capability 及邻近单测；apps/desktop/host 下选择命令、启动/预检/Preview 相关路径及邻近单测；apps/desktop/src/types/projection.ts、types/runtime.ts、types/preview.ts 等确有必要的合约类型。不得编辑 UI 组件、翻译或浏览器用例。
- 前端 Agent：ChangeDefinitionSection、ChangeServiceSelector 及必要调用方、翻译/样式、quality/cases/preview/runtime-configuration.spec.ts。消费 editRuntimeSelection，与后端约定投影接口；不得改 Rust、Spec 或合约类型。
- 两位实施 Agent 在同一个隔离 worktree 处理不重叠文件。共享接口变化先报告协调者，禁止双重 owner。
- 施工完成后由未继承实施上下文的独立 Agent 审查；只修复确认与本目标相关的问题。

## Risks and recovery

- 选择在启动过程中变化：检查与启动固定准入输入，后续选择保存不丢失。
- A→空时遗留 A 资源：从旧运行 owner 清理，不能因新图为空提前跳过。
- 空→B时一直复用空 Basis：仅显式新运行走重新采纳，普通重启仍保留空 Basis。
- 启动动作与独立 Preview 并发：沿现有 lifecycle 排他拒绝冲突，错误保留稳定身份。
- 取消服务不等于豁免验证：旧材料来源不被重写，证明不足仍保留。

## Validation budget

先运行严格 OpenSpec 校验、Scenario/Catalog 结构检查和受影响的 Core、Host、浏览器测试；前端构建通过 Catalog 执行一次。只因本次变化、失败或审查修复重跑必要检查。完整 Core/Host 套件若运行，必须通过 Catalog；不重复广泛验证或为 fixture 绿灯修改无关代码。

真实 Native/Agent 测试作一次可行性检查；已有入口或环境不可直接使用时记录未验证项，交由用户实机操作，不反复安装/配置/运行重型环境。用户已明确允许保留此类证据缺口。任何编译或明确的本次缺陷仍需解决后才合并。

验收重点：Draft/Running 权限；A→空、空→B、A→B及依赖；启动中修改；普通 Preview 与重启不采纳；清理失败、发布/启动失败及重试；服务选择编辑与本轮运行事实保持独立；历史证据保持归属。
