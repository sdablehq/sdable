## 1. 桌面展示与原值
- [ ] 统一 Change 最近读取、批准启动、恢复执行、专项固定基线、Accept 的目标与工作区 HEAD、基线变更确认、代码证据详情与历史来源（含元数据）的提交号展示与完整值复制。
- [ ] 将恢复确认页对长度区间的判断收敛为完整 OID 格式；沿用现有拒绝与重新读取路径。

## 2. 验收
- [ ] 从具名入口读取同一提交并检查 8 位展示和完整复制；核对完整观察副本、历史来源、批准请求及恢复确认依据。使用相同前缀的不同提交确认选择与命令始终取原值。
- [ ] 用合法 40 位与 64 位、41 位、63 位及全零值检查恢复资格；无效材料不进入确认，重读有效材料后可继续。运行 OpenSpec strict、Scenario coverage 和受影响的桌面测试，记录实际运行范围。

## 3. 对照落点交付证据
- [ ] 按设计表八行逐项记录实际入口、字段和值。分别覆盖 Accept 的两个 GitFacts 调用、基线变更弹窗两种 HEAD 来源，以及历史证据的来源标签与元数据。
- [ ] 在 features/projects/useApproveAndRunConfirmation.browser.vitest.test.tsx 附近验证恢复资格；在 features/chat/initiativePlanView.browser.vitest.test.tsx、EvidenceContent 和 HistoryEventContent 的既有桌面用例中验证对应展示。断言复制值、批准请求和恢复请求，以区分短号文本与操作依据。上述路径相对 apps/desktop/src。