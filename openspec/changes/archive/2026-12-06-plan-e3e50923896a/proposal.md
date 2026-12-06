## Why

官方与 Sdable 方案目前共用带 contexts 的输入。项目切换工作流时，Agent 需要得到正确格式，也需要知道旧 Plan 能否继续编辑。

## What Changes

- change-definition/project-plans、fixed-material、revisions 固定身份、正文、指纹和校验基础；Project 编辑按当前选择，已有 Change 修订按原绑定。
- agent-collaboration/turn-surface 发布对应工具定义；user-interface/settings 在保存前显示切换提醒。

## Impact

第一份独立施工，基于已落地的 Context 提交与审阅能力。先交付内置工作流切换与通用身份绑定；外部自定义文件交付归第二份方案。