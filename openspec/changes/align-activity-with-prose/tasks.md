## 1. 对齐规则

- [x] 1.1 检查 Current、active delta 与共享活动/详情样式，归集叠加缩进来源。
- [x] 1.2 在 Proposed delta 中保留原 Scenario 并明确标题与展开内容的共同左边缘。
- [x] 1.3 修改共享样式，移除活动标题、展开容器与原始数据入口的额外缩进。

## 2. 验证与工程收束

- [x] 2.1 测量真实共享组件的折叠与展开几何，检查明暗主题、宽窄窗口、静态标题和键盘重新展开。
- [x] 2.2 运行 OpenSpec、Scenario coverage、受影响活动回归、样式和源码尺寸检查，记录证据边界。
- [x] 2.3 审查仅含本次改动的 staged diff，以独立 commit 收束。

工程 commit 不代表 Current 推广、原生/真实 Provider 验证或 Human Accept。
