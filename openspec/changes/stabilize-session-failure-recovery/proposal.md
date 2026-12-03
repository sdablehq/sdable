# 收敛 Session 历史读取与故障恢复

Status: Proposed; implementation authorized; Current promotion and Human Accept not implied.

## Why

打开含项目级 Definition 候选的历史 Session 会在异步线程内进入同步 Git 桥接；panic 解栈关闭所持项目句柄。后台对账随后逐 Session 重复访问同一个失效句柄，重新分配错误身份，并每五秒再次执行。前端自动读取也可能持续重复失败。

## What Changes

- 历史页与完成 Turn 的结果投影由同一等待完成的阻塞入口执行，Git 校验不持 Session/Turn 锁。
- 项目句柄关闭由句柄 owner 分配一次稳定、带项目上下文的错误；所有后续观察保留该身份。
- 对账按实际项目和工作项限制自动尝试，共享存储关闭立即停止项目扫描；独立项目和工作项继续。
- 受影响的自动读取失败后暂停，保留旧事实，明确恢复触发；定时器不重新激活失败读取。

## Capabilities

### Modified Capabilities

- agent-conversation
- error-reporting
- entity-read-projection

## Scope

不改变存储格式、Provider Prompt 重发、Human 确认、Accept 或发布。此次为外部工程修复，不宣称由 Sdable 自托管。
