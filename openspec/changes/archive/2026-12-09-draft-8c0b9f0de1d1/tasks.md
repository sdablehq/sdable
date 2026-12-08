## 1. 实施与验收

- [ ] 1.1 删除创建路径中的 allocate_or_reuse、按 creation_key 查旧对象、按 payload 派生 Change ID 的内存分支和复用命中后的写入。保留命令输入比对、短 ID 分配及碰撞重试。
- [ ] 1.2 移除当前 Project 与 Authority 建库及写入器中的 creation_key 和专用索引。登记 Project SQLite 升级，验证旧库回执、对象、工作区与关联原样回读，失败可回滚。
- [ ] 1.3 删除 concurrent_connections_commit_one_creation_and_independent_receipts，以及混合用例中要求不同命令返回相同对象的断言；清除已删用例和场景的 coverage 引用。
- [ ] 1.4 推广后核对 Current Spec、正常创建路径和测试：移除「两个连接创建同一内容」、内容匹配规则及其反向说明。历史归档、已发布迁移保留原记录。
- [ ] 1.5 使用两个同文 Plan 和一次命令重放验收。两个 Plan 各得可写 Draft，原命令重放返回原 Draft。运行 strict、coverage、受影响用例与 Project 布局检查。