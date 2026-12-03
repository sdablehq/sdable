## ADDED Requirements

### Requirement: Composer 展示当前图片附件

Composer SHALL 从现有 assistant-ui 附件 runtime 的 File 或 image content 显示图片缩略图，保留可识别的文件名和移除操作。预览 SHALL NOT 建立第二份附件状态、改写提交图片或依赖发送后才能生成的数据。临时 object URL SHALL 在对应 File 被替换或组件卸载时释放；普通正文、发送状态和模型刷新 SHALL NOT 重建同一 File 的预览。

#### Scenario: 添加或移除图片草稿

- **WHEN** Human 通过附件入口或粘贴加入图片
- **THEN** Composer SHALL 显示实际图片缩略图；只有图片时仍可按现有模型准入发送
- **AND** 移除图片 SHALL 清除同一附件及其临时预览资源，不发送图片内容

#### Scenario: 未接纳或队列编辑恢复图片

- **WHEN** 明确未接纳的提交恢复附件，或待发消息编辑成功将图片放回主 Composer
- **THEN** 恢复的图片 SHALL 显示缩略图，重新发送 SHALL 携带原图片一次
- **AND** 晚回执 SHALL 继续遵守既有草稿恢复资格，不覆盖新输入
