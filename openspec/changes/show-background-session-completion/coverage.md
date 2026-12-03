# Scenario coverage

| Scenario | Executable coverage |
| --- | --- |
| 运行结束后仍有未读 | `quality/cases/preview/project-session-rail.spec.ts` 通过受控的 Host Turn 更新点亮蓝点，点击 Rail 行后清除，重复通知保持清除，新一轮完成再次点亮。 |
| 前台完成或没有成功完成 | 同一场景在前台完成后离开会话，随后发送重复成功、失败、中断和子 Turn 完成，检查根会话无蓝点，同时检查实际子行无独立完成提醒。 |
| 重启清空待查看状态 | 同一场景重载桌面页面，检查无旧蓝点，并验证新完成可点亮。 |
| Session 同时具有活跃 Turn 和未读事件 | 同一场景在运行圆环显示时接收完成事实，确认圆环优先，停止显示圆环后出现蓝点。 |
| 非 Terminal Change 中的 Session 已读且停止 | 同一场景在停止且无待查看结果时检查原 Session 行仍可访问。`quality/cases/contracts/session-rail-presentation.vitest.test.ts` 验证指示的优先级与空状态。 |
| 各 Chat Space 的 Session 与 Change 分组对齐 | Rail 既有浏览器检查覆盖布局。Change 行的状态依次变化，标题位置不移动。 |

三个既有 Scenario 保留其标题以保持 OpenSpec 与 Catalog 的身份关联。触发条件和可观察结果以更新后的 Scenario 正文为准。

浏览器夹具使用生产 Rail 和完成提醒订阅，以受控 Host 事件触发前端行为。

## Verification

- 三个受影响 Change 均通过 OpenSpec strict。Current Scenario coverage 报告能解析三个既有 Scenario 的 Catalog 关联。新增 Scenario 的执行映射见上表。
- Session Rail Playwright 套件实际执行 18 项，全部通过。受影响的 Turn 订阅和 Rail Vitest 过滤集执行 20 项，会话治理过滤集执行 18 项，均通过。仓库 TypeScript 检查通过。
- 合跑的旧 `subagent-rail.spec.ts` 两项失败，均在读取子会话前发现列表为空。在隔离目录用改动前的 HEAD 15a9ad9f3 运行同一套件，两个断言同样失败。HEAD 中的夹具对所有 IPC 返回 `items`，而总体会话分页读取 `get_project_session_page` 的 `sessions`。此次直接用有效 Change 分页夹具验证了子行行为。
- 前端使用受控 Host Turn 事件，重启用浏览器页面重载验证。尚无打包桌面与真实 Agent 联动的实机证据。
