## Why

窄栏中的复查按钮会把 API Key 输入框挤到只剩边框。尚未保存就复查时，连接只能读取之前的凭据，导致反复提示缺少密钥或使用旧密钥。

本机复现了另一处故障。旧版向 macOS 密码提示只写入一行，工具返回成功但读回空值。补写确认行时，163 字节的假密钥只读回 128 字节。

## What Changes

接入配置表设置最小宽度，空间不足时整表横向滚动。编辑密钥时提供保存和取消，支持回车保存，限制提前复查。

通过 Rust 的 security-framework 调用 macOS 原生钥匙串。保存后比较完整内容，删除后确认条目已不可用。读回值只用于 Host 内部核对。

## Proven

参照 Orca [钥匙串写入与回读](https://github.com/stablyai/orca/blob/686cf1c72c81e2fdaddd25f23181d162356453ef/src/main/claude-accounts/runtime-auth/keychain.ts#L270-L316)、[长凭据处理](https://github.com/stablyai/orca/blob/686cf1c72c81e2fdaddd25f23181d162356453ef/src/main/macos-keychain/write-large-password.ts)和[隔离条目测试](https://github.com/stablyai/orca/blob/686cf1c72c81e2fdaddd25f23181d162356453ef/src/main/claude-accounts/runtime-auth/keychain.test.ts#L11-L39)。该实现服务于 Claude 登录。Orca 的 [Codex 凭据就绪检查](https://github.com/stablyai/orca/blob/686cf1c72c81e2fdaddd25f23181d162356453ef/src/main/codex-accounts/credentials/managed-codex-auth-readiness.ts#L40-L60)读取其管理的 auth.json。

Orca 采用 MIT 许可。此处参考行为和故障场景，独立编写 Rust 实现和测试。Sdable 对所有长度直接调用系统接口，避开交互命令的行长限制。

## Impact

首次引导和设置共用同一接入面板。沿用原服务名和账户名。已写空或被截断的密钥需要用户重新输入。沿用现有连接验证流程。
