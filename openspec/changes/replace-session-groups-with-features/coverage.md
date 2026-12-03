# Proposed Scenario 覆盖计划

表中记录各场景需要的运行证据。保留的 Scenario 复用既有覆盖。文末单独记录已执行检查及其范围。

| 能力规格 | Requirement | Scenario | 预期验证 | 状态 |
| --- | --- | --- | --- | --- |
| agent-tool-access | 受管工具与会话业务视图只通过 SessionFeature 装配 | 完整声明目录通过同一入口装配 | Host 比对生产 SdableTool 和两个 Preview 目录、稳定视图身份与真实注册集合。 | Host 声明通过，实际 MCP 注册待验 |
| agent-tool-access | 受管工具与会话业务视图只通过 SessionFeature 装配 | 工具与视图可以独立出现 | Host 分别构造有工具无材料、有材料无写资格、legacy 只读会话，并比较导航和注册结果。 | Host 解析及旧会话投影复验通过 |
| agent-tool-access | 受管工具与会话业务视图只通过 SessionFeature 装配 | 纯错误历史不形成会话视图 | 仅产生失败诊断并读取导航，核对无方案和子会话入口。 | 待验证 |
| agent-tool-access | 受管工具与会话业务视图只通过 SessionFeature 装配 | 声明遗漏或引用无效 | 声明校验分别输入遗漏、未知成员、重复功能，观察具体错误及零注册。 | Host 拒绝遗漏及冲突声明通过 |
| agent-tool-access | 受管工具与会话业务视图只通过 SessionFeature 装配 | 同一成员被重复引用 | 合法重复只建一次，冲突定义失败，检查资源没有二次启动。 | Host 成员去重通过，资源生命周期待验 |
| agent-tool-access | 受管工具与会话业务视图只通过 SessionFeature 装配 | 项目会话分别提供 Plan 与 Change | 真实项目级 Agent 列举工具，分别调用方案与经 Human 确认的 CreateChange，核对独立 Draft、原 Session 和实际回执。 | 待验证 |
| agent-tool-access | 受管工具与会话业务视图只通过 SessionFeature 装配 | 已绑定 Change 的 Definition 修订归 Plan | 在 Draft／Running／Ready 检查修订准备与登记、读取来源提案及原确认边界。 | 待验证 |
| agent-tool-access | 受管工具与会话业务视图只通过 SessionFeature 装配 | Preview 配置同时约束两项功能 | Host 用配置开／关 × Settings／绑定 Change 核对项目服务与静态、Web、原生 Preview 工具选集。 | Host 开关与作用域通过 |
| agent-tool-access | 受管工具与会话业务视图只通过 SessionFeature 装配 | 功能替换后没有旧装配入口 | 结合 design.md 限定范围的残留清查与真实目录、导航、续轮及重开回读，记录历史/无关同名命中的理由。 | 待验证 |
| agent-tool-access | Host 从本轮实际注册的工具生成能力目录 | Agent 读取当前能力 | ACP/MCP 目录与实际绑定的集成验证，按该场景读取并核对工具契约、效果及恢复期调用结果。 | 待验证 |
| agent-tool-access | Host 从本轮实际注册的工具生成能力目录 | 恢复期间发现当前工具且不执行 | ACP/MCP 目录与实际绑定的集成验证，按该场景读取并核对工具契约、效果及恢复期调用结果。 | 待验证 |
| agent-tool-access | Host 从本轮实际注册的工具生成能力目录 | 恢复完成后使用同一目录继续 | ACP/MCP 目录与实际绑定的集成验证，按该场景读取并核对工具契约、效果及恢复期调用结果。 | 待验证 |
| agent-tool-access | Host 从本轮实际注册的工具生成能力目录 | 目录读取不依赖初始化快照 | ACP/MCP 目录与实际绑定的集成验证，按该场景读取并核对工具契约、效果及恢复期调用结果。 | 待验证 |
| agent-tool-access | Host 从本轮实际注册的工具生成能力目录 | 两个发现入口表达同一效果 | ACP/MCP 目录与实际绑定的集成验证，按该场景读取并核对工具契约、效果及恢复期调用结果。 | 待验证 |
| agent-tool-access | Host 从本轮实际注册的工具生成能力目录 | 按名称读取所需工具契约 | ACP/MCP 目录与实际绑定的集成验证，按该场景读取并核对工具契约、效果及恢复期调用结果。 | 待验证 |
| agent-tool-access | Host 从本轮实际注册的工具生成能力目录 | 已获得契约的 Agent 直接调用 | ACP/MCP 目录与实际绑定的集成验证，按该场景读取并核对工具契约、效果及恢复期调用结果。 | 待验证 |
| agent-tool-access | Host 从本轮实际注册的工具生成能力目录 | 功能解析结果与实际工具入口一致 | ACP/MCP 目录与实际绑定的集成验证，按该场景读取并核对工具契约、效果及恢复期调用结果。 | 待验证 |
| agent-tool-access | Host 以 SessionRoleContract 与 TurnSurface 声明角色与每轮工作面 | 同一交付工具按角色收窄操作 | Root 与 Delegated 的 Ready 工具选集比较：两者获得 ReadReadyReceipt，仅 Root 获得 SubmitReadyRequest；直接尝试越权 submit，核对拒绝及零写入。 | 待验证 |
| agent-tool-access | Host 以 SessionRoleContract 与 TurnSurface 声明角色与每轮工作面 | Reviewer 调用已发布的正式结果工具 | Host 角色与 Provider 权限路由，用场景中的身份和 Turn 记录实际审批归因、拒绝及领域结果。 | 待验证 |
| agent-tool-access | Host 以 SessionRoleContract 与 TurnSurface 声明角色与每轮工作面 | Reviewer 请求发布面之外的权限 | Host 角色与 Provider 权限路由，用场景中的身份和 Turn 记录实际审批归因、拒绝及领域结果。 | 待验证 |
| agent-tool-access | Host 以 SessionRoleContract 与 TurnSurface 声明角色与每轮工作面 | 角色身份不变但工作面重建 | Host 角色与 Provider 权限路由，用场景中的身份和 Turn 记录实际审批归因、拒绝及领域结果。 | 待验证 |
| agent-tool-access | Host 以 SessionRoleContract 与 TurnSurface 声明角色与每轮工作面 | TurnSurface 不扩大权限 | Host 角色与 Provider 权限路由，用场景中的身份和 Turn 记录实际审批归因、拒绝及领域结果。 | 待验证 |
| agent-tool-access | Host 以 SessionRoleContract 与 TurnSurface 声明角色与每轮工作面 | Provider 无法表达 TurnSurface | Host 角色与 Provider 权限路由，用场景中的身份和 Turn 记录实际审批归因、拒绝及领域结果。 | 待验证 |
| agent-tool-access | Host 以 SessionRoleContract 与 TurnSurface 声明角色与每轮工作面 | Provider 私有标记与稳定身份冲突 | Host 角色与 Provider 权限路由，用场景中的身份和 Turn 记录实际审批归因、拒绝及领域结果。 | 待验证 |
| agent-tool-access | 会话装配使用权威环境并保持调用准入 | 同一阶段的主执行与委派执行 | Host 会话选择与真实处理函数准入，比较注册、直接调用和失败后的领域状态。 | 待验证 |
| agent-tool-access | 会话装配使用权威环境并保持调用准入 | 独立评审保持固定范围 | Host 会话选择与真实处理函数准入，比较注册、直接调用和失败后的领域状态。 | 待验证 |
| agent-tool-access | 会话装配使用权威环境并保持调用准入 | 场景不同且没有 Change 阶段 | Host 会话选择与真实处理函数准入，比较注册、直接调用和失败后的领域状态。 | 待验证 |
| agent-tool-access | 会话装配使用权威环境并保持调用准入 | 展示后权威状态发生变化 | Host 会话选择与真实处理函数准入，比较注册、直接调用和失败后的领域状态。 | 待验证 |
| agent-tool-access | 会话装配使用权威环境并保持调用准入 | 环境读取失败或身份无法确认 | Host 会话选择与真实处理函数准入，比较注册、直接调用和失败后的领域状态。 | 待验证 |
| agent-conversation-presentation | 打开方案时只选择最新版本可读的方案 | 从固定入口与历史锚点阅读不同版本 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 阅读中的方案随自身新稿更新并保留意见归属 | 阅读期间新稿登记 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 聊天方案锚点以可验证来源定位最新方案 | 正文历史不可恢复但方案已持久保存 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案弹窗交互保持阅读焦点并沿用只读操作 | 弹窗焦点与窄窗口阅读 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案固定入口按会话持久记录装配 | 空会话不制造方案 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案材料仅在主动读取或相关发布后更新 | 首次读取独立于方案按钮和正文恢复 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 读取方案失败后保留精确正文和显式重试 | 读取失败后显式恢复 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案固定入口按会话持久记录装配 | 只读方案保留阅读入口 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 聊天方案锚点以紧凑可访问按钮呈现 | 对话中的方案按钮保持紧凑 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案材料仅在主动读取或相关发布后更新 | 新材料与会话切换更新入口 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案材料仅在主动读取或相关发布后更新 | 重新打开方案读取持久材料 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案材料仅在主动读取或相关发布后更新 | 漏通知后通过主动读取恢复 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案材料仅在主动读取或相关发布后更新 | 无关通知和周期信号不触发方案补读 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案材料仅在主动读取或相关发布后更新 | 方案材料由自身发布事实更新 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案确认资格在接纳时按当前目标重新校验 | 打开方案先呈现正文后完成资格 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案确认资格在接纳时按当前目标重新校验 | 目标变化后确认接纳只同步状态 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案确认资格在接纳时按当前目标重新校验 | 陈旧资格可显式重新校验 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 中断保存按原命令显式重试 | 中断保存由显式重试恢复 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 会话跨阶段读取自己的最新修订 | Draft 固定入口读取统一修订 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案固定入口按会话持久记录装配 | 无适用方案能力且无历史时不挂空入口 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案固定入口按会话持久记录装配 | 当前没有方案工具仍可阅读合法历史 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 打开方案时只选择最新版本可读的方案 | 历史方案不作为用户阅读对象 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 会话跨阶段读取自己的最新修订 | 固定入口跨阶段和重启读取本会话的统一修订 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案固定入口按会话持久记录装配 | 有方案工具但无记录时不挂空入口 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 打开方案时只选择最新版本可读的方案 | 最新记录不可读时不回退可读历史 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 阅读中的方案随自身新稿更新并保留意见归属 | 多方案阅读位置和最新版本各自独立 | 复用原方案材料、桌面阅读与确认场景，按原精确版本核对入口、可读状态、操作资格和恢复结果。 | 待验证 |
| agent-conversation-presentation | 方案与子会话视图按 Session 保持生命周期 | Turn 结束后阅读入口保持 | 复用桌面导航与会话视图场景，核对来源、内容、焦点及操作结果的会话隔离。 | 待验证 |
| agent-conversation-presentation | 方案与子会话视图按 Session 保持生命周期 | 切换会话隔离迟到结果 | 复用桌面导航与会话视图场景，核对来源、内容、焦点及操作结果的会话隔离。 | 待验证 |
| agent-conversation-presentation | 方案与子会话视图按 Session 保持生命周期 | 关闭视图时操作仍在进行 | 复用桌面导航与会话视图场景，核对来源、内容、焦点及操作结果的会话隔离。 | 待验证 |
| agent-conversation-presentation | 方案与子会话视图按 Session 保持生命周期 | 方案与子会话保持各自业务行为 | 复用桌面导航与会话视图场景，核对来源、内容、焦点及操作结果的会话隔离。 | 待验证 |
| agent-conversation-presentation | 方案与子会话视图按 Session 保持生命周期 | 视图读取失败并恢复 | 复用桌面导航与会话视图场景，核对来源、内容、焦点及操作结果的会话隔离。 | 待验证 |
| agent-conversation-presentation | 方案与子会话视图按 Session 保持生命周期 | 统一入口保持可访问性 | 复用桌面导航与会话视图场景，核对来源、内容、焦点及操作结果的会话隔离。 | 待验证 |
| agent-conversation-presentation | 方案与子会话视图按 Session 保持生命周期 | Change 仅提供创建工具时操作区保持原有入口 | 原生 App 和桌面导航在仅适用 CreateChange 的业务情形核对空视图列表及无 Change 面板、按钮、占位。 | Host 单工具、空视图通过，原生操作区待验 |

## 证据边界

- OpenSpec strict 与 Scenario 清单核对验证提案结构和覆盖关系。仓库 coverage 命令读取 Current；正式推广时另核其结果。
- Host 定向测试检查声明失败、成员去重、适用条件和角色拒绝。浏览器测试使用模拟 Host 投影，仅证明桌面交互。
- 真实 Agent 使用公开 MCP 目录与稳定工具名验证 Plan、Change、Subagents，以及 Reviewer 或委派会话的收窄与拒绝。记录实际会话、Turn、回执和业务回读。
- 原生 App 分别记录当前会话无材料、形成合法材料、Turn 结束、切换与重启后的导航及视图。恢复后读取材料不重放写入。Preview 暂缓的 live 路径独立列示；工具选择覆盖不能代替 Preview 运行证据。

## 本次检查记录

| 检查 | 已取得的证据 |
| --- | --- |
| OpenSpec 差量 | `openspec validate replace-session-groups-with-features --strict` 通过。两份 delta 的 62 条 Scenario 均可在上表找到。 |
| 声明与旧入口 | Host 声明包含 12 个功能，42 个内置工具各出现一次。Change 的唯一成员为 CreateChange，视图为空。工具装配、导航、角色和实际探针中，旧组类型、解析函数、宏、探针环境变量和角色 Capability 枚举扫描零命中。两份 Current 仍待推广。 |
| 独立代码审查 | 已复核 Change 身份查询、空间与会话族导航、缺失身份与查询失败、Preview 配置冲突及转发目录遗漏。三个审查发现均已修正并复审通过。 |
| 验证范围 | 迁移涉及的四个 Host 测试文件合计保留 32 个测试函数，断言位置从 215 减至 200。实际运行结果见下表。真实 Agent 和原生 App 尚待验收。 |

### 首轮定向验证

三次 Host 命令均为 `CARGO_BUILD_JOBS=2 node tooling/build/src/application-build-context.ts --env test run cargo test -p sdable-desktop --lib --locked --offline --no-default-features <过滤名>`，按表中顺序各运行一次，再运行浏览器。首次测试目标编译用时 5 分 47 秒。

| 范围 | 通过 | 失败 | 实际结果 |
| --- | ---: | ---: | --- |
| `session_features` | 6 | 0 | 声明遗漏与冲突、成员去重、角色与阶段、Change 单工具与空视图、历史视图、Preview 配置均通过。 |
| `evidence_review_projection` | 8 | 1 | `legacy_candidate_preserves_history_without_publishing_an_unlinked_plan` 在共享夹具读取旧方案列表时失败，尚未执行视图断言。已将该用例改为直接读取历史无来源候选快照，保留原断言，待复验。 |
| `project_related_projection` | 5 | 2 | 身份查询与 50 个全局会话上限通过。`reviewer_family_refresh_preserves_requester_and_round_across_turns` 向 5 列的 work_round_submissions 写入 6 项而失败。`family_read_isolates_broken_sibling_and_preserves_its_own_storage_error` 的错误显示文本缺少预期的 broken-target-status。两项失败保留。 |
| `pnpm --filter @sdable/quality test:vitest cases/preview/chat-capability-views.browser.vitest.test.tsx --maxWorkers=1` | 3 | 0 | 通过模拟 Host 的确认进度、已创建 Change 卡片及两种宽度下的布局检查。 |

首轮共执行 25 项，22 项通过，3 项失败。旧会话夹具修正已通过独立静态复审。用户已决定暂缓后续修复和复验；两项项目导航失败仍保留原状，本次迁移尚未推广到 Current。

### 合并测试套件后的复验

- `evidence_review_projection` 执行 9 项，9 项通过，0 项失败，用例耗时 0.38 秒。修正后的历史快照用例执行到视图断言，已登记修订的来源会话、无材料的 worker、Reviewer 与普通子会话的区分也通过。
- `project_related_projection` 执行 7 项，6 项通过，1 项失败，用例耗时 1.81 秒。按当前数据库列名写入后，Reviewer 夹具能够进入投影。损坏会话状态的原始 serde 诊断在 Host 类型化原因链和命令响应的 sources 中均已验到。剩余失败为局部 Reviewer 投影返回 order=1，旧用例期待 2。
- 两次 Rust 复验分别沿用首轮 Cargo 命令及过滤名，串行运行。合并后的浏览器用例位置为 `quality/cases/session/chat-capability-views.browser.vitest.test.tsx`。
- 差量 strict 通过；按规格和场景名称逐项核对，62 项均有 coverage 记录。Host、Core、质量用例、工具链及现行公开文档中的旧 Rust 装配标识与探针环境变量复扫零命中。Current 和相关 active delta 的推广仍待协调。
- Reviewer 用例现只建立一条 Ready 请求，通过真实 family 导航读回所选 Reviewer、请求 ID 和 family 外的原 worker。独立 CR 通过。原用例按 requester 对局部数据计数，未建立 WorkRound，跨 Reviewer 排名与跨 Turn 重读均退出该用例。仅有复核关系时无子会话入口仍由已通过的独立投影用例覆盖。WorkRound 轮序由轮次历史读取器按持久 ordinal 提供。
- 精简后串行复验 `project_related_projection`，7 项通过、0 项失败，用例耗时 1.98 秒。按四组最近一次执行结果，Host 功能声明 6 项、证据复核导航 9 项、项目导航 7 项及模拟 Host 的浏览器用例 3 项全部通过。这些结果来自不同轮次。
