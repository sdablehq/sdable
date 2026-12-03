# 责任边界与问题归集

| 现象与触发条件 | 证据与根因 | owner 与修复 |
| --- | --- | --- |
| 真实 Agent 使用 `requests: Array<string>` 并逐项 `JSON.stringify`，Host 解析失败 | 2026-10-13 的真实调用与错误身份 `c407c72f-f3cb-4b45-a2f0-1dcf5dc790ce` 对应；改用对象数组后成功。Host 顶层声明对象项，材料 `oneOf` 分支未声明 `items` | Host 批量工具声明；共享完整属性 schema，使顶层与各操作分支都可描述实际输入 |
| Guides 分支也只声明数组而遗漏项边界 | 同一声明位置，根因相同；尚无对应实际失败 | 复用同一属性定义保留字符串 ID、长度和数量边界，不新增兼容或转换路径 |

MCP sidecar 与 Rust bridge 原样传递 schema 和请求，没有把对象改成字符串。Core 的严格反序列化是正确拒绝边界。修复不接受字符串编码的对象，也不复制 Provider 的类型生成器。

JSON Schema 的 `oneOf` 要求恰好一个子 schema 匹配，`items` 描述数组元素。现有整体 schema 并不允许字符串项，但仅遍历分支的工具类型消费者缺少完整输入形状。采用完整分支及共享属性定义，适配已观察到的消费者；不引入新协议、schema 框架或第二业务规则。

来源：通过 Context7 核对的 [JSON Schema 组合](https://json-schema.org/understanding-json-schema/reference/combining) 与 [数组项](https://json-schema.org/understanding-json-schema/reference/array) 文档。消费者错误类型及恢复结果来自本机真实调用记录，不能推广为所有 Provider 均有相同表现。

## 验证边界

先让既有 MCP stdio 回归在缺失材料分支 `items` 上失败，再补全声明并验证成功读取、非法输入拒绝及恢复。真实 Codex ACP 继续使用生产 Host 工具与 sidecar；其调用成功和生成类型分别核对。测试及 commit 不代表正式 App 已更新或 Human Accept。
