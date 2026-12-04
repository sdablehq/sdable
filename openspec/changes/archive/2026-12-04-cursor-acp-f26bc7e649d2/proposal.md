## Why

同一账号下，Cursor CLI 列出 DeepSeek Flash 的五个档位，默认 ACP 会话只声明 high。Sdable 展示 CLI 的 -max 标识，在正式会话准备阶段报 30530。

## What Changes

修改 agent-collaboration/provider-protocol 的模型目录逐维映射条款，明确 Cursor 目录来源、参数化握手与原始值。复用 agent-collaboration/connection-preparation 的预会话发现、agent-collaboration/turn-admission 的快照与显式重试、agent-collaboration/provider-runtime 的热配置确认，以及 user-interface/composer 的模型能力菜单。交付结果是用户在发送前可选择目标模型真实声明的档位，发送时能核实该选择。