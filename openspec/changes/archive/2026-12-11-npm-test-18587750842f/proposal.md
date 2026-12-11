## Why
首次引导的连接器检查依赖本机 Registry，旧目录与 Host 格式不兼容时会以 30529 失败。开发版需要能直接安装与线上相同的官方制品。

## What Changes
Codex 与 Claude Code 共用官方 npm 目录包。test 构建和开发启动读取 test 标签，production 读取 stable。移除连接器专用本机取包与准备路径。首次切换用现有线上 stable 版本初始化 test。

## Impact
Current Spec 只修改 agent-collaboration/connection-preparation 既有「Agent 目录与安装产物由 manifest 驱动且可校验」。两个在途 Change 中待替换的条款见任务 1。首次标签对齐作为一次性迁移验收。Tilt、Preview、自定义 Agent 和更新器在本次范围之外。