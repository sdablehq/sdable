## Why
Cursor ACP 的并发 prompt 会终止前一次执行。官方 SDK 在已有 run 上提供文本追加。直接前置方案《为 Provider 提供 ACP 与官方 SDK 两种执行路径》提供运行绑定与操作契约。
## What Changes
替换 Cursor ACP 运行入口，旧 ACP 会话跨协议续聊不属于交付。合并旧档位占用条款与目录映射，改写 ACP 配置、CLI 检测及输入编码要求。沿用用户正文回放、公共队列、停止与权限规则。