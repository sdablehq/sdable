## 1. Spec 与边界
- [x] 确认旧归档、安装和 Catalog 的同源旧协议根因
- [x] 定义递增完整交付 delta、复用范围、问题清单及文件所有权
- [x] OpenSpec 严格校验和初始 Scenario coverage

## 2. 发布材料与交付验证
- [x] 同步 Tauri 0.1.1 的发布版本、打包版本、发布登记和说明
- [x] 真实旧 0.1.0 到 0.1.1 的隔离 Registry 升级、重开与配置调用已实际通过；首次 B1 失败保留在历史验证。
- [x] 缺材料声明、缺协议及不兼容协议候选在提交前拒绝，原安装保留并重开读取已实际通过。
- [x] 构建签名 Tauri 0.1.1，核验归档中的协议与直接入口材料并执行协议 2 配置请求（后续完整材料声明与 Host Registry 验证已通过）
- [x] 验证 App、Web 版本和 Web 现有发布材料不变

## 3. 交付与实际观察
- [x] 相称实现检查、OpenSpec 与 coverage 通过；后续 Registry 和产品发布边界检查通过。完整 Catalog 的已知失败仍见工作区验证记录。
- [ ] 审查候选证据后更新当前本地签名 Catalog
- [ ] 通过真实 App 的既有升级入口验证配置读取及新启动；占用阻塞须如实记录
- [ ] 取得真实 Agent 的既有 Service 入口观察，或明确未取得的原因
- [x] 独立复核，记录当前阻塞与未验证范围
- [x] 实现及材料验证已在 `65e7e326476df6182c35d5aa63310d5a795cfbc7` 收束；Current 推广独立提交。

## 2026-10-07 收口范围

- [x] 完整「Preview Bundle 独立版本与发布」Requirement 的 3 个 Scenario 推广 Current，对应 delta 已移除。
- [x] B1 的 Host 第二份文件门禁由签名归档材料声明替换；B2 的交付归属由产品工作区和实际输入图收敛。先前失败保留于 verification.md，不再列为待授权阻塞。
- [ ] 实际用户 App 的本地 Catalog、原生升级/新启动及真实 Agent Service 观察仍按上方任务保留，不以隔离 Host Registry 结果推定完成。

产品行为已进入 Current；本 Change 继续承载未完成的实际交付与观察任务，标记 `skip_specs: true`，不重复保留已成立产品 delta。远程公开发布与 Human Accept 均未发生。
