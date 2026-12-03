# 测试工作台与并行执行框架

## Why
现有 Catalog 只可编辑命令源码，Run 缺少原子用例结果，顶层串行执行与内部 worker 没有共同资源预算。测试执行设施散落使统一结果与正式产物边界难以验证；单元测试靠近源码不构成这一问题。

## What Changes
- quality/ 内仓库版本化定义、补充测试合约、统一 Runner 与本地图形编辑工作台。
- 原子结果、冻结材料、乐观并发保存、统一资源预算、取消/超时/清理、串并行实测。
- 单元测试就近维护，集成与端到端套件保留 quality/；取消普通单测入口的逐文件白名单。
- 源码边界在昂贵构建前检查，正式产物继续在构建后验证；产品资源仍由产品拥有。

## Impact
- Affected specs: release-verification.
- 继续 manual-governed；本地开发工具不代表 SDable 已自托管、Human 确认或 Accept。
- fast/full 不增加或放宽。Allure 仍是只读投影。

## 后续拟议差量

`scenario-centered-test-workbench` 对本 Change 中 Catalog JSON 编辑、全局 Scenario 摘要门禁、固定 fast/full Gate 与强度含义提出替换。后续差量以全量 Scenario 目录、Catalog v2 单文件 CAS、可编辑测试集、独立运行选项和显式 Agent 维护动作承载这些行为；旧整份 JSON 编辑入口与 v1 配置不保留兼容路径。本段标明 Proposed 之间的先后关系，不把后续施工或验证记成 Current 推广、Ready 或 Human Accept；本 Change 的历史验证记录仍保留原始范围。
