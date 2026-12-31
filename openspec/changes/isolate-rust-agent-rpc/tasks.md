## 1. 双向 RPC 消息按方向关联

- [x] 1.1 将分类与写入下沉至 Rust crate，接入 Host 并声明依赖边界。
- [x] 1.2 验证同号请求、非法 method、空结果、换行及写入失败。
- [x] 1.3 回归桌面端的双向分发与错误投影。

## Verification

`cargo test --locked --offline -p agent-transport` 通过 7 项。双向握手在同一条字节流注入同号请求和非法 method，然后接收真实响应。另测写帧转义和刷新失败。

干净构建的桌面 Host 15 项定向测试通过，覆盖消息方向、原生错误对象、脱敏、管道失败与模型发现重试。
