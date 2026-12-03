# 修复 Tauri Preview 的应用目录解析

## Why

Tauri Bundle 在接入规划和隔离启动两处固定读取 `workingDirectory/src-tauri`。SDable 自身已采用 `apps/desktop/host` 布局，实际 Attempt 的依赖准备成功后，Bundle 在执行启动命令前读取不存在的旧配置并返回 50511。必须让两条路径使用同一托管目标。

## What Changes

- Bundle 的现有集成 helper 统一解析应用目录与前端目录，复用 Tauri 的 `TAURI_APP_PATH`、`TAURI_FRONTEND_PATH` 和有界配置发现惯例。
- 自动发现只接受唯一目标；显式目录无效、目标歧义或越出所选 Service 时明确拒绝。解析只读，不运行项目脚本。
- 接入规划和隔离启动消费相同解析结果；启动将确定的目录传给 Tauri，实例隔离配置仍在 runtime 中生成。
- 保持 Host/Core 协议、持久配置格式和资源生命周期不变。

## Impact

受影响能力：`preview-runtime`。实现与交付 owner 为 `previews/tauri`；增加相称的邻近测试与 Bundle 协议测试。本任务为外部工具实施的工程修复，不宣称 SDable 已自托管、Human Accept 或远程发布。
