## Decisions

1. 复用项目内现有草稿身份和会话关联。每次独立创建分配自己的专项 ID，同一请求的重放沿用原回执。
2. 在 InitiativePlanRepository 创建入口移除 active_draft_for_session 检查、查询和专用方法。成员与前序继续按请求中的 initiativePlanId 定位。
3. 既有来源记录可直接参与同一会话的多专项读取，无需迁移或清理旧草稿。