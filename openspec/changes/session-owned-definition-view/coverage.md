# Scenario coverage

| Scenario | 验证边界 |
| --- | --- |
| 空会话不制造方案、有方案工具但无记录时不挂空入口 | Host `definition_view_requires_session_history` 及浏览器 `DefinitionPlanEntry` |
| 新材料与会话切换更新入口、方案材料由自身发布事实更新 | `sessionNavigation.browser.vitest.test.tsx` 通过生产会话导航、视图装配和有序发布消费者验证，无需 Turn 结束或手动刷新。模拟同 Change 另一会话无记录和拥有自身记录两种情况 |
| 固定入口跨阶段和重启读取本会话的统一修订、当前没有方案工具仍可阅读合法历史 | Core `registered_revision_adds_history_only_to_its_source_after_reopen`；Host `registered_revision_keeps_definition_view_for_its_source_across_stages` 与 `definition_view_session_reader_retains_exact_revision_after_starting`；浏览器重挂载验证原正文及只读状态。显式 Delete 清理会话和历史，跨阶段验收采用保留材料的阶段转换 |
| 首次读取独立于方案按钮和正文恢复、读取失败后显式恢复 | `DefinitionPlanEntry` 区分无记录与已有记录但无可读正文；`DefinitionPlanAnchorReading` 验证正文和聊天位置独立 |
| 工具与视图可以独立出现、展示后权威状态发生变化 | Host 会话视图装配和既有工具准入测试 |

## 执行结果

- OpenSpec strict 校验通过。Current Scenario coverage 报告已生成。上表记录 Proposed Scenario 与实际验证入口的对应关系。
- 方案入口、精确修订和锚点浏览器测试 12 项通过。来源会话登记、同 Change 两种隔离和重挂载的新增浏览器回归通过。直接相关的确认与阅读浏览器契约 14 项通过。浏览器使用模拟 Host IPC。
- 实时会话和导航读取单元测试 15 项通过。整个会话导航浏览器文件复跑 3 项通过。工作区 TypeScript 检查覆盖 12 个项目、1462 个维护源码。
- 使用本轮编译的 Core 库运行两个独立 SQLite 探针，验证来源独占、已处理修订精确回读，以及 Draft → Running 后重开数据库读取原正文和比较基础、拒绝旧确认。显式 Delete 按 Current 清理会话及历史。
- 完整 Catalog 的 `core` 在准入阶段超时，`frontend-build` 在准备隔离输入时缺少 `@sdable/codex-acp` 路径。定向 Core 首轮的导航夹具漏了处理步骤，补齐后 `cargo test -p sdable-core --lib registered_revision_adds_history_only_to_its_source_after_reopen --locked --offline` 通过（1 项）。旧夹具的定向 Host 编译已停止，更新后的 Host 用例尚无执行结果。
- 隔离原生验证的前两次在复制源码时超时。按 Git 文件清单重试后，隔离 App 已成功构建、启动并建立临时项目。验证在 `real-codex-prepare` 停止，错误为 `No verified connector target is available for codex`。未执行真实 Agent 修订或原生进程重启回读。隔离进程正常清理。
- 扩大运行遇到方案保存入口失败文案和卡片几何断言，以及并行修订审阅的旧正文断言。原断言保留。定向运行结果不替代扩大运行。

## 2026-11-12 续验收

- Host 定向回归 `node tooling/build/src/application-build-context.ts --env test run cargo test -p sdable-desktop --lib --no-default-features --locked --offline definition_view` 执行 4 项，全部通过。覆盖空会话、来源隔离、Stage 变化与 Draft → Running 后的原提案读取。当前工作区方案入口、修订导航与会话隔离浏览器测试 14 项通过。TypeScript 复查覆盖 12 个项目、1464 个维护源码，OpenSpec strict 通过。
- 隔离 App 显式选择受支持的 Node/npm 后，Host 核验并安装 `@agentclientprotocol/codex-acp@2.6.0`，安装入口 SHA-256 与仓库声明的精确 npm 包内容一致。通过正式会话消息队列运行真实 Codex `gpt-6.1-sol`。首次 Turn 后来源 Session 无方案入口。第二个 Turn 通过准备工具和 `sdable_propose_definition_revision` 登记标题修订，真实工具回执及聊天锚点关联同一持久请求，随后导航包含 `definition-plan`。
- 停止原生 App 后用同一隔离 AppData 重启，两个进程 PID 分别为 65769 和 74749。通过真实 IPC 读取同一 Session，入口仍存在，精确提案引用、指纹、正文及比较基础相等。两次进程均清理为 stopped，测试未采纳提案。原生证据目录为 `sdable-session-plan-live-k3D34w`。
- 原生复跑使用前轮隔离构建。方案视图 Host 判定、Core 导航及 SQLite 摘要生产文件与本次提交一致。之后三处前端会话接线由当前源码浏览器回归与类型检查验证。此前完整 Catalog 的执行环境限制仍保留。
