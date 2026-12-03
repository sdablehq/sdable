use super::*;
use sdable_core::{
    authority::ChangeId,
    session::{SessionId, SessionStatus},
};

#[derive(Debug, Default)]
pub(crate) struct ClosingBatch {
    pub updated: Vec<SessionId>,
    pub unchanged: Vec<SessionId>,
    pub unconfirmed: Vec<SessionId>,
}
impl ClosingBatch {
    pub(crate) fn detail(&self, elapsed: Duration) -> String {
        format!(
            "检查 {} 个会话；实际更新 {}；无需更新 {}；仍未确认关闭 {}；批次数据库工作用时 {} ms（不含进度接纳与结果发布）；未确认：{}",
            self.updated.len() + self.unchanged.len() + self.unconfirmed.len(),
            self.updated.len(),
            self.unchanged.len(),
            self.unconfirmed.len(),
            elapsed.as_millis(),
            self.unconfirmed
                .iter()
                .map(|id| id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

pub(crate) fn settle_closed_sessions(
    controller: &agent_runtime::SessionController,
    project: &ProjectId,
    change: &ChangeId,
    checked: &[SessionId],
    closing: Option<&sdable_core::acceptance::AcceptClosing>,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> Result<ClosingBatch, ErrorInput> {
    controller
        .with_closing_sessions(project, change, permit, |sessions, has_active_turn| {
            let mut next = sessions.clone();
            let mut result = ClosingBatch::default();
            for id in checked {
                let current = sessions.session(id).ok_or_else(|| {
                    ErrorInput::message(format!(
                        "会话关闭结果核验失败：{} 不在所属 Change 中",
                        id.as_str()
                    ))
                })?;
                if current.project_id != *project || current.change_id() != Some(change) {
                    return Err(ErrorInput::message(format!(
                        "会话关闭结果作用域不匹配：{}",
                        id.as_str()
                    )));
                }
                if close_unconfirmed(id, closing, || has_active_turn(id)) {
                    result.unconfirmed.push(id.clone());
                    continue;
                }
                if current.status == SessionStatus::Archived
                    || connection_observation_unchanged(
                        &current,
                        SessionStatus::Disconnected,
                        &None,
                        sessions.has_child_start_failure(id),
                    )
                {
                    result.unchanged.push(id.clone());
                    continue;
                }
                next.record_connection(
                    id,
                    runtime_event_id("accept-session-closed"),
                    current.revision,
                    SessionStatus::Disconnected,
                    None,
                )
                .map_err(ErrorInput::source)
                .map_err(|error| error.context(format!("保存会话关闭结果：{}", id.as_str())))?;
                result.updated.push(id.clone());
            }
            if !result.updated.is_empty() {
                sessions.persist(next).map_err(|error| {
                    error.context(format!(
                        "批量保存会话关闭结果：{}",
                        result
                            .updated
                            .iter()
                            .map(|id| id.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                })?;
            }
            Ok(result)
        })
        .map_err(|error| {
            error.context(format!(
                "会话关闭结果范围：{}",
                checked
                    .iter()
                    .map(|id| id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        })
}

pub(in crate::commands) fn is_close_unconfirmed(
    controller: &agent_runtime::SessionController,
    id: &SessionId,
    closing: Option<&sdable_core::acceptance::AcceptClosing>,
) -> bool {
    close_unconfirmed(id, closing, || controller.has_active_turn(id.as_str()))
}

fn close_unconfirmed(
    id: &SessionId,
    closing: Option<&sdable_core::acceptance::AcceptClosing>,
    has_active_turn: impl FnOnce() -> bool,
) -> bool {
    closing.is_none_or(|closing| {
        closing
            .remaining
            .iter()
            .any(|item| item.session_id == id.as_str())
    }) || has_active_turn()
}

#[cfg(test)]
mod tests;
