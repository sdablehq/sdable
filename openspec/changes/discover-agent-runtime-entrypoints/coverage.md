# Scenario coverage

本表覆盖 Proposed delta；Current 场景绑定继续由 `quality/coverage/conversation.mjs` 与测试目录校验。

| Requirement / Scenario | 可执行验证 |
| --- | --- |
| 外部环境变化被准确探测并提供最小修复 / 外部 Agent 更新或移动 | `agents::catalog` 包入口更新与 runtime identity 既有测试 |
| 外部环境变化被准确探测并提供最小修复 / 核对失败 | `agents::catalog` 解析拒绝、身份缺失与 metadata 不被失败替换测试 |
| 外部环境变化被准确探测并提供最小修复 / 连接中断 | 既有 `commands::agent_connection::connection_state_tests` |
| 外部环境变化被准确探测并提供最小修复 / Codex App 声明当前包入口 | 任意包目录的声明入口 fixture、同入口 availability 与 identity、真实安装 ACP 初始化测试 |
| 外部环境变化被准确探测并提供最小修复 / Codex App 包入口不可用 | 清单与入口拒绝 fixture、包外符号链接、不可执行入口失败测试 |
| 外部环境变化被准确探测并提供最小修复 / 修复 Codex App 包后重试 | 失败后修复入口 fixture、既有首次连接失败重试测试 |
| 外部环境变化被准确探测并提供最小修复 / 所有 Agent 复用来源解析规则 | 全部内置运行时来源矩阵、失败诊断测试、自定义 ACP 既有测试 |
| 外部环境变化被准确探测并提供最小修复 / Codex App 或 CLI 包目录移动 | 应用与包目录移动、多个声明与目录符号链接 fixture，实际 macOS 应用身份定位 |

共用回归：`agent-connection` 的本机运行时可执行决定 Agent 可用性与可选项，以及 `agent-conversation` 的首次连接没有历史元数据、首次连接失败后重试。新增 Catalog 测试进入 `agent-adapters` Definition，不将 Proposed 场景写为 Current。

本次已执行结果与各证据层的边界见 [verification.md](verification.md)。安装版 SDable、模型 Turn、Current 推广与 Human Accept 未由 fixture 或 ACP 初始化推断。

## 探测恢复扩展

| Requirement / Scenario | 可执行验证 |
| --- | --- |
| 外部环境变化被准确探测并提供最小修复 / 连接前发现失败属于可用性观测 | Host 连接结果分类、观测回写、异常保留与真实 ACP 初始化 |
| 外部环境变化被准确探测并提供最小修复 / 修复提示与重新探测 | Host 观测更新/陈旧结果拒绝与浏览器修复、复制、重探测恢复 |
| 本机运行时可执行决定 Agent 可用性与可选项 / 所选运行时失效但其他来源可用 | Host 所选来源门禁与浏览器主动切换、配置锁 |
| 唯一下一步动作由分层事实推导 / 运行时探测失败的下一步 | Host 来源修复投影与浏览器共享动作验证 |

继承的 Current Scenario 仍由 `agent-adapters` / `setup-guide` 绑定验证。
