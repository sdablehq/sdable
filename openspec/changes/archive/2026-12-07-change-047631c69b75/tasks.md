## 1. 文件输入与阅读

- [ ] 1.1 在 external 类别接入 files，检查路径、必需项、源文件及模板身份。用 review.md 必需、design 省略的项目外部 schema 验证创建和编辑。
- [ ] 1.2 按版本展示路径、原文及修订差异。验证缺项、重复、越界、未声明路径的诊断与原版保留。
- [ ] 1.3 用外部 A/B 验证同形状工具继续工作，B 指引生效，编辑 A 得到准确失配提示。

## 2. 交付与验收

- [ ] 2.1 真实 Agent 提交自定义 review.md，Human 审阅并确认；核对登记原文、Draft 中的文件和 Accept 回执目标提交里 Change 归档中的文件逐字一致。
- [ ] 2.2 在已建 Change 中修订文件，验证按路径展示增删改；中断后沿原命令恢复，同次写入只生效一次。
- [ ] 2.3 纯 review.md 产生零个 OpenSpec R；追加有效原生 Spec delta 后核对实际 R 和 Current；无效 delta 返回原诊断。运行 OpenSpec strict、Scenario coverage、相关 Core/Host/UI 测试，分别记录原生 App 和真实 Agent 结果。