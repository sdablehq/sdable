## ADDED Requirements

### Requirement: 交付与合并提交对应的 App 安装包草稿

App Release PR 合入 main 后，发布工作流 SHALL 从其合并提交构建生产 DMG，交付同版本的 GitHub Release 草稿，供维护者验收和公开。

#### Scenario: 合并后从草稿下载已验证的安装包

- **WHEN** App Release PR 合入 main，生产签名、公证及最终包验证通过
- **THEN** 对应版本草稿 SHALL 提供通过验证的 DMG，显示合并 SHA、定稿说明、附件名、SHA-256 和构建记录。工作流 SHALL 校验远端附件摘要并给出草稿链接；公开由维护者触发。

#### Scenario: 生产验证失败

- **WHEN** 签名、公证或最终包验证失败
- **THEN** 工作流 SHALL 报告失败阶段并停止上传；修复运行条件后可对原提交重试。

#### Scenario: 附件上传中断或交付重复触发

- **WHEN** 上传结果未知或同版本交付重试
- **THEN** 工作流 SHALL 回读版本、目标提交及附件；相同提交和摘要复用既有结果，缺件使用同次验证材料续传。材料过期且远端无附件时可从原提交重新构建验证；目标或摘要冲突时保留已有资产并报告差异。