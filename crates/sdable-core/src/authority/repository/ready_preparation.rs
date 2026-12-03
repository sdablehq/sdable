use super::*;
use crate::{
    action::{ActionExecution, ready_request::ReadyRequest},
    error::ErrorInput,
};

impl AuthorityRepository {
    pub fn ready_preparation_context(
        &self,
        project: &ProjectId,
        change_id: &ChangeId,
        request: &ReadyRequest,
        preflight: bool,
    ) -> Result<
        (
            ActionExecution,
            ChangeRecord,
            AttemptRecord,
            crate::change_runtime::CapabilityDecision,
        ),
        ErrorInput,
    > {
        self.with_read_snapshot(|repository| {
            let authority = hydrate::change_detail(&repository.db, project, change_id)?;
            let change = authority.changes().find(|change| &change.id == change_id)
                .cloned().ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
            if &change.project_id != project { return Err(AuthorityError::ProjectMismatch.into()); }
            if repository.has_pending_change_commit(project, change_id)? {
                return Err(AuthorityError::Persistence(
                    "Change has an incomplete durable commit; retry its operation to recover".into(),
                ).into());
            }
            let execution = repository.action_execution(project, &request.execution_id)?
                .ok_or("ImplementChange execution disappeared")?;
            if execution.kind != crate::action::ActionKey::ImplementChange
                || execution.project_id != *project || execution.change_id.as_ref() != Some(change_id)
                || execution.attempt_id != change.attempt_id {
                return Err(crate::error::ErrorScope::named("changeAuthorityRejected")
                    .rejection("Ready execution belongs to another Change or Attempt").into());
            }
            if !preflight {
                let current = repository.ready_request_for_change(project, change_id, &request.request_id)?;
                if !current.is_some_and(|current| current.status == crate::work_round::SubmissionStatus::Working
                    && current.execution_id == request.execution_id
                    && current.round_id == request.round_id
                    && current.requester_session_id == request.requester_session_id
                    && current.requester_turn_id == request.requester_turn_id
                    && current.commit_message == request.commit_message) {
                    return Err(crate::error::ErrorScope::named("changeAuthorityRejected")
                        .rejection("The original Ready request is no longer working").into());
                }
            }
            let attempt = change.attempt_id.as_ref().and_then(|id| authority.attempt(id))
                .ok_or("ImplementChange Attempt disappeared")?;
            let mut query = repository.db.prepare(
                "SELECT id FROM work_actions WHERE change_id=?1 AND json_extract(record_json,'$.kind')='implementChange' AND json_extract(record_json,'$.status')='active'"
            )?;
            let active = query.query_map([change_id.as_str()], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            let capability = crate::change_runtime::request_ready_capability(&change, Some(&attempt), &authority, active);
            Ok((execution, change, attempt, capability))
        })
    }
}
