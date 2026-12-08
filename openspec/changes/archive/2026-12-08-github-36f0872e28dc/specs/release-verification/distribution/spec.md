## ADDED Requirements

### Requirement: 按产品建立唯一发布候选

GitHub 发布工作流 SHALL 为 main 上每个已开放产品维护至多一张打开的 Release PR，自动运行和维护者主动请求共用该候选。

#### Scenario: 主分支积累产品变更

- **WHEN** 可发布的产品变更合入 main
- **THEN** 工作流 SHALL 按产品配置新建或刷新 Release PR；后续同产品变更进入同一张 PR。首版暂缓的 Preview 保持暂缓，日常贡献无需登记产品标记。

#### Scenario: 维护者主动准备候选

- **WHEN** 维护者在「准备发布」选择一个已开放产品
- **THEN** 工作流 SHALL 返回已有候选；仅含目录外共享改动且没有候选时，SHALL 以该产品发布基线至当前 main 的全仓变更补建候选。重复或并发请求返回同一 PR，空区间显示没有新增提交。

### Requirement: 维护者在发布候选中定稿版本和说明

Release PR SHALL 提供产品版本、全仓审阅范围、用户可见的更新说明及版本一致性结果，以合并的版本文件和 CHANGELOG 为交付依据。

#### Scenario: 核对完整发布范围

- **WHEN** 维护者打开候选
- **THEN** PR SHALL 显示产品上次公开发布的 tag、本次目标 SHA 和完整区间链接；首发 SHALL 展示并包含经审定的公开源码起点。

#### Scenario: 人工定稿后有新提交

- **WHEN** 维护者在候选分支提交版本或说明修订，随后 main 又有变更
- **THEN** 自动刷新 SHALL 保留人工修订并提示新增范围。合并检查 SHALL 验证最终版本文件、CHANGELOG 版本和产品镜像一致；失败时指出具体文件。