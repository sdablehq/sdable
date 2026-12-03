# Scenario coverage

| Requirement / Scenario | 最小验证 | 当前状态 |
| --- | --- | --- |
| Every error surface exposes diagnostic copying / 原生窗口复制不依赖浏览器剪贴板权限 | 邻近 `clipboard.test.ts` 验证真实宿主标记路由到官方插件、浏览器 API 被拒绝时仍不调用它、等待完成且原生失败无回退；原生运行证据另记 | 受控 IPC 通过；真实 App 未验证 |
| Every error surface exposes diagnostic copying / Clipboard fails and user retries | `clipboard.test.ts` 验证失败原样传播、显式重试；`global-error-notifications.spec.ts` 的消费者路径验证原诊断保留、失败通知和恢复 | 通过；证据范围见下文 |
| Every error surface exposes diagnostic copying / Copy collapsed and constrained errors | `global-error-notifications.spec.ts` 验证完整诊断复制、cause 保留及未完成时不宣告成功 | 通过；证据范围见下文 |
| application-appearance / Human 导入或复制主题 | 复用 `appearance.spec.ts` 的剪贴板失败与恢复用例，证明既有浏览器调用方未改变 | 通过；证据范围见下文 |

新增原生 Scenario 的平台路由、失败和消费者恢复已有受控 IPC 证据；真实 App 写入与系统回读尚未验证，因此不能据此完成原生验收或推广 Current。

OpenSpec 校验、Current Scenario coverage、类型检查、Host 编译及原生验证结果在 `verification.md` 中分别记录。只读网页 Preview worker 的剪贴板不属于本次系统文本复制适配。
