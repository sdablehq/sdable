# Tasks

状态：Proposed。本轮仅完成 A 组方案交付；B–F 为后续实施与验收，不因文档提交而获得运行完成、Human Accept 或公开发布结论。后续按依赖顺序施工，不并行维护同一公共规则。

## A. Proposal

文件 owner：本 Change 文档及 delegate-conversation-history-to-agents 的重叠读取说明。

- [x] A.1 核对 Current、active delta、Host 入口、缓存、Provider 映射与现有连接器交付约束。
- [x] A.2 明确共同语义优先、原生锚点分别映射、四 Provider 模式及不降级原则；比较 ACP、SDK 和 Tutti 实现。
- [x] A.3 建立完整 delta、设计、逐 Scenario coverage 计划，精确同步相关 active 读取条款。
- [x] A.4 运行 OpenSpec strict、Scenario coverage 映射与 Current 基线检查、链接/敏感信息检查；记录真实结果并审查 staged diff 后提交文档。

## B. Shared contract

文件 owner：apps/desktop/host/src/agent_runtime 的历史读取契约、Provider 能力入口、native_history/native_facts 边界；不先迁移调用方制造双轨。

- [x] B.1 从共同读取语义定义最小公共类型与扩展版本，区分原生续读位置、展示窗口和精确 Turn 能力。
- [x] B.2 建立跨适配器契约测试，验证真实会话/消息边界、原生关联可缺失、不透明续读、范围失效和结构化错误透传。
- [x] B.3 按当前连接声明和已实现契约选择模式；删除以 Codex 身份放行的共享判断，缺能力不降级。

## C. Provider adapters and delivery

文件 owner：Codex 连接器、Host 各 Provider 适配器与既有 Connector 交付 owner；Claude 上游变更及发布是外部协作边界。

- [x] C.1 Codex 转换为公共消息窗口，保留真实 Turn/item、工具回执和现有精确 Turn 刷新。
- [ ] C.2 固定 CC SDK/客户端/连接器的实际来源，证明最新页定位、真实有界读取、消息/工具锚点及追加/压缩时的范围一致性；不通过时保留未接通。
- [ ] C.3 沿既有上游原包路径扩展 Claude ACP 能力，取得可独立安装且实际声明新契约的交付版本；上游未接纳/未发布不得勾选完成，公共分页不自行引入派生包或 Host SDK 直连。安全同轮投递所需的应用 ACP 适配器由 deliver-steering-at-native-boundaries 独立接管，不授权本任务宣称分页交付。
- [ ] C.4 OpenCode、Cursor 与 Claude Code 接入明确的完整回放模式，复用公共回放生命周期与各自已有内容适配。Claude 受控路径已实现；三家真实 Agent 验证未完成。
- [ ] C.5 按既有目录/安装/发布边界验证实际材料和新旧协议切换；公开发布与安装需独立的执行授权，不由本 Change 文档或代码 commit 推断。

## D. Host and consumers

文件 owner：commands/session_history_read、session_controller/history、acp_history 与现有 frontend history/子会话/精确 Turn 调用方。

- [x] D.1 复用单一读取租约、被动执行防护与 HistoryCache，保证完整回放成功后发布、失败保留、同会话串行和其他会话隔离。
- [ ] D.2 前端继续有界窗口；正确消费原生页或完整快照，覆盖实时交错、旧代次、重试、返回会话、图片/Part 及治理材料。
- [x] D.3 精确 Turn 刷新只按真实能力和映射开放；不能精确读取时保留原内容及原因，不触发整会话 load。
- [x] D.4 删除旧 Codex 专用公共页面协议、旧能力声明及所有可达兼容入口，核对旧配置、旧协议和旧执行路径零残留；不删除历史材料。

## E. Verification

文件 owner：上述 owner 邻近单测、既有 quality Catalog、preview/native/live 入口；新增测试只证明本 delta Scenario。

- [ ] E.1 执行公共契约与各连接器最小测试，覆盖成功、失败、范围失效、重启及重试；保留真实生产者到实际消费者的错误身份。
- [ ] E.2 通过既有 Catalog 执行受影响 Core/Host、类型检查与前端构建；运行 OpenSpec strict 和逐 Scenario coverage，不刷新无关历史证据。
- [ ] E.3 分别执行真实 Codex、CC、OpenCode、Cursor 的初读、续读或完整回放、重启、失败重试和被动性路径；连接器未交付或环境缺失时明确未执行，不以 fixture 冒充。
- [ ] E.4 记录真实原生 App 的读取模式、长历史有界展示、治理材料和精确 Turn 能力；真实 Agent 与原生 UI 证据分别记录。
- [ ] E.5 审查 staged diff，以范围清晰的实现 commit 收束；不顺带修复未授权的既有问题。

## F. Closeout

文件 owner：本 Change、相关 active delta 与 Current 的正式收口。

- [ ] F.1 按实际证据处理未接通 Provider、上游交付依赖与未验证范围，不把计划标为支持。
- [ ] F.2 经适用治理流程确认后合并完整 Requirement、保留未修改 Scenario，清理重叠 Proposed 并归档；不由 Agent 自行推断 Human Accept。
