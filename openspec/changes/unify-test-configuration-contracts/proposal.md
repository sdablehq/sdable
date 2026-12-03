# 统一测试配置与数据来源契约

## Why

具体源码形状断言将重构写法变成产品行为的第二权威；分散的 cwd/路径和字符串 TSX 入口又绕过模块解析与编译检查。现有 fake-Cua fixture 的生产者写 process.json、消费者读 observation.json，证明数据来源和消费者未共享同一契约。用户明确要求先全量删除源码匹配测试，再统一剩余测试配置与数据来源，并将 Rust include! 与 UUID 问题独立修复、验证和提交。

## What Changes

- 全仓库删除匹配具体产品或测试实现源码字节、函数名、调用文本、顺序和私有结构的用例；混合文件仅删除此类断言及无用装配，不用 AST 改写保留同一种约束。
- 清理无效 Catalog 执行入口及不再有证据支持的关联，保留产品 Scenario 和历史 Run 原始事实；不以刷新 scenarioBasis 或降低断言制造通过。
- 剩余测试通过既有 workspace/测试框架配置接入源码、依赖和数据来源；将必要的浏览器入口纳入真实模块编译。
- fixture 生产者与消费者共用所属 owner 的类型、来源和读取契约。配置管理接线；运行时数据写入、外部材料缺失和失败恢复仍由现有 owner 负责。
- Rust 编译 fixture 装配与 commandId/UUID 类型不一致单独修复；不扩大到 UI、Core 业务或发布流水线。

## Capabilities

### New Capabilities

无。本 Change 为工程测试治理，`skip_specs: true`，不新增产品能力。

### Modified Capabilities

复用 Current release-verification 的「执行冻结材料并保留真实原子结果」及已有 active complete-test-resource-providers、scenario-centered-test-workbench 的材料 owner、缺失、取消、冻结与可编辑测试集约束。现有产品 Requirement 和 Scenario 不变。若施工证据要求改变可观察执行语义，先添加精确 delta，再实施。

## Impact

实施顺序及验证见 tasks.md；归集见 issues.md；删除与保留清单、覆盖损失及实际运行结果随批次记录。第一批全量审计覆盖 quality、apps、packages、connectors、previews、tooling 和 Rust 邻近测试，不限当前失败项。生产源码检查器、编译/类型/依赖政策、解析器以源码作为业务输入的测试、持久兼容来源及正式产物隔离不因含源码文本而自动删除。

所有工程提交仅在当前隔离工作树收束，不代表 Current 推广、Ready、Human Accept、合并、发布或原生/真实 Agent 验收。
