# 采用 Vitest 原生执行能力

> 后续范围调整：`unify-native-test-suites` 按用户要求接管统一准备与剩余 JS/TS 套件；本文保留的 Playwright 独立执行边界由该 Change 取代。本文中的已执行历史证据不改写。

## Why

已固定的 Vitest 5.0.4 只有空发现配置。当前 Node CLI 解析、按文件拆分调度、临时 React bundle、Node reporter 与维护 Agent 生成协议共同拥有测试执行知识，单改 import 无法替换它们。目标是让 Vitest 原生拥有 JS/TS 测试发现、筛选、加载、fixture、mock、内部并发和真实结果，删除被替换的旧入口。

## What Changes

- 以原生 Projects、filters、test.extend、provide/inject 与 reporter 接入同一根配置；不增加 VitestRunner、Pool、文件 registry 或第二资源依赖图。
- SDable 外层只保留跨执行器预算、冻结材料、整轮取消、Scenario 关联与持久 Run 证据，以及执行器被强制结束后的所属资源回收。
- 包与资源 owner 声明依赖、配置语义、构建产物与真实资源操作；测试生命周期交给 Vitest fixture。历史 producer/来源字节保持固定，仅操作隔离副本。
- 维护 Agent 的源码生成与 Catalog 绑定同步替换；Playwright 与 Rust 执行器不替换。

## Capabilities

### New Capabilities
无。本 Change 是工程执行器替换，`skip_specs: true`，现有 Scenario 约束保持。

### Modified Capabilities
无已确认产品差量。复用 Current release-verification 与 active scenario-centered-test-workbench 的执行配置约束，见 coverage.md。若后续证明 repeats 或结果协议必须改变可观察执行语义，先在本 Change 增加精确 delta，再实施；不得修改 Current 或 foundation Change 来追认代码。

## Impact

第 1 批只新增本 Change 文档。实施批次见 tasks.md，逐文件快照见 inventory.md。文档是交接材料，不供运行时消费、不作为测试白名单。独立 worktree、fresh 施工上下文、主 Agent 验收与每批独立 CR 属外部工程流程；不代表 SDable 自托管、Ready、Human Accept、合并或发布。

## 第 3.3b 批施工范围

构建、staging、历史材料 consumer 的 23 个旧 Node 文件原位置迁入 Vitest；真实构建继续由 tooling/build、desktop 与 Preview owner 执行。补充收敛包脚本的官方 CLI 启动入口，避免 pnpm shim 注入全局 NODE_PATH 破坏隔离包缺失验证。保持 skip_specs、历史 producer 字节及现有产品断言，不推广 Current。工程冻结等待主 Agent 验收与 fresh CR。
