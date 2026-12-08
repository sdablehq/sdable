## Decisions

- 自动入口识别合入 main 的 App Release PR，以该 PR 的合并 SHA 检出源码。版本取该提交的 App 版本文件，tag 沿用 v<version>，说明取同一提交的 App CHANGELOG 对应段落。普通 PR、关闭未合并的 PR 和其他产品的候选不触发 macOS 出包。
- 复用 Production build 的 production 配置、严格 notices、签名、DMG 公证、staple 验证及 Gatekeeper 检查。以通过最终验证的 DMG 原字节计算 SHA-256，先保存该次运行可恢复的文件，再上传草稿。正文记录版本、合并 SHA、用户说明、附件名、摘要与运行链接。
- 按 App tag 串行交付。创建草稿前回读已有 tag 与 Release 并核对提交。上传后回读附件并校验摘要，验证完成才报告可验收。GitHub Actions 摘要给出草稿链接；维护者从草稿验包，在 Releases 点击 Publish release。
- 失败记录阶段及可用材料。公证或验证失败停在打包阶段。上传超时或响应丢失时先读远端；相同附件摘要视为该步完成，缺件从留存材料补传。同名异摘要、同 tag 异提交或既有已公开资产冲突，报告冲突并保留现场。已验证材料过期且无远端附件时，从原提交重新构建并完成整套验证；已存在无法核实的远端字节时保留现场。
- 首版继续执行独立公开源码树门禁、实际原生安装和真实 Agent 验收。对草稿交付和公开后匿名下载分别记录事实。