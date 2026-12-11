## Why

长命令会把决定按钮推到首屏之外，结构化范围与多个授权选项也缺少稳定对齐。两个已评审 Demo 给出了同一面板在两种请求下的目标视觉。

## What Changes

所有 Agent 的 permission 请求共用 Sdable 权限审批面板。内容由原请求与已验证的选项语义决定，布局随可用字段、选项数量、标签长度和面板宽度调整。以两个已评审 Demo 的右侧视图为视觉基准，新增说明性文案为零。

## Capabilities

### Modified Capabilities

- user-interface/interaction-timeline：修改「输入区展示原生权限请求并只回应原选项」，把阅读布局及窄宽操作要求并入原有场景，保留回应失败及过期场景。相邻的 Composer 放置、全局外观及 Provider 授权语义独立成立，无需删除或合并其他 Requirement。

## Impact

原生请求到共享展示字段的映射、桌面共享 PermissionPanel、权限局部样式及对应验证。