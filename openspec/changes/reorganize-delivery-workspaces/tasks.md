# Tasks

## 1. 本轮设计与 Spec

- [x] 1.1 确认三个产品、Tilt 固定资产、按 Agent Connector 的交付清单及内部共享范围。
- [x] 1.2 沿实际构建输入、TS imports、Cargo/Swift targets 归集同根因问题。
- [x] 1.3 完成内部包、目标结构、依赖方向与各类发布流程设计。
- [x] 1.4 将 Tilt/Connector 新行为归入原有 Proposed delta，不创建重复产品权威。
- [x] 1.5 完成 OpenSpec、Scenario coverage、链接与差异审查，并记录设计验证。
- [x] 1.6 用仅包含本轮设计与 Spec 的 commit 收束；保留旧 0.1.1 工作现场。

## 2. 批次 A：共享接口与包

- [x] 2.1 锁定现用 pnpm/TS；以当前实际入口确定包 exports、编译域与非静态资源。
- [x] 2.2 提炼 node-operations 与 preview-contracts，保持原类型、诊断和文件操作语义。
- [x] 2.3 收敛 Service 公共分派与 adapter 接口，先消除共享层到 Tauri 产品的反向依赖。
- [x] 2.4 迁移 Web/Tauri 调用方；验证无依赖循环、真实历史 payload/读取/恢复不变，以及 helper 定位、缺失拒绝与实际租约。

## 3. 批次 B：产品工作区与输入

- [x] 3.1 建立产品根与私有脚本，迁移 pnpm/TS/Cargo/Swift 配置及邻近单测。
- [x] 3.2 将 build-tools 与产品私有输入分开，保留 native targets 和资源真实 owner；为 Tauri 裸 swiftc helper 建立产品内目标声明。
- [x] 3.3 隔离产品 staging/notices，以实际交付闭包生成许可证。
- [ ] 3.4 独立干净构建三个产品，并在工作树外执行；验证并行输出无互相覆盖。

## 4. 批次 C：发布影响替换

- [x] 4.1 以包依赖、原生 metadata 和消费者资源引用投影影响；覆盖删除与 rename 两端。
- [x] 4.2 将候选版本、发布意图与 Release Please 根归入实际产品，保留既有 tag 身份。
- [x] 4.3 同批删除 impact-rules、旧分类器、旧路由断言与可达执行入口；不保留双轨门禁。
- [x] 4.4 验证产品私有、共享、资源和锁文件变化；未知生产 owner 拒绝；移除影响与发布集合等值要求，以 Release Please dry-run 验证仅所选产品变更版本/日志/PR。

## 5. 批次 D/E：对应产品 delta

- [ ] 5.1 按 Connector Change 实施 Codex 独立 npm 制品及可信候选；验证现有 Claude 路径，不预建空 Connector。
- [ ] 5.2 记录真实 Codex/Claude 的连接、工具、权限、Turn 完成及重开；失败与忙碌保持旧安装。
- [x] 5.3 按 Tilt Change 接通可重用资产、显式安装与缺失引导；验证真实 Service 和占用保护。
- [x] 5.4 各自删除对应旧内置入口；npm 公布、远端索引和资产公开按真实发布边界单独执行。

## 6. 批次 F：整体收口

- [x] 6.1 更新 Catalog owner 路径与 coverage；统一执行受影响实现测试、OpenSpec 与工程验证，完整保留失败、skip 及未执行步骤。
- [x] 6.2 记录原生 App/Web/Tauri/真实 Agent 与正式分发的各自证据，不以 fixture 替代；既有未获修复授权的阻塞按原记录报告。
- [ ] 6.3 检查旧映射及被对应 delta 明确替换的入口/协议零残留；保留仍有效的归档契约与历史引用，按所属 Change 分别完成 Current 推广、归档及发布判断。

## 本轮收束说明

上述勾选只对应已实现与已执行的部分。3.4 的逐层产物边界、5.1 的公共 npm 来源、5.2 的完整 Agent 证据以及 6.3 的 Current/发布判断 以 [验证记录](verification.md) 为准；存在失败或未覆盖分支时不提前勾选。Current 已按 [分项推广记录](current-promotion.md) 推进；其余产品差量仍为 Proposed，整项 6.3 不据此勾选。远端发布尚未执行。
