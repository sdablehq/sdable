# 验证记录

本次为 Proposed delta 的工程验证，不代表 Current 推广、Human Definition 确认或 Accept。用户明确要求不进行完整测试；后续仅保留专项验证。

## 根因与边界

- 自动推进原先仅识别 WorkRound blocker；未确认 Definition proposal 被 active delta 明确排除在等待条件外。现在在 AuthorityRepository 派生统一等待读取，Coordinator、轮次摘要与事务准入消费同一规则。Definition、Session interaction、WorkRound blocker 的命令与持久权威保持原属，不新增数据版本、等待表或同步状态机。
- 运行页原先单独读取当前 Definition revision，决定清除当前提案后卡片消失。现在统一列表只提供来源引用，原 Session interaction 提供精确提案和决定历史；原 blocker 卡片与命令复用。旧 WorkRoundBlockerPanel 独立读列表及旧修订正式提案 Dialog 分支被移除，原排队准备和其他内联编辑入口仍承担各自职责。
- 聊天正文气泡在收起长正文时，正文仍参与固有宽度计算。修复前真实浏览器四个几何用例有三个失败，多余宽度为 132/160/188 px；共享 disclosure 收起时施加 inline-size containment 后四个均通过。覆盖自动推进、手动命令、恢复消息与长标题，并核对展开、重新收起和普通短消息。

## 已执行

- `node .runtime/openspec/package/bin/openspec.js validate <change> --strict`：本 Change、`compact-definition-revision-review`、`workround-blocker-coordinator-73cbc5969214` 均通过。
- `node quality/run-test-plan.ts coverage`：正常完成。新 delta 的独立映射检查为 5/5 Scenario，引用测试文件均存在；映射本身不证明执行通过。
- `node quality/typecheck.ts`：12 projects、1522 sources 通过。
- 定向浏览器：气泡 4 个用例通过；统一 blocker 3 个用例通过；修订运行页、轮次文案和真实 Turn 时间的组合为 31 个用例通过。
- `node quality/run-test-plan.ts change-detail-presentation --no-report`：定义实际执行通过，52 个用例通过。证据 Run `2026-11-15T11-35-36-600Z-72a0339d`。Run 总体为 failed，因为 Catalog 报 Current Scenario 与已有 coverage 基线不一致；本次没有修改 Current 或这些 coverage 文件，也没有刷新基线来制造通过。

## 未完成的完整验证与既有问题

- 完整 Core 的前序尝试分别停在新增类型 Clone 编译错误（已修正，未执行用例）、测试准备期间源码集变动（未执行用例）；并发 Core/build Run 在调度准入超时，均为 0/1 checks，不能计作测试执行证据。
- 串行 Core Run `2026-11-15T11-39-02-937Z-6d227e7b` 停在缺少 `SDABLE_TEST_RESOURCE_HOST`，尚未执行完整套件。用户随后要求不进行完整测试，不再补齐或重跑这一套件。
- 前端 build Run `2026-11-15T11-40-33-716Z-ff766ba4` 按用户要求停止；停止请求后进程 exit 1，输出 `Bundle writer lease lost during an operation`，没有完整构建通过的结论。
- Catalog 的既有过期场景映射不在本次修复范围。编译中既有 unused/private-interface 警告未修复。
- 原生专项使用隔离临时项目及受控 ACP worker；它不是完整桌面 UI 验收，也不是认证真实 Agent 验证。真实 Agent 路径未验证。

## 专项 Core 与原生执行

- `cargo test --manifest-path crates/sdable-core/Cargo.toml --lib human_decisions`：实际执行 2 passed、1315 filtered out。新增投影测试在 accept/decline 两个分支覆盖同时待决策、决定写入失败回滚、重开保留历史与人工暂停。
- `cargo test --manifest-path crates/sdable-core/Cargo.toml --lib pending_definition_rejects_automatic_turn_at_commit_without_spending_resume`：实际执行 1 passed、1316 filtered out，证明提案在预读后提交时最终事务拒绝自动 Turn，不消费 resume 次数。
- 设置 `SDABLE_TEST_RESOURCES=apps/desktop/.runtime` 的绝对路径及可用 Node 后，执行 `node tooling/build/src/application-build-context.ts --env test run cargo test -p sdable-desktop --features definition-command-test-support --test definition-command-probe --offline -- --work-round-definition-revisions`：编译成功，实际运行 exit 0；观察输出 `realHostCommands=true`、`nativeWindowsCreated=0`、`status=passed`。两次采纳在原 worker 活跃期间保存；第三次待确认 proposal 在 worker 释放后仍保持原轮和未消耗进展指纹；decline 后应用前两次确认的最终材料并启动下一 worker。输出 `pendingRevisionHeldReleasedWorker=true`、`declineResumed=true`。

- `node tooling/build/src/application-build-context.ts --env test run cargo test -p sdable-desktop --no-default-features --lib pending_definition_waits_without_overwriting_workround_playback`：实际执行 1 passed、2445 filtered out。证明有效提案等待、过期决定拒绝、采纳后可重新推进，以及人工暂停保持原值。
- 提交前 `git diff --cached --check` 通过；原独立 WorkRoundBlockerPanel 的产品引用为零。Catalog 内容寻址分片的语义对比仅 `change-detail-presentation` 一个 definition 变化，未改写已有 Scenario 基线。所有本次行为源文件低于 900 行；两个语言文件仅更新既有声明式文案。
