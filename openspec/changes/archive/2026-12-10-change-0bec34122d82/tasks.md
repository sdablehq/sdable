## 1. 接口与持久化
- [ ] 1.1 在现有提交入口替换 code、terminal 内联输入，接通 Git 文件读取、原子快照与回执。为前端和历史复核提供 origin。
- [ ] 1.2 按既有 Project 升级链迁移受影响的 SQL 和 payload，验证旧证据、旧回执及 Review 回读，核对正式布局、失败回滚与重开。
## 2. 终端留存与验收
- [ ] 2.1 由 Turn 工具接入工作区 prepare/read/release，再接原 Attempt/Workspace 收尾。验证分配登记与文件创建之间中断、同键重试保留已有输出、文件遗失、并发使用与回收、工作树复用时仅清本 Attempt。
- [ ] 2.2 让真实 Agent 提交指定 commit、工作区片段和失败命令日志；改写或移除来源后重放并从现有原件入口读回，核对行号、原文和绑定。验证分配或写文件时无 Evidence，只有事务提交后才发布摘要；检查越界整笔失败、文本和两种图片入口。运行受影响测试、OpenSpec 校验与 Scenario coverage。