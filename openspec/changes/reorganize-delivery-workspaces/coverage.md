# Scenario 与工程验证范围

本 Change 为行为不变的工程重组，没有新增产品 Scenario。以下记录实施复用的语义和验收入口；各层实际执行、失败和未覆盖分支见 [验证记录](verification.md)。

| 权威 Requirement / Scenario | 受影响边界 | 最小验证边界 |
| --- | --- | --- |
| managed-component-delivery：Preview Bundle 独立版本与发布 / 单独发布一个 Preview | 产品版本、打包与发布影响 | 单改 Web/Tauri，另一产品版本与既有制品不变；共享包变化显示真实消费者 |
| managed-component-delivery：Human 升级 Preview Bundle、下载的 Bundle 验证失败、Bundle 验证成功 | 独立归档入口、签名、协议及完整材料 | 真实安装/升级/重开；错误材料拒绝且保留原安装；离开源码目录运行 |
| managed-component-delivery：Preview 可用版本由签名 Catalog 决定 / Catalog 单独提升一个 Preview、Catalog 无法提供有效候选 | 发布索引生成与 Host 取值 | 上传/验证失败不改旧索引；App 未发版时检测独立兼容候选 |
| preview-runtime：Preview 反映所选 Attempt Service / 所选 Service 就绪、所选 Service 未能就绪 | Service adapter 组合、native/helper 装配 | Web/Tauri 各自真实运行；身份与错误阶段不变，不能用 schema 调用替代 native Ready |
| agent-connection：唯一下一步动作由分层事实推导 / 连接组件存在更新版本 | App 与 Connector 交付拆分 | 存在更新不阻断兼容连接；交付与配置测试、真实连接事实分开 |
| agent-connection：连接组件维护按 Agent 隔离并先探测更新 / 安装中切换 Agent、探测未发现更新或失败、探测确认更新后升级 | Connector 独立候选与安装 | 既有隔离/显式动作保持；新增语义仅按 Connector delta 验收 |
| release-verification：Release 验证将行为绑定到执行 / 工程检查没有产品 Scenario | workspace、类型检查、发布影响 | 工程策略归 source-maintainability/release-artifact，不给路径或源码字节造产品 Scenario |
| storage-compatibility 当前及实际 reader owner | Service 模块搬迁、历史解码器、资源 helper | 不变更持久版本或填补历史事实；逐已登记转换保留原生发现和执行，不新建文件白名单 |

新增 Tilt 资产场景由 [其 coverage](../deliver-managed-components/coverage.md) 记录；新增 Connector 场景由 [其 coverage](../bind-codex-connector-to-sdable-release/coverage.md) 记录。产品新行为不能由本 Change 的 skip_specs 获得豁免。

## 工程验收

- 新增包内源码、删除源码、跨包 rename、共享包与资源变化分别进入正确消费者；不要求另改路径表。
- pnpm、TS、Cargo、Swift 的实际项目可发现、无循环；测试邻近规则和正式产物隔离不变。
- 每产品独立干净构建；Web/Tauri 不要求未交付的 Codex/Tilt/OpenSpec runtime staging。
- 许可证失败、缺失资源、错误 native 平台/摘要、签名失败都阻止发布；不得生成可被视为完成的半成品。
- 共享包不单独发布，Connector 制品不依赖无法获取的私有 workspace 包。
- 共享改动可以验证多个产品而只发布所选产品；Release Please dry-run 证明版本、日志与 PR 的实际范围，不以旧 missing/extra 集合等值判定。
- native writer helper 在正式归档布局/显式路径下实际运行，缺失时拒绝；Tauri Swift helpers 由其产品 target 描述输入。
- 当前根类型检查、构建和必要测试继续经统一 Catalog 入口编排；不另造一套验证调度。
- 旧 impact-rules 与路径分类入口零残留；真正的安装协议和历史持久引用不能因源码搬迁被“清理”。

首次设计仅执行 Spec/coverage/链接检查。后续已执行本地构建、实现测试、隔离原生 App、两个 Preview 和真实 Agent 验证；完整 Host 套件受保留的 Core 失败阻断，公开分发与 Current 推广未执行，不能把这些层合并为全部通过。
