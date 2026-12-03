# 场景覆盖

## 初始角标布局验证

「统一角标形态与标题避让」由 `apps/desktop/src/features/orchestration/OrchestrationControls.browser.vitest.test.tsx` 的布局用例覆盖，检查中英文 Done 角标、Running 和 Ready 拖拽角标与长标题的实际布局。同文件既有用例覆盖验收读取和拖拽身份。

定向 Chromium 验证：OrchestrationControls 18 条全部通过。额外执行的 OrchestrationAdoption 9 条通过、1 条失败；HEAD 的提示已使用中点，现有断言仍期待冒号。该提示未改动。

本差量通过 OpenSpec 严格校验。Current Scenario 矩阵可生成，目标场景尚无 Catalog 测试定义绑定；本差量使用上述定向浏览器执行作为证据。

## 队列状态和整卡拖拽

| 场景 | 浏览器证据 |
| --- | --- |
| 从 Board 卡片拖入托管；拖拽不影响卡片原有交互 | `OrchestrationAdoption` 使用 Chromium 指针从实际 Running 卡片的标题拖到托管模式卡片，在默认暂停且尚未授予委托时校验精确 Change 身份和 revision、点击导航仍可用、拖动本身不触发导航、Draft 和 Done 不可拖。 |
| Running 与 Ready 的角标跟随托管任务归属 | 同一测试读取项目托管摘要，覆盖未入队、托付在途、已入队（工作组和阻塞组）、暂停、接管及结算，确认看板与侧栏只发起一次初始摘要读取。 |
| 禁止状态不可放入 | 同一测试从已有活动任务的 Ready 卡片发起拖拽，确认放置区显示原因，放下不执行命令。既有禁止状态测试验证中点文案、容量、背压及重复托付。 |
| 键盘使用非拖拽入口 | 管理弹窗测试校验首次打开零候选读取、键盘展开、收起后再次展开重新读取，并在默认暂停且没有委托时提交，校验精确身份、结果回读和焦点恢复。 |
| 统一角标形态与标题避让；Done 验收来源及查看记录 | `OrchestrationControls` 验证双语角标布局、Done 的有界标记读取、提交事件更新和验收记录入口。 |

调整托管准入前，四个相关 Chromium 测试文件执行 37 条，36 条通过，唯一失败是既有标点断言。保留界面中点并更新断言后，四个文件 37 条全部通过。浏览器测试使用模拟 Host IPC。

TypeScript 检查通过（12 个项目）。本差量和受影响 Current Spec 均通过 OpenSpec strict。Current Scenario coverage 矩阵可生成，目标场景暂无 Catalog 绑定。上表记录直接运行的浏览器场景，未执行原生桌面验收。

「暂停时人工托付独立于自动执行」由 Core 的 `manual_adoption_while_paused_does_not_grant_or_start_automatic_execution` 验证。Ready 任务可在默认暂停且无委托的项目入队并持久读回，自动验收准备在明确 play 前不受理，play 后同一任务可进入既有准入。定向 Core 托管测试 34 条全部通过。首次编译因磁盘空间不足未执行测试，关闭调试信息及增量缓存后编译并执行成功。Rust 格式检查通过；编译保留范围查询测试已有的未使用变量警告。
