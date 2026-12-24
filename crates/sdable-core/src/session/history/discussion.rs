use super::*;
use crate::authority_storage::AuthorityRepository;
use rusqlite::OptionalExtension;

impl AuthorityRepository {
    pub fn worker_discussion(&self, worker: &AgentSession) -> Result<Option<String>, ErrorInput> {
        if worker.trigger.map(AgentTrigger::intent) != Some(AgentIntent::Execute)
            || worker.parent_session_id.is_some()
        {
            return Ok(None);
        }
        let Some(change) = worker.subject.as_ref().and_then(SessionSubject::change_id) else {
            return Ok(None);
        };
        let Some(attempt) = worker.attempt_id.as_ref() else {
            return Ok(None);
        };
        let active = self.change(&worker.project_id, change)?;
        if active.stage != crate::authority::Stage::Running
            || active.attempt_id.as_ref() != Some(attempt)
        {
            return Ok(None);
        }
        self.db
            .query_row(
                "SELECT worker_discussion_json FROM change_definitions WHERE change_id=?1
           AND json_type(worker_discussion_json,'$.excerpt')='array'",
                [change.as_str()],
                |r| r.get(0),
            )
            .optional()
            .map_err(ErrorInput::from)
    }
}
