# 本地 init 集成验证 — 2026-09-09

## 边界与来源

本次是外部手工治理的本地 Git 集成，不是 SDable Human Accept、远端推送或发布。Current Spec 未推广，active deltas 保留其未完成任务。没有操作实际 Host 或 Board Preview。

- 初始 init：f6ec5f66dfda6a2c69911754163fb368d1cbb197。
- 共同基线：d51326a6fe784e566757c5db306e77dff16318ef（init 的后代）。
- 执行工作区：b7e10f3b51dafe18e5b055e1786167f0fba0d3b8，已包含 managed loop f8205f1f08e2ae59caa7ea5a7926a0fdd06d37c7 和 da0bf359。
- 启动修复：1cf18e9149ec840cc0b86b968f6296a9b2a4910f。
- 在独立 codex/local-init-integration 分支，以 readability 为第一父系，标准 merge 启动修复，验证后将本地 init 快进至集成提交。没有 cherry-pick、reset、历史重写或批量合并旧分支。
- 缓存 origin/init：8cfd5e5a8a01d035178ad33e389ca621471fb907。初始本地/远端独有提交为 928/668；未 fetch，不把缓存当作当前服务器事实。

## 冲突语义

九处文本冲突按责任边界处理。图片资源保留 loop 的 retain、显式可恢复账本升级及普通引用读取；复用启动修复的严格引用解析、按 EvidenceKind 计算摘要和损坏资源错误。不保留内嵌图片兼容读取或重复 image_resources 方法。Human 弹窗、Agent 上下文、独立复核共用资源读取，loop 的上下文缓存、输入/决定和综合复核保持不变。

初始化采用启动修复的 app_initialization 边界，资源升级位于 Action/Evidence 账本加载之前。失败不发布 RegistryState、不启动业务后台任务；IPC 仅允许诊断，退出不访问不存在的业务状态。保存意见、构建产物和决策历史命令均保留。

ProjectEntry 和模型保持 readability 结构，唯一 EvidenceOriginalDialog 按选择读取。saved-input 原文机械迁回既有语言目录。旧静态断言按新初始化职责调整；Capture fixture 使用真实内容寻址资源。旧整页 fixture 补充决策历史及原件命令，并经新“验收”入口测试，未削减原来的意见保存、失败提示及图片断言。

recover-startup-evidence-loading 的 proposal/delta/coverage 已对齐集成后的显式升级语义，未推广为 Current。

## 已验证

- OpenSpec 全部严格校验：60 passed / 0 failed；Current coverage 151 Scenarios / 38 test definitions，目录校验通过。
- Core：349 passed / 1 ignored；统一解析最终修改后资源七项回归通过。
- Host library：232 passed / 17 ignored，包含新增显式升级失败、保留账本、修复与重开组合测试。
- 全部合约：345 passed / 1 skipped；最终相关静态合约另跑 50 passed。
- TypeScript app/node 严格检查，app noUnusedLocals/noUnusedParameters；runtime bundle、Vite production build、原生 debug executable build 通过。
- 浏览器：原件 2 项、执行工作区 7 项、整页状态与证据阅读 6 项，全部通过；使用隔离 Chromium fixture，未操作真实 Board。
- Native command parity：158 commands；源文件规模、样式、语言目录和 diff whitespace 校验通过。

## 限制

未运行需要凭据或专用 live 环境的 17 项 Host 测试，以及 Core/合约各一项跳过测试；未跑完整发布门禁、签名安装包或组合版本 native UI/真实 Agent 重放。前序真实运行证据见 recover-startup-evidence-loading/coverage.md、redesign-execution-workspace/verification.md 和 complete-managed-change-loop/tasks.md，不能替代本次组合 native 证明。

初次 sandbox 禁止临时 socket/进程检查；相应 fixture 在授权环境重跑通过。共享依赖仅作读取；构建缓存和 runtime staging 在当前工作区，未改变其他工作区依赖或实际应用数据。

## Board 排除

以下全部 Board 专属提交经完整祖先检查排除：

- 40b24ce65c180502848c00bf04e4e39f45e6012e
- afe4ba3043e60ac5146945603e63e73e4dd8cc59
- 058188ffd010172cbd0a877022aa8e85e66e8cad
- 1d37dce4e9b65bd4883236fb6ede168b965ef9e0
- 99bc58a8274c056a47a8dfcf3262703c4a85d7db

共享历史内已有的 Board 试验文档、构造阅读样本和通用 Preview 支持仍按来源保留，不代表合入 Board 全屏实现，也不宣称该受管 Change 达到 Ready。
