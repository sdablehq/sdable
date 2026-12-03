# 场景覆盖

「运行暂停与主题」沿用 `apps/desktop/src/features/orchestration/OrchestrationControls.browser.vitest.test.tsx` 的两个场景。「页面读取不启动托管，play 直接提交且不显示确认面，pause 回读实际状态」验证暂停、播放与再次暂停时的波纹可见性。「窄窗口、减少动态效果及主题大字号长列表保持可操作，Escape 恢复焦点」验证双层动效时长、系统减少动画偏好以及故障移除波纹。

2026-11-18 定向 Chromium 验证执行上述两项，均通过；同文件其余 20 项未选择。测试通过模拟 IPC 切换托管状态并读取浏览器实际样式。该 Change 通过 OpenSpec strict 校验，Current Scenario coverage 矩阵可生成。未运行原生桌面应用。
