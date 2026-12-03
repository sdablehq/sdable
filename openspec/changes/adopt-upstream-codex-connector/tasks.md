## 1. 精确原包验收

- [x] 1.1 校验 npm 归档完整性与 ACP 初始化身份，记录 Codex CLI 与 Codex App 后端。
- [ ] 1.2 用真实 Sdable 工具验证原生策略直接允许、Host 按当前 TurnSurface 回应、Human 明确确认或拒绝、Host/Core 越界拒绝及实际业务效果。以同一调用身份验证审批呈现与执行次数。
- [x] 1.3 在原包探针中验证重启后同一 Session 恢复和下一 Turn；Host 验收见 2.1。
- [x] 1.4 衡量交替执行的合成角色 Session 完整回放，记录数据与首版判断；真实 Sdable 样本见 2.1。

## 2. 集成和切换

- [x] 2.1 对照真实 Sdable Host 的 Queue、MCP、原会话恢复和完整回放。首版实际角色样本的 UI 回放成本仍属发布复验。
- [x] 2.2 目录与生产启动路径切换原包，派生包退出构建和发布注册，Current 同步切换后的能力边界。
- [x] 2.3 运行 OpenSpec、Scenario coverage 和受影响的实现验证，保留基线失败、真实验收及公开发布边界。
