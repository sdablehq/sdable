## 1. 接入工具
- [ ] 同步代码证据字段的公布 Schema 与 Rust 参数校验，复用 Git OID 判断与字段级拒绝；保留工作区来源、Git 精确解析和引用重放路径。

## 2. 验收
- [ ] 由真实 Agent 在 Running Attempt 提交短号，核对 evidence.commit、isError=true、调用记录、零故障报告、零 Toast、零 Evidence/Binding 写入。改用正确长号后验证原文、提交身份与回执；省略字段时验证读取接纳时工作区。
- [ ] 用窄范围契约测试覆盖 40/64 位外形、错误长度、非法字符、全零及成功解析后发现的缩写。制造真实 Git 读取故障，核对 Agent 诊断与 Human 单次同源报告；恢复读取后重提成功。
- [ ] 执行 OpenSpec strict、Scenario coverage、受影响 Host 与桌面检查，分别记录原生和真实 Agent 的实际结果。

## 3. 按生产路径核对
- [ ] 对照设计表核对公布字段、Rust 解码与 Git 来源读取；从 MCP 确认字段错误到达 Agent，明显无效值未进入 Git；合法 SHA-256 形态及 40 位前缀解析不匹配走各自既定结果。
- [ ] 分别出示短号、修正提交、仓库真实故障与恢复后的证据。标清 Host 测试、桌面通知测试和真实 Agent 的实际执行结果。