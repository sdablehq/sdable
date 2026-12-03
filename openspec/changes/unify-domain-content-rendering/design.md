## Context

状态：2026-09-26，首轮代码已在独立 worktree 实施，工程验证见 [verification.md](verification.md)。实施基线为 eab572ac；Current 未推广，原生 Tauri 与真实 Provider 正文路径仍待验证。本文属于内部 OpenSpec 设计，不是对外能力文档，也不是第二行为权威。

目标：相同内容在不同入口复用一个语义实现；实时与历史、完整材料与部分记录仍由真实来源区分。

## First principles

表面现象是同一次启动在进度框与记录中形态不同。已确认的最早可控分歧位于前端内容投影与渲染边界：外壳已有复用，步骤、文档目录、内容类型与错误规则仍被入口组件独立实现。

实施前源码证据：

| 内容族 | 当前生产者与事实来源 | 重复消费者 | 最小整改边界 |
| --- | --- | --- | --- |
| 执行 | Host 持久 ActionExecution、事件与快照 | [ExecutionProgress](../../../apps/desktop/src/features/actions/ExecutionProgress.tsx)、[StartupReview](../../../src/features/projects/StartupReview.tsx)、[ActionExecutionCard](../../../apps/desktop/src/features/chat/ActionExecutionCard.tsx) | 执行内容、依赖投影、输出归属与读取合并规则 |
| Definition | 流式 Review、持久 DefinitionDocuments、修订 proposal、历史快照 | [DefinitionReview](../../../apps/desktop/src/features/chat/DefinitionReview.tsx)、[ChangeOpenSpec](../../../apps/desktop/src/features/projects/ChangeOpenSpec.tsx)、[DefinitionRevisionPanel](../../../apps/desktop/src/features/projects/DefinitionRevisionPanel.tsx)、[ProjectEntry](../../../apps/desktop/src/features/projects/ProjectEntry.tsx) 内的 Specs 正文 | 文档目录、Specs 正文、本地化与完整性呈现 |
| Evidence | 受控原件读取与已核验历史正文 | [RequirementEvidenceTabs](../../../apps/desktop/src/features/projects/RequirementEvidenceTabs.tsx)、[EvidenceOriginalDialog](../../../apps/desktop/src/features/projects/EvidenceOriginalDialog.tsx)、历史 FieldValue | 类型渲染与有界读取，保留不同事实来源 |
| 历史 | Core HistoryData、有界查询与 historyVersion | [ExecutionDecisions](../../../apps/desktop/src/features/projects/ExecutionDecisions.tsx) 的 Body / FieldValue | 已知事件适配与领域正文分发 |

实施前执行进度按数组次序连线，记录按 dependsOn 排布；Preview 读取有 revision 门禁，项目事件列表更新采用直接替换。文档审阅与详情使用 OpenSpec 本地化投影，修订正文另行直接渲染。Evidence 摘要使用 Markdown，完整弹窗将 text 当普通文本；需把“阅读”和“原始内容”设为明确阅读方式，而非让入口偶然决定。上述为源码事实，未据此声称已复现原生缺陷。

## Spec basis

| 权威 / 相关 Change | 本方案复用的 Requirement 与 Scenario | 处理方式 |
| --- | --- | --- |
| [Current change-definition](../../specs/change-definition/spec.md) | Definition 使用经过验证的 OpenSpec 行为；一套按语言选择的文档；展示中文 Definition、未知结构关键字、拟议 Definition 无效 | 保留精确材料、原文和确认边界 |
| [Current preview-runtime](../../specs/preview-runtime/spec.md) | Preview 反映所选 Attempt Service；Service 就绪与未能就绪；观察不改变生命周期 | 执行结果和 Service 当前观察分别呈现 |
| [Current trusted-evidence-candidate-gate](../../specs/trusted-evidence-candidate-gate/spec.md) | 可信 Evidence 控制满足状态；Human 接纳与 Accept 独立；Human 仅查看证明 | 共享阅读不形成接纳或满足结论 |
| [Current change-event-history](../../specs/change-event-history/spec.md) | 对象与事件历史分工；Action 完整状态重新加载；精确历史内容；历史材料或版本不可读；有界只读接口 | 当前对象和历史正文各用自己的来源，不从事件拼出另一权威 |
| unify-preview-lifecycle、align-progress-dialog-timers | 可恢复进度流、乱序恢复、共享进度弹窗、按步骤输出、紧凑标题计时 | 扩展共同内容，保留内容插槽外壳和关闭不取消 |
| refine-definition-tabs-and-reference-links | 稳定页签、乱序材料、中断与空 Specs、专用确认 | 文档正文共享，六页签及确认控制器保持 |
| unify-chat-capability-views | 卡片共同外壳、必要状态、结构化 blocker、流式折叠保留 | 复用现有壳与 BlockerContent，不恢复类型专有外壳 |
| [change-workspace-presentation Current](../../specs/change-workspace-presentation/spec.md) | 定义 / 运行 / 记录分工、历史启动诊断、四类证据与旧读取拒绝 | 保持已有页面职责和 Evidence 操作边界 |
| [Current change-workspace-presentation](../../specs/change-workspace-presentation/spec.md)（来源：redesign-execution-workspace archive） | 启动记录只投影实际依赖、并行汇合、来源日志 | 保留依赖与日志语义；入口位置差异见下段 |

domain-content-presentation delta 拥有跨入口一致性、复用边界和首轮阅读行为；合并衔接的 change-workspace-presentation delta 只修改已成立的记录入口 Requirement。设计、任务与 coverage 分别映射这两个差量，不复制其他领域规则。Current 推广只在实施、证据与关联 delta 收口后进行。

首轮实施同步了当时 active 的 redesign-execution-workspace 与 unify-change-workspace。合并 init 8fd1147c6 时，前者已推广并归档：归档快照保留原样，本 Change 当时新增的 preview-runtime MODIFIED delta 已随 Current 职责重组迁至 [change-workspace-presentation MODIFIED delta](specs/change-workspace-presentation/spec.md)，完整承接 Current 的“启动记录只投影实际依赖”Requirement 和“并行步骤汇合”Scenario，仅将记录入口调整为 Change 记录页及四类执行共享正文。仍 active 的 unify-change-workspace 主题差量同步同一入口约束。Preview 保留查看当前进度入口；本次合并不推广 Current。

## Decisions

### 1. 三层职责

| 层次 | 输入与输出 | 身份 / 生命周期 / 失败责任 |
| --- | --- | --- |
| 领域控制器与读取适配 | 原有 Host / Core DTO、事件、命令；输出经归属与版本约束的可读材料 | 原模块拥有操作；读取按 Project / Change / 对象 / 版本隔离，保留原错误；订阅随所属页面或会话关闭 |
| 领域内容组件 | 明确类型及来源的材料；输出正文、状态、阅读控件和用户意图回调 | 无领域写入；仅持有页签、展开、缩放等局部状态；切换身份重置，刷新保留有效选择 |
| 入口容器 | 选中对象、现有外壳、内容和已有动作 | 管理入口、尺寸、布局、关闭与导航；动作调用原控制器，关闭不推断完成 |

类型以 Execution、Definition、Evidence、Blocker 等语义划分。组件不通过“处于聊天 / 弹窗 / 历史”的开关重做正文。摘要与完整阅读是有消费者的阅读方式，明确标识范围；不以入口名隐藏事实。

历史可能只有部分内容，因此复用粒度以真实输入为限。完整 ActionExecution 内容与 ActionSettled 摘要可以共享状态和步骤原语，但不能强转成同一完整对象。

### 2. 借鉴与选型

[GitHub Actions 的执行图](https://docs.github.com/en/actions/how-tos/monitor-workflows/use-the-visualization-graph)以同一次 run 展示实时状态、依赖与节点日志；[运行历史](https://docs.github.com/en/actions/how-tos/monitor-workflows/view-workflow-run-history)按执行身份进入详情。适合借鉴其“记录目录 + 执行详情”的阅读方式。SDable 已有 ActionExecution 与 Host 执行，不引入外部调度、存储或 CI 运行时；外部文档不证明本产品接入或原生行为。

内部成熟样例是 BlockerContent、ChangeLifecycleActions、InteractionPanel，以及被运行详情和进度共同使用的 ExecutionLogs。采用相同的组合方式，在最近领域边界提炼内容。

仅统一 CSS 无法消除类型与版本规则的重复；全局万能 Renderer / registry 会将无关领域耦合。选择每个已存在内容族的明确组件，历史模块做有限、可校验的类型分发。

### 3. 首轮模块落点

以下为本轮实际模块落点，不是新增业务实体或持久 Schema。

| 边界 | 实际职责与落点 | 实际消费者 |
| --- | --- | --- |
| features/actions | ExecutionContent；现有 executionFailure；迁入 executionGraph 的拓扑投影；executionReadMerge 归属与 revision 合并 | 进度弹窗、执行记录详情、现有聊天执行卡 |
| features/definition | DefinitionDocumentContent / DefinitionSpecsContent 与文档目录；ChangeDefinitionSpecsContent 保留详情附属信息；复用 MarkdownView、DocumentTabs、openSpecPresentation | Review、ChangeOpenSpec、修订比较、Definition 历史正文 |
| features/evidence | EvidenceContent 按四类内容渲染；useEvidenceOriginal 控制当前原件读取 | Requirement 预览、完整弹窗、历史 Evidence 正文 |
| features/projects 的历史边界 | HistoryEventContent 与受支持 payload 适配；读取保留原历史 controller | 历程正文、关联记录正文 |
| components/ui | 继续提供 Dialog、ProgressDialog、DocumentTabs、MarkdownView、ErrorProjection 等现有无领域外壳或原语 | 上述业务组件按需组合 |

内容组件不导入页面容器；历史适配可依赖领域内容，领域内容不反向依赖历史页。替换时先移除旧正文及其可达渲染分支，再接入共同内容和全部消费者；不创建仅转发旧实现的文件。

### 4. 执行详情

- 完整内容共用唯一的步骤列表、有效耗时、按步骤输出和必要错误。2026-09-29 展示修订移除重复的步骤 SVG；实际 dependsOn 在所选步骤详情中列出，仍由原依赖分析推导阻塞和报告损坏。完成步骤以绿色确认图标与辅助技术可读状态表达，不重复显示完成文案；聊天执行卡不额外显示 completed 状态文字。
- 保留 ProgressDialog 的标题、计时、关闭、actions、children；执行内容不拥有 Modal。聊天卡保留 SdableCapabilityCard 及原出现资格，可收起细节，必要错误与待处理信息始终可见。
- 记录目录查询同一 Change 下四种执行：approveAndRun、resumeChange、startPreview、stopPreview。列表显示类型、时间、状态，选中精确 ID 后呈现共同详情。历史阻塞与决定仍在各自条目内展开，不因共享正文改成条目外的共同弹窗。中文用“执行记录”，英文用“Execution records”；不扩展到其他领域操作。
- 现有 Project projection 与 Preview 读取复用 executionReadMerge 的归属 / revision 规则。集合成员由权威快照决定；事件只快速更新已准入的同 ID，新 ID 先失效现有读取，再由快照接纳，防止删除后的排队旧事件恢复对象。对同 ID 拒绝旧 revision；记录选择由入口持有精确 ID，Preview 的当前身份由 Host status 给出。
- ProjectProjectionCollection 复用已有 dirty generation：飞行中失效的快照不发布，重读后才更新成员；新订阅者不回放失效缓存。失败保留已显示事实，下次读取或既有恢复轮询重试。所有相关命令刷新均经该集合，不再用独立 listActionExecutions 覆盖。
- Preview 使用本地读取 generation 拒绝事件期间完成的旧 status；权威 execution:null 清除旧对象。命令回执仍通过 executionId 精确读取，因此快速失败不依赖捕获事件。读取失败只报告失败，不推断执行已消失。
- ActionExecution 的终态与 Service 当前 ready 分离；受理不是成功。计时使用原有效时间，缺少依据就显示未知。没有对象身份的请求拒绝保持现有错误路径，不生成虚构执行。
- 执行步骤详情是执行自身记录；ExecutionLogs 当前按 Attempt / Service 读取，不能证明属于某一次启停。后者明确标为“运行日志”，读取仍在服务领域。首轮不添加日志归档协议或历史日志快照。

### 5. Definition 文档

共享 proposal / specs / design / tasks 的目录、文档正文和结构关键字映射，Specs 以 capability 保留身份。流式字段缺失、完整空集合、中断和历史材料均使用来源事实，不在 UI 推导确认。

Review 保留总览、说明、提案、需求、设计、任务六页签，以及标题、目标和流式完整性；详情保持已有 OpenSpec 阅读入口；修订面保留当前与拟议材料的比较和原提交控制器。三者使用共同正文，元信息与阅读导航按既有 Spec 组合。影响类型、Requirement 数量等详情附属信息由详情适配提供，不能改写 Specs 原文或因没有统计而隐藏文档。

ProjectEntry 原接近文件门禁，因此同时提取 ChangeDefinitionSection 作为 Definition 入口布局；它组合共同正文及已有编辑控制器，ProjectEntry 保留路由、选中对象和命令回调。没有迁移 Principle、Service 或 Draft 的业务所有权。ProjectEntry 拆分后为 788 个非空行；最终行数门禁见 verification。

### 6. Evidence 内容与读取

- EvidenceContent 接收已获得的 kind、content、来源及明确阅读方式，不自行判断某个 ID 对应当前还是历史。
- 当前原件 hook 包装既有 getEvidenceOriginal，以 Project / Change / Evidence 及可用 contentHash 绑定请求；复用 loading / error / empty / retry，拒绝晚到成功和失败，卸载即失效。保持选中才读取，不增加全局长驻缓存。
- 摘要按现有有界预算展示，并明确“预览 / Preview”与完整入口。完整阅读不截断；text 使用 Markdown，code / terminal 保留原格式，image 等比展示。文本类完整视图提供“原始内容 / Source”入口，保留未转换原文；图片原件保持受控来源。
- 不把 Markdown 截取后看似完整的区块当成完整原文；预览标识与全文入口一直可达。空、失败、图片解码失败及重试分别有可读反馈。图片完整阅读保留放大、键盘关闭与焦点返回；代码和终端保留等宽字体。
- admission、limitations、rationale、Requirement 状态与批量操作保持在证明所属层，不随阅读方式改变。

### 7. 历史适配的真实数据范围

已核对 [HistoryData](../../../crates/sdable-core/src/change_history/model.rs)、[历史 detail 读取](../../../crates/sdable-core/src/change_history/query.rs)、[ActionJournalRecord](../../../crates/sdable-core/src/action/journal.rs)。后者的类型被 actionSettled payload 使用，但诊断 sidecar 不成为历史读取来源。

| 事件 / 来源 | 可复用内容 | 必须保留的限制 |
| --- | --- | --- |
| definitionConfirmed.content | 说明与已有文档内容 | frozen revision / applicability 使用事件事实；没有文档保持缺失 |
| definitionRevisionRecorded.pending | 有真实 proposal 时的文档正文 | pending 为空或只有请求说明时，不补全 proposal |
| humanAttentionRaised.blockers | BlockerContent | 只读，不因展示成为当前 attention |
| humanDecisionRecorded.originalBlockers / resolution | BlockerContent + 已记录决定正文 | 不挂载可提交的决策表单 |
| evidenceRecorded.record | EvidenceContent | Host 已校验当时 contentHash；直接使用事件内容，不重新读取当前 Evidence |
| actionStarted / actionStepRecorded | 已记录的步骤身份或单步状态原语 | 不含完整图与正文，不重放生成完整 ActionExecution |
| actionSettled.receipt | 执行结算摘要与状态原语 | 摘要没有完整 steps、依赖、原始错误正文及完整起止时间，缺失不补造 |

其他受支持事件暂保留既有完整信息展示；仅首轮已适配内容移除旧 FieldValue 路径，不同时维护两种同类正文。未知版本、结构不匹配与材料校验失败明确报错，不以通用字段树假装支持。

若提供“查看执行对象 / View execution”导航，应明确与事件正文区分；它打开的是该对象可用的持久状态，而不是声称重建了当时快照。historyVersion、游标、关联查询、适用性与缺口仍由现有历史模块决定。适用性由 Core detail_snapshot 按读取时的 Authority 计算；当 currentRevision / currentDefinitionRevision / currentCandidateBasis 改变时，前端失效旧详情请求并重读，保留展开和关联选择，旧成功或失败均不能回写。

### 8. 第二轮候选与保留边界

| 候选 | 将来可复用的部分 | 本轮保留 |
| --- | --- | --- |
| Capture | 图像与元信息正文 | Turn 归属、Preview 选择/删除、懒加载与 Capture 不等于 Evidence 的语义 |
| 启动测试 / 初始化 / 删除 / 退出进度 | 步骤节点、耗时、阶段标签等无状态部件 | 各流程的事实来源、可取消性、确认与恢复；未给出度量时不造百分比 |
| 配置图与执行图 | 有明确第二消费者的拓扑布局与连线原语 | Service 配置编辑与 Action 实际依赖，不能共用领域状态或可变边集 |

Provider 专有展示策略、Human 输入面板、生命周期按钮、全局主题仍保持原责任。现有有效复用不重复重建。

## Migration plan

按内容族纵向替换，不先铺设空框架。每个小批次先圈定旧实现和所有消费者，先删除被替换的旧正文、映射及其可达渲染分支，再实现共同内容并接回原有用户入口；整个替换在同一工程变更内完成，最终提交不能保留兼容回退或双轨入口。

1. 执行：提取内容与归属合并，迁移进度/聊天/记录，补齐四类执行目录与来源标签，清除旧线性连线、独立记录 SVG 与聊天重复步骤正文。
2. Definition：统一目录与正文，迁移 Review、详情和修订；保留各自导航、流式与确认控制器，删除重复的文档遍历和本地化分支。
3. Evidence：统一当前原件读取与类型内容，迁移摘要/完整阅读，保留原始内容入口及证明操作边界。
4. 历史：按上表接入文档/Evidence/Blocker，Action 部分事件只复用真实摘要；删除已适配事件的旧正文分支，保留其他事件信息。
5. 跨入口收口：生产 CSS、键盘、主题/字号、失败与重连对照，真实 Agent 与安装版观察，清理等价样式和反向依赖。

发生回归时回退对应工程变更或修复所属边界，不留产品运行时旧实现开关。恢复、升级或旧数据转换不属于本轮迁移。

## Validation

[coverage.md](coverage.md) 逐条映射本 delta 的 Scenario，实际结果与未验证边界见 [verification.md](verification.md)。每个内容族必须证明成功、失败、恢复和原调用方未回归，特别覆盖：相同 ID 不同 revision、跨项目晚到请求、事件只有摘要、流式中断、空 Specs、图片失败、历史材料失效、关闭重开与日志归属。

Current coverage 只检查 Current 的既有绑定；不会拿它证明 Proposed 行为。文档校验、源码/浏览器、原生 Tauri、真实 Provider 与 Human Accept 分别记录。模型验证包含真实 Agent 产物路径，但不新增 Agent 同步参数，也不替 Human 做确认。

## Risks and constraints

- 当前对象与历史事件同名但不一定同形；按真实 payload 适配是门禁，无法适配就保留范围说明或明确失败。
- 主题扩展等尚未实现的 active Change 仍在提案阶段；本轮只同步执行记录入口定位并承接 init 已完成的规格推广，其余待实现 Change 不因本工程提交而成立。
- UI 阅读选择按内容身份保留；新对象不能继承旧异步结果，投影刷新不能随意重建正文组件。
- 共享组件应保留完整内容与来源，不能为统一外观缩减失败信息、限制、原始材料或确认前阅读能力。
- 行为源文件修改后达到 900 行即触发职责拆分；本方案按正文责任拆分，不通过删空行、压缩或转发文件规避上限。

## Delivery boundary

本轮交付包含共享正文、入口迁移、读取竞态修复、回归测试与 Proposed 文档同步。开发由外部工具和三个分工 subagent 完成，主代理负责集成与提交。没有执行产品内 Definition 确认或 Accept，也没有推广 Current。真实 Provider 产物跨入口与安装版 Tauri 观察仍未完成；现有原生脚本仅覆盖创建 Draft 的烟测，不能充当本轮正文原件的验收。
