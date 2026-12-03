## Why

Session 和 WorkRound 的项目身份已经收敛到项目库 owner。长操作、证据、候选与门禁记录仍保留相同项目列和索引前缀。保留的旧 Ready 审计行同样归属于该项目库。

## What Changes

- 长操作及其待完成提交、证据及其绑定与 Review、候选及其命令、门禁配置及结果均改用项目库的归属和库内键。
- 门禁结果继续按库内序号排序，序号分配仍由同一门禁事务管理。
- 保留旧 Ready 审计行的对象标识和原始业务内容，行归属由项目库提供。
- 已登记历史布局继续由各自的相邻转换器验证和读取。

## Impact

- Affected specs: storage-compatibility
- Affected code: Core Work persistence, Project storage upgrade and owner-specific read projections
