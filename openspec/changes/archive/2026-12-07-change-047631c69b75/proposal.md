## Why

项目能选用外部工作流，也能读取其产物指引。文件形状超出内置四项时，Agent 缺少提交入口，Human 无法审阅和交付完整方案。

## What Changes

- change-definition/project-plans 接通外部 files 输入、精确身份校验和适用 R 派生。
- user-interface/session-plan-reader 按登记文件展示全文与修订差异。
- change-definition/delivery 按确认版本将文件交付到 Change 并恢复未完成的写入。

## Impact

先完成《按项目工作流切换方案工具并绑定 Plan 版本》（plan:700d51ba-04ad-4aa7-a146-4bcb71ff12c1）。本方案复用其身份、指纹、切换通知和编辑准入。