## 1. Spec 与 Core

- [x] 1.1 完成 agent-conversation 与 managed-execution delta，并登记 Scenario coverage
- [x] 1.2 删除 SessionOrigin 与 Mainline/Sidecar/DraftReview 生产和消费路径
- [x] 1.3 让 Turn 从 Session 继承 Project/Attempt 范围，并在 Core 校验 stage 兼容
- [x] 1.4 让 Approve & Run / Resume 创建普通 Session 并返回精确 Session 身份

## 2. Discussion 投影

- [x] 2.1 统一 Draft/Established 选择，进入 Discussion 时恢复精确 Session 或打开零 Session Draft
- [x] 2.2 新 Session 在首条消息接纳后插入 scope 顶部并成为当前选择
- [x] 2.3 从 Core active Turn 投影 Session/Change activity，移除 ActionExecution 反推
- [x] 2.4 移除 Rail 永久分隔线，让选中 Session 跨过 padding 与动画裁剪边界后以局部阴影连接主区域
- [x] 2.5 将用户可见会话概念统一为 Discussion / 讨论，Session 保持持久讨论身份
- [x] 2.6 让 Nav 与 Discussion Rail 共享 Side Surface，并以中间 Main 的同色双向阴影表达抬升层级
- [x] 2.7 将 Session/Main 连接态提炼为独立 Discussion 关联 store，非 Discussion target 必须断开
- [x] 2.8 让 Change 内 New Discussion 直接绑定当前 Change 并继承其关联上下文
- [x] 2.9 让 Changes 总体 New Session 直接打开无 Subject、无关联上下文的 Draft，并删除关联 Dialog 与临时目标状态
- [x] 2.10 从 Change Discussion Header 的 Session 标题投影中移除 Stage
- [x] 2.11 Running 成立后释放 Approve & Run / Resume 的本地启动锁，并允许关闭非 needs-input 的进行中 ActionExecution 展示

## 3. Coverage 与验证

- [x] 3.1 覆盖重启恢复、空 Draft、首条消息、后台运行不抢占、stage 拒绝和 Action receipt 边界
- [x] 3.2 运行 OpenSpec strict、Scenario coverage、Core/Tauri/前端 focused tests 与 build
- [x] 3.3 检查 Mainline/Sidecar/DraftReview 零残留并审查 scoped/staged diff
- [x] 3.4 以不包含既有工作区改动的独立 commit 收束
- [x] 3.5 验证关联 store、两侧 Surface、双向阴影、OpenSpec strict、Scenario coverage、focused contracts 与 build
- [x] 3.6 修复 Discussion Rail 不透明背景层遮挡父级投影，并让契约验证实际可见背景层复用同一右侧阴影 token
- [x] 3.7 覆盖两种直接入口与旧 Dialog 零残留，并重新运行 strict、coverage、focused contracts 与 build
- [ ] 3.8 覆盖启动回执等待期间的 Stop 可达性、展示关闭语义，并重走中断恢复后的真实 Resume

## 2026-09-26 明暗表面方案扩展

- [x] 将 Main 双侧阴影限定为 light，dark 采用 application-visual-system 的无装饰阴影策略
- [ ] 更新上述 2.4 / 2.6 / 3.5 / 3.6 的样式与断言，双主题验证连接面、无永久 border、选择断开和状态保留；此前勾选只对应旧策略

## 2026-09-26 明暗主题实现协调

- [x] 复用共享 card / overlay 角色；light 保留浅投影，dark 使用无装饰阴影的表面层级
- [x] 定向实现与回归证据汇入 [统一视觉验证记录](../unify-application-visual-system/verification.md)
- [ ] 完整安装版视觉验收及生命周期收口继续独立处理；Current 未推广
