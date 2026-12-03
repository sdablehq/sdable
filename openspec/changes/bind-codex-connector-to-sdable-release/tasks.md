# Tasks

本轮已获实现授权并完成配置、精确目录读取、Host 检查/安装和 UI 投影；行为仍为 Proposed。以下勾选仅对应已实现且有实际证据的有限批次，完整兼容、原生、公开发布及 Current 推广仍未完成。每批只修改所属文件，使用同一 delta 与 [coverage](coverage.md)；历史勾选项单独保留在文末，不作为新流程已接通的证据。

## A. 契约与方案收束

文件 owner：本 Change 与统一应用配置 Change 的文档，必要的工程重组交叉引用。

- [x] A.1 归集来源选择、界面候选状态和整目录复核问题，确定 Connector owner；比较 npm 标准分发与现有安装器。
- [x] A.2 明确共享数据目录、Codex/Claude 制品归属、stable 发布次序、自动检查、显式安装与按条目复核。
- [x] A.3 同步配置注入、旧入口退出、历史记录保留和逐 Scenario coverage，撤销相冲突的旧 Proposed 来源规则。
- [x] A.4 完成 strict、完整 MODIFIED、coverage、链接及既有覆盖基线检查，记录实际文档证据；当前检查不证明运行实现或发布完成。

## B. 目录与发布

文件 owner：拟议目录数据包及既有 tooling/build 发布 owner；不更改无关产品生命周期。

- [x] B.1 在既有 catalog owner 明确版本化数据 Schema、每条完整性/更新说明及受支持身份；构建数据包只包含目录与必要元数据，无执行入口、脚本及运行依赖。
- [x] B.2 为 `@sdable/connector-catalog` 登记独立版本、真实输入与发布归属，接入既有发布编排；不另建路径映射或通用发布系统。
- [ ] B.3 确认 `@sdable/connector-catalog` 的实际组织发布权限、公开访问及 stable 管理权限；自动化采用 npm Trusted Publishing，凭据不进入 Git。
- [ ] B.4 实现并验证制品回读 → 兼容验证 → 新目录版本上传/回读 → stable 推进/回读；失败不提前推进，标签结果未知先核实。
- [x] 首发本地准备已通过生产配置、公开上游材料、两个 Agent 的真实 Host Turn 和候选归档复核。B.4 的公开上传、回读与 stable 推进待授权。
- [ ] B.5 Claude 直接验证并引用上游原包；证明仅更新该条目不改变 Codex 制品、App 版本或其他条目。
- [ ] B.6 目录说明/证据更正使用新版本；真实材料、支持范围与回读记录一致。公开发布仍需后续明确执行授权，本轮不执行。

## C. 配置注入与 Host

文件 owner：统一应用配置的配置/装配批次，以及 `apps/desktop/host/src/agent_connectors*`、连接命令和既有 Host 状态入口。先收敛共享接口，再适配调用方。

- [x] C.1 按 [配置任务](../unify-application-configuration/tasks.md) 注入目录包、stable、同一 Registry 与检查间隔；默认六小时在配置层唯一声明。
- [x] C.2 先删除显式来源参数、来源选择/记忆读写、packaged 和 mutable catalog 运行入口，再接通精确 npm 目录的数据读取及完整性验证；App 静态身份声明不再提供运行候选版本。
- [x] C.3 Host 持有按 Agent 的运行期结果，接通启动/周期/过期/手动检查、重叠合并及过期响应隔离；不引入持久检查任务或自动安装队列。
- [x] C.4 两次候选复核只绑定所选完整条目、当前客户端与材料；覆盖另一条目更新可继续、自身变化/撤回/不可核验拒绝。
- [x] C.5 复用忙碌拒绝、结构化错误、超时、staging、原子安装及提交前/后恢复；真实安装支持记录保留原值。
- [x] C.6 盘点新目录身份是否必须持久化；如需修改安装支持格式，先明确所属版本、真实旧来源及相邻转换/读取契约并补充 storage-compatibility delta 与邻近验证，禁止重解释旧字段。检查状态仅驻运行期。
- [ ] C.7 使用最小共用矩阵验证 Codex/Claude 成功、失败、恢复、未知证据及 capability 边界；检查旧入口零残留。

## D. 统一界面

文件 owner：既有 Agent connection hooks、Settings、First Setup Guide、连接失败入口与相应文案。共享状态只能来自 C 批 Host。

- [x] D.1 删除 URL/来源记忆/packaged 控件与额外候选选择，改为目标版本和更新说明旁的安装/更新动作；技术来源仅只读详情。
- [x] D.2 所有入口读取同一 Host 状态，切 Agent/关页/重开不丢候选、不串状态；过期目标确认由 Host 拒绝。
- [x] D.3 以最小浏览器交互覆盖未检查、失败、无更新、有效候选、忙碌及重试；生命周期与维护动作保持既有分层。

## E. 真实闭环与治理收口

- [ ] E.1 从原生 App 验证新用户零来源配置、启动与周期发现、显式安装及关页重开；区分浏览器与原生证据。
- [ ] E.2 两 Agent 分别证明 App 不变时获取目录更新，安装后完成真实连接、受控工具、权限、Turn 与重连，记录精确身份。
- [ ] E.3 验证 test 本机 Registry 完整依赖、无远端代理，及 production 真实 npm 目录/精确包下载；两类证据分开。
- [ ] E.4 在途 Turn 继续、结算后显式重试、提交前/后中断重启、旧来源与历史安装字节保留分别验证。
- [ ] E.5 通过统一 Catalog 执行受影响基础检查和实现测试；保留既有无关失败，新增 Proposed 场景不得伪装 Current 通过。
- [ ] E.6 核对 Current/active delta/实现/界面一致；完成实际治理验收后再决定 Current 推广。commit、npm 发布与 Human Accept 分别记录。

当前未勾选事项的实际进展见 [verification](verification.md)：B.4 的 prepare/readback 已可执行，但 publish 缺真实兼容 owner 时明确拒绝；C.7/E 的本机安装与浏览器部分通过，完整 Host 被 Core 失败阻止、原生未验证、真实 Agent 由父协调器独立执行且各1个首 Turn 通过（Codex严格一次工具），权限/重连/原生及零缺失Registry验收仍未证明。D.3 主链 34/34 通过，附加 Settings closeout 的历史 toast 自动关闭断言 2 项失败并保留，不能据勾选推断完整全库通过。

## F. 独立 CR 两项 P2 修复与分支复查（2026-10-08）

文件 owner：共享 Agent connection action hook、Settings/Guide/Notice 消费者、Connector 调度命令及邻近测试；不修改存储历史与全局通知 owner。

- [x] F.1 补充目录检查不阻挡连接/认证、取消退出后恢复定期检查的 Proposed Scenario 与 coverage。
- [x] F.2 在共享忙碌投影和实际回调边界消除维护检查拦截，保持安装/运行时刷新互斥；浏览器 38/38 通过。
- [x] F.3 真实生产定时循环跨越临时退出准入拒绝继续存活；实际 ExitCoordinator 可控时钟测试 1/1、Connector owner 22/22 通过。
- [x] F.4 独立只读复核未发现剩余 finding；经单一 Catalog 复查门禁，保留相同 Core 22 项、Toast 2 项失败及完整 Host、发布和原生缺口，不扩展修复范围。

## G. 恢复 Codex 队列 Steering（2026-10-17）

历史批次说明：以下勾选和精确支持记录门禁描述保留当时实施与验证事实。仓库前序差量现按 `acp-steering-9529e590d06f` 冻结决议对齐，精确版本证据不再作为 Steering 能力授权门禁；新语义见 spec/design/coverage，未由这些历史勾选证明通过。本次文本对齐不表示本 Change 的 Core Definition 已受管修订或确认。

文件 owner：Codex 派生 Connector、Host steering 协商及各自测试。复用 Current `agent-conversation` 的「Human 引导待发送消息」「原 Turn 在引导前结束」「投递结果未知与恢复」；不改变 Core 队列、Human 接纳或发布权限。

- [x] G.1 修复派生包身份协商；真实包名/版本与安装材料一致时继续校验精确支持记录，缺失或不匹配仍拒绝。Host 生产编译通过；邻近测试受既有编译错误阻塞，按用户明确授权保留缺口提交。
- [x] G.2 在 Connector 的既有串行 steering 入口实现显式请求的安全空闲契约；未请求扩展时保留上游自动新开 Turn 等默认行为，扩展调用只将明确未消费解释为 `promptRequired`，未知结果继续不自动重放。
- [x] G.3 使用新派生版本构建并验证实际连接器生产入口，原样运行上游 Steering 测试，并覆盖扩展的成功、结束竞争、空闲、并发及未知错误；保留实际许可证/来源。
- [x] G.4 通过实际派生 Connector 验证真实 Codex 活动 Turn 注入、空闲拒绝与未请求扩展的默认行为，记录精确材料及客户端；队列浏览器投影、OpenSpec、coverage 和基础检查通过。初次源码提交时保留的原生 App 点击缺口已在下述推广验证补齐；Host 测试编译缺口仍保留。
- [x] G.5 审查并按用户“忽略测试错误，允许直接提交”的明确授权提交本次边界；源码、测试材料、已安装 App/Connector、发布及 Human Accept 分别记录。

问题清单与初次源码证据见 [steering 修复记录](steering-repair.md)。Steering 的有限差量已通过后续原生验证并推广 Current；本 Change 其余未勾选项仍未完成，不随此推广自动成立。

## 历史实施任务（原路径，非当前计划）

以下原勾选与条目保留其历史含义。显式 HTTPS、来源记忆、packaged 和原整目录复核已由 A–E 方案替代；通过记录不迁移为新方案证据。

### 历史批次 1. 设计修订

- [x] 1.1 明确 App 支持边界与 Connector 独立候选的权威，替代旧 App 固定目标方案。
- [x] 1.2 区分 Codex 派生包、Claude 上游包及 Native ACP，并给出标准制品与来源边界。
- [x] 1.3 完成新 delta 与逐 Scenario 验收计划，保留所有 Current 场景。
- [x] 1.4 通过 OpenSpec strict、coverage 与设计审查；后续实际执行与保留失败见验证记录。

### 历史批次 2. 最小交付闭环

- [x] 2.1 构建可离开工作树安装的 Codex npm 制品，保留上游/patch/锁定依赖/许可证及材料身份。
- [ ] 2.2 确认实际 npm 发布权限与支持目录生产责任；候选使用唯一精确版本，不依赖私有未发布 workspace 包。
- [x] 2.3 在既有 catalog 边界接通 v2 支持信息与独立探测；以 Agent 隔离来源，校验精确制品及 `verifiedAgainst` 证据，来源、身份或材料不符时拒绝。
- [x] 2.4 接通安装前与发布前候选/客户端/适用证据复核、按 Agent 占用拒绝、失败保留与重启读取。
- [x] 2.5 删除 App 内嵌 Codex 的旧发行入口和回退路径，再完成独立安装接线；检查零残留。
- [x] 2.6 在 Agent Settings 提供显式 HTTPS 来源输入与 `packaged` bootstrap 动作；空输入只请求 Host 复用同 Agent 最近成功来源，Host 无记忆时投影结构化错误。
- [x] 2.7 UI 只投影 Host `supportSource`、候选 `upstreamVersion`、`selectedClient` 与 `verifiedAgainst`；移除废弃的全局 `refresh_agent_catalog`/`CatalogChange` 前端入口，不以浏览器状态持久化来源或推导兼容性。

### 历史批次 3. 真实兼容与恢复

- [ ] 3.1 验证 App 不变而 Connector 独立升级；同一制品可被多个兼容 App 复用。
- [ ] 3.2 验证 Codex 客户端独立更新、相同上游不同 SDable 构建、真实协议失败与显式恢复。
- [x] 3.3 验证 Claude 现有上游包及其客户端，记录两 Agent 的状态隔离。
- [ ] 3.4 验证目录变化/失效、损坏材料、安装中断后重启、在途 Turn 继续及结算后重试。
- [x] 3.5 分别记录交付、配置测试、真实连接/工具/权限/Turn 结果；未知兼容范围保持未知。
- [ ] 3.6 完成覆盖、原生路径和实现审查后再决定 Current 推广与公开发布。

已勾选项只对应验证记录列出的当前身份与执行边界；公开发布、完整兼容矩阵和未覆盖原生分支保持未完成。

### 历史批次 4. 应用配置协同（2026-10-07 Proposed）

- [ ] 4.1 按 [统一应用配置任务](../unify-application-configuration/tasks.md) 接通环境默认来源、test 限制与同源 Registry；验证历史快照不变及新的优先级。上文 2.6 的勾选仅证明原来源行为，不能作为本项完成依据。
