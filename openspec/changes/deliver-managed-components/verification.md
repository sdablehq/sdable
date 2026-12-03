# 组件交付验证记录

2026-10-07 状态：本 Change 的 7 个完整 Requirement 已按 [推广记录](../reorganize-delivery-workspaces/current-promotion.md) 进入 Current，对应 delta 已移除；其余条款仍为 Proposed。以下历史验证的执行边界保持原样。

日期：2026-10-06。实施对应本 Change 的 Proposed 差量；Current 尚未推广。

## 已执行证据

| Scenario 组 | 执行与结果 |
| --- | --- |
| 固定资产、来源、校验失败、更新失败与恢复 | `managed_tilt` 的 6 项普通单元测试通过；另有真实签名 Tilt 下载、执行 `version`、安装读取及卸载通过。错误生产者与 command/status 投影保留同一身份 |
| 多 App 复用同一资产 | 安装目录按固定材料摘要标识，App 版本不参与安装身份；实际重复安装保持资产路径/mtime，旧支持版本保留；不证明未知平台资产 |
| 材料清单、损坏拒绝及历史恢复 | 签名归档内 `bundle-materials.json` 成为必需材料的唯一声明；实际 Web/Tauri 0.1.0 历史安装到 0.1.1 的显式升级、重开、模板/入口验证通过；缺声明、缺协议与错误协议拒绝且保留旧材料 |
| 运行引用与隔离 | 实际 Tilt + 已签名 Web Service 的双 Attempt 测试通过：端口、HTTP、日志和回执隔离；停止 B 后 A 继续；全部停止后占用释放并可卸载 |
| 原生缺失与安装 | 独立 App 标识和数据目录的真实 IPC 完成 Web 安装、实际 Service 资格检查与清理；合法继承 Project 默认目标后，缺 Tilt 的批准执行请求返回 code 0 未就绪，Change/Action 未前进且未安装；显式安装后没有自动重放 |
| 来源和组件分组 | Host 输出实际 sourceKind/group；Settings 投影该事实。新增 Tilt UI 错误保留和精确调用用例，以及 Preview 刷新区域定位用例通过；完整 Browser 用例仍有下面的旧不一致 |
| 清理 | 原生测试使用的 Tilt/Web 组件均卸载且无 cleanupPending；按已记录的 PID 与二进制身份退出隔离 App。真实双 Attempt 进程与占用由 owner 验证清理 |

原始输出保存在本工作区忽略目录：`.runtime/workspace-managed-tilt-focused.log`、`.runtime/workspace-preview-materials-install-focused-final.log`、`.runtime/workspace-preview-upgrade-materials-live-final.log`、`.runtime/workspace-preview-web-011-upgrade-live.log`、`.runtime/workspace-tilt-signed-web-service-live-current.log`、`.runtime/workspace-components-native-ipc.log`、`.runtime/workspace-components-native-cleanup.log`。总体 Catalog、构建和独立 CR 见 [工程验证记录](../reorganize-delivery-workspaces/verification.md)。

## 保留失败与边界

- 原生 fixture 首次调用显式 Change 目标 setter 时，触发既有 `block_on` 嵌套异步运行时 panic；HEAD 调用链相同。本次改用现有的 Project 默认目标继承证明已授权组件缺失路径，未修复该既有缺陷。
- 原生空 Service、Resume/Rework/Preview 各入口和忙碌 UI 尚未逐项验收。真实占用来自 Host/Tilt 执行测试，不能替代全部 UI 路径。
- Browser 原有 Toast 的成功重试清除预期，以及 Preview Dialog/Toast 计数预期与 HEAD 行为不一致，保留失败；没有修改这些断言制造通过。
- 首次 Catalog 在 App runtime 的 cwd 准备步骤失败；最终 Catalog、已修复的装配问题及保留失败见工程验证记录。Core 既有 22 项失败由 Human 要求保留，后续完整 Host 步骤未执行；不能把聚焦测试或 fixture 等同于全套原生验收。
- 来源公开托管、未知平台、退出中安装的联合验收与 `unify-managed-process-execution` 的其他后续工作没有由本次证据证明。没有远端发布、合并、Current 推广或 Human Accept。
