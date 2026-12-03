# Scenario coverage

| Scenario | 验证入口 | 范围 |
| --- | --- | --- |
| 同一 Turn 在目标分支变化后重新准备 | Core preparation tests, Host `definition-command-probe --revision-metadata` | 真实 Git 引用变化、不同请求身份、正常工具响应、当前准备持久化、上下文与提交使用新材料。 |
| 分支变化后重放相同的准备请求 | Core preparation tests, Host `definition-command-probe --revision-metadata` | 相同请求重放使用原提交；新请求不会改写旧预留。 |
| 同一 Turn 在 Project HEAD 变化后重新准备方案 | Host `definition-command-probe --revision-metadata` | 通过真实 MCP bridge 核对新旧提交、重新准备指引和原请求重放。 |

- Core 定向执行 `cargo test --locked -p sdable-core session::definition_preparation --lib`，8 项通过。覆盖持久化、重开后原身份重放及既有并发保护。
- 原生 Host 探针 `definition-command-probe --revision-metadata` 在隔离仓库和受控 ACP fixture 中通过。真实 Git 推进后，原请求重放使用原提交；新调用返回 `isError: false`、新旧提交及重拟指引；上下文工具读取新提交独有的 Current Spec；正式修订登记使用新提交，状态为 `awaitingHumanConfirmation`。
- 同一原生探针的 Project 路径已通过：用同一方案发出新请求得到正常结果、新旧 HEAD 与重拟指引；在新请求完成后重放原请求，仍返回原提交。
- 本 Change 和 Current `change-definition` 的 OpenSpec 严格校验通过。Current Scenario coverage 命令生成了现行映射，拟议 Scenario 的执行证据由上表提供。
- 真实 Provider Agent 的隔离原生验收停在磁盘空间预检。入口需要 8 GiB，执行时约有 2 GiB 可用，尚未启动 Agent。Current 待推广。
