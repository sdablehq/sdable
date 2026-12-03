## ADDED Requirements

### Requirement: 输入图片随原消息结构化投影

Host SHALL 在同一输入事件上投影正文及真实图片源，图片 SHALL NOT 编码为用户正文中的 Markdown 或 base64 文本。实时派发与已确认引导 SHALL 使用本次实际提交的图片；历史回放 SHALL 使用 Provider 返回的 typed image 内容，或该 Provider 明确声明的回放图片标记。通用投影 SHALL NOT 从普通 Markdown、外部链接或本地路径推断图片。该展示投影 SHALL 保留原有 Core 锚点、来源、预设标题及同一输入的图片顺序，不建立正文持久存储，不修改发送协议、准入指纹或队列事实。

#### Scenario: 普通提交及引导显示完整图片输入

- **WHEN** 包含图片的输入被正常派发或确认 injected
- **THEN** 同一 Human 输入事件 SHALL 保留精确正文及本次真实图片，只有图片的输入 SHALL 不丢失
- **AND** Agent SHALL 继续收到原有独立 ACP 图片块，图片展示 SHALL NOT 产生额外 Turn 或重复发送

#### Scenario: 回放保留已返回图片及来源边界

- **WHEN** Provider 为同一协议消息返回图片块和可验证输入帧，或返回普通图片消息
- **THEN** Host SHALL 将真实图片源投影在同一输入事件，图片在帧前后均不干扰身份核对，Provider 明确声明的回放图片标记按其位置投影，正文中的普通 Markdown SHALL 保持原文
- **AND** Provider 未返回图片内容或 URI 时 SHALL NOT 按图片数量、文本链接、其他 Session 或缓存补造图片；无协议身份的内容 SHALL 继续保持原有可证明的归属边界

#### Scenario: Codex 内嵌图片跨重启回放

- **WHEN** Codex 原生历史包含由 Sdable 发送的 image data URL，或用户正文中完整的 `[@image](data:...)` 标记
- **THEN** Codex Provider SHALL 在原消息身份内将原生 image 字段，以及每个携带可解码内嵌图片数据的完整标记，映射为携带原始 MIME/base64 的 ACP image，保留标记外文字与相对位置
- **AND** Host 与 UI SHALL 在重启读取后显示同一图片，不把图片写入普通正文，不通过通用 Markdown 解析、外部地址或本地文件恢复图片
- **AND** 原生内容只有外部 URI 或本地路径、没有内嵌数据时 SHALL 保留既有引用，不声明图片像素已恢复
