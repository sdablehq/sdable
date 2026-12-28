## Why

Agent 在回复中用 Markdown 嵌入本地截图时，桌面 WebView 将文件路径当作应用资源地址，用户只能看到破图标记。普通回复和长回复均受影响。

## What Changes

聊天中的图片按所属会话定位。Host 只读校验位图，界面在接近可视区域时读取并缓存，支持放大和失败后重试。参考 Orca 的[聊天图片预览](https://github.com/stablyai/orca/blob/41a4fd752a469fe2adf622988c7184127ee0ebd0/src/renderer/src/components/native-chat/media/images/NativeChatMarkdownImage.tsx#L133-L195)与[项目外图片规则](https://github.com/stablyai/orca/blob/41a4fd752a469fe2adf622988c7184127ee0ebd0/src/main/ipc/filesystem/access/local-file-access-resolution.ts#L120-L145)，按工程原则归为 Proven。复用 Sdable 的会话工作目录、读取调度、渲染缓存和放大交互。

## Impact

增加只读命令 `read_chat_image`。本地预览支持 PNG、JPEG、GIF 和 WebP，单图最多 16 MiB、33,554,432 像素。普通文件链接、附件、会话存储和网页图片加载策略保持原行为。临时文件删除后需要恢复原图才能再次读取。
