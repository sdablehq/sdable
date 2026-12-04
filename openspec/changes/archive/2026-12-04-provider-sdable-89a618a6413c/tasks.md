## 1. 实现与检查
- [x] 对齐 turn-admission、session-history 与 restore-shared-turn-feedback 的重叠约定，移除公共能力表和派发路径对 TurnSupplement 的依赖。
- [x] 接入四家 Provider 的发送与回放映射，运行 OpenSpec 校验、Scenario coverage 和受影响实现测试。

## 2. 原生 App 验收
实施者从本次源码自行编译并启动原生桌面 App。对已连接的 Codex、Claude Code、OpenCode 和 Cursor 各执行以下两项，记录构建标识、Agent 版本和八项实测结果。

未执行：本环境没有 App UI 自动化入口；一次真实 Codex ACP 尝试未取得既有 live 断言所需的 FinalAnswer 文本。实际执行与缺口见 [verification.md](verification.md)，不声明原生 App 通过。

- [ ] 首次发送：在 App 内新建会话、选择模型，发送多行正文和该模型支持的附件。为该会话设置可从回答辨认的内置指令，例如指定一个用户正文中未出现的答复前缀。首轮回复遵循指令并回答用户问题，聊天区展示一次原始用户输入。
- [ ] 回放：重启 App 后从界面打开刚才的记录及一条已有旧记录。核对双方消息的角色、顺序、多行正文和已发送的附件。用户气泡只呈现用户可见内容；Cursor 样例中的用户原文包含字面 <sdable> 标签，回放后逐字保留。