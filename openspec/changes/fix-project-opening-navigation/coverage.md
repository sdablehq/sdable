# Coverage

The prior fixture gated route restoration on Board. Focused browser IPC tests now verify independent Board and Rail completion in either order, one Rail request, an isolated Board failure and retry, and late results from another opening. Host preparation and optional setup retain their own gate. Direct navigation to each saved non-Board route and native application behavior are not covered by this result.

模型目录不参与 Project 打开对应 project-opening.spec.ts 的旧版项目准备场景。Host 准备中没有发现启动请求，工作区可见后请求才发出，即使挂起仍可读取 Board 和 Session Rail。按 Agent 诊断与恢复对应 surface-agent-initialization 的浏览器用例。

「Project 准备完成通知丢失时继续打开」对应 `project-opening.spec.ts` 的 `missed Host completion notification reconciles by snapshot`。修改前在完全省略完成通知时等待 Board 超时。修改后先观测等待中的 Host 快照读，再将同一准备请求设为 Active 而不发事件。原用例验证 Board 可见、打开对话框关闭、`prepare_project` 恰好一次、`retry_project_preparation` 零次。浏览器使用模拟 Host IPC。

「从 Projects 打开期间保留选择页」对应 `quality/cases/application/project-opening.page.vitest.test.ts`。旧版本项目等候 Host 时检查可见的品牌与项目条目、背景交互隔离以及成功后切换；准备失败场景检查底层选择页和返回后打开另一项目。
