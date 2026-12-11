## 落地层级

1. **Provider 展示数据**。沿用 Host 在 acp_permission.rs 调用的 permission_presentation / permission_options。各适配器从原请求提取可核实的来源、操作原文、理由、命令和范围，对应到同一组可选展示字段。共享界面只读这些字段和原生选项。缺字段时使用已有原文，保留完整原件。来自任意 Agent 的同形请求使用同一布局。
2. **共享权限面板**。AgentInteraction 将 permission 交给 PermissionPanel；permissionPresentation 整理可见字段，PermissionPanel 编排阅读区和操作区。外部 InteractionPanel 和 Composer 继续拥有放置、草稿和焦点生命周期。本次样式限定于 permission，其他问题、表单、URL、方案确认沿用各自布局。
3. **视觉**。以下两份独立 HTML 的右侧面板是交付基准。对照标题、调宽控件、左右样例外框均属于演示页。生产界面使用单层审批卡、细描边、轻阴影。顶行中性图标与「待批准」靠左，有已确认来源时靠右。操作名沿用原文；理由为普通正文；命令、路径等机器值用等宽字体。长命令在浅色块内独立滚动，原始请求详情默认折叠；展开时阅读区可滚动，操作区留在面板底部。结构化权限用轻底色承载，两列左对齐，左侧字段名、右侧原值。原件、选项附带说明照录；不得新增任何摘要、提示、解释、占位段落或说明标签。
4. **尺寸与操作**。按 Demo 默认外观，面板圆角约 12px，按钮约 7px，上部左右留白 20px，操作区上下 12px、左右 16px，顶部分隔线 1px。视觉基准字号为操作名 17px、理由 15px、状态和按钮 14px、机器值 13px，随现有 Appearance 的 UI 和代码字号缩放。用既有主题角色适配明暗。宽面板取消请求靠左、真实选项成组靠右。未提供经验证的选项语义时，各选项按原顺序等权展示。默认字号下，两个短选项在常规与 310px 面板均同排；四个示例选项在宽面板同行，在 310px 排成两列两行。仅由适配层验证的角色决定强调方式。适配依据面板可用宽度；更大的字或更长的选项先让整项换行，超过单列可用宽时完整展示标签及随附说明。不得预选。
   
## 视觉参照

- 长命令与两个短选项（样例来源为 Claude Code） [交互 Demo](/Users/owencsy/Workspace/sdable/harness/.test-results/permission-demo/index.html) · [对照图](/Users/owencsy/Workspace/sdable/harness/.test-results/permission-demo/comparison.png)
- 结构化权限范围与多个选项（样例来源为 Codex） [交互 Demo](/Users/owencsy/Workspace/sdable/harness/.test-results/permission-demo/scoped-permission.html) · [常规宽度](/Users/owencsy/Workspace/sdable/harness/.test-results/permission-demo/scoped-wide.png) · [310px](/Users/owencsy/Workspace/sdable/harness/.test-results/permission-demo/scoped-narrow.png)

## 异常与恢复

未识别 Provider 数据保留通用原文回退。原始资料按文本渲染。提交沿用现有 requestId、回调和忙态；保存失败保留本请求和重试入口，过期停止提交，后到的请求有自己的响应状态。