# Scenario coverage

2026-10-07：完整「Preview Bundle 独立版本与发布」Requirement 已进入 Current，对应 delta 已删除。以下区分当前可执行映射、实际证据及剩余交付观察。

| Current Scenario / 关联边界 | 验证责任 | 实际证据 |
| --- | --- | --- |
| 单独发布一个 Preview | 独立产品版本、打包输入与签名 Catalog | Tauri/Web 独立严格打包与最终签名、大小和摘要验证通过；App 版本未因 Preview 更新改变。工作区改造另行交付 Web 0.1.1，不覆盖初始单独 Tauri 候选的独立性证明。 |
| 旧 Tauri Service 协议通过完整修复版本升级 | Host Registry 生产 upgrade → 原子发布 → 重开 → service_bundle::call | 真实 0.1.0 到签名 0.1.1 专项测试 1 passed，实际 schema/templates/validate 通过。 |
| 修复候选缺少匹配的 Service 协议材料 | 同一专项测试的失败与重开分支；邻近协议/材料测试 | 缺声明、缺协议、不兼容协议均在提交前拒绝；历史活动身份与材料保留，重开通过。 |
| Current 签名 Catalog 与 active guard 占用边界 | 既有 Registry 和 installation 邻近测试 | 复用现有 owner，不从升级专项推断完整占用及退出路径均已验收。 |
| 实际用户 App 的本地 Catalog 与原生升级、新启动 | 现有 App 升级入口 | 尚未执行，tasks.md 保留待办。隔离原生 IPC 的 Web 安装/Service 资格证据不替代它。 |
| 真实 Agent 的 Service 配置发现 | 既有 Agent Service 入口 | 尚未取得；Connector 的真实 Turn 证据不替代 Service 配置发现。 |

命令、日志与 Current Catalog 映射见 [推广记录](../reorganize-delivery-workspaces/current-promotion.md)。Current 推广及 Git 合并不等于实际用户安装、远程公开发布或 Human Accept。
