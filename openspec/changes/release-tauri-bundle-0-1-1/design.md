## Context
现象：service_bundle_configuration 返回 Service Bundle protocol declaration is unavailable。
触发：Host 在 service_entry 中读取旧 Tauri Bundle 的 service-bundle/protocol.json。
根因：Host 已采用协议 2，但候选版本与本地签名产物仍为协议 1 的 0.1.0。旧归档不存在该文件，安装入口与归档一致。
责任边界：Bundle 打包和独立版本发布拥有完整可升级材料；Registry 拥有验证与原子安装；Service 配置和历史仍归既有 Core/Host 合约。

## Bounded issue inventory
| 同一根因下的表现 | 证据 | 处理 |
| --- | --- | --- |
| 配置读取在协议声明处失败 | 旧安装与原归档均无 protocol.json，entry 仅接受协议 1 | 从当前源码完整打包协议 2 的新版本 |
| 正常升级不可用 | 已安装、Catalog、打包版本均为 0.1.0 | 独立提升 Tauri 为 0.1.1，复用严格递增升级 |
| 只补声明仍不能执行 | 旧入口拒绝 protocolVersion 2 | 校验声明与真实入口一起交付并实际执行 |

## Decisions
1. 复用成熟且已存在的签名 Catalog、摘要校验、完整暂存与原子发布流程；不新增安装器、兼容读取、下载来源或控制面。
2. 包级版本 0.1.1 与 Service/资源协议 2 是不同责任层；Tauri 外层 Preview 协议继续按现有 Host 合约，不将所有 protocolVersion 一律改为 2。
3. 先保存并校验 delta，再并行处理互不重叠的发布元数据和交付验证。协调者独占 Spec、共享 Catalog、产物发布及本机操作；子 Agent 不修改用户安装根或项目数据。
4. 升级前使用既有无占用查询；有占用或未知归属时保留原状态并报告，不为发布停止用户运行。若实质阻塞本机升级，只继续独立的包和隔离验证。
5. 当前 Bundle 的 schema/templates/validate 通过显式当前引用读取。旧 Service/运行/Capture 的冻结引用保持原值；旧版本不再活动时按现有不可用语义展示。新启动按既有入口解析当前活动 Bundle，若新版拒绝旧配置，明确报告而不改写原配置。
6. 使用当前 App 的本地签名 Catalog 完成交付；先验证候选产物，再更新该 Catalog。保留旧签名归档及原 Catalog 的可核对副本，Web 条目与产物保持一致。
7. 原生和真实 Agent 观察单独记录。隔离 Registry 测试只能证明安装边界，不能证明实际原生 Preview、Agent、Ready 或 Accept。

## Ownership and sequence
- 协调者：此 Change 的 Spec、设计、coverage、证据汇总；审查子 Agent 输出；控制产物发布、本机验证与最终 Git 收束。
- 发布子 Agent：Tauri 发布单元版本、打包版本、发布说明及发布登记，严格限定拥有文件。
- 验证子 Agent：复用并最小扩展 Bundle 交付集成测试，验证真实旧包升级、协议拒绝、原安装保留和重开读取；先反馈最小方案再施工。
- 独立复核子 Agent：只读审查 delta 与实现、候选包内容和证据边界，后于主要实现进行。

## Validation
- OpenSpec 严格校验与 Scenario coverage。
- 发布版本一致性与相关实现的类型/编译检查。
- 实际签名归档的摘要、大小、声明及无源码目录依赖的 schema/templates/validate；拒绝协议 1。
- 真实旧包在隔离安装根通过生产 Registry 升级、失败保留、重开读取；不将源码 fixture 冒称真实旧生产材料。
- 原生 App 的显式检测、升级及配置读取；现有配置读取和新启动分别观察。
- 真实 Agent 使用既有 Service 发现或执行入口的观察，不由子 Agent 的阅读结论代替。
