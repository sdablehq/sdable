# 任务

- [x] 确认 raw 边界：仅 compaction.auto_fallback_prompt 建立 hint；排除 token_budget.reminder。
- [x] 协商版本化 ACP 扩展；验证 request、Session/Thread、真实 Turn、item ID。
- [x] 接通 Connector、Provider、Host 易失快照及既有增量 UI；不建立持久 Part。
- [x] 实现去重、旧身份拒绝、普通工具保留、formal Part 同次接管、completion-only 不造开始、终态/断连/替换清除和新 Turn 隔离。
- [x] Codex 文案统一，Claude 文案保持；构建独立受管 Connector，复用安装验证。
- [x] Connector 4 Node tests 与上游 typecheck/build 通过；修正本次构建的嵌套依赖许可收集，17 份包许可包含同名的两个实际版本，运行 bundle SHA 不变。
- [x] Rust context-focused 20 passed/2 ignored；UI history 11 passed/1 skipped；Turn-status 11 passed；Node contract 15 passed。
- [x] Root typecheck 4 projects/702 sources 通过；Current coverage 1,548；两个 active Change strict OpenSpec validation 通过。
- [x] 真实 ACP 新建、缓存续问、session/load 自动压缩及 same-ID cold resume 验证。见 [live ACP evidence](evidence/live-context-preparation.json)。
- [x] 原生 Tauri raw/Host/DOM 与 restart history 内部状态已观测；不等于用户可见验收。
- [x] Catalog frontend-build 3 steps 通过（TypeScript 4 projects/702 sources、产物边界、chunks）。
- [x] 在无遮挡聊天窗口执行真实原生模型 Turn，验证 viewport 内 hint、formal Part 接管、原生 ID/状态和终态清除；保留首轮遮挡限制以及现场附带警告。
- [x] 执行并如实保留 Catalog Host 结果：766 passed、49 skipped、1 failed，后续 Catalog steps 未执行；既有失败仅报告，不追加到本 Change 修复范围。
- [x] 保留 Catalog Core 690 passed、2 skipped；Host 失败为既有范围且改动文件无 diff。

状态仍 Proposed；本轮工程施工与上述验证已完成，完整 Catalog 因既有失败未通过，发布许可清单也保留既有缺项。未推广 Current、未 Accept、未升级已安装 App 或发布。恢复后的原生 UI、真实 Claude/手动压缩/取消/断连矩阵没有在本轮重新录制，不以其他层证据代替。
