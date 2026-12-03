# 责任边界与修复清单

| 现象与触发 | 证据与根因 | 责任与关联路径 |
| --- | --- | --- |
| 已安装材料仍报 50511 | 安装记录在共享 preview-runtime/bundles；冻结 run.json 指向 Project data/resources/runtime。worker 用后者拼接 bundles，读错安装记录 | Host 启动入口、Tilt 子进程环境、worker Provider 构造；运行恢复仍按 Project 资源根清理 |
| 停止状态反复弹出 ENOENT | 原生运行面板显示 process-group combined 为 0 批；runtime.log 尚不存在。runtime_log 每次 open 失败，applicationErrorResults 按新请求报告字符串 | Host 游标读取器拥有“尚未产生”和“已读后消失”的区分；UI 继续投影读取结果 |

## 最小模型与成熟方案

沿用操作系统的父子进程环境传递，由 Host 为受管 Tilt 命令显式设置共享 Bundle 安装目录。Rust [Command::env](https://doc.rust-lang.org/std/process/struct.Command.html#method.env) 提供显式子进程环境；Tilt [local_resource](https://docs.tilt.dev/api.html#api.local_resource) 的 cmd / serve_cmd 继承父进程环境，其 env / serve_env 仅按需覆盖。无需新增控制面、持久格式或目录迁移。

启动输入取自应用已有 PreviewBundleRegistry，worker 只接受该明确路径，不从项目运行目录猜测安装位置。项目运行根继续决定资源 owner、Service 回执、日志与恢复。Bundle 缺失或 digest 不一致仍由原材料校验失败关闭，停止与清理仍不依赖 Bundle 可读。

Service 实时日志首次读取没有游标，说明本 reader 尚未建立文件代次。仅 Service 入口调用 service_batch，且 File::open 返回 NotFound、没有游标时，返回空内容、空游标、无错误。Host 诊断历史复用的 batch 继续严格要求文件存在；共享游标与读取实现不复制。已有游标时的缺失不被改写为空日志；其他 I/O 失败和非法游标仍按现有通路报告。本修复不为这些独立故障引入第二错误缓存或新通知规则。

## 验证边界

两个目录必须真实分离，避免原 fixture 将运行根与材料根合并而遗漏生产输入。检查成功解析、错误安装根拒绝、冻结 digest 拒绝和项目资源清理；真实 worker / Tilt 路径作为独立 live 验证。日志验证重复空读、首次产生、已读后删除及恢复轮转。已有错误观察器继续接收真实错误，不做同文案消重。

原生复现确认运行页显示 0 批 process-group combined 日志与重复 ENOENT；结合文件缺失与轮询调用链定位触发来源。这不等于代码修复已经装入原生 App。最终执行证据记录在 verification.md。
