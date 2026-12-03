## Why

服务启动的即时进度、启动记录与聊天执行卡共享 ActionExecution，却分别解释步骤与外观。进一步审计确认，Definition 文档、Evidence 内容与历史正文也在不同入口中重复组织。共享外壳已经存在，但相同内容的类型、错误与完整性规则仍分散。

本方案以“组件按领域内容类型渲染，容器负责入口与布局”为原则，补齐读取控制器的责任，形成可分批替换的第一轮范围。

状态：2026-09-26 Proposed，已按指令在独立 worktree 实施首轮代码，工程结果与验收缺口见 verification.md。原方案文档提交仅收束方案；本轮工程实施仍为外部开发工具执行，不表示产品内 Definition 确认、Ready 或 Human Accept。

## What Changes

- 首轮收敛执行详情、Definition 文档、四类 Evidence，以及相应历史正文；扩展已有内容能力并移除被替换的重复实现。
- 领域读取控制器负责归属、版本、异步读取和既有命令；内容组件负责类型呈现与局部阅读状态；容器负责选中对象、外壳、位置、布局和导航。
- 同一执行通过现有进度、记录和聊天入口复用内容；记录查询纳入 approveAndRun、resumeChange、startPreview、stopPreview，并使用“执行记录 / Execution records”名称，不新增独立执行中心。
- 文档共用目录与正文转换，保留不同入口的流式审阅、详情与修订比较职责。
- Evidence 共用类型渲染与受控读取，明确摘要、完整阅读和原始内容。
- 历史按已有类型适配正文，保留事件快照与适用性；部分 Action 事件仅展示已有单步变化或结算摘要。

## Scope

第二轮候选为 Capture 正文、各流程的阶段进度展示部件和无状态图布局。它们只保留在本次设计清单，不进入本 delta 的实施承诺。

本方案不改变 Core 生命周期、Provider 策略、执行调度、权限、历史持久化格式、Evidence 准入、全局主题数值或 Human 确认规则，不引入万能渲染注册表、插件协议、全局内容缓存或新的业务实体。

## Impact

新增 Proposed capability：domain-content-presentation，专门约束跨入口内容呈现。既有 change-definition、preview-runtime、change-workspace-presentation、trusted-evidence-candidate-gate、change-event-history 的领域权威保持；active Change 的衔接与入口定位冲突见 [design.md](design.md)。本 Change 不直接推广 Current；首轮同步相关 active delta，合并 init 已推广的基线后以 change-workspace-presentation MODIFIED delta 承接执行记录入口约定，归档快照保持原样。

- [设计与迁移方案](design.md)
- [拟议行为与场景](specs/domain-content-presentation/spec.md)
- [实施任务](tasks.md)
- [场景验证计划](coverage.md)
- [本轮方案校验](verification.md)
