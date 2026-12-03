## 1. 合同与闭环
- [x] 1.1 版本化 Catalog/Schema、补充 zone 合约与定义校验
- [x] 1.2 保存冲突、冻结材料与原子结果闭环
## 2. 工作台与调度
- [x] 2.1 本地 React 工作台编辑、筛选、差异、执行、结果和 Allure
- [x] 2.2 统一资源预算、隔离、取消、超时、恢复与分阶段计时；已验证真实 App 取消及 Cua/Node/Preview 清理
## 3. 接入与迁移
- [x] 3.1 机械、原生、真实 Agent、升级恢复统一接入与实际验证；Codex 和原生实测通过，其他 Provider 环境与容器未实现边界见 verification.md
- [x] 3.2 迁移既有测试、清理旧入口、目录和正式产物检查
## 4. 验证与交付
- [x] 4.1 浏览器端到端、真实能力执行和最终同材料串并行对照；52 个原子事实一致
- [x] 4.2 OpenSpec、coverage、fast 与受影响验证，明确环境未验证项；full 发布门禁仍未通过
- [x] 4.3 审查 staged diff 并仅提交本任务文件

## 5. init 整合与集中修复
- [x] 5.1 合入 init 26b6fa8ed，保留产品语义并迁移新增测试到单一 Catalog / quality 边界
- [x] 5.2 按根因集中修复夹具、断言、Spec 重叠及预构建 writer helper 复用
- [x] 5.3 一次集中运行完整 fast 范围、Preview 浏览器及受影响 Agent / Preview Rust 验证，保留真实失败与环境边界
- [x] 5.4 审查合并差异并以清晰 commit 收束；Current 推广与 Human Accept 不在本轮内

## 6. 应用准备凭据回归
- [x] 6.1 恢复 checksum 所引用 configuration_storage 源字节，复用不可变测试装配并登记边界
- [x] 6.2 回归原始历史准备凭据重开、原请求续做、显式恢复、未知 checksum 拒绝与原配置测试
- [x] 6.3 运行边界/coverage/OpenSpec/存储门禁、编译产物隔离夹具全链与正式库只读检查，记录原生边界后提交
- [x] 6.4 撤回未实施的第二历史源码指纹对白名单提案；由逐版本升级 Change 处理已完成数据与执行器源码解耦，未曾应用原补丁。
- [ ] 6.5 正式桌面窗口重启及真实 Agent 验收；本轮仅重建 debug 可执行文件，未安装或启动正式 App

原 6.4 白名单场景已撤回；本 Change 的已实施修复仍是还原原始源码指纹。新正常打开语义及验证归属逐版本升级 Change，不能由本历史记录推断已完成。

## 7. 单元测试就近与边界简化
- [x] 7.1 核对 Rust 标准发现、Current/active policy、目录搬迁与历史迁移摘要边界，先更新 delta。
- [x] 7.2 普通 Rust 单测就近，保留用例身份与历史源码摘要；集成/原生套件保持质量工程归属。
- [x] 7.3 删除普通单测白名单，校验有效的测试隔离和模块目标；源码检查前置、产物检查后置。
- [x] 7.4 同步工程说明与来源链接，执行测试、Spec/coverage/边界及实际打包验证。
- [x] 7.5 完成 staged diff 审查并前移至并发 init 基线，确认提交与合并范围；工程提交与合并事实以 Git 为准，不推断 Current 推广或 Human Accept。

## 8. 测试文件命名取代目录许可
- [x] 8.1 核对 Jest 默认文件命名约定，明确命名、执行和隔离各自的证明边界，更新既有 delta 与 coverage。
- [x] 8.2 删除 JS/Rust 源码目录许可、旧识别入口与命名例外配置，统一质量检查和发布影响分析的文件命名匹配。
- [x] 8.3 执行未登记目录正反例、生产依赖修正后恢复、Rust 编译隔离、打包流程及 Connector 单测；校验 Spec、类型和 coverage，保留原有全局失败。
- [x] 8.4 完成原始 App 打包命令复验与改动审查；本次工程提交以 Git 记录为准，不推断 Current 推广或 Human Accept。

## 9. 测试执行边界部分推广

- [x] 9.1 按用户授权推广两条完整执行 Requirement、四个 Scenario，维护原 `test-workbench` Definition 的精确绑定与 basis，清除对应 active 差量。其余 Proposed 能力与既有失败、原生和真实 Agent 未验证层保持原状态。

## 10. 测试结构 Current 收束

- [x] 10.1 按现行步骤身份合约修正未推广的旧源码 checksum 约束，保留历史记录与证据边界；复用 remove-source-fingerprint-gates 已实现的发布校验，不新增存储迁移。
- [x] 10.2 推广测试工程完整 Requirement；旧任意定义编辑 Requirement 由场景维护动作替代，其余展示差量保留。

10.2 已完成：测试工程完整 Requirement 及五个 Scenario 推广至 Current；旧任意定义编辑 Requirement 被场景维护与测试集表单替代，不推广其旧 UI。其他 capability 的 Proposed 与历史原生未验证层保持原记录。
