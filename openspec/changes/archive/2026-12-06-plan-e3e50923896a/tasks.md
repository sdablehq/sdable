## 1. 版本与工具

- [ ] 1.1 接通版本及请求绑定、存储迁移、历史回读和重放；验证失败回滚与中断恢复。
- [ ] 1.2 为两种内置工作流提供各自的 create/edit 输入和指引。接通设置提醒、项目级通知、下轮工具发现和写入准入。
- [ ] 1.3 将例子放入 Sdable 起草指引，保持已有域只改行为的简写和具体路径诊断。

## 2. 验收

- [ ] 2.1 原生 App 中用真实 Agent 创建官方 Plan，切到 Sdable 后下一轮出现 contexts，提交新域及首份 Spec 并按同一版本审阅。漏声明时回执含 openspec/specs/initiative-plan/context.yaml；缺对端时回执指出 initiative-plan 和 missing-peer；修正后登记。
- [ ] 2.2 编辑旧 Plan 返回两份身份，切回后可追加版本。覆盖保存失败、重复保存、校验期间切换、已提交调用重放、应用重启及另一个项目的工具定义。
- [ ] 2.3 运行 OpenSpec strict、Scenario coverage、相关 Core/Host/UI 测试；记录原生 Agent 的发现、校验和确认回执。