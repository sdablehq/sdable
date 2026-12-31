## 1. 接入与管理

- [x] 1.1 按当前登记判断显式引用，核对两个自定义入口的更名、移除和启动身份。
- [x] 1.2 复查受管更新失败隔离、重试与制品路径。
- [x] 1.3 复查凭据回读、旧认证迟到及登记移除边界。
- [x] 1.4 核对参数、环境、冲突和默认用途与 Discuss 的重启解析。
- [x] 1.5 在隔离真实环境复核重启后两个工作入口发送、原会话绑定和显式修复后的单次发送。

## Verification

基线为 `af9413284` 加本次工作树改动。两个域共用 macOS 无头浏览器回归，Vitest 5 个文件 79 项通过。本变更通过 OpenSpec 严格校验。

| 模块 | 操作和证据 | 结果 |
| --- | --- | --- |
| 01 | `agent_availability::tests::renamed_custom_entry` 重开双入口配置，`agents::intents::tests::connection::reopened_discuss_override` 核对移除后旧选项和就绪缓存不能恢复资格 | Rust 通过 |
| 02 | `agent_connectors::candidates::tests::exact_candidate_recheck` 校验失败留用原件，`agent_connectors::npm::tests::shared_directory_install` 修复重试。另见 `discovery_and_connector_publication_exclude_each_other_only_for_the_target` 的占用隔离 | Rust 通过，`settings-connection-repair.browser.vitest.test.tsx` 中英文修复入口通过 |
| 03 | `agent_preparation::tests::authentication` 核对旧结果迟到，`agent_authentication::key_tests` 比对写入和回读。移除登记只写自定义配置，不调用钥匙串删除 | Rust 通过，`AgentConnectionsPanel.recovery.browser.vitest.test.tsx` 合成密钥不出现在界面和复制内容 |
| 04 | `AgentConnectionsPanel.catalog.browser.vitest.test.tsx` 和上述恢复用例核对冲突、保留草稿、顺序、空参数和含等号环境值。`custom_agent_tests` 用测试子进程检查实参，重开用途配置再核对默认和 Discuss | 浏览器通过，Rust 通过 |

通过隔离的系统钥匙串合成值读写和真实 Settings 三路验收。Cursor 未登录，验至认证阻断。

[六域验收记录与实测限制](../../../docs/plans/agent-contexts/verification.md)
