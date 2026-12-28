## Context

已核对 release-verification/distribution 当前规范及未归档变更，没有其他变更重述这两项承诺。沿用 Release Please 17.11.1 提供的产品变更和版本。参考 [Release Please 配置](https://github.com/googleapis/release-please/blob/main/docs/manifest-releaser.md) 与 [T3 的折叠明细](https://github.com/pingdotgg/t3code/releases/tag/v0.1.17)。

## Decisions

- 每次从目标提交的日志和本次完整候选重新生成，防止同版本遗漏条目或换版本后残留未发布版本。预写 Unreleased 和候选分支人工修改继续优先，新增提交保留在审阅区。
- 使用分类、来源、英文和可选中文组成的内容对象。提供异步生成接口，默认无网络依赖。只有准备候选可以调用，校验、打包、重试只读合并结果。保留三级语言标题和四级分类标题。
- 正文仅输出有内容的分组。候选中的待审提交、版本及验证状态独立于对外正文。App 的完整提交、签名、摘要位于折叠区，构建来源只留在归档。继续验证交付目标、源码和字节。
- 无可展示条目的手动补建需要维护者定稿。第一阶段不推断缺少的用户影响、风险或翻译。回滚时保留已生成日志并为只有英文的待发版本补齐中文，再恢复原有双语门禁。
