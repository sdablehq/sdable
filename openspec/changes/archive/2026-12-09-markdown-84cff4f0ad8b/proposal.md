## Why

Agent 已能把磁盘文档作为 Markdown 链接交付。用户目前还需要手动找到并打开文件。

## What Changes

修改 user-interface/markdown-reader 的「Markdown 外链保留应用界面」。共享阅读器发起用户选择的打开操作，桌面 Host 解析来源并请求系统默认应用。验收结果是从真实消息一次打开正确文档，失败后在原处恢复。前提为本机桌面 Host、明确的文件引用及可用的来源上下文（相对路径）。本能力独立于受管 Preview。