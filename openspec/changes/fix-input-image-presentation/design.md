# 原因归集与统一修复

| 现象与触发 | 证据与原因 | owner / 影响路径 | 修复与验证 |
| --- | --- | --- | --- |
| 添加图片后仅扩展名与文件名 | 锁定版本 AttachmentThumb 只返回 div 文本；SimpleImageAttachmentAdapter 在 send 前保留 File | Composer 附件展示 / 添加、删除、未接纳恢复、队列编辑 | 复用 runtime File/content，object URL 与组件生命周期一致；浏览器检查像素解码、发送和释放 |
| 已发送图片未出现在 user input | AgentInputDisplay::to_session_event 只接正文；typed ACP image 被 replay_content_text 拼入 Markdown，而用户消息使用普通文本 renderer | Host 输入展示 / 普通派发、steering、回放；Renderer 转换缓存 | 同一 SessionEvent 投影 images；保留真实来源与稳定消息身份；真实生产者和消费者测试 |
| Codex 图片在历史刷新后丢失类型 | 真实 Agent smoke 收到正确颜色回答；session/load 将完整 data URI 返回为 `[@image]` 文本；上游 userInputToContentBlocks 与 response-item 用户图片分支均执行该转换 | Codex Provider 回放映射 | 复用 ACP ImageContent；原生 image 字段与完整内嵌图片标记共用同一转换，真实重启回放验证 |
| App 持续报错 | 现有 Host 日志出现 90801 嵌套运行时 panic、90508 closed storage，未建立与图片的因果关联；按应用名称定位到的旧副本停在 90513，未确认它是用户报错所用构建，不作为当前版本证据 | 既有 Host 执行与应用数据边界 | 保留记录，等待原始图片报错匹配；不把显示修复宣称为已消除这些错误 |

## 成熟方案与复用

assistant-ui 的标准附件 adapter 保有 File 与发送后的 image content；扩展名 Thumb 不是图片组件。预览按浏览器 object URL 生命周期释放，发送消息用 SDK image content / MessagePrimitive.Parts。参考官方 [Attachment primitives](https://www.assistant-ui.com/docs/primitives/attachment) 与 [External store runtime](https://www.assistant-ui.com/docs/runtimes/custom/external-store)。以项目锁定的 0.15.4 源码为具体接线依据，不升级依赖。

Host 沿现有 AgentInputDisplay 与 ACP typed content 做投影；不能从普通文本中的 Markdown、文件名或 image_count 猜测图片。图片 URI 只用于展示；缺失或无法读取时显示局部不可用，不自动打开本地任意文件，不从另一个 Session 或历史队列补图。Provider 仅返回文本链接时继续保留原文，不声明获得了原图。

实现顺序：delta → 最小浏览器反例 → 输入事件投影及调用方 → 共享图片展示与缓存 → 单元/浏览器/类型/OpenSpec/coverage 验证。文件所有权仅为本次新增及直接修改文件；无子 Agent 并行施工。

真实 Codex 回放补充：Codex Provider 只识别原生 image 字段，以及正文中完整且携带可解码内嵌图片数据的 `[@image](data:...)` 标记；其他普通 text、外部地址和本地路径保持原文。普通 Markdown 的解析仍不承担 Codex 标记识别。该范围由 `change-b8b6fbfd1d4e` 收敛，避免两处提议差量互相矛盾。
