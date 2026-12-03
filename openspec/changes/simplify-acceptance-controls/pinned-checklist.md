# 验收检查清单入口收敛

日期：2026-10-15。初始状态：Proposed；本文件与 delta、coverage 先于施工编写。实施后用户明确授权合并并推广，本条款已移交 Current，见 [推广记录](promotion-pinned-checklist.md)。范围：用户明确授权移除“验收检查详情”按钮和独立 dialog，统一到可固定、展开的检查清单。summary 问题由另一上下文处理。

## 问题与责任

当前 AcceptAction 同时显示 hover compact 检查清单、常驻详情按钮、独立详情 dialog 和外部 retry。compact CheckList 不展示 comparison/paths 和完整 ErrorProjection；dialog 独有的目标分支、HEAD、工作区、OpenSpec issues、writer holder 与错误链不能随删除丢失。

最小改动责任在验收 UI。AcceptInteraction 是已有资格查询、失效与点击 owner；Host/Core 报告是业务权威。固定、展开和关闭仅作为当前入口的临时阅读状态，不创建检查任务、资格副本、持久化或第二错误系统。

## 单一实现与交互

1. 先移除 AcceptanceCheckDetails 的旧可达入口、独立 dialog 和 acceptCheckDetails 文案，再将已有完整事实投影移入验收清单。基础变化确认、返工与实际进度继续沿各自现有入口。
2. 复用 Base UI 非模态 Popover 的 hover、焦点、Escape、外部点击与焦点返回语义。hover/focus 显示摘要；清单内明确固定后可移出鼠标、展开、滚动、复制和重试。键盘固定可由所属检查入口直接到达；验收按钮自身点击仍执行 Accept，不承担固定操作。
3. 复用 AcceptanceChecks → CheckList → StatusList 的状态投影，在最近共同责任边界增加按项展开能力；已有默认消费者保持原展示。ErrorProjection/ErrorCopyButton 承担原错误、复制、脱敏及剪贴板失败反馈。普通观察的复制也使用既有剪贴板/脱敏边界，不能伪造错误身份。
4. 保留 CheckDetail comparison/paths、完整诊断与 handling_failed；报告额外的 OpenSpec/Git/holder 事实按所属检查或清晰的观察折叠项展示。只读外层错误没有报告时仍可固定、展开、复制和重试。
5. 删除外部重复 retry。失败后在清单中使用 owner.refresh；显示进行中并防重复。成功替换旧错误、隐藏重试，浮层可继续阅读新的清单。普通 blocked 不新增日常刷新按钮。
6. Project/Change/Revision 变化关闭并重置阅读状态；同作用域更新消费 owner 的新结果，不缓存资格。阅读交互不得查询或 Accept；所有真实 Accept 点击继续由原 owner 复检。

## 成熟交互与约束

Base UI 的 Popover 提供 openOnHover、受控 open、onOpenChange 原因、取消关闭、modal=false 与焦点管理，可在既有依赖内实现固定。Context7 已查询官方 Base UI 文档，实施前需核对仓库安装的 @base-ui/react 1.7.0 类型，避免照搬较新 API。参考：[Popover](https://base-ui.com/react/components/popover)。不新增第三方依赖或全局浮层控制面。

## 文件所有权与交付顺序

- 主 Agent：本 Change 的 Spec、设计、coverage、任务与最终验证记录；负责 Spec first、集成验收及工程提交。
- UI 子 Agent（gpt-6.1-sol）：AcceptAction、删除 AcceptanceCheckDetails、验收浮层/事实投影、AcceptanceChecks、共享 CheckList 的最小扩展、相关样式与中英文文案；需要修改 AcceptInteraction 时先说明是否仅暴露现有 checking 状态。
- 验证子 Agent（gpt-6.1-sol）：quality/cases/preview 下验收检查与共享列表回归，不修改生产文件或 Spec；先与 UI 子 Agent 约定公开交互，再编写测试。
- 独立 CR：在施工完成后新建独立上下文，审查精确差量、Spec 对齐、旧入口删除、无查询/Accept 副作用、键盘/作用域/错误恢复和测试证据；不沿用施工自评。

实现与测试在同一隔离 worktree 按文件分工。共享接口先由 UI owner 确定，再适配测试；不得多个 Agent 同时修改同一规则。

## 验证与证据边界

最小浏览器回归覆盖 delta 新增七项 Scenario，并复用旧五项诊断场景。必须观察非模态固定、鼠标移出、键盘打开/退出与焦点、窄屏长诊断、全部状态、外层无报告错误、原诊断/路径/issues/holder、复制成功与失败、重试中的单次请求及成功/再失败、revision/跨 Change 切换、hover/focus/pin/expand/copy 查询数不变及原 Accept 一次点击。

主 Agent 运行受影响回归与 Catalog frontend-build，执行 OpenSpec strict、Scenario coverage、diff/文件上限、旧入口和原实现零残留检查。独立 CR 后核对最终提交与结果属于同一材料。

本轮为外部手工治理施工。不得操作生产 Ready Change、真实 Accept 或修复 summary 数据。原生 App 与真实 Agent 可用路径单独记录；若只有生产组件浏览器 fixture，必须明确该层限制，不推断 Human Accept、Current 或发布。
