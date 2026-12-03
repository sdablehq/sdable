## Why

项目停止仅接收 ACP 资源结果，可能把已结束资源但仍待保存的闲置回收报告为 90806。退出时项目关闭和应用级连接关闭并发，已接纳的断连保存必须在普通写入门禁关闭后仍能完成。

## What Changes

- 让项目停止和应用退出接收同一个原闲置回收结果。
- 以项目原激活授权保存断连；真实保存失败保留原实例和诊断。

## Impact

- 受影响能力：`agent-connection` 的闲置运行资源回收，与 `application-lifecycle` 的现有关闭顺序衔接。
- 受影响实现：Desktop Host 的 SessionController、ACP owner 及项目停止与退出路径。
