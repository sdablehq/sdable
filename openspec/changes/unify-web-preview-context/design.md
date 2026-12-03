# 设计与统一问题清单

## 问题归集与责任边界

| 组 | 现象/触发 | 已确认来源 | 根因与修复 owner |
| --- | --- | --- | --- |
| 页面分裂 | Human 改页面后 Capture/Agent 看到另一现场 | ExecutionPreview iframe；preview-capture 新建 context 并 goto；preview-browser MCP 独立会话 | Web Browser worker 统一 context/current Page 和采集源 |
| 现场重建 | Agent 控制释放后 Human 页面重新加载 | useSelectedAttemptRuntime 的 frameRevision 更新 | UI 仅订阅展示，Preview owner 持有浏览器 |
| 交接与旧请求 | Human 接管需等待实际占用 Turn 与在途操作 | PreviewController、PreviewTurnGuard、实例操作互斥 | Host 复用租约与 Turn 停止，不新增暂停生命周期 |
| 瞬态输入交接 | 按下后失权使抬起事件被拒绝；旧排队输入或结果跨过重连 | Host 租约拒绝正确，浏览器按住状态与前端输入代次仍须收尾 | worker 单一瞬态释放，UI 单一输入代次；不保留未知输入重放 |
| 当前 Page 映射 | contextGetter 只注入上下文，不能单独证明 MCP 当前tab与显示Page一致 | Playwright MCP 公共API及本地锁定依赖 | 技术验证必须证明同URL多标签页与弹窗身份；正常关闭选邻页只失效旧frame/target，MCP身份短延迟与实际故障分开；不依赖URL猜测/私有MCP字段 |

服务就绪探测、容器网络及其他历史问题不进入本次修复清单。

## 最小执行模型

- 一个 Web Preview 运行拥有一个 Browser worker、一个 BrowserContext、一个权威当前 Page；identity 绑定既有 Attempt Service 和运行基础。
- worker 创建浏览器与隔离 context。MCP 使用公开 createConnection(config, contextGetter) 接入；注入模式 isolated:false 表示 MCP 不另建 context，隔离仍由 owner 创建的 context 保证。
- Human 画面通过公开 page.screencast.start({ onFrame }) 获取，正式 Capture 从当前 Page 新鲜截图。画面订阅与命令响应分流、缓冲有界；在不改变业务身份的 Web Preview 模块内实现协议。
- Human 输入、导航、刷新、当前页和视口变更在 Host 检查输入权与目标，并进入已有实例操作互斥。Agent 公共工具名和参数保留，不恢复被删除的 Agent 自有坐标工具。
- 浏览器生命周期跟随 Preview；Turn guard 只释放控制权。MCP 会话跟随 worker 而非每个 Agent Turn，Human 接管及后续 Agent 连接必须取得新观察。
- 与 Host 资源归属整合时，worker 复用既有 ResourceScope 和 protocol helper 登记；同 Page 显示状态不另建资源 owner。停止必须确认已登记的 browser/native/service 及持久 helper 已结算；正常退出由运行器级联关闭内部资源。Web 容器运行器及其专属材料随 Web Bundle 交付，App 仅保留通用进程与私有目录管理；异常退出后的未登记后代边界遵循 guard-preview-bundle-uninstall。
- 精确占用 Turn 从 Host 控制归属派生，不能使用当前选中聊天的 Turn 作为替代。请求停止后先拒绝新操作，在途调用收尾后交还输入权；失败保留原错误与 handling_failed。
- worker NDJSON 由 envelope protocolVersion=1 明确标识共享页面协议；已安装的旧无版本 worker 必须拒绝并提示更新 Web Bundle，不读取旧 capture 入口或降级。新 owner 与共享协议加入 Web Bundle 构建指纹及发布影响归属。
- Preview start/stop 保持精确 Attempt 作用范围；独立 stop 的准入、旧控制失效与回收由 `complete-attempt-runtime-lifecycle` 协调。普通 stop 不请求、等待或取消 Agent，也不以活动 Turn / 静态 lease 拒绝；真实在途 operation 仍有界互斥，start 门禁保持。Human 显式接管取消精确 Turn 的语义不变。服务错误、浏览器错误和工具错误分别由 owner 产生并投影到同一 Preview；不维护第二运行状态库。

## 成熟方案比较与技术验证门禁

选择现有 Chromium/MCP +公开 Screencast，保留 App 内预览与可由Host强制控制的Human输入路径。独立 Chromium 窗口会改变内嵌体验且需要处理浏览器窗口的Human输入互斥；独立原生WebView需要新Agent驱动并无法直接复用同一Chromium现场。

公开接口来源：
- https://github.com/microsoft/playwright-mcp/blob/v0.0.80/index.d.ts
- https://playwright.dev/docs/api/class-screencast#screencast-start

当前接口可用性已核对，不等于产品交互已验证。必须先证明当前 Page 映射（包括两个相同URL页面）、MCP断开与owner生命周期、中文组合输入、剪贴板/选择、拖动/滚动、缩放坐标和画面断线恢复。验证不能通过时，保留结果并更新方案，不把不完整输入能力宣称为完成。

## 文件所有权与批次

主 Agent 拥有 delta、共享协议决策、Rust Host/Controller/session/Capture接线与集成；browser 子Agent在契约确定后拥有 Node browser worker及其邻近实现测试；human_view 子Agent拥有前端实时呈现/输入组件及其邻近测试；spec_review 子Agent只读审查规范和coverage。共享文件由主Agent单独编辑，跨边界修改先协调。

1. delta与问题归集先行；技术验证不接入正式产品入口。
2. 共同协议与owner确定后，再并行实施互不冲突的worker/前端路径；Host由主Agent接线。
3. 正式替换先删除旧产品入口，再接入新入口；离线fixture工具仅保留测试职责。
4. scoped与Catalog验证、真实Host/Agent验收、审查diff与commit；证据不足不推广Current。
