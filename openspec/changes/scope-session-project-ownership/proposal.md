## Why

单项目 SQLite 已在打开和替换时验证数据库 owner。Session 行重复保存相同归属，使会话导航和操作再次检查项目身份。

## What Changes

- 移除项目库 Session 行中的 `project_id`，以已验证的数据库 owner 构造业务 Session 身份。
- Session 索引只保留实际筛选字段，历史格式仍由已登记的转换器读取。
- 项目库升级通过相邻事务保留 Session、Turn、锚点和既有业务回执。

## Impact

- Affected specs: storage-compatibility
- Affected code: Session persistence and Project SQLite storage upgrade
