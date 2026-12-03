# 最终待确认 Definition：Verify Web Preview

这是原 SDable Definition Session 已重新完整展示的最终对象，尚未获得 Human 确认。旧 db9d770 版本仅作历史来历，不再作为确认对象。本页正文直接展开同名 JSON，字段比对确认与已审阅的协调者修订稿完全一致。

## 精确身份

- Change：`change:ee78a0a88ff9`，Draft revision 0，标题 `Verify Web Preview`。
- Session：`session:a322a82413e3f6ef7b651c6eaf7a2d70e90133bb04c6df4d7e1744ae4a24dc23`。
- 新 Turn：`turn:c63d11ba-ebc3-4307-922d-ef749a6d9c0f`，completed。
- 新消息：`acp-message:msg_00de4b6d733f40b7016aa170a8693887d0a06b0f61f1dfd6f3`。
- 最终 JSON 文件 SHA256：`b2055451a00b8981bc3174c72ba6a05dfa8a1bd0fd7eef587fb1099b59eb4cbc`。
- 原新消息 UTF-8 字节 SHA256：`cb2e4c1348a049e01627e437c6b551910b75084ee6b2cf7f51a9b53c5d11d2d9`。
- Payload version 1 是对象格式版本，不是已成立的 Core Definition revision。只读 Core 核对：Definition fingerprint/documents/revision 均为空，无 Attempt。

## 当前确认边界

原生 UI 显示“同意 / 自定义”，本任务没有点击同意；App 已正常退出并释放窗口。需要 Human 对下面完整对象明确确认，然后才由原 Session 正常工具记录 Definition；不把协调者修订指令、文件哈希一致或 Agent 重呈当作确认。当前尚未运行 Service/Capture/跨 Session 重走。

依据：`src-tauri/src/commands/agent_turn_tools.rs:66` 要求完整 fenced JSON、explicit Human confirmation、工具参数等于确认对象。Current `openspec/specs/change-definition/spec.md:8-16` 规定持久化前呈现完整 Contract/Requirements；active delta 仍允许可选 Definition 路线，本测试采用完整 Definition 是为了获得 Reachability 需要的 Requirement key。

范围保持一个 Requirement、七个 Scenario；Agent 最终 Capture 使用实际 Requirement key+rationale，普通原生截图独立验证空 keys 与 UI 可读性。来源、入口与限制已写入正文。待确认 JSON 尚需确认后的正式 OpenSpec 校验，不以本次文档检查替代。

## Contract

在当前独立临时项目中，验证 Agent 能通过正常绑定的 Reliability Web Service 和真实 Preview 操作，观察既有页面从 ready 经点击 Verify 变为 clicked。验证范围包括受管启动、停止后重开、普通原生 Preview 截图入口生成的未关联 Capture（requirementKeys=[]）及 Agent 使用当前 Requirement key 和非空 rationale 的最终 Capture，以及成功路径的跨 Session 实际重走。首次成功后仅提出语义 Reachability Draft；等待 Human 接受该记录后，新 Session 读取其精确版本，刷新页面至 ready，再实际点击并观察 clicked。仅设一个 Requirement。复用现有 server.mjs，依据真实运行结果判断是否需要修正 Service 端口或工作区配置；不预先改写代码。Bundle 本地测试来源不能证明公网分发，Capture 不能单独证明 Ready 或 Accept。Definition 确认、Reachability 接受与 Change Accept 分别由 Human 决定；不推断任何确认或接受。不涉及暂停 Board 项目或正式发布。

## proposal

## Why

现有测试页面已经具备 ready → 点击 Verify → clicked 的行为，但源码检查不能证明 Agent 经由真实受管 Service 和 Preview 完成了该路径。本次隔离测试将验证首次操作、停止后重开，以及 Human 接受成功路径经验后的跨 Session 实际复用。

## What Changes

- 为隔离测试建立一个明确的验证 Requirement，覆盖同一条 Web Preview 路径的首次运行、重开与跨 Session 重走。
- 执行获准后，将已保存的 Reliability Web 正常选入并绑定到当前 Change 的执行上下文，复用现有页面。
- 通过真实 Agent Preview 操作观察 ready 和 clicked，由 Agent 以当前 Requirement key 和非空 evidenceRationale 创建最终 Capture；测试协调者另经普通原生 Preview 截图入口核对未关联 Capture（requirementKeys=[]）及 UI 可读性，并将用于证明 Requirement 的原始 Capture 另行提交为 Evidence。
- 首次实际成功后提出语义 Reachability Draft。Human 接受该记录后，在新 Session 读取精确版本并实际重走，再记录该版本的使用结果。
- 根据运行事实检查端口与工作区，仅在发现不一致时实施满足本路径所需的最小配置修正。

## Capabilities

### New Capabilities

- `reliability-web-preview`: 在独立测试项目中验证受管 Web Preview 路径可实际操作，并可依据已接受的语义经验在新 Session 中重走；本次仅新增一个测试行为保证。

### Modified Capabilities

## Impact

影响范围为本临时项目的 Definition 文档、Reliability Web 的 Change 选择及执行绑定、测试观察材料、Evidence 和 Reachability 记录。当前快照没有既有 specs；本次新增上述测试规范，不改变现有页面的业务行为。

现有 server.mjs 使用 PORT，缺省端口为 19401。测试协调者通过 CUA 提供的既有 Service 配置 使用端口名 web、targetPort 5173，readiness 和 Preview 均引用 web。environment={} 本身不能证明 Host 是否注入 PORT；若 Host 按端口约定注入，源码可遵循该值，实际注入、监听、端口映射及工作目录仍须运行验证。

不增加依赖，不涉及其他项目，不暂停 Board 项目，不进行正式发布。Bundle 的本地测试来源仅用于说明本次运行来源，不作为公网下载、分发或安装成功的证明。

## design

## Context

动机与范围见 proposal.md。当前只读快照基线为 1becc5dba26bebce706c9a6c99ac6f5e4a24ec01，Core 报告 dirty=false。快照包含 server.mjs、README.md 和 openspec/config.yaml；配置使用 spec-driven，产物语言为 Chinese，保留英文 OpenSpec 结构标题与 SHALL/MUST。Definition 采用当前工具返回的 spec-driven 指引。

server.mjs 每次 HTTP 请求返回初始输出 ready，Verify 按钮在页面内将输出改为 clicked。服务监听 127.0.0.1，使用 Number(process.env.PORT || 19401)。刷新返回 ready 是现有页面行为，不需要新增复位逻辑。

Core 摘要确认已保存 Reliability Web（id web），支持 Preview，当前 selectedForChange=false。以下完整配置来自测试协调者通过 CUA 提供的既有 Service 配置，尚未通过实际运行核验：workingDirectory 为 .；startCommand 为 node server.mjs；environment 为 {}；execution.kind 为 hostProcess；ports 为 [{name: web, targetPort: 5173, protocol: tcp, appProtocol: http}]；readiness 为 {kind: http, portName: web, path: /, timeoutSeconds: 120}；preview 为 {kind: web, portName: web, initialPath: /}。

## Goals / Non-Goals

**Goals:**

- 采用唯一 Requirement 约束同一条真实路径的首次验证、停止后重开和跨 Session 复用。
- 将当前运行事实、原始观察、Evidence 绑定和语义经验分别保留，使失败可定位、恢复可重做。
- 在执行前明确端口与工作区约束，避免把配置推断报告为运行成功。

**Non-Goals:**

- 不改造现有页面，不引入额外服务、依赖或通用测试框架。
- 不修改 SDable 产品实现，不接管或暂停 Board 项目。
- 不测试公网分发，不进行正式发布。
- 不代替 Human 确认 Definition、接受 Reachability 或执行 Change Accept。

## Decisions

1. 复用已保存 Service 和现有 server.mjs。environment={} 不能单独证明 Host 是否注入 PORT；若实际注入，源码会遵循该值；targetPort 5173 与源码缺省 19401 不构成已证实的冲突。保留现有配置，执行时核对 Host 实际注入值、监听和端口映射。相比硬编码 5173，此方案保留既有 Host 端口约定。

2. workingDirectory=. 必须相对当次 Core 绑定的执行工作区解析。当前只读检查位于 /private/tmp/sdable-reliability-project/.sdable/worktree/read-1becc5dba26bebce706c9a6c；指引给出的受管 Definition 根为 /private/tmp/sdable-reliability-project/.sdable/worktree/workspace-ee78a0a88ff9。路径不同不自动代表冲突，也不扩大本轮权限。后续执行前重新读取 Core 的实际绑定，确认从该工作区启动相同项目的 server.mjs；不从源仓库或另一个项目手工启动进程替代证明。

3. 当前没有已证实需要修正的代码或配置。最小必要准备是正常选择并绑定 Reliability Web。若运行暴露工作目录或端口不一致，仅通过授权的受管配置入口修正该不一致并重新验证；不预先改写端口、不修改其他项目。若问题来自 SDable 产品实现或需要扩大范围，记录阻塞并另行取得范围决定。

4. 首次操作前保留 ready Capture，再进行真实 Agent Preview 点击并保留 clicked Capture。两次 Agent 最终 Capture 均显式使用当前实际 Requirement key 和非空 evidenceRationale。测试协调者另在 Agent Turn 结算并释放租约后，经普通原生 Preview 截图入口 capture_attempt_preview 截取当前绑定路由，核对返回 requirementKeys=[]、原始图片与 UI 可读性；普通 Web 截图是独立路由观察，不要求继承 Agent 浏览上下文的 clicked 状态。不得通过 Agent sdable_capture_preview 传空数组，也不放宽门禁。原始 Capture 通过 evidence: {captureId: 精确返回的 Capture ID} 另行提交至本 Requirement 的适用绑定，并在 applicabilityRationale 解释其证明作用。实际启动、停止或诊断输出按需单独提交；不使用仅列出 Capture ID 的文字报告替代原件。

5. 停止与重开通过 Core 支持的入口执行，并在当时可用的工具和 Session 权限内操作。关闭 Preview、刷新页面或重新连接并不等于停止服务。停止验证结合 Core 状态与服务进程或监听终止事实；重开后核验新的运行关联，再加载到 ready 并点击。若当前入口需要新的 Attempt，则遵循 Core 的恢复流程，不能手工启动补足证据。

6. 首次真实成功后，使用当前 Requirement 的实际 key 提出 Reachability Draft。语义内容为：适用于已正常绑定并可打开测试网页的受管 Preview；打开或刷新验证页面；确认 ready；点击 Verify；确认 clicked。记录不固化端口、路径、选择器、坐标或进程身份。相比保存可执行脚本，此记录只提供可迁移的场景经验。

7. 跨 Session 阶段以 Human 接受该 Reachability 记录为前提。新 Session 读取 accepted 状态、ID、revision 和完整内容；上下文版本不匹配时刷新索引。随后核验当前运行身份，刷新到 ready，先 Capture 再实际点击并 Capture。只有真实成功且该经验确实提供帮助后，才以 mode=use 记录精确 ID 和 revision。读到记录、复述步骤或沿用旧截图均不算重走。

8. Bundle 来源按实际本地运行材料记录。最终证明说明依次回答：要证明什么、实际如何验证、观察到什么、为什么支持要求、还有什么没有证明。Ready 读取 Core 事实，Accept 保留给 Human；不依据 Capture 数量或 Agent 宣告推断二者。

## Risks / Trade-offs

- [Host 注入 PORT 或端口映射与提供的信息不一致] → 以实际运行值、readiness 和当前 Preview 身份核对；失败时保留原始输出，修正后重跑。
- [相对工作目录指向错误检出] → 启动前核对 Core 执行绑定和项目基线；身份不明时不计成功。
- [停止后页面仍显示旧内容] → 核查停止事实；不把缓存或残留 DOM 视为活跃服务证明。
- [旧 Capture 被误认为本次观察] → 读取原始时间、来源和验证依据；完成必要修正后再采集最终材料。
- [跨 Session 前 Human 尚未接受经验] → 保持该阶段待完成，不自动接受，不提前记录 use。
- [缺少 Preview、Capture、提交或 Core 验证工具] → 如实报告能力阻塞，不通过手工启动或文字声明替代。
- [为验证失败分支而引入破坏性故障] → 本次不新增破坏性故障注入；明确失败判据并记录实际遇到的故障，未触发的失败分支不声称已实测。

## Migration Plan

执行前读取 Core 核实 Definition 与 Human 已确认的完整内容一致，并确认执行获授权；后续启动与恢复均遵循 Core 流程。

执行时读取最新绑定和配置，选择 Reliability Web，完成首次路径与停止后重开，再提出 Reachability Draft。Human 接受后，由新 Session 完成精确版本重走、原始 Evidence 提交及 Core 验证。

如需最小配置修正，先记录原值；验证失败时经受管入口停止测试运行，按需恢复该修正并核对结果。保留失败观察，不删除它们来制造成功记录。不进行生产迁移。

## tasks

## 1. 确认与执行准备

- [ ] 1.1 执行前读取 Core，核实 Definition 与 Human 已确认的完整内容一致且执行获授权；不在执行阶段重复物化 Definition。
- [ ] 1.2 在获准执行后读取最新 Core 上下文、Requirement key、Git 基线及执行工作区；以实际绑定确认所有后续操作属于本隔离项目。
- [ ] 1.3 通过正常受管入口选择并绑定已保存的 Reliability Web；读取结果确认 Service 选择、执行绑定及 Preview 关联有效。
- [ ] 1.4 核对已保存配置与 测试协调者通过 CUA 提供的既有 Service 配置，确认 workingDirectory=. 的实际解析位置，并在运行中核验 Host 是否注入 PORT、实际值与端口映射；不得仅由 environment={} 推断；仅在发现不一致时完成最小配置修正，保留原值并以重新读取和真实启动结果验证修正。

## 2. 首次路径与停止后重开

- [ ] 2.1 通过 Core 流程启动运行，核对实际进程来源、Service 与 Preview 身份，以及 120 秒 readiness 结果；记录 Bundle 的真实本地测试来源，不将其解释为公网分发证明。
- [ ] 2.2 使用真实 Agent Preview 打开页面，确认 ready 后以当前实际 Requirement key 和非空 evidenceRationale 创建 Agent 最终 Capture；读取返回记录确认 ID、时间、来源及绑定。
- [ ] 2.3 通过真实 Agent Preview 点击 Verify，确认 clicked 后以当前实际 Requirement key 和非空 evidenceRationale 创建 Agent 最终 Capture；以实际输入观察和前后原件验证状态变化。
- [ ] 2.4 通过 Core 支持的入口停止当前测试运行；结合 Core 状态和对应进程或监听终止事实验证停止，记录残留页面不能证明服务仍在运行。
- [ ] 2.5 通过 Core 支持的入口重新启动并打开关联 Preview；核验当前运行身份，重新保留 ready Capture，实际点击后保留 clicked Capture，确认重开路径成功。

- [ ] 2.6 Agent 释放自动化租约后，由测试协调者经普通原生 Preview 截图入口 capture_attempt_preview 截取当前绑定路由；核对返回 requirementKeys=[]、原件与普通 UI 可读性。记录操作者和入口，明确普通 Web 截图是独立路由观察，不冒充 Agent 点击后状态，不使用 Agent 工具传空数组。

## 3. 语义经验与跨 Session 实际复用

- [ ] 3.1 仅在首次真实路径成功后，为当前 Requirement 提出语义 Reachability Draft；读取结果确认 Draft 状态，并检查内容不含进程 ID、选择器、坐标、端口或绝对路径。
- [ ] 3.2 等待 Human 接受指定 Reachability 记录；通过 Core 可读材料核实 accepted 状态及精确 ID、revision，未接受时保持后续复用待完成。
- [ ] 3.3 在新 Session 中读取该已接受记录的完整精确版本及当前 Core 上下文；索引版本不匹配时刷新索引，确认本 Session 的作用域和运行关联有效。
- [ ] 3.4 在新 Session 的真实 Preview 中刷新到 ready 并取得新的绑定当前 Requirement key、带非空 evidenceRationale 的 Agent Capture；根据所读语义步骤实际点击 Verify，观察 clicked 并取得新的绑定当前 Requirement key、带非空 evidenceRationale 的 Agent Capture，以新观察证明重走。
- [ ] 3.5 在重走成功且经验确实提供帮助后，以 mode=use 引用实际采用的 Reachability ID 和 revision；读取返回结果核实精确版本使用记录，不把读取或复述当作使用成功。

## 4. Evidence 与结果核验

- [ ] 4.1 按真实操作者、入口和观察来源，将首次、重开、新 Session 及普通原生截图中适用的原始 Capture 通过精确 captureId 另行提交至本 Requirement 的实际绑定；逐项读取提交结果与绑定，确认原件已送达而非仅注册 Capture。
- [ ] 4.2 按需另行提交真实启动、停止和故障输出；为每项材料解释证明目标、验证方法、观察结果、支持理由与限制，并核对材料时间及运行依据。
- [ ] 4.3 使用 Core 验证工具检查本 Requirement 的绑定和验证结论；若失败或未证明，明确具体步骤，完成授权范围内的最小恢复后重新采集必要材料，不复用失效观察冒充新结果。
- [ ] 4.4 读取 Core 的最终生命周期事实并如实报告；明确本地 Bundle 来源不能证明公网分发、Capture 不能单独证明 Ready 或 Accept，并将 Change Accept 留给 Human。


## delta：reliability-web-preview

## Purpose

本能力用于在独立临时项目中确认 Agent 可以通过受管 Web Service 和真实 Preview 操作完成既有页面的验证路径，并在成功经验经 Human 接受后，由新 Session 读取精确版本再次完成该路径。验证同时区分页面观察、运行身份、Evidence 审查和生命周期事实。

## ADDED Requirements

### Requirement: Agent 可在受管 Preview 中重走网页验证路径

在已获准执行且正常绑定 Reliability Web 的隔离测试中，系统 SHALL 让 Agent 通过真实 Preview 操作完成从 ready 到 clicked 的网页验证路径。

Proof method: 在受管启动后核验当前 Project、Change、Attempt、Service 与 Preview 的运行关联；保留 ready 的原始 Capture，再通过 Agent Preview 点击 Verify 并保留 clicked 的原始 Capture，Agent 最终 Capture 使用当前实际 Requirement key 和非空 evidenceRationale；另由测试协调者在 Agent 释放租约后，通过普通原生 Preview 截图入口 capture_attempt_preview 注册未关联观察，核对 requirementKeys=[] 和 UI 图片可读性；经受管停止和重开后重复观察；首次成功后提出语义 Reachability Draft，待 Human 接受后由新 Session 读取精确版本、刷新到 ready 并实际重走；将适用原始 Capture 与必要的实际运行输出分别提交，并通过 Core 检查 Evidence 绑定和验证结果。
Expected observation: 首次打开、停止后重开及新 Session 刷新后均可观察 ready，随后真实点击 Verify 均可观察 clicked；普通原生截图入口的空 requirementKeys Capture 注册成功且没有被冒充为已绑定 Evidence；停止结果有 Core 状态和当前运行终止事实支持；Reachability 首次为 Draft，经 Human 接受后才用于新 Session 的精确版本复用记录。
Verification conditions: 使用当前独立测试项目获准的执行工作区和已保存的 Reliability Web；Host 提供的 PORT 与实际 Service 端口映射一致；真实 Agent Preview、Capture、Evidence 提交和 Core 验证能力可用；跨 Session 验证须先取得 Human 对指定 Reachability 记录的接受。
Proof limitations: 源码、HTTP readiness、截图数量和旧 Capture 均不能替代真实点击或当前运行身份核验；Bundle 本地测试来源不能证明公网分发；Capture 注册或 Evidence 提交本身不证明 Requirement 满足、Ready 或 Accept。

#### Scenario: 受管启动后完成首次点击

- **WHEN** 已获准执行的 Reliability Web 经正常绑定启动，Agent 打开与当前运行关联的 Preview
- **THEN** 页面显示 ready
- **AND** Agent 在点击前取得绑定当前 Requirement key 且包含非空 evidenceRationale 的原始 Capture
- **WHEN** Agent 通过真实 Preview 操作点击 Verify
- **THEN** 页面显示 clicked
- **AND** Agent 取得绑定当前 Requirement key 且包含非空 evidenceRationale 的点击后原始 Capture

#### Scenario: 停止当前运行后重开

- **WHEN** 首次路径完成后，通过 Core 支持的受管入口停止当前测试运行
- **THEN** Core 显示该运行已停止
- **AND** 运行观察确认对应服务进程或监听已终止，残留页面不作为仍在运行的证明
- **WHEN** 通过 Core 支持的入口重新启动所需服务并打开其关联 Preview
- **THEN** 新加载页面显示 ready
- **AND** Agent 再次实际点击 Verify 后看到 clicked

#### Scenario: 空绑定 Capture 独立于 Evidence 提交

- **WHEN** Agent 已释放自动化租约，测试协调者通过普通原生 Preview 截图入口 capture_attempt_preview 对当前绑定路由截图
- **THEN** 返回 Capture 记录，其 requirementKeys=[]，且普通 UI 可读取并显示原始图片
- **AND** 该普通截图作为独立路由观察，不冒充 Agent 同一浏览上下文的点击后状态，且注册操作不被报告为 Evidence 提交
- **WHEN** 按实际来源将适用 Capture 原件另行提交并绑定至本 Requirement
- **THEN** Core 的提交结果和后续绑定读取可用于确认实际提交关系
- **AND** Requirement 是否满足仍以 Core 验证结果为准

#### Scenario: 首次成功后仅提出语义经验

- **WHEN** Agent 已实际完成首次 ready → 点击 Verify → clicked 路径，并提出 Reachability 记录
- **THEN** 记录描述适用条件、起始场景、语义操作和成功观察
- **AND** 记录不包含进程 ID、选择器、坐标、端口或绝对路径
- **AND** Agent 提出的记录保持 Draft，等待 Human 接受

#### Scenario: 新 Session 使用已接受的精确版本重走

- **WHEN** Human 已接受指定 Reachability 记录，新 Session 读取该记录的精确版本并核验当前运行关联
- **AND** Agent 在当前 Preview 刷新页面
- **THEN** 页面显示 ready，并在点击前留下绑定当前 Requirement key、带非空 evidenceRationale 的新 Agent Capture
- **WHEN** Agent 根据所读语义路径实际点击 Verify
- **THEN** 页面显示 clicked，并留下绑定当前 Requirement key、带非空 evidenceRationale 的新 Agent Capture
- **AND** 成功后的使用记录引用实际读取并采用的 Reachability ID 和 revision

#### Scenario: 失败时不报告路径成功

- **WHEN** 启动报错、readiness 超时、端口或工作区不一致、运行身份无法核验、页面未显示 ready、真实点击后未显示 clicked、停止未生效、Capture 注册失败或精确 Reachability 版本无法读取
- **THEN** 验证结果明确指出失败或未证明的步骤
- **AND** 不把源码结果、残留页面、旧 Capture 或经验文字替代该步骤的实际成功
- **WHEN** 在授权范围内完成必要修正并通过受管入口恢复验证
- **THEN** 从所需起始状态重新观察并获取新材料，不将失败前的材料重新标为新观察

#### Scenario: 观察不替代生命周期与分发证明

- **WHEN** 本地 Bundle 运行中已取得页面 Capture 或完成 Evidence 提交
- **THEN** 报告仅声明实际验证的本地路径与材料状态
- **AND** Ready 仅依据 Core 的相应事实报告
- **AND** Accept 仅依据 Human 的接受及 Core 记录报告
- **AND** 报告不据此声称公网分发成功
