## Why

从 Settings 提交一条 48 字节的合成密钥，Host 报告保存成功，隔离系统钥匙串实际只有 44 字节。命令先裁掉了首尾空白，再拿处理后的值核对，下一次启动得到的值与用户确认的不同。

## What Changes

保留现有空白输入拒绝规则，对非空密钥按提交原文保存并核对。沿用现有账户归属、失效顺序和显式复查。旧凭据不改写，已经被裁掉的字符需由用户重新输入。

## Proven

沿用 fix-agent-api-key-entry 的原生存储与精确回读，复用 Rust 的 change_api_key、系统钥匙串及原有命令。Orca 9cd26919 的 src/main/claude-accounts/runtime-auth/keychain.ts 只对照按账户核对读写。Sdable 的不透明密钥无需对内容做格式转换。

## Impact

只涉及 connection-preparation 的凭据保存入口。用途继承、制品发布、会话绑定和登录均沿用现有行为。
