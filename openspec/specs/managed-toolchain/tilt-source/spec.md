# managed-toolchain/tilt-source Specification

## Purpose

工具链根据锁定的上游发行记录准备 Sdable 所需的 Tilt 资产，使工作区能够复用经过校验的下载和运行材料，并在准备失败后重新取得正确版本。

## Requirements

### Requirement: Tilt 工具取自固定的上游资产

Sdable 自身准备 Tilt 时 SHALL 使用版本控制中的唯一 darwin-arm64 发行声明，以版本、来源、归档及二进制摘要识别资产。Workspace 外的下载缓存以归档摘要复用，不采用旧 Workspace 内的归档缓存。在本 Workspace 准备经校验的运行资源。完整的本地运行资源 SHALL 经校验复用。缓存和暂存写入使用各自的临时路径，只发布通过完整性及版本校验的材料。

#### Scenario: 缓存失效后重试固定来源

- **WHEN** 缓存缺失或损坏，或不同 Workspace 请求同一归档
- **THEN** 准备 SHALL 校验命中内容，必要时重新获取声明的资产；获取、摘要或版本检验失败时终止准备并保留诊断，显式重试可在材料有效时完成，不发布未验证归档
