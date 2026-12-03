## ADDED Requirements

### Requirement: Tauri Preview 的接入与启动共享托管目录解析

Tauri Bundle SHALL 在所选 Service 的托管范围内以同一只读规则确定 Rust 应用目录与前端目录，并将结果用于接入规划、隔离配置及启动环境。系统 SHALL 复用显式 `TAURI_APP_PATH`、`TAURI_FRONTEND_PATH`；未显式指定时 SHALL 支持默认布局与有界范围内唯一的嵌套 JSON 配置，前端目录由最近的所属 package 确定。系统 SHALL NOT 通过执行项目命令探测路径、修改源配置或猜选歧义目标。

#### Scenario: 默认布局的接入与启动
- **WHEN** 所选 Service 使用 `src-tauri/tauri.conf.json` 和前端 package 的默认布局
- **THEN** 接入规划与隔离启动 SHALL 使用同一应用和前端目录，保留既有接入行为及独立 Preview identifier
- **AND** 源配置 SHALL 保持不变

#### Scenario: 唯一嵌套布局的接入与启动
- **WHEN** Service 根不是应用根，且有界托管范围内只有一个可发现的 `tauri.conf.json`
- **THEN** Bundle SHALL 从真实应用目录读取配置并定位所属前端 package，接入修改与启动环境 SHALL 指向相同目标
- **AND** 依赖、构建产物和忽略目录 SHALL 不作为候选目标

#### Scenario: 显式目录确定所选目标
- **WHEN** Service 通过已有环境配置显式指定托管范围内的 Tauri 应用或前端目录
- **THEN** 接入与启动 SHALL 使用指定的有效目录，不以其他目录代替
- **AND** 同一范围存在多个应用时，显式应用目录 SHALL 能确定唯一目标

#### Scenario: 目标缺失歧义或越界后重试
- **WHEN** 配置或前端 package 缺失、自动发现存在歧义，或者显式路径或符号链接越出所选 Service 范围
- **THEN** Bundle SHALL 在写入接入修改或执行启动命令之前明确失败并保留原因，不发布不确定目标的隔离配置
- **AND** 修正托管材料或显式配置后，后续请求 SHALL 可重新解析并继续，不沿用失败目标
