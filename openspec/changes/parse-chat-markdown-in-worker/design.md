## 问题归集与责任边界

| 现象 / 条件 | 证据与原因 | owner / 修法 |
| --- | --- | --- |
| 冷正文和长尾准备慢 | 原版解析器被 markdownGenerateAst 改写，MarkdownBudgetTask 每 2048 操作让出；同语义 AST 的同步测量高出约 97–170 倍 | Markdown 解析层恢复原版并移入 Worker |
| 持续追加重做 | useArtifact effect 随 identity 清理，取消未完成任务 | 展示 artifact owner 保留在途、覆盖最新待处理快照 |
| 每次追加先遍历完整来源 | 缓存 fingerprintMarkdown 双哈希与 exact compare generator | 复用身份，按 kind/variant/长度索引有界目录，原生精确比较 |

不把前端等待时间推断为原生 Turn 的状态；此前日志中的结束时间差没有证明全部来自渲染。

## 成熟方案比较

Zed 的 markdown.rs 在后台 executor 解析；已有任务时仅设置 should_reparse，发布后处理最新内容。它仍全量解析快照；本实现保留 Sdable 的已完成块复用，不照搬全量重做。Zed 的 acp_thread.rs 另有 16 ms 文本 tick / 200 ms 平滑目标，结束时 flush；Sdable 已有 rAF 合并，不新增逐字播放。

- https://github.com/zed-industries/zed/blob/main/crates/markdown/src/markdown.rs
- https://github.com/zed-industries/zed/blob/main/crates/acp_thread/src/acp_thread.rs
- https://vite.dev/guide/features#web-workers

Vite 原生 Worker 构建支持用于产品及浏览器测试。esbuild 页面 fixture 只适配标准 Worker import 的打包，不拥有另一套解析器。上游 decode-named-character-reference 的 browser 导出依赖 DOM，其 worker 导出使用实体表；Vite 开发 Worker 共用 client resolver，显式启用 worker 导出条件，产品构建与测试一致，未改写上游源码。

## 最小执行模型

分块扫描和块身份仍归正文展示 owner；成熟语法解析、HTML/URL 安全处理与渲染元数据准备进入单个共享 Worker。只有可见块请求解析，客户端仅在 Worker 空闲时投递下一请求。每个 artifact owner 保留一个当前任务和一个最新请求，避免 Worker 内消息积压；追加完成后发布可读快照，再解析最新正文。替换/截短使旧结果失效；卸载和 scope 变化取消所属任务，不允许迟到回写缓存或 UI。

AST 元数据使用可 structured-clone 的字段，不能使用 Worker 内 WeakMap 供主线程读取。失败在解析边界形成既有结构化错误，UI 保留已有可读内容；新输入或重新进入可重新准备。缓存保持既有容量、pin 和 history retention owner。

## 独立 CR 收敛

替换时按长度桶从头查找重复块会产生 O(N²) 主线程工作；改为精确 source→occurrence cursor，每个旧/新块仅访问一次，保留重复内容的独立身份。相同热路径中尾部追加不再复制未变化的完整块来源数组，仅在提交新块时产生新不可变快照。

## 有限施工批次

1. 本 delta 与原版 parser/Worker 边界，删除旧执行路径及构建入口。
2. artifact 调度、缓存与分块接线；保持 DOM/窗口 owner。
3. Scenario 最小验证、构建、独立 CR、修正与 scoped commit。

本聊天拥有 Markdown presentation、AssistantMarkdown 相关测试与 chatRenderCache、必要构建配置和本 Change；Steering 上下文拥有 Host/Core/bridge/Composer 队列行为。共享仓库只暂存本次文件。

## 基线证据与限制

同机器、同锁定上游依赖、AST deepEqual，预热后 3 次中位数；generator 同步 drain，不含 MessageChannel 或 DOM。

| 输入 | 原版 ms | 改写版 ms | 比率 | 批次数 |
| --- | ---: | ---: | ---: | ---: |
| plain 1020 chars | 1.20 | 116.27 | 97.2 | 87 |
| plain 10200 chars | 5.00 | 846.97 | 169.5 | 824 |
| rich 10780 chars | 30.04 | 3181.49 | 105.9 | 6392 |

这些不是原生 App 帧率或 Zed 性能对比。真实 Agent 路径、原生 UI 验证与自动化结果分别记录，不以合成 fixture 冒充。
