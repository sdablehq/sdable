# init 合入验证记录

日期：2026-10-01。本记录是工程合并证据，不定义新产品行为。

## 收敛范围

纳入原 TypeScript 迁移（f5988d57e）及其必要接线，并纳入已完成的 Preview 旧错误回灌链清理。Preview 复用现有应用级报告入口，保留执行详情和读取失败的操作准入控制。

合并保留 init 的 7ef1480be 与 33a78749a，包括其他上下文的存储、退出和 Error 改动。这里只为其新增源码补齐 TS 类型及路径；未重新设计这些产品能力。Rust 运行时代码与 33a78749a 相同。

本任务试作的 Cua SDK 替换、command-output 新输出协议及对应分发改造未纳入。它们保留在原 codex/typescript-boundaries 隔离工作区。

## 合并接线

- 维护源码、测试和构建入口均经过统一严格类型检查；冻结历史 JS 解码器和两个外部程序 fixture 保留既有身份。
- 新增的存储验收类型触发文件门禁后，将已有无状态观察函数及其契约移至 storage-compatibility-native-observations.ts。主脚本 796 非空行、观察模块 100 非空行；迁出函数体和主流程经过类型擦除等价核对。
- 保留 33a78749a 的 AST 原生命令检查；检查器与相关测试经过类型擦除等价核对。JSON 读取显式采用 UTF-8，避免将 Buffer 伪装为 string。
- 最新 init 测试的三个可空索引复用现有 required 断言收窄；未弱化原断言。

## 实际验证

| 检查 | 结果 |
| --- | --- |
| pnpm build，包含 pnpm typecheck | 通过；4 个项目、680 份维护源码，资源准备和生产前端构建完成 |
| Preview 通知、执行工作区、Preview 生命周期、应用退出四个 Playwright 文件 | 78/78 通过 |
| TS 门禁、暂存转换、打包缓存、Catalog、Preview 契约六个 Node 文件 | 27/27 通过 |
| 合并后进程组关闭、暂存转换、历史生产者 | 7/7 通过 |
| 合并后 module-errors、native-command-signatures、response-i18n | 18/18 通过 |
| src/lib/desktop.test.ts | 4/4 通过 |
| 合并后 Catalog 契约 | 7/7 通过 |
| 原生命令 AST parity | 167 commands、171 typed calls，通过 |
| OpenSpec validate --all --strict | 72/72 通过 |
| Source size、quality source/artifact boundary | 通过 |
| Catalog schema / preflight | 无结构诊断；1548 个 Current Scenario、50 个 Definition、2 个 Test Set；3 个既有待维护执行绑定保留 |

Node 检查部分存在重叠，表中数量不相加为独立测试总数。最终构建和浏览器日志分别保存在本候选的 .test-results/init-consolidation/final-build.log、final-browser.log。

第一次构建因最新 init 测试的三个索引类型诊断失败，修正后重新构建通过；首次失败日志 build.log 保留。

## 验证边界

原迁移的全量验证及既有失败仍见 [原验证记录](verification.md)，本次没有宣称全部历史问题已修复。截图删除后的过期读取通知冲突按用户要求保留，见 [通知 coverage](../global-operation-error-messages/coverage.md)。

开发构建仍报告 1 个缺失许可文本及未暂存的 Swift 依赖材料；本次未执行正式发布或严格许可发布门禁。未重跑安装版原生 App、真实 Provider/Agent 或 Human Accept。Spec 保持既有 Current/Proposed 边界。
