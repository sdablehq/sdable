# 如何验收 Sdable

日常运行 `pnpm test:fast`。它在当前工作区直接检查架构、类型和发布结构。首次准备、迁移、前端与安装包命令见[工程检查](../quality/README.md)。

从[用户和开发者的 Golden Journeys](plans/golden-journeys.md)选择本次要判断的结果，在真实桌面应用中完成。把版本、实际走过的路径、结果和未验证范围放进 PR 或发布记录。发布使用独立候选版本及其产物，工程检查通过不自动证明旅程通过。

[双语验收指南](public/testing-workbench.md)介绍验证范围。旧运行和报告保留原始记录，不再从当前工作区重建。
