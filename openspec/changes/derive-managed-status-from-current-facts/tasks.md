## 1. Spec

- [x] 1.1 建立并校验 delta，同步相关 active delta。

## 2. Implementation

- [x] 2.1 从原 owner 事实推导当前等待和失败适用性。
- [x] 2.2 人工临时工作结束按当前事实重新分组。
- [x] 2.3 调度与界面共用状态判断，复用事件唤醒和去重。
- [x] 2.4 删除旧等待恢复和历史错误直接展示入口。

## 3. Verification

- [x] 3.1 OpenSpec strict、Scenario coverage、受影响实现测试与基础检查。
- [x] 3.2 实现后启动独立 CR 并处理相关发现。
- [x] 3.3 记录实际证据与未验证范围，审查并提交本任务改动。

实施与本次针对性验证已完成；真实 Agent/原生 App 未验收，Current 未推广，范围见 verification.md。Commit 不表示 Human Accept。
