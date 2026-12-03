# 验收矩阵

下表列出验收目标。每次核对调用的真实回执、业务写入和 Host 报告；toast 计数由原生桌面观察。已有命令与历史结果见[Plan 历史验证](../submit-project-plans-directly/coverage.md)。

| Scenario | 输入与预期观察 |
| --- | --- |
| 请求未知工具与当前已公告处理器缺失 | 经真实 stdio 分别发送畸形信封、未知名、有效面已公告但内部 handler 缺失、正常换轮后旧名。前三类协议失败核对 error code、消息和无业务写入；仅内部故障走一次报告。换轮按当前目录判断。区分协议已返回与真实 Agent 已消费。 |
| 已知工具的输入拒绝在各入口等价 | 同一带 issues 的纯拒绝分别经 handler 与 bridge，比较回执、适用诊断、可选 data；另以 Change 和 Principle 的非法字段验证零写入、零 toast，修正后按原权限成功。 |
| 转发依赖的失败保留上游事实 | 分别以浏览器、native 入口核对原 content、附件、structuredContent、元数据。前置拒绝无 toast；未分类上游失败一次报告；再核对真实断连的恢复及成功回读。 |
| Agent 收到方案工具的所有 OpenSpec 错误（Plan delta） | 同一真实 Agent/原生桌面会话：缺 Why → 具体 issue、无版本、零 toast；修正 → 只登记一次；独立缺 CLI → 具体诊断、无版本、一次 toast。Host 定向补验畸形输出与仅退出状态。 |
| 拒绝或业务成功后发生处理异常（Current） | 缺 Why 后清理失败保留内容原因及次生故障，一次通知；成功提交后响应丢失，按原请求回读同一版本，无重复提交。 |
| 否定业务事实不等于调用失败；批量请求部分拒绝保留成功条目（Current） | 对照正常等待、否定复核、读取 failed 回执、批量部分拒绝或条目读取异常；核对调用状态、数据及故障发生次数。 |
| 一次异常经响应事件与精确快照观察（Current） | 同一 errorId 分别经报告事件和恢复回读，观察同一 toast；断连时分别记录 Host 诊断、客户端观察和模型消费证据。 |

新 delta 及修改的 Plan Scenario 逐项对照此表。本轮执行结果与待验范围如下。

## 2026-11-18 Host 与 stdio 验证

| 入口 | 本轮观察 |
| --- | --- |
| Plan 实际 OpenSpec 命令 → Host bridge | `proposal_format_feedback` 使用锁定的 1.10.0 包隔离副本与显式 Node。缺 Why、违反 strict 的 delta 均返回具体 issue，修正 proposal 后校验成功，这三次调用累计零条 Host 报告。缺 CLI、带结构化诊断的未分类 show 错误、不可解析输出、仅有退出状态和无依据的无效报告，分别返回故障并产生一条同身份报告。错形指引在命令边界失败。真实 proposal 拒绝加注入的资源清理失败保留 issue、次生错误与同一报告身份。 |
| 共享 Host 路径 | `acp_mcp_bridge::request::tests` 8 项，`acp_mcp_bridge::replay_tests` 2 项，真实 Host + stdio 工具换轮 1 项。原始与适配 handler 给出相同业务 issues 和诊断；显式拒绝、实际失败、准入、换轮、handler panic、投影失败分别走对应路径。发布之前由 `validate_selected` 比较声明与处理器；已发布的工具名与 handler 位于同一不可变条目。 |
| 横向 owner | Change 与 Principle 两种创建输入覆以同一解码契约，陌生字段被拒绝，改正后成功解码。另验证 Change 的会话、轮次及已确认方案准入。Preview 的浏览器和原生转发共用既有投影，验证上游错误的附件、元数据、业务对象与报告身份。共 3 项。 |
| 生产 stdio 入口 | 单 worker 的 `mcp-bridge-client.vitest.test.ts` 18 项通过。坏 JSON 返回 −32700，错协议版本返回 −32600，非法工具调用参数与已移除名称返回 −32602。可识别的请求保留原 ID，后续合法请求成功，取消和正常并发调用保持独立。 |
| Spec 和静态检查 | 两个 active change 的 `validate --strict --json` 均通过。`node quality/run-test-plan.ts coverage` 成功生成 Current Scenario 映射。旧构造器 `ToolOutcome::rejected` 和 Plan 的宽泛转换 `agent_openspec_error` 已退出。 |

Host 使用测试构建配置，执行 `cargo test --locked --offline -p sdable-desktop --lib --no-default-features proposal_format_feedback -- --ignored --test-threads=1`，再用同一测试二进制串行运行表中筛选。最后一轮共 15 项通过。独立 CR 找到的畸形信封、OpenSpec 上游字段丢失、畸形命令结果以及拒绝伴随清理失败均已修复并复核。原投影回退用例在修改前、后均因来源仅格式化一次而无法触发指定故障。经批准，测试同时验证正常生产回执保存主错误，以及在实际投影边界发生 panic 后回退仍保留主错误与次生故障。

## 横向复核及待验范围

12 个 SessionFeature 的 42 个自有工具通过当前会话工具面共享路由。Plan、Change、Principles 的源错误分类有改动。Preview 与 ContextAccess 沿用既有的部分结果和独立上报路径。HumanInteraction、Subagents、Guides、ProjectServices、AgentSettings、ChangeDelivery、EvidenceReview 沿用各 owner 的取消、等待、版本、权限、业务结论和持久化语义。具体入口及转发目录见[设计清单](design.md)。此次没有逐一运行 42 个工具。

首次隔离制备在应用补丁前因 npm 锁文件报缺 `openspec@0.1.0` 而退出。经批准复制仓库已有的锁定包，在隔离目录应用相同补丁并复用既有依赖运行测试。全新 npm 安装、正式 App 打包、真实浏览器或原生 Preview 断连恢复未在本轮验证。Host 测试观察到的报告次数与身份记录于上表。真实 Provider 的模型消费、桌面 toast 次数及实际版本登记数量按本轮授权保留为原生验收项。

## 2026-11-18 内联图片 Evidence 的拒绝与写入故障

覆盖 Current 的「常规拒绝可由 Agent 修正」「同样 isError 的异常必须报告」「Evidence 常规拒绝没有部分提交」及本 Change 的「已知工具的输入拒绝在各入口等价」。Core 的图片 URI 检查在任何文件写入前返回 `EvidenceError::InvalidImageDataUri`，经既有准入工厂产生 `OperationRejection`。

在临时项目中启动 Wry Host，由真实 Codex 通过 ACP/MCP 调用 Running 阶段装配的 `sdable_submit_evidence`。三次请求使用相同的 PNG 字节。第二次调用期间将测试项目的图片目录设为只读，随后恢复其权限。

| 输入 | Agent 回执 | Host 和桌面观察 |
| --- | --- | --- |
| `data:application/octet-stream;base64,…` | 格式拒绝，工具调用记录为失败，说明要求图片 data URI | 0 条故障报告。浏览器回放该工具记录后为 0 个 toast。 |
| 正确的 `data:image/png;base64,…`，目录只读 | 写入失败，返回 `Permission denied` 及 errorId | Host 产生 1 条故障报告。浏览器回放实际诊断快照后显示 1 个 30501 toast，重复读取仍为 1 个。从 toast 复制的 errorId 与 Agent 回报的 `dc896447-316d-48c3-b04d-7eb4d1f39964` 一致。 |
| 恢复写权限后再次提交 PNG | 成功，返回 Evidence ID 和内容摘要 | 三次调用合计 1 条故障报告。 |

定向 Rust 测试执行了 `evidence::resources::` 和 `agent_runtime::acp_mcp_bridge::request::tests::`。新增回归用例通过生产图片保存函数、工具结果适配器和 MCP bridge 核对格式拒绝零上报、文件系统故障单次同源上报，以及恢复后的原件回读。桌面通知另外执行了 `application-error-boundaries.page.vitest.test.ts` 中的 MCP 拒绝和纯故障两项用例。真实 Agent 验证使用临时的原生 Host 测试入口，toast 计数来自 Chromium 中的桌面通知组件，原生 WebView 未开启。
