# 设计与问题归集

## 统一问题清单

| 组 | 现象、触发与证据 | 原因与 owner | 处理 |
| --- | --- | --- | --- |
| Tauri 目录 | Attempt 配置为 `workingDirectory: .`、`pnpm tauri dev`；实际配置在 `apps/desktop/host/tauri.conf.json`，旧 Bundle 在 `isolatedStartCommand` 读取 `src-tauri/tauri.conf.json` 时 ENOENT | Tauri Bundle 把默认模板目录当成唯一布局；接入 helper 也有相同假设 | 在 Bundle 内统一解析，接入与启动共同消费 |
| 资源采样 | 同一 Attempt 出现 50104；启动失败后 Service 和 Tilt owner 均记录为 stopped | 当前 Host 在采样前后 owner 集合、阶段、进程或 Tilt 会话不同即丢弃样本；本次缺少两份 owner 快照，具体触发变化尚未确认 | 保留现有拒绝与后续轮询恢复；不以删除校验消除提示 |
| 实际交付 | 用户运行的是已安装的 Tauri Bundle 0.1.1 | 源码修复不改变签名安装材料与 Attempt 固定的 Bundle 身份 | 单独记录构建、包验证、实际安装与真实启动的证据边界；不手改安装文件或历史 Attempt |

## 成熟方案与本地边界

Tauri CLI 已提供 `TAURI_APP_PATH`、`TAURI_FRONTEND_PATH`，并通过有界目录遍历发现配置。参考 [官方路径实现](https://github.com/tauri-apps/tauri/blob/dev/crates/tauri-cli/src/helpers/app_paths.rs) 和 [官方环境变量说明](https://github.com/tauri-apps/tauri/blob/dev/crates/tauri-cli/ENVIRONMENT_VARIABLES.md)。复用同一 `ignore::WalkBuilder` 遍历库、默认三层目录深度、`.gitignore` / `.taurignore` 与排除依赖、构建目录的惯例。

CLI 的全局环境和 OnceLock 不是 Bundle 的每请求作用域；选择第一个匹配也不能证明所选 Service 的唯一目标。因此由现有 Rust helper 增加只读解析操作，不引入新的运行时 owner 或持久状态。显式路径按 Service 工作目录解析并校验；未显式指定时在包含当前目录、标准 `src-tauri` 和嵌套目录的有界范围内查找唯一 JSON 配置。保持原先仅支持 `tauri.conf.json` 的范围，不在本次扩展 JSON5/TOML。

前端目录优先使用显式 `TAURI_FRONTEND_PATH`；否则从应用目录向所选 Service 根查找最近的 `package.json`。前端与 Rust 应用允许不同根，但都必须位于同一所选 Service 范围。没有可用 package、目标不存在、歧义或越界时失败，不执行 setup/start，不发布隔离配置。修正文件或显式环境后可重新解析，不缓存失败。

## 实现与责任

1. Rust `project` 模块负责路径解析；集成 helper 的普通模式生成既有规划，`resolve` 模式只返回当前解析结果。两种模式使用同一实现。
2. Node helper 调用保留既有请求/响应边界，限定超时与输出，传递 Service 自身的 Tauri 环境变量，保留子进程错误诊断。Host/Core 外层协议不变。
3. Provider 从解析出的应用目录读源配置，在当前 runtime 中生成独立 identifier 与 frontend hook，向启动环境传入确定的两个根目录。源配置保持不变。
4. 先收敛 helper，再接线调用方和测试；所有文件由本任务独占修改。无新持久模型，无迁移，无目录软链兼容层。

## 验证与限制

邻近 Rust 测试覆盖默认、嵌套和显式布局、忽略目录、歧义、越界及修正后重试。Node 和打包 helper 测试核对接入修改路径、隔离配置与启动环境属于同一目标，失败保留源材料，错误保留诊断。实际工作区的只读解析复核必须指向真实 `apps/desktop/host`。

原生 Preview 启动、已安装 Bundle 升级与真实 Agent 路径分别记录，任何未执行项不得用 fixture、源码检查或代理阅读结论替代。
