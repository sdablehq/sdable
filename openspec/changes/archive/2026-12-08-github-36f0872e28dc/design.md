## Decisions

- 两个触发器共用一个候选入口。push 到 main 时按 RP manifest 处理产品；workflow_dispatch 从 main 取当前 SHA，表单仅含产品。首版开放 app 和 connector-catalog，沿用 defer-preview-first-release 对两个 Preview 的暂缓。每个产品沿用已登记的 tag 格式。
- 以 main、产品和既有 RP 发布分支识别候选，串行处理同一候选。重复请求先读已有 PR；并发更新以最新 main 和 PR head 重新判断。候选 PR 的链接写入 Actions 摘要。
- 审阅区间从该产品最近一次已公开版本的 tag 到本次 main SHA，全仓可见。初次发布从审定的公开源码起始提交起计，包含该提交。已知历史发布但缺少可定位基线时，报出产品及缺失基线。各产品独立取基线。
- 自动候选沿用 RP 的提交类型、版本策略和 CHANGELOG 生成规则。手动请求优先复用已有 PR，再尝试 RP；仅有共享改动导致无候选时，从同一区间列出待审提交。已有发布版本时建议下一补丁版本，首次发布使用产品配置的初始版本。建议值可在审阅时修订。空区间返回「没有新增提交」。
- 机器维护的 PR 正文放全仓比较入口、基线、目标 SHA 和检查结果。交付说明以产品 CHANGELOG 的候选版本段落为准。维护者向候选分支提交版本或说明修订即进入人工定稿；后续自动运行保留其提交，并在 PR 提示审阅基线之后的新变更。合并前校验 manifest、产品版本文件及相关镜像；App 包括 Tauri、Cargo.toml 和 Cargo.lock。
- 移除 release:mark、release:pr、逐变更标记的生产读写及旧用法；有测试选择消费者时保留影响计算为内部函数。迁移 release:impact 的实际调用。Current 明确要求的 release:check 和 Catalog full 检查由既有门禁调用。首版源码导出、开发打包入口各自保留。同步更新 reorganize-delivery-workspaces 中仍适用的发布约定及公开指南。