# 渲染优化验证记录

## 已执行

最后验证日期：2026-11-17。定向测试共69项通过（34单元、34浏览器、1构建运行smoke）；原始执行日志保存在 `.test-results/rendering-optimization/`。

- OpenSpec：`node .runtime/openspec/package/bin/openspec.js validate parse-chat-markdown-in-worker --strict` 通过。
- Scenario coverage：`node quality/run-test-plan.ts coverage` 成功生成；本差量逐场景映射见 coverage.md，Current 的 Catalog coverage 不等于本差量已推广。
- 定向单元：`node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project apps/desktop`，选中 markdownParser、markdownBlocks、markdownBlockRows、markdownLatest、markdownWorkerClient、chatRenderCache 六个邻近文件，34 tests passed。
- 定向浏览器：同一入口 `--project apps/desktop-browser`，选中 AssistantMarkdown、AssistantMarkdownWindow、ReasoningSteering、markdownWorker 四个文件，34 tests passed。包含真实 Worker、主线程 heartbeat、语义/安全/序号/表格元数据、持续追加、替换、窗口、缓存与错误恢复。
- 构建运行 smoke：`--project quality-ui quality/cases/preview/markdown-worker-build.vitest.test.ts`，1 test passed；Vite 生产 bundle 与 esbuild 单脚本 fixture 均在真实 Chromium 启动 Worker，得到相同 AST。
- 质量类型：`node node_modules/typescript/bin/tsc -b quality/tsconfig.json --pretty false` 通过；不是仅完成测试发现。
- Catalog 前端生产构建先于独立检出 `2026-11-17T03-58-26-984Z-d307a2bd` 通过 1/1；全部 CR 修正后的最终源码于 `2026-11-17T04-05-22-479Z-c8a91ac6` 再次通过 1/1。两次完整隔离材料、stdout/stderr、events 与 summary 已保存在原工作区 `.test-results/runs/` 对应 runId 下，未混入正式构建产物。

## 独立 CR

用户授权的独立审查上下文 rendering_cr 发现两组问题，均在原 owner 修复后复核通过：

1. 同长度重复段落替换的二次匹配：使用 exact-source→occurrence cursor；12,000 段由约 885 ms 降到 1.96 ms，保留 11,999 个原块身份且无重复 key。尾部追加同时复用未变化的 completed source 数组。
2. 缓存命中与 scanner/React state 的旧基线：以最新已接受/实际可读 snapshot 对账，取消旧 state 的显示优先权。same-scope remount→append、A→B→cached A→append 两个场景由审查者独立执行，2 passed，其余7个因筛选未执行。

审查最终结论：无剩余已确认阻塞项。独立审查不替代构建或 Human Accept。

## 性能观察

同一基线输入，预热后5次中位数，新路径包含安全处理及可克隆元数据：1020 chars 1.35 ms；10200 chars 4.59 ms；10780 chars rich 31.38 ms。旧改写解析器分别116.27/846.97/3181.49 ms（旧基线3次中位数）。这些是隔离 CPU 测量，不含 Worker 消息传输、DOM/绘制，不是原生 App 帧率，也不是 Zed 的运行时对比。

## 真实 Agent 流回放

读取 Steering 独立上下文于本次运行产生的隔离 Codex ACP 2.6.0 报告，提取75个真实 agent_message_chunk，共287字符；保持原片段顺序，经生产 LatestMarkdown 与 Worker 在 Chromium 回放，69次解析/发布，最终 AST 与冷读正文解析完全一致。来源 SHA256 为 `e977d5dd30e2b4c17af7db97b64684a2f9830371cb12c10cecca16e638526a32`。本地详细证据位于 `.test-results/rendering-optimization/agent-replay.json`。这是已录真实 Agent 流回放，不冒充打包桌面 App 的在线验证；长正文压力由合成场景独立证明。

## 保留的失败与边界

- 初次 Worker 浏览器验证失败：上游实体解码库选到依赖 document 的 browser 导出。通过标准 worker condition 选择上游无DOM导出修复；未写自制解码器。
- 替换初测暴露 scanner reset 原地更新 state，使用扫描前 blockOwner 判断追加后已修复；缓存恢复的 CR 回归也先失败后修复。未跳过断言或增加等待掩盖。
- 首次 Catalog 构建 `2026-11-17T03-46-13-866Z-86a8747c` 因共享工作区并发修改 sessionQueue 测试文件，冻结校验中止，0/1，未执行构建。独立稳定材料验证保留上述失败记录。
- Steering 的 Host/Core/bridge 由独立上下文施工和审查。这里没有改动流状态、输入队列、Turn 完成或重试语义。
- 本次不宣称 macOS 打包 App/WebView 已在线回归；浏览器与真实 Agent 流回放分别记录。Current 推广、Human Accept、合并和发布仍为外部边界。
