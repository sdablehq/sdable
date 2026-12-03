# Tasks

- [x] 1. 检查 Current、active Change、既有实现及公开 Playwright 接口，归集同根因问题。
- [x] 2. 创建独立 worktree，建立本 delta、设计和验证计划，保留全部未修改 Scenario。
- [x] 3. 审查并校验 delta；完成当前 Page、Human 输入与 Capture 的真实 Chromium 技术验证。
- [x] 4. 收敛 worker 协议、页面所有权、画面分流和输入权边界。
- [x] 5. 替换 Human 界面、Capture 与控制交接入口；移除旧产品运行路径并检查零残留。
- [x] 6. 完成有边界的目标失效、故障、显示重连、停止回收和同 URL 标签页验证；具体证据层级见 coverage。
- [x] 7. 运行 OpenSpec、Scenario coverage、类型、受影响测试与规定 Catalog 检查，记录失败和未验证范围。
- [x] 8.1 真实 Codex ACP 两轮通过同一 worker/Page 延续 Human 未提交内容，独立回读与 Capture 身份通过。
- [ ] 8.2 完成真实 SDable Host 与真实 Agent 的生产 IPC/租约/Capture admission 组合交接、系统 IME 与剪贴板验收。
- [x] 9. 审查 staged diff 并以边界清晰的 commit 收束本次改动。
- [ ] 10. 全部成立证据具备后再推广 Current 并清理 delta；当前保留 Proposed 与验证缺口。
- [x] 11. 用现有 Browser worker 的推帧替换桌面画面轮询，验证可见性、迟到消息、慢速消费者与断开恢复。
- [x] 12. 在隔离原生 App 验证详情、讨论、截图切换时停止画面投递，切回保留同一页面；记录 Scenario coverage 与实际执行证据。
