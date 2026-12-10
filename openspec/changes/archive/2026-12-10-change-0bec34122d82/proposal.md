## Why
代码和终端证据当前由 Agent 填写正文。复核者需要核对指定版本、指定行上的实际内容。
## What Changes
代码按文件定位，终端按执行前分配的日志定位。Host 在提交时取样并保存不可变片段。文本、图片和已有绑定继续使用原入口。
## Impact
修改 acceptance-evidence/observations。复用 Git、Attempt 工具发布、Project SQLite 升级和原件读取。align-evidence-review-contract 中的作者摘要和用途绑定沿用现有语义。