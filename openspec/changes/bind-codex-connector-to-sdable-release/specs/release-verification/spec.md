## ADDED Requirements

### Requirement: 连接器稳定目录仅在精确制品验证后推进

SDable SHALL 以组织 scope 管理自己发布的目录数据包，并在仓库登记公开包名、Registry、访问级别、标签及发布职责；实际 npm 组织成员、包发布与 dist-tag 权限 SHALL 由 npm 平台管理，仓库声明 SHALL NOT 被当作权限证明，凭据 SHALL NOT 进入版本库。

Codex 与 Claude SHALL 由同一目录生产流程引用经过验证的精确上游原包。目录 SHALL 有独立版本及发布输入，修改其中一个 Agent 不要求另一个 Connector 或 App 发版。每次目录内容变化 SHALL 使用新版本，SHALL NOT 覆盖已发布的同名同版本。

发布 SHALL 依序准备精确制品、验证、从目标 Registry 回读实际材料并确认声明的兼容证据，再生成/上传非 stable 的新目录版本、回读核验目录及引用材料，最后推进 stable 并回读确认指向。推进前失败 SHALL 保留原 stable；标签更新结果未知时 SHALL 先核对 npm 事实，不虚构成功/回滚。自动化 SHOULD 采用 npm Trusted Publishing，并分别核对发布及标签管理权限；这些平台操作继续作为外部发布边界，不由文档、测试或 commit 推断 Human Accept。

#### Scenario: 验证上游原包并更新目录
- **WHEN** 上游发布新的 Codex 或 Claude Connector，Sdable 决定验证并纳入
- **THEN** SHALL 对上游原包的精确版本、完整性及实际客户端路径验证，通过后仅更新相应目录条目
- **AND** SHALL NOT 重打包上游制品、跟随 latest 自动纳入，或要求 App 同步发版

#### Scenario: 首发目录准备与公开发布使用同一归档
- **WHEN** 维护者准备生产目录候选
- **THEN** 既有发布入口 SHALL 从生产 Registry 回读精确上游原包，并对两个条目实际执行 Host 兼容验证，通过后才输出候选归档与完整性
- **AND** 准备 SHALL 不上传包或变更标签；获授权的发布 SHALL 以已审核的候选归档为输入，再次通过同一材料与兼容验证后才写入 Registry
- **AND** 缺失客户端、未实际执行、身份或归档不一致及兼容失败 SHALL 阻止发布

#### Scenario: 目录内容改变使用新的独立版本
- **WHEN** 条目版本、完整性、更新说明或支持证据发生变化
- **THEN** SHALL 发布新版本目录数据包，并保留未修改 Agent 的原条目事实
- **AND** SHALL 先验证新目录再改 stable，不覆盖已发布版本，也不把目录版本用作 Connector 版本

#### Scenario: 制品或目录验证失败不推进 stable
- **WHEN** 权限检查、制品上传/回读、声明的兼容验证、目录上传/回读在 stable 更新前失败
- **THEN** SHALL 保留具体阶段错误和旧 stable 指向，不发布指向未验证材料的稳定入口
- **AND** 修复后可显式重试；本地 tarball 或 fixture 成功 SHALL NOT 被当作公开发布成功

#### Scenario: stable 更新结果未知后核对
- **WHEN** stable 更新请求的返回结果不确定
- **THEN** 发布流程 SHALL 从 npm 回读实际标签，在确认目标前保留结果未知
- **AND** 若已指向预期精确目录则记录实际完成，否则明确保留未完成/冲突，不盲目覆盖、自动回退或重复发布版本
