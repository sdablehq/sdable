# Proposed Scenario coverage

Current release-verification 的现有 Binding 保留；本 Change 不把关联当执行证明。

| Scenario | 验证路径 |
| --- | --- |
| 编辑并执行真实定义 | quality/cases/workbench 编辑保存与执行浏览器测试 |
| 并发编辑与未实现用例 | Catalog CAS/语义校验，HTTP 冲突与 UI 冲突解决 |
| Current / 运行期间继续编辑 | 冻结材料、Cargo 内嵌旧路径的真实编译回归、旧原生临时目录复用拒绝与历史 Run 回读测试；实际 execution 标准 TMPDIR/TMP/TEMP 同源、并行隔离、显式错误配置无回退与短根真实 Unix socket listen/connect |
| Current / 关联与执行状态分离 | 原子 adapter、原生 IPC 结构化失败与脱敏、缺失/失败/skip/环境/未实现结果及 Allure 测试 |
| Current / 资源等待与取消 | scheduler 预算、Cargo 编译额度传播、冻结 writer helper 复用及 Cargo/Node 并发参数覆盖拒绝、进程树取消、超时与清理测试；同 execution 临时根准入、停止后 scratch 回收、原生证据/未确认残留保留及下次 fresh root 恢复 |
| Current / 升级恢复与并行对照 | 原生升级中断恢复与同材料 benchmark |
| 测试装配保留已发布迁移步骤身份 | quality-boundary 合约核验测试文件隔离及不可变源，Cargo 编译验证模块目标；application_storage 回归核验历史 checksum、重开、续做、恢复与未知凭据拒绝；configuration_storage 原测试继续执行 |
| 迁移与产物检查 | 就近测试文件隔离、Cargo 用例身份与原断言、历史迁移源字节对照及 release 产物扫描 |

执行证据与未验证项在 verification.md 实际追加，不预填通过。

## 2026-09-28 集中修复与 init 整合

以下是完整 MODIFIED Requirements 的 Proposed 验证映射。Current 的冲突文本保留待正式收口，Catalog 的 Current 关联不等于旧文本已经执行通过。

| Requirement / Scenario | 验证路径与边界 |
| --- | --- |
| Session 消息复用统一 Composer / 全部五个 Scenario | `quality/cases/preview/session-message-queue.spec.ts`：FIFO、原文附件撤回、删除失败、单次接纳、晚回执及互斥停止/发送；`composer-submission.spec.ts` 保留最新输入切换模型 |
| 删除操作展示真实清理步骤 / 确认删除、清理逐步执行、失败和恢复、清理围栏保持真实停止能力 | `quality/cases/preview/change-deletion-progress.spec.ts` 精确六个 UI 步骤与完成前缀；Core `authority/cleanup`、Host `commands/change_cleanup` / `control_plane/change/cleanup` 保留真正清理、失败及恢复责任 |
| 删除操作展示真实清理步骤 / 同步清理从异步命令执行 | 既有 Host cleanup 合约测试保持阻塞线程执行与错误投影；本次不改清理执行器 |
| 详情按阶段选择首次页签并保留已选位置 / 首次打开与阶段刷新；快捷状态摘要显示当前事项并定向导航 / 状态与证明摘要、普通状态不占据快捷栏 | 既有 change-detail presentation 合约及 `change-detail-status.spec.ts`；夹具使用当前 Runtime 类型 |
| 快捷状态摘要显示当前事项并定向导航 / 原因按需展开与跨页签稳定导航、快捷状态栏浮出与主卡落定；快捷栏按操作生命周期呈现进度与终态反馈 / 后台进度与终态短暂停留 | `change-detail-status.spec.ts` 引用产品全局 token，覆盖键盘、窄窗、3 秒时限、切换、attention、失败恢复；既有布局测试保留浮出规则 |
| 资源等待与取消 / helper 构建竞争 | `build-cache.test.ts` 子进程确认 Runner 已冻结 helper 时零 Cargo 调用，缺失时保留原构建与明确失败，writer lease 仍生效 |
| init 新增测试装配（当时方案，已由本次简化替代） | 当时将私有测试移入 `quality/` 并登记入口；当前普通单测已就近，Cargo 负责模块编译和用例收集，普通入口不再登记 |

启动准备、活动详情和配置修订夹具恢复现有 IPC / 展示语义；不因此新增产品状态。真实 Provider 与已安装原生应用的历史证据单列，不由本次机械或浏览器测试继承。

补充执行路径：Current `error-reporting` 的结构化错误码、折叠复制、步骤详情和剪贴板失败恢复，以及 `unify-domain-content-rendering` 的同对象刷新与新身份隔离，由 `quality/cases/contracts/startup-error-presentation.test.ts` 定向覆盖；共享错误与执行正文继续使用各自原有权威，不新增展示状态。

## 应用准备凭据指纹

| Requirement / Scenario | 验证路径与边界 |
| --- | --- |
| 迁移步骤不可变且随拥有格式的发布物交付 / 已发布步骤被修改或迁移链缺失、发布兼容性能力 | 原 checksum 与测试装配指纹的来源字节证明、未知执行器拒绝；原发布兼容性门禁保持 |
| 历史指纹对白名单提案 | 已撤回且未实施；完成态准入改造与新证据见逐版本升级 Change |

## 单元测试就近与边界简化

| Scenario | 验证路径与边界 |
| --- | --- |
| 新增普通单元测试无需登记文件清单 | `quality/cases/contracts/quality-boundary.test.ts` 未登记模块及根目录中按后缀/文件名识别的 Rust/JS 测试正例、缺失文件 guard 与未登记模块生产测试依赖反例；真实 Cargo 编译与用例列表比对，Connector 既有 Node 单测独立执行 |
| 就近单测不触发产品发布 | `quality/cases/scripts/release-framework.test.ts` 对照未登记目录的命名测试文件、生产 owner 和两者混合变更的发布影响；命名匹配与质量边界共用，不维护源码目录许可清单 |
| 源码错误在昂贵构建前发现 | `quality/cases/scripts/package-tauri.test.ts` 确认 source gate 失败时零 Tauri 调用，artifact gate 仍在构建后否决不合格产物 |
| 迁移与产物检查 | 原 206 个搬迁测试正文及用例身份对照、真实 Cargo 单测执行与 App 打包；写入点检查排除原生测试文件但继续核验生产 writer |
| 测试装配保留已发布迁移步骤身份 | 34 份摘要来源字节前后相同，原 migration lock 不变；编译出的 App manifest 与兼容性发布门禁核验 |

本表只给出验证路径；命令结果见 verification.md 的本轮追加记录。

## 2026-10-13 Host 编译夹具打包边界

复用“迁移与产物检查”及“源码错误在昂贵构建前发现”，不新增产品语义或普通单测入口清单。`quality-boundary.test.ts` 验证真实跨边界编译夹具的精确入口、目标存在性和专用文件 cfg：合法入口通过，缺失目标、错误保护、替换路径与其他调用方拒绝；真实 rustc 编译对照证明普通构建排除夹具，显式 cfg 才启用。既有 `package-tauri.test.ts` 继续证明源码拒绝先于 Tauri、产物拒绝发生在构建后；完整 `pnpm package:app` 验证真实流水线。

## 2026-10-13 部分 Current 收口

用户授权合并后推广 Current。“执行冻结材料并保留真实原子结果”与“统一预算驱动并行执行与资源隔离”两条完整 Requirement、四个 Scenario 已推广至 [release-verification Current](../../specs/release-verification/spec.md)，上述对应映射现属于 Current；本 Change 的其余差量保持 active。Catalog 复用原 `test-workbench` Definition，不复制结果或推断原生通过。具体工程证据、旧失败及未验证层保留于领域边界归档记录。
