# 参与贡献

[English](CONTRIBUTING.md) · [安装与升级](docs/public/install.md) · [公开文档](docs/public/index.md)

[最新正式版](https://github.com/sdablehq/sdable/releases/latest)提供面向 Apple Silicon Mac 的签名、公证安装包。开发时请从源码构建，使用独立测试项目。

## 准备变更

先阅读[产品原则](docs/adr/ADR-0003-product-principles.md)和[工程原则](docs/adr/ADR-0002-engineering-principles.md)。遇到熟悉的问题，先比较仓库内已有方案与同类实现，包括失败路径和测试。常规实现选择在约定范围内解决，仍需权衡的产品问题请附证据和建议。新增模块或依赖前检查[依赖边界](docs/dependency-boundaries.md)。

调整交付流程时，查阅[交付与治理原则](docs/refactor/product-principles.md)和相关的[现行规范](openspec/specs/)。Sdable 维护本项目的工程原则。行为变更先在 OpenSpec Change 中描述，再让实现、场景和检查保持一致。

## 构建、测试与提交

在 Apple Silicon Mac 上按 [README](README.zh-CN.md#从源码构建) 准备开发环境。在仓库根目录运行 `pnpm setup`、`pnpm typecheck` 和与改动相关的测试。说明已完成的验证和缺少的环境，尤其是原生界面和需要凭据的路径。详见[测试工作台](docs/public/testing-workbench.md)。

将范围明确的改动提交到独立分支，向 `main` 提交 PR 并与其保持同步。检查覆盖依赖边界、数据库布局与迁移、macOS 升级及重开。发布候选还要核对版本和更新日志。参见[合入检查与本地命令](docs/development.md#合入主分支)。

### 桌面改动

共同 Rust 场景按包名和完整测试名写入[双端用例目录](quality/catalog/desktop-contracts.txt)，并在原生任务中实际执行。两端都要与目录完全一致。依赖系统能力的测试另列，记录不可用行为及恢复条件。

业务规则由两端共享，系统调用放在对应适配器。每个功能或修复都补一份可在两端执行的回归场景。运行 `pnpm check:architecture` 和 `pnpm typecheck`，核对[双端流水线](.github/workflows/desktop-contracts.yml)的原生任务及场景清单。诊断记录提交号、系统、架构、失败步骤、阶段和数字错误码，移除账户、本机路径、令牌和项目内容。未验证的能力在[验收清单](openspec/changes/support-windows-macos/tasks.md)中标注。

## 对外内容

公开文档和贡献指南同步更新中英文版本，并保留双向链接。应用和连接器目录独立发布。请按 Conventional Commits 规范用英文概括用户可感知的变化，候选默认生成英文说明，开启模型后自动生成双语说明。如在 `CHANGELOG.md` 补充简体中文，请放在英文后，确保版本、代码标识和升级警告一致。详见[发布候选与定稿](docs/public/release-framework.md)。

## 代码审查

[源码规模规则](quality/config/source-size-policy.ts)规定行为源码默认上限为 1000 个物理行。编辑到 900 行时，按职责或状态归属拆分，原文件和拆出的文件各自控制在 800 个非空行以内。复查调用方与失败路径。只格式化改动涉及的文件，全仓格式化单独提交。

生产代码避免新增断言、调试断言、类型断言和用于强制假设的 panic。用类型、构造器或存储约束表达不变量，在负责该操作的边界按[错误契约](openspec/specs/diagnostics/occurrences/spec.md)处理可预期的失败。

## 问题与安全反馈

普通可复现问题和功能讨论请提交到 [GitHub Issues](https://github.com/sdablehq/sdable/issues)。请勿公开凭据、个人项目内容、会话记录、私有运行数据或漏洞细节。敏感问题请遵循[安全反馈指南](SECURITY.md)。

PR、测试结果和 Agent 回复均不能代替用户确认或验收。
