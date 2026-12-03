# Scenario coverage

| Scenario | Planned verification |
| --- | --- |
| Read an automatic review in the chat stream | Full AssistantThread browser test measures the review row and neighboring activity spacing, and checks shield, title and native outcome. |
| Inspect the native review decision | Review browser fixture verifies compact rationale, retained diagnostics, and distinct outcomes on the same Part without an invented retry. |
| Preserve Codex reviews on the managed ACP connection | Native bridge transport test matches the lifecycle notifications to the observed AIR reports. Host classification test covers a review without a target item. Installed connector probe verifies actual review start, decision, and rationale. |

This is external development. Component tests do not establish native App or real Provider evidence, Current promotion, or Human Accept.

2026-11-17：OpenSpec strict 校验、测试工作台 Current Scenario coverage 报告及桌面 TypeScript 类型检查通过。两个浏览器项目的相关回归共 9 项通过，两个 Node 契约文件共 21 项通过。浏览器直接测量了完整聊天中的活动间距，并验证点击后的理由、原始输出、拒绝、超时及中止。

`codex-live` 在冻结源码材料时因验证夹具正在更新而终止，未启动 Agent；当前环境也没有配置该 Catalog 入口所需的 `SDABLE_CODEX_EXECUTABLE` 和 `SDABLE_CODEX_ACP_CONNECTOR`。本次未验证原生 App 或真实 Provider。

### 打包复现后的验证

- 旧本地 App 的聊天中仍显示通用 `Guardian Review` 行。已安装 Connector 2.6.0 的 AIR renderer 只输出 action input 和可读 verdict；已安装 Codex CLI 生成的原生协议类型确认 `targetItemId` 可为空。
- 已安装 Codex 和 Connector 的专用 MCP echo 探针通过。一轮真实审核发送同一 ID 的 `inProgress` 和 `approved`，桥接后的完成报告包含原生理由和对应原生身份。既有真实 Host 回合也通过，但该回合未触发审核。
- 7 项桥接测试、3 项 Host 分类与历史恢复测试、5 项聊天浏览器测试、桥接层类型检查与 OpenSpec strict 校验通过。上述分开验证传输、Host 和组件，不表示已看见新包中的真实审核行。
